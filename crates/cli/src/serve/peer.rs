//! The peer protocol of `ratchet serve`, between two member machines over one duplex byte stream: TCP,
//! iroh's QUIC, or any [`Transport`].
//!
//! 1. **An encrypted channel.** A Noise `NNpsk0` handshake (X25519, ChaCha20-Poly1305, SHA-256) whose
//!    pre-shared key is derived from the ledger's id gives the two ends keys nobody else holds, and a hash of
//!    the handshake that names this session alone. A machine that doesn't know the ledger can't finish it,
//!    so it learns nothing, not even which key would have answered. Every later byte is sealed with those
//!    keys, so a machine between the two, relaying or not, reads nothing and changes nothing.
//! 2. **Who is at each end.** The dialer sends `hello`: the protocol, the ledger's id, its public key, an id
//!    of this daemon's run, and a signature, for a purpose of its own, over all of those, its role and the
//!    session's hash. A relay that ran a handshake of its own with each end holds two sessions with two
//!    hashes, so no signature carries from one to the other. The end that was dialed answers only once the
//!    dialer's signature holds and its key is a live member's in its own copy of the ledger; anyone else is
//!    told `refused`. Then it sends its own `hello`, checked the same way.
//! 3. **The store.** Messages are JSON, each sealed in frames: `sum`, a fingerprint of the paths held;
//!    `ranges`, the set reconciliation that follows when two differ ([`super::recon`]); `new`, `want`,
//!    `items`; and `ping` to keep a quiet connection open.
//!
//! Before a peer has proven itself it gets a few kilobytes and a few seconds, and caps hold how many may be
//! proving themselves at once, from one address and in all, apart from this daemon's own dials. After, each
//! connection has a reader that hands messages to the daemon, waiting while the daemon has a bound of bytes
//! from peers still to read, and a writer with a queue of its own, so a peer that stops reading is dropped
//! rather than holding the daemon up.

use super::transport::{Closer, Duplex, Tcp, Transport, Via};
use client::keys::{self, KeyHolder};
use client::store::{GitRefs, Store};
use client::{Error, Result, hex};
use serde_json::{Value as Json, json};
use sha2::{Digest as _, Sha256};
use snow::{Builder, StatelessTransportState};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

/// The protocol's version.
pub(crate) const PROTOCOL: u64 = 4;
/// The purpose a `hello` is signed for.
pub(crate) const PURPOSE: &str = "application/vnd.ratchet.peer-hello.v4+text";
const NOISE: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
const FRAME: usize = 65535;
const TAG: usize = 16;
const CHUNK: usize = FRAME - TAG;
/// The largest `hello`.
const HELLO_LIMIT: usize = 8 * 1024;
/// The largest message from a peer that proved itself.
pub(crate) const MESSAGE_LIMIT: usize = 16 * 1024 * 1024;
/// The largest item a peer may send or take: items go as hex, so one alone, with its path, fits in a message.
/// A larger one travels only by the git remote.
pub(crate) const ITEM_LIMIT: usize = MESSAGE_LIMIT / 2 - 64 * 1024;
/// Bytes of messages read from peers and not yet handled by the daemon, past which readers wait.
const IN_FLIGHT: usize = 32 * 1024 * 1024;
/// How long a peer has to prove itself, and to send its first frame.
const HANDSHAKE: Duration = Duration::from_secs(10);
const FIRST_FRAME: Duration = Duration::from_secs(3);
/// How many connections that arrived may be proving themselves at once, in all and from one address.
const PROVING_IN: usize = 32;
const PROVING_PER_ADDRESS: usize = 4;
/// How many of this daemon's own dials may be.
const PROVING_OUT: usize = 64;
const CONNECT: Duration = Duration::from_secs(3);
const WRITE: Duration = Duration::from_secs(30);
/// How often a writer with nothing to send says it is still there.
const KEEPALIVE: Duration = Duration::from_secs(20);
/// Messages queued for one peer before it is dropped as not reading.
const QUEUE: usize = 256;
/// Bytes of items in one message.
const BATCH: usize = 1024 * 1024;

/// What a `hello`'s signer signs.
pub(crate) fn transcript(
    role: &str,
    ledger: &str,
    key: &str,
    instance: &str,
    session: &[u8],
) -> Vec<u8> {
    format!(
        "ratchet peer v4\nrole {role}\nledger {ledger}\nkey {key}\ninstance {instance}\nsession {}\n",
        hex::encode(session)
    )
    .into_bytes()
}

