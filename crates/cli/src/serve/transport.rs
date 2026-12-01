//! What peers' encrypted channels run over: a duplex byte stream, and a way to dial and be dialed,
//! behind traits so another transport can sit beside TCP without the protocol or the daemon changing.
//! The channel ([`super::peer`]) assumes nothing of a stream but that bytes arrive in order or it ends:
//! a relay, a tunnel or a transport that dials by key all do.

use client::{Error, Result};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// Ends a stream from any thread, so a read waiting on it returns.
#[derive(Clone)]
pub(crate) struct Closer(Arc<dyn Fn() + Send + Sync>);

impl Closer {
    pub(crate) fn new(f: impl Fn() + Send + Sync + 'static) -> Closer {
        Closer(Arc::new(f))
    }

    pub(crate) fn close(&self) {
        (self.0)();
    }
}

/// A duplex byte stream to one peer.
pub(crate) trait Duplex: Read + Write + Send {
    /// How long a read may wait for bytes (none: for ever); one that waits longer fails with
    /// [`ErrorKind::WouldBlock`] or [`ErrorKind::TimedOut`].
    fn set_read_timeout(&mut self, t: Option<Duration>) -> io::Result<()>;
    /// How long a write may wait.
    fn set_write_timeout(&mut self, t: Option<Duration>) -> io::Result<()>;
    /// The writing direction, for a thread of its own, and a handle that ends the stream; reading
    /// stays with this one. Timeouts set before carry over.
    fn split_writer(&mut self) -> io::Result<(Box<dyn Write + Send>, Closer)>;
    /// Ends both directions.
    fn close(&mut self);
}

/// A connection that arrived.
pub(crate) struct Incoming {
    pub(crate) stream: Box<dyn Duplex>,
    /// Where it came from, for the log.
    pub(crate) from: String,
    /// What the caps on connections still proving themselves count it under: for TCP, its IP address.
    pub(crate) origin: String,
}

/// Where connections arrive.
pub(crate) trait Listener: Send {
    /// The address peers dial it at.
    fn addr(&self) -> String;
    /// The next connection, after waiting a little at most.
    fn accept(&mut self) -> Option<Incoming>;
}

/// A way to reach peers and to be reached.
pub(crate) trait Transport: Send + Sync {
    /// A stream to the peer at an address in this transport's form, within `timeout`.
    fn dial(&self, addr: &str, timeout: Duration) -> std::result::Result<Box<dyn Duplex>, String>;
    /// Listens at an address in this transport's form.
    fn listen(&self, addr: &str) -> Result<Box<dyn Listener>>;
}

/// TCP: addresses are `host:port`.
pub(crate) struct Tcp;

impl Duplex for TcpStream {
    fn set_read_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
        TcpStream::set_read_timeout(self, t)
    }

    fn set_write_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
        TcpStream::set_write_timeout(self, t)
    }

    fn split_writer(&mut self) -> io::Result<(Box<dyn Write + Send>, Closer)> {
        let w = self.try_clone()?;
        let c = self.try_clone()?;
        Ok((
            Box::new(w),
            Closer::new(move || {
                let _ = c.shutdown(Shutdown::Both);
            }),
        ))
    }

    fn close(&mut self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

struct TcpIn(TcpListener);

impl Listener for TcpIn {
    fn addr(&self) -> String {
        self.0
            .local_addr()
            .map(|a| a.to_string())
            .unwrap_or_default()
    }

    fn accept(&mut self) -> Option<Incoming> {
        match self.0.accept() {
            Ok((s, from)) => {
                let _ = s.set_nonblocking(false);
                let _ = s.set_nodelay(true);
                Some(Incoming {
                    stream: Box::new(s),
                    from: from.to_string(),
                    origin: from.ip().to_string(),
                })
            }
            Err(e) => {
                if e.kind() == ErrorKind::WouldBlock {
                    std::thread::sleep(Duration::from_millis(50));
                }
                None
            }
        }
    }
}

impl Transport for Tcp {
    fn dial(&self, addr: &str, timeout: Duration) -> std::result::Result<Box<dyn Duplex>, String> {
        let found = addr.to_socket_addrs().map(|mut a| a.next());
        let s = match found {
            Ok(Some(sa)) => TcpStream::connect_timeout(&sa, timeout).map_err(|e| e.to_string())?,
            Ok(None) => return Err("no address".to_string()),
            Err(e) => return Err(e.to_string()),
        };
        let _ = s.set_nodelay(true);
        Ok(Box::new(s))
    }

    fn listen(&self, addr: &str) -> Result<Box<dyn Listener>> {
        let l = TcpListener::bind(addr)
            .map_err(|e| Error::new(format!("can't listen on {addr}: {e}")))?;
        l.set_nonblocking(true)?;
        Ok(Box::new(TcpIn(l)))
    }
}
