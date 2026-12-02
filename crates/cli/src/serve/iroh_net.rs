//! The iroh transport: QUIC between nodes addressed by a node id (an Ed25519 key of the endpoint's own,
//! kept in `<git dir>/ratchet/serve/iroh.key`), reached at the direct addresses a ticket names, through a
//! relay when one is configured, or found by discovery when that is. Each peer connection is one QUIC
//! connection carrying one bidirectional stream, and the stream is all the rest of the daemon sees: the
//! Noise handshake, the signed `hello` and every bound run over it as over TCP. A node id is an address,
//! nothing more; iroh's own TLS proves only that the other end holds it, and membership is still the
//! `hello`'s.
//!
//! iroh's TLS agrees its keys by X25519 with ML-KEM-768 ([`tls`]), so bytes recorded on the way can't be read
//! later by whoever breaks X25519 alone. The Noise channel inside is X25519 only, under a key derived from the
//! ledger's id, which everyone who can read the repository knows.
//!
//! Nothing here is contacted unless configured: no relay (iroh's public ones, or a team's own, only when
//! `relay` says so), no discovery (n0's DNS and pkarr only when `discovery = "n0"`), and no port mapping on
//! the router (UPnP, NAT-PMP, PCP only when `portmap = true`).
//!
//! iroh is async; the daemon isn't. The transport owns a small runtime of its own, and its streams are
//! blocking `Read` and `Write` that wait on it, with the timeouts the daemon sets.

use super::ticket::{Relay, Settings, Ticket};
use super::transport::{Closer, Duplex, Incoming as Came, Listener, Transport, Via};
use ::iroh::endpoint::{
    BindOpts, Connection, IncomingAddr, PortmapperConfig, QuicTransportConfig, RecvStream,
    SendStream, VarInt, presets,
};
use ::iroh::{
    Endpoint, EndpointAddr, NetReportConfig, RelayMode, RelayUrl, SecretKey, TransportAddr,
};
use client::{Error, Result};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::Semaphore;

/// What both ends say they speak, in QUIC's handshake. The peer protocol's own version is in `hello`.
const ALPN: &[u8] = b"ratchet/serve/1";
/// QUIC handshakes with strangers under way at once, and how long one may take, with its stream opened.
const HANDSHAKES: usize = 32;
const HANDSHAKE: Duration = Duration::from_secs(5);
/// Connections handed to the daemon and not yet taken.
const QUEUE: usize = 32;
/// The least time a dial gets: a relay or a path through a NAT takes longer than a TCP connect.
const DIAL: Duration = Duration::from_secs(10);
/// What a connection may hold of the other end's bytes before it proves itself, and after.
const WINDOW_STRANGER: u32 = 64 * 1024;
const WINDOW_PEER: u32 = 16 * 1024 * 1024;
const STREAM_WINDOW: u32 = 4 * 1024 * 1024;

fn err(what: &str, e: impl std::fmt::Display) -> Error {
    Error::new(format!("iroh: {what}: {e}"))
}

fn addr(text: &str) -> Result<SocketAddr> {
    text.to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
        .ok_or_else(|| Error::new(format!("iroh: `{text}` isn't an address and port")))
}

/// iroh's TLS: aws-lc-rs, offering X25519 with ML-KEM-768 first, so two daemons always agree on it. The
/// classical groups follow only for what the endpoint reaches over HTTPS: a relay, and DNS over HTTPS with
/// discovery, which may not speak the hybrid. Named here, not left to iroh's preset, which picks ring when any
/// crate turns on `tls-ring`, or to rustls's `prefer-post-quantum`, which puts the hybrid last when off.
pub(crate) fn tls() -> Arc<rustls::crypto::CryptoProvider> {
    use rustls::crypto::aws_lc_rs::{default_provider, kx_group};
    let mut provider = default_provider();
    provider.kx_groups = vec![
        kx_group::X25519MLKEM768,
        kx_group::X25519,
        kx_group::SECP256R1,
        kx_group::SECP384R1,
    ];
    Arc::new(provider)
}