/// The handshake's pre-shared key: known to whoever knows the ledger's id.
fn psk(ledger: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"ratchet peer psk v1\n");
    h.update(ledger.as_bytes());
    h.finalize().into()
}

/// This machine, as its connections need it.
pub(crate) struct Local {
    /// The ledger's id, in hex.
    pub(crate) ledger: String,
    /// What holds the key it proves itself with: a key file, or the signer process.
    pub(crate) key: Box<dyn KeyHolder>,
    /// Its public half, as text.
    pub(crate) public: String,
    /// This run of the daemon, so two machines with one key, or a restart, are told apart.
    pub(crate) instance: String,
    /// Every live member's key, as text, to the name it signs as. Kept current by the daemon.
    pub(crate) members: RwLock<BTreeMap<String, String>>,
    /// How long a connection may be silent before it is dropped.
    pub(crate) idle: Duration,
    /// Where the store is, for writers that send items.
    pub(crate) store: PathBuf,
    /// Bytes of messages read and not yet handled; the daemon takes each message's off once handled.
    pub(crate) in_flight: AtomicUsize,
    /// Connections turned away before they could start, as too many were proving themselves.
    pub(crate) turned_away: Arc<AtomicU64>,
    /// How peers are dialed and listened for.
    pub(crate) transport: Arc<dyn Transport>,
    proving_in: Mutex<BTreeMap<String, usize>>,
    proving_out: AtomicUsize,
}

impl Local {
    pub(crate) fn new(
        ledger: String,
        key: Box<dyn KeyHolder>,
        members: BTreeMap<String, String>,
        idle: Duration,
        store: PathBuf,
    ) -> Result<Local> {
        Ok(Local {
            ledger,
            public: key.public_text()?,
            key,
            instance: random_hex(16)?,
            members: RwLock::new(members),
            idle,
            store,
            in_flight: AtomicUsize::new(0),
            turned_away: Arc::new(AtomicU64::new(0)),
            transport: Arc::new(Tcp),
            proving_in: Mutex::new(BTreeMap::new()),
            proving_out: AtomicUsize::new(0),
        })
    }

    fn is_member(&self, key: &str) -> bool {
        self.members
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(key)
    }

    /// A place for a connection that arrived from `origin` (for TCP, an IP address) to prove itself, if
    /// one is free.
    pub(crate) fn slot_in(self: &Arc<Self>, origin: &str) -> Option<Slot> {
        let mut m = self
            .proving_in
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let all: usize = m.values().sum();
        let here = m.get(origin).copied().unwrap_or(0);
        if all >= PROVING_IN || here >= PROVING_PER_ADDRESS {
            self.turned_away.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        m.insert(origin.to_string(), here + 1);
        Some(Slot {
            local: self.clone(),
            origin: Some(origin.to_string()),
        })
    }

    fn slot_out(self: &Arc<Self>) -> Option<Slot> {
        if self.proving_out.fetch_add(1, Ordering::Relaxed) >= PROVING_OUT {
            self.proving_out.fetch_sub(1, Ordering::Relaxed);
            return None;
        }
        Some(Slot {
            local: self.clone(),
            origin: None,
        })
    }
}

/// A connection's place among those proving themselves, given back when it is dropped.
pub(crate) struct Slot {
    local: Arc<Local>,
    origin: Option<String>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        match &self.origin {
            None => {
                self.local.proving_out.fetch_sub(1, Ordering::Relaxed);
            }
            Some(origin) => {
                let mut m = self
                    .local
                    .proving_in
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if let Some(n) = m.get_mut(origin) {
                    *n = n.saturating_sub(1);
                    if *n == 0 {
                        m.remove(origin);
                    }
                }
            }
        }
    }
}

fn random_hex(n: usize) -> Result<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| Error::new(format!("no randomness: {e}")))?;
    Ok(hex::encode(&b))
}

/// What connections tell the daemon.
pub(crate) enum Ev {
    /// A peer proved itself.
    Up {
        conn: u64,
        key: String,
        instance: String,
        /// The session's hash, which both ends hold alike.
        session: Vec<u8>,
        addr: String,
        dialed: bool,
        /// What carries it.
        via: Via,
        writer: Writer,
    },
    /// A message from a peer that proved itself, and its size, to take off what is in flight.
    Msg { conn: u64, msg: Json, size: usize },
    /// A connection that was up has ended.
    Down { conn: u64, why: String },
    /// A dial or a handshake failed.
    Failed {
        addr: String,
        dialed: bool,
        why: String,
    },
}

enum Out {
    Msg(Json),
    /// Paths and their content ids, to read from the store and send as `items`.
    Give(Vec<(String, String)>),
}

/// Bytes of messages a connection carried, each way: in all, and of comparing what each end holds
/// (`sum` and `ranges`).
#[derive(Default)]
pub(crate) struct Stats {
    pub(crate) sent: AtomicU64,
    pub(crate) received: AtomicU64,
    pub(crate) compare_sent: AtomicU64,
    pub(crate) compare_received: AtomicU64,
}

impl Stats {
    fn count(&self, msg: &Json, n: usize, sent: bool) {
        let n = n as u64;
        let compare = matches!(msg.get("op").and_then(Json::as_str), Some("sum" | "ranges"));
        let (all, cmp) = if sent {
            (&self.sent, &self.compare_sent)
        } else {
            (&self.received, &self.compare_received)
        };
        all.fetch_add(n, Ordering::Relaxed);
        if compare {
            cmp.fetch_add(n, Ordering::Relaxed);
        }
    }

    pub(crate) fn json(&self) -> Json {
        let n = |a: &AtomicU64| a.load(Ordering::Relaxed);
        json!({
            "sent": n(&self.sent), "received": n(&self.received),
            "compare_sent": n(&self.compare_sent), "compare_received": n(&self.compare_received),
        })
    }
}

/// The sending half of a connection: a queue its own thread empties.
#[derive(Clone)]
pub(crate) struct Writer {
    tx: SyncSender<Out>,
    closer: Closer,
    /// What the connection carried.
    pub(crate) stats: Arc<Stats>,
}