/// An iroh endpoint and the runtime that drives it.
pub(crate) struct Iroh {
    rt: Arc<Runtime>,
    ep: Endpoint,
    settings: Settings,
    /// Whether a listener took the connections that arrive.
    listening: Mutex<bool>,
    /// Strangers turned away before they could start proving themselves; the daemon's own count.
    turned_away: Arc<AtomicU64>,
}

impl Iroh {
    /// Binds an endpoint with this secret key: its node id is the key's public half.
    pub(crate) fn start(
        settings: &Settings,
        port: u16,
        secret: [u8; 32],
        turned_away: Arc<AtomicU64>,
    ) -> Result<Iroh> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("ratchet-iroh")
            .enable_all()
            .build()
            .map_err(|e| err("can't start its runtime", e))?;
        let quic = QuicTransportConfig::builder()
            .max_concurrent_bidi_streams(VarInt::from_u32(1))
            .max_concurrent_uni_streams(VarInt::from_u32(0))
            .datagram_receive_buffer_size(None)
            .stream_receive_window(VarInt::from_u32(STREAM_WINDOW))
            .receive_window(VarInt::from_u32(WINDOW_STRANGER))
            .build();
        let mut b = Endpoint::builder(presets::Empty)
            .crypto_provider(tls())
            .secret_key(SecretKey::from_bytes(&secret))
            .alpns(vec![ALPN.to_vec()])
            .transport_config(quic)
            .portmapper_config(if settings.portmap {
                PortmapperConfig::default()
            } else {
                PortmapperConfig::Disabled
            })
            .clear_ip_transports();
        b = match &settings.relay {
            Relay::None => b
                .relay_mode(RelayMode::Disabled)
                .net_report_config(NetReportConfig::minimal()),
            Relay::Default => b.relay_mode(RelayMode::Default),
            Relay::Url(u) => {
                let url: RelayUrl = u.parse().map_err(|e| err(&format!("relay `{u}`"), e))?;
                b.relay_mode(RelayMode::Custom(url.into()))
            }
        };
        if settings.bind.is_empty() {
            b = b
                .bind_addr(SocketAddr::from(([0, 0, 0, 0], port)))
                .map_err(|e| err("bind", e))?
                .bind_addr_with_opts(
                    SocketAddr::from(([0u16; 8], port)),
                    BindOpts::default().set_is_required(false),
                )
                .map_err(|e| err("bind", e))?;
        }
        for a in &settings.bind {
            b = b.bind_addr(addr(a)?).map_err(|e| err("bind", e))?;
        }
        for a in &settings.external {
            b = b.external_addr(addr(a)?);
        }
        if settings.discovery {
            use ::iroh::address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver};
            b = b
                .address_lookup(PkarrPublisher::n0_dns())
                .address_lookup(PkarrResolver::n0_dns())
                .address_lookup(DnsAddressLookup::n0_dns());
        }
        let ep = rt
            .block_on(b.bind())
            .map_err(|e| err("can't bind its endpoint", e))?;
        Ok(Iroh {
            rt: Arc::new(rt),
            ep,
            settings: settings.clone(),
            listening: Mutex::new(false),
            turned_away,
        })
    }

    /// This endpoint's node id, in hex.
    pub(crate) fn id(&self) -> String {
        self.ep.id().to_string()
    }

    pub(crate) fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Where peers reach this machine now: its node id, the addresses it is bound at (and any given as
    /// external), and its relay once it has one.
    pub(crate) fn ticket(&self) -> Ticket {
        let a = self.ep.addr();
        let mut addrs: Vec<SocketAddr> = a.ip_addrs().copied().collect();
        addrs.sort();
        addrs.dedup();
        let relay = a
            .relay_urls()
            .next()
            .map(|u| u.to_string())
            .or(match &self.settings.relay {
                Relay::Url(u) => Some(u.clone()),
                _ => None,
            });
        Ticket {
            node: *self.ep.id().as_bytes(),
            addrs,
            relay,
        }
    }

    /// Takes QUIC connections as they arrive, at most [`HANDSHAKES`] at once, each with [`HANDSHAKE`] to
    /// finish and open its stream; anything past that is ignored, unanswered.
    fn accept_loop(&self, tx: SyncSender<Opened>) {
        let ep = self.ep.clone();
        let away = self.turned_away.clone();
        let permits = Arc::new(Semaphore::new(HANDSHAKES));
        self.rt.spawn(async move {
            while let Some(incoming) = ep.accept().await {
                let Ok(permit) = permits.clone().try_acquire_owned() else {
                    away.fetch_add(1, Ordering::Relaxed);
                    incoming.ignore();
                    continue;
                };
                let origin = match incoming.remote_addr() {
                    IncomingAddr::Ip(a) => a.ip().to_string(),
                    IncomingAddr::Relay { endpoint_id, .. } => format!("iroh {endpoint_id}"),
                    _ => "iroh".to_string(),
                };
                let (tx, away) = (tx.clone(), away.clone());
                tokio::spawn(async move {
                    let opened = tokio::time::timeout(HANDSHAKE, async move {
                        let conn = incoming.accept().ok()?.await.ok()?;
                        let (send, recv) = conn.accept_bi().await.ok()?;
                        Some((conn, send, recv))
                    })
                    .await;
                    drop(permit);
                    let Ok(Some((conn, send, recv))) = opened else {
                        return;
                    };
                    let opened = Opened {
                        conn: conn.clone(),
                        send,
                        recv,
                        origin,
                    };
                    if tx.try_send(opened).is_err() {
                        away.fetch_add(1, Ordering::Relaxed);
                        conn.close(VarInt::from_u32(0), b"busy");
                    }
                });
            }
        });
    }
}