impl Writer {
    fn queue(&self, out: Out) -> bool {
        match self.tx.try_send(out) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.close();
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// Queues a message; a peer whose queue is full is dropped.
    pub(crate) fn send(&self, msg: Json) -> bool {
        self.queue(Out::Msg(msg))
    }

    /// Queues the content at these paths, read from the store as it is sent.
    pub(crate) fn give(&self, items: Vec<(String, String)>) -> bool {
        items.is_empty() || self.queue(Out::Give(items))
    }

    /// Ends the connection; its reader then reports it down.
    pub(crate) fn close(&self) {
        self.closer.close();
    }
}

// ---- frames

fn read_full(s: &mut dyn Duplex, buf: &mut [u8], until: Option<Instant>) -> Result<()> {
    let mut at = 0usize;
    while at < buf.len() {
        if let Some(u) = until {
            let left = u.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Error::new("too slow to prove itself"));
            }
            s.set_read_timeout(Some(left.min(Duration::from_secs(1))))?;
        }
        let Some(rest) = buf.get_mut(at..) else { break };
        match s.read(rest) {
            Ok(0) => return Err(Error::new("closed")),
            Ok(n) => at += n,
            Err(e)
                if until.is_some()
                    && matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err(Error::new("silent too long"));
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

fn read_frame(s: &mut dyn Duplex, until: Option<Instant>) -> Result<Vec<u8>> {
    let mut len = [0u8; 2];
    read_full(s, &mut len, until)?;
    let mut buf = vec![0u8; usize::from(u16::from_be_bytes(len))];
    read_full(s, &mut buf, until)?;
    Ok(buf)
}

fn write_frame(s: &mut dyn Write, bytes: &[u8]) -> Result<()> {
    let len = u16::try_from(bytes.len()).map_err(|_| Error::new("a frame too large"))?;
    let mut out = Vec::with_capacity(bytes.len() + 2);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
    s.write_all(&out)?;
    Ok(())
}

fn noise_err(e: snow::Error) -> Error {
    Error::new(format!("the encrypted channel: {e}"))
}

/// One direction of the channel: its keys, and the count of frames that is each frame's nonce.
struct Sealer {
    t: Arc<StatelessTransportState>,
    nonce: u64,
}

impl Sealer {
    fn seal(&mut self, s: &mut dyn Write, plain: &[u8]) -> Result<()> {
        let mut out = vec![0u8; plain.len() + TAG];
        let n = self
            .t
            .write_message(self.nonce, plain, &mut out)
            .map_err(noise_err)?;
        self.nonce += 1;
        write_frame(s, out.get(..n).unwrap_or_default())
    }

    /// A message: its length in one frame, then its bytes in as many as it takes. How many bytes it was.
    fn send(&mut self, s: &mut dyn Write, msg: &Json) -> Result<usize> {
        let bytes = msg.to_string().into_bytes();
        let len = u32::try_from(bytes.len()).map_err(|_| Error::new("a message too large"))?;
        self.seal(s, &len.to_be_bytes())?;
        for chunk in bytes.chunks(CHUNK) {
            self.seal(s, chunk)?;
        }
        s.flush()?;
        Ok(bytes.len())
    }
}

struct Opener {
    t: Arc<StatelessTransportState>,
    nonce: u64,
}

impl Opener {
    fn open(&mut self, s: &mut dyn Duplex, until: Option<Instant>) -> Result<Vec<u8>> {
        let frame = read_frame(s, until)?;
        let mut out = vec![0u8; frame.len()];
        let n = self
            .t
            .read_message(self.nonce, &frame, &mut out)
            .map_err(noise_err)?;
        self.nonce += 1;
        out.truncate(n);
        Ok(out)
    }

    /// The next message's bytes, refused past `limit` before any of them is read.
    fn recv_bytes(
        &mut self,
        s: &mut dyn Duplex,
        limit: usize,
        until: Option<Instant>,
    ) -> Result<Vec<u8>> {
        let head = self.open(s, until)?;
        let len: [u8; 4] = head
            .as_slice()
            .try_into()
            .map_err(|_| Error::new("a message without its length"))?;
        let len = usize::try_from(u32::from_be_bytes(len)).unwrap_or(usize::MAX);
        if len > limit {
            return Err(Error::new(format!(
                "a message of {len} bytes, past {limit}"
            )));
        }
        let mut bytes = Vec::with_capacity(len);
        while bytes.len() < len {
            let part = self.open(s, until)?;
            if part.is_empty() || bytes.len() + part.len() > len {
                return Err(Error::new("a message longer than it said"));
            }
            bytes.extend_from_slice(&part);
        }
        Ok(bytes)
    }

    fn recv(&mut self, s: &mut dyn Duplex, limit: usize, until: Option<Instant>) -> Result<Json> {
        let bytes = self.recv_bytes(s, limit, until)?;
        parse(&bytes)
    }
}

fn parse(bytes: &[u8]) -> Result<Json> {
    serde_json::from_slice(bytes).map_err(|e| Error::new(format!("a message that isn't JSON: {e}")))
}

/// The Noise handshake: both directions' keys, and the session's hash. The dialed end gives the first
/// frame only a few seconds.
fn channel(
    s: &mut dyn Duplex,
    dialer: bool,
    ledger: &str,
    until: Instant,
) -> Result<(Sealer, Opener, Vec<u8>)> {
    let params = NOISE.parse().map_err(noise_err)?;
    let key = psk(ledger);
    let b = Builder::new(params).psk(0, &key).map_err(noise_err)?;
    let mut hs = if dialer {
        b.build_initiator()
    } else {
        b.build_responder()
    }
    .map_err(noise_err)?;
    let mut buf = vec![0u8; FRAME];
    if dialer {
        let n = hs.write_message(&[], &mut buf).map_err(noise_err)?;
        write_frame(s, buf.get(..n).unwrap_or_default())?;
        let m = read_frame(s, Some(until))?;
        hs.read_message(&m, &mut buf).map_err(noise_err)?;
    } else {
        let first = until.min(Instant::now() + FIRST_FRAME);
        let m = read_frame(s, Some(first))?;
        hs.read_message(&m, &mut buf).map_err(noise_err)?;
        let n = hs.write_message(&[], &mut buf).map_err(noise_err)?;
        write_frame(s, buf.get(..n).unwrap_or_default())?;
    }
    let hash = hs.get_handshake_hash().to_vec();
    let t = Arc::new(hs.into_stateless_transport_mode().map_err(noise_err)?);
    Ok((
        Sealer {
            t: t.clone(),
            nonce: 0,
        },
        Opener { t, nonce: 0 },
        hash,
    ))
}

fn role(dialer: bool) -> &'static str {
    if dialer { "dialer" } else { "dialed" }
}

fn hello(local: &Local, dialer: bool, session: &[u8]) -> Json {
    let sig = local.key.sign_for(
        PURPOSE,
        &transcript(
            role(dialer),
            &local.ledger,
            &local.public,
            &local.instance,
            session,
        ),
    );
    json!({
        "op": "hello", "protocol": PROTOCOL, "ledger": local.ledger, "key": local.public,
        "instance": local.instance, "sig": sig.map(|s| hex::encode(&s)).unwrap_or_default(),
    })
}

fn text<'a>(msg: &'a Json, name: &str) -> &'a str {
    msg.get(name).and_then(Json::as_str).unwrap_or("")
}