fn target(t: &Ticket) -> std::result::Result<EndpointAddr, String> {
    let id = ::iroh::EndpointId::from_bytes(&t.node).map_err(|e| format!("its node id: {e}"))?;
    let mut addrs: Vec<TransportAddr> = t.addrs.iter().map(|a| TransportAddr::Ip(*a)).collect();
    if let Some(r) = &t.relay {
        let url: RelayUrl = r.parse().map_err(|e| format!("its relay: {e}"))?;
        addrs.push(TransportAddr::Relay(url));
    }
    Ok(EndpointAddr::from_parts(id, addrs))
}

impl Transport for Iroh {
    fn dial(&self, addr: &str, timeout: Duration) -> std::result::Result<Box<dyn Duplex>, String> {
        let t = Ticket::parse(addr)?;
        if t.node == *self.ep.id().as_bytes() {
            return Err("this machine's own node id".into());
        }
        let to = target(&t)?;
        let ep = self.ep.clone();
        let opened = self.rt.block_on(async move {
            tokio::time::timeout(timeout.max(DIAL), async move {
                let conn = ep.connect(to, ALPN).await.map_err(|e| e.to_string())?;
                let (send, recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
                Ok::<_, String>((conn, send, recv))
            })
            .await
        });
        let (conn, send, recv) = match opened {
            Ok(r) => r?,
            Err(_) => return Err("no answer in time".into()),
        };
        Ok(Box::new(Stream::new(
            self.rt.clone(),
            conn,
            send,
            recv,
            t.node_hex(),
        )))
    }

    /// The endpoint is bound already; this hands its connections to one listener.
    fn listen(&self, _addr: &str) -> Result<Box<dyn Listener>> {
        let mut listening = self
            .listening
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *listening {
            return Err(Error::new("iroh: already listening"));
        }
        *listening = true;
        let (tx, rx) = mpsc::sync_channel(QUEUE);
        self.accept_loop(tx);
        Ok(Box::new(Arrivals {
            iroh: self.ticket().short(),
            rt: self.rt.clone(),
            rx,
        }))
    }

    fn shutdown(&self) {
        let ep = self.ep.clone();
        let _ = self.rt.block_on(async move {
            tokio::time::timeout(Duration::from_secs(2), ep.close()).await
        });
    }
}

/// A connection the endpoint took, with its stream opened. It holds nothing of the runtime, so a task
/// that drops one never drops the runtime it runs on.
struct Opened {
    conn: Connection,
    send: SendStream,
    recv: RecvStream,
    origin: String,
}

/// Connections the endpoint took, for the daemon's accepting thread.
struct Arrivals {
    iroh: String,
    rt: Arc<Runtime>,
    rx: Receiver<Opened>,
}

impl Listener for Arrivals {
    fn addr(&self) -> String {
        self.iroh.clone()
    }