fn lower_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Checks the other end's `hello`: the key and the run it names, if the signature holds for this session
/// and then `admit` takes the key. The signature is checked first, so how long a refusal takes says
/// nothing of whether a key is a member.
fn check(
    local: &Local,
    msg: &Json,
    signer_dialed: bool,
    session: &[u8],
    admit: &dyn Fn(&str) -> bool,
) -> Result<(String, String)> {
    if text(msg, "op") == "error" {
        return Err(Error::new(format!(
            "the peer refused: {}",
            text(msg, "error")
        )));
    }
    if text(msg, "op") != "hello" || msg.get("protocol").and_then(Json::as_u64) != Some(PROTOCOL) {
        return Err(Error::new(format!("not peer protocol {PROTOCOL}")));
    }
    if text(msg, "ledger") != local.ledger {
        return Err(Error::new("a different ledger"));
    }
    let instance = text(msg, "instance");
    if !lower_hex(instance, 32) {
        return Err(Error::new("a bad instance"));
    }
    let public = keys::parse_public(text(msg, "key"))?;
    let key = keys::public_text(&public);
    let sig: Option<[u8; 64]> = Some(text(msg, "sig"))
        .filter(|s| lower_hex(s, 128))
        .and_then(hex::decode)
        .and_then(|b| b.try_into().ok());
    let signed = sig.is_some_and(|s| {
        public.verify(
            PURPOSE,
            &transcript(role(signer_dialed), &local.ledger, &key, instance, session),
            &s,
        )
    });
    if !signed {
        return Err(Error::new("a bad hello signature"));
    }
    if key == local.public && instance == local.instance {
        return Err(Error::new("this daemon itself"));
    }
    if !admit(&key) {
        return Err(Error::new(format!(
            "{key} is not a live member of this ledger"
        )));
    }
    Ok((key, instance.to_string()))
}

struct Proved {
    key: String,
    instance: String,
    session: Vec<u8>,
    sealer: Sealer,
    opener: Opener,
}

/// The channel, then each end's `hello`: the dialer's first, so the dialed end says nothing to a stranger.
fn prove(
    s: &mut dyn Duplex,
    dialer: bool,
    local: &Local,
    admit: &dyn Fn(&str) -> bool,
) -> Result<Proved> {
    let until = Instant::now() + HANDSHAKE;
    s.set_write_timeout(Some(HANDSHAKE))?;
    let (mut sealer, mut opener, session) = channel(s, dialer, &local.ledger, until)?;
    let (key, instance) = if dialer {
        sealer.send(s, &hello(local, true, &session))?;
        let theirs = opener.recv(s, HELLO_LIMIT, Some(until))?;
        check(local, &theirs, false, &session, admit)?
    } else {
        let theirs = opener.recv(s, HELLO_LIMIT, Some(until))?;
        match check(local, &theirs, true, &session, admit) {
            Ok(who) => {
                sealer.send(s, &hello(local, false, &session))?;
                who
            }
            Err(e) => {
                let _ = sealer.send(s, &json!({ "op": "error", "error": "refused" }));
                return Err(e);
            }
        }
    };
    s.set_read_timeout(Some(local.idle))?;
    s.set_write_timeout(Some(WRITE))?;
    s.proven();
    Ok(Proved {
        key,
        instance,
        session,
        sealer,
        opener,
    })
}