    fn accept(&mut self) -> Option<Came> {
        match self.rx.recv_timeout(Duration::from_millis(50)) {
            Ok(o) => {
                let node = o.conn.remote_id().to_string();
                Some(Came {
                    from: format!("iroh:{node}"),
                    origin: o.origin,
                    stream: Box::new(Stream::new(self.rt.clone(), o.conn, o.send, o.recv, node)),
                })
            }
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                std::thread::sleep(Duration::from_millis(50));
                None
            }
        }
    }
}

/// One QUIC stream as a blocking duplex stream.
struct Stream {
    rt: Arc<Runtime>,
    conn: Connection,
    send: Option<SendStream>,
    recv: RecvStream,
    read_timeout: Option<Duration>,
    write_timeout: Option<Duration>,
    node: String,
}

impl Stream {
    fn new(
        rt: Arc<Runtime>,
        conn: Connection,
        send: SendStream,
        recv: RecvStream,
        node: String,
    ) -> Stream {
        Stream {
            rt,
            conn,
            send: Some(send),
            recv,
            read_timeout: None,
            write_timeout: None,
            node,
        }
    }
}

fn timed_out() -> io::Error {
    io::Error::from(ErrorKind::TimedOut)
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let t = self.read_timeout;
        let recv = &mut self.recv;
        self.rt.block_on(async move {
            let read = recv.read(buf);
            let r = match t {
                Some(t) => tokio::time::timeout(t, read)
                    .await
                    .map_err(|_| timed_out())?,
                None => read.await,
            };
            r.map(|n| n.unwrap_or(0)).map_err(io::Error::other)
        })
    }
}

/// The sending half, with the runtime it waits on.
struct Sender {
    rt: Arc<Runtime>,
    send: SendStream,
    timeout: Option<Duration>,
}

fn send(
    rt: &Runtime,
    s: &mut SendStream,
    timeout: Option<Duration>,
    buf: &[u8],
) -> io::Result<usize> {
    rt.block_on(async move {
        let write = s.write(buf);
        let r = match timeout {
            Some(t) => tokio::time::timeout(t, write)
                .await
                .map_err(|_| timed_out())?,
            None => write.await,
        };
        r.map_err(io::Error::other)
    })
}

impl Write for Sender {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        send(&self.rt, &mut self.send, self.timeout, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let Some(s) = self.send.as_mut() else {
            return Err(io::Error::from(ErrorKind::NotConnected));
        };
        send(&self.rt, s, self.write_timeout, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Duplex for Stream {
    fn set_read_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
        self.read_timeout = t;
        Ok(())
    }

    fn set_write_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
        self.write_timeout = t;
        Ok(())
    }

    fn split_writer(&mut self) -> io::Result<(Box<dyn Write + Send>, Closer)> {
        let send = self
            .send
            .take()
            .ok_or_else(|| io::Error::from(ErrorKind::NotConnected))?;
        let conn = self.conn.clone();
        Ok((
            Box::new(Sender {
                rt: self.rt.clone(),
                send,
                timeout: self.write_timeout,
            }),
            Closer::new(move || conn.close(VarInt::from_u32(0), b"closed")),
        ))
    }

    /// Closing a QUIC connection drops what it hasn't sent yet, where TCP sends it first: what was
    /// written (a refusal, say) is given a second to arrive.
    fn close(&mut self) {
        if let Some(mut s) = self.send.take()
            && s.finish().is_ok()
        {
            let _ = self.rt.block_on(async move {
                tokio::time::timeout(Duration::from_secs(1), s.stopped()).await
            });
        }
        self.conn.close(VarInt::from_u32(0), b"closed");
    }

    fn proven(&mut self) {
        self.conn.set_receive_window(VarInt::from_u32(WINDOW_PEER));
    }

    fn via(&self) -> Via {
        Via {
            transport: "iroh",
            node: Some(self.node.clone()),
        }
    }
}