/// Runs one connection to its end: proving each end in its slot, then a writer of its own and every
/// message to the daemon.
pub(crate) fn run(
    mut stream: Box<dyn Duplex>,
    addr: String,
    dialed: bool,
    conn: u64,
    local: &Arc<Local>,
    tx: &SyncSender<Ev>,
    slot: Slot,
) {
    // Told first: closing may wait a moment for what was written to arrive.
    let fail = |stream: &mut Box<dyn Duplex>, why: String| {
        let _ = tx.send(Ev::Failed {
            addr: addr.clone(),
            dialed,
            why,
        });
        stream.close();
    };
    let proved = prove(&mut *stream, dialed, local, &|k| local.is_member(k));
    drop(slot);
    let Proved {
        key,
        instance,
        session,
        sealer,
        mut opener,
    } = match proved {
        Ok(p) => p,
        Err(e) => return fail(&mut stream, e.0),
    };
    let (writer_stream, closer) = match stream.split_writer() {
        Ok(w) => w,
        Err(_) => return fail(&mut stream, "can't split the connection".into()),
    };
    let (out_tx, out_rx) = mpsc::sync_channel(QUEUE);
    let store = local.store.clone();
    let stats = Arc::new(Stats::default());
    let (w_closer, w_stats) = (closer.clone(), stats.clone());
    let started = std::thread::Builder::new()
        .name("ratchet-peer-writer".into())
        .spawn(move || write_loop(writer_stream, sealer, &out_rx, &store, &w_closer, &w_stats));
    if started.is_err() {
        return fail(&mut stream, "can't start the connection's writer".into());
    }
    let writer = Writer {
        tx: out_tx,
        closer,
        stats: stats.clone(),
    };
    if tx
        .send(Ev::Up {
            conn,
            key,
            instance,
            session,
            addr: addr.clone(),
            dialed,
            via: stream.via(),
            writer: writer.clone(),
        })
        .is_err()
    {
        return writer.close();
    }
    let why = loop {
        let bytes = match opener.recv_bytes(&mut *stream, MESSAGE_LIMIT, None) {
            Ok(b) => b,
            Err(e) => break e.0,
        };
        // Wait while the daemon has its fill of what peers sent; then this message is in flight too.
        let size = bytes.len();
        while local.in_flight.load(Ordering::Relaxed) > 0
            && local.in_flight.load(Ordering::Relaxed) + size > IN_FLIGHT
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        let msg = match parse(&bytes) {
            Ok(m) => m,
            Err(e) => break e.0,
        };
        stats.count(&msg, size, false);
        drop(bytes);
        local.in_flight.fetch_add(size, Ordering::Relaxed);
        if tx.send(Ev::Msg { conn, msg, size }).is_err() {
            local.in_flight.fetch_sub(size, Ordering::Relaxed);
            break "the daemon stopped".to_string();
        }
    };
    writer.close();
    let _ = tx.send(Ev::Down { conn, why });
}

fn write_loop(
    mut s: Box<dyn Write + Send>,
    mut sealer: Sealer,
    rx: &Receiver<Out>,
    store: &std::path::Path,
    closer: &Closer,
    stats: &Stats,
) {
    let store = GitRefs::open(store);
    loop {
        let mut one =
            |m: &Json, s: &mut dyn Write| sealer.send(s, m).map(|n| stats.count(m, n, true));
        let sent = match rx.recv_timeout(KEEPALIVE) {
            Ok(Out::Msg(m)) => one(&m, &mut *s),
            Ok(Out::Give(items)) => give(&mut *s, &mut one, &store, &items),
            Err(RecvTimeoutError::Timeout) => one(&json!({ "op": "ping" }), &mut *s),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if sent.is_err() {
            break;
        }
    }
    closer.close();
}

/// Reads and sends items in batches, so a large store is never held in memory at once.
fn give(
    s: &mut dyn Write,
    send: &mut dyn FnMut(&Json, &mut dyn Write) -> Result<()>,
    store: &GitRefs,
    items: &[(String, String)],
) -> Result<()> {
    for group in items.chunks(64) {
        let oids: Vec<String> = group.iter().map(|(_, o)| o.clone()).collect();
        let blobs = store.read(&oids)?;
        let mut batch: Vec<Json> = Vec::new();
        let mut size = 0usize;
        for ((path, _), bytes) in group.iter().zip(blobs) {
            // No message holds more than `BATCH` of items, or one item alone: never past `MESSAGE_LIMIT`.
            if bytes.len() > ITEM_LIMIT {
                continue;
            }
            let n = bytes.len() * 2 + path.len() + 32;
            if size > 0 && size + n > BATCH {
                send(
                    &json!({ "op": "items", "items": std::mem::take(&mut batch) }),
                    s,
                )?;
                size = 0;
            }
            size += n;
            batch.push(json!({ "path": path, "data": hex::encode(&bytes) }));
        }
        if !batch.is_empty() {
            send(&json!({ "op": "items", "items": batch }), s)?;
        }
    }
    Ok(())
}

/// Dials an address and runs the connection, if one of this daemon's dial slots is free.
pub(crate) fn dial(addr: String, conn: u64, local: &Arc<Local>, tx: &SyncSender<Ev>) {
    let Some(slot) = local.slot_out() else {
        let _ = tx.send(Ev::Failed {
            addr,
            dialed: true,
            why: "too many dials at once".into(),
        });
        return;
    };
    match local.transport.dial(&addr, CONNECT) {
        Ok(s) => run(s, addr, true, conn, local, tx, slot),
        Err(why) => {
            let _ = tx.send(Ev::Failed {
                addr,
                dialed: true,
                why,
            });
        }
    }
}

/// An iroh endpoint of its own for a connection by hand, with a key made for it.
#[cfg(feature = "iroh")]
fn by_hand(addr: &str) -> Result<Arc<dyn Transport>> {
    let to = super::ticket::Ticket::parse(addr).map_err(Error::new)?;
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).map_err(|e| Error::new(format!("no randomness: {e}")))?;
    Ok(Arc::new(super::iroh_net::Iroh::start(
        &super::ticket::Settings::dialing(&to),
        0,
        secret,
        Arc::new(AtomicU64::new(0)),
    )?))
}

#[cfg(not(feature = "iroh"))]
fn by_hand(_addr: &str) -> Result<Arc<dyn Transport>> {
    Err(Error::new("this ratchet was built without iroh"))
}

/// A connection to a daemon by hand, as a member: for tools, and for tests that speak the protocol. It
/// proves this end with `key`, checks the daemon's signature (not its membership: the caller has no ledger),
/// and then sends and receives messages as they are.
pub struct Session {
    stream: Box<dyn Duplex>,
    sealer: Sealer,
    opener: Opener,
    /// The daemon's key, as text.
    pub peer: String,
    /// What carries the stream, as it says.
    pub via: String,
    /// The iroh endpoint the stream runs on, for an iroh ticket: one of its own, on any port, with no relay
    /// but the ticket's and no discovery.
    _transport: Option<Arc<dyn Transport>>,
}

impl Session {
    /// Dials `addr` (TCP's `host:port`, or an iroh ticket) for the ledger with id `ledger` (hex).
    pub fn connect(addr: &str, key: impl KeyHolder + 'static, ledger: &str) -> Result<Session> {
        let transport: Option<Arc<dyn Transport>> = if super::ticket::is_iroh(addr) {
            Some(by_hand(addr)?)
        } else {
            None
        };
        let mut stream = match &transport {
            Some(t) => t.dial(addr, CONNECT),
            None => Tcp.dial(addr, CONNECT),
        }
        .map_err(Error::new)?;
        let via = stream.via();
        let local = Local::new(
            ledger.to_string(),
            Box::new(key),
            BTreeMap::new(),
            Duration::from_secs(30),
            PathBuf::new(),
        )?;
        let p = prove(&mut *stream, true, &local, &|_| true)?;
        Ok(Session {
            stream,
            sealer: p.sealer,
            opener: p.opener,
            peer: p.key,
            via: match via.node {
                Some(n) => format!("{} {n}", via.transport),
                None => via.transport.to_string(),
            },
            _transport: transport,
        })
    }

    /// Sends a message.
    pub fn send(&mut self, msg: &Json) -> Result<()> {
        self.sealer.send(&mut *self.stream, msg).map(|_| ())
    }

    /// The next message other than a `ping`; an error when the daemon closed or stayed silent 30 seconds.
    pub fn recv(&mut self) -> Result<Json> {
        loop {
            let m = self.opener.recv(&mut *self.stream, MESSAGE_LIMIT, None)?;
            if m.get("op").and_then(Json::as_str) != Some("ping") {
                return Ok(m);
            }
        }
    }
}
