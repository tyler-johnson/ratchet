//! The signer process's near end: a key held by `ratchet signer serve`, which nothing else reads, reached
//! over a Unix socket in a directory only the user can open. The signer decodes what it is asked to sign
//! and checks it against its own policy (crates/cli/README.md, "The signer"); this end only asks.
//!
//! The conversation is one line of JSON each way per connection:
//!
//! ```text
//! → {"v":1,"op":"public","key":"me"}                         ← {"ok":true,"key":"me","public":"ed25519:..."}
//! → {"v":1,"op":"sign","key":"me","purpose":P,"bytes":HEX}  ← {"ok":true,"sig":HEX}
//! → {"v":1,"op":"status"}                                    ← {"ok":true,...}
//! → {"v":1,"op":"stop"}                                      ← {"ok":true}
//!                                                            ← {"ok":false,"error":"why"}
//! ```
//!
//! `key` may be left out of `public` when the signer holds `default` or only one key. `purpose` is the
//! event purpose (formats §1) for an event's bytes, or another, as a peer's handshake.

use crate::keys::{self, KeyHolder};
use crate::{Env, Error, Result, hex};
use kernel::id::EVENT;
use kernel::{PublicKey, Signature};
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};

/// The conversation's version.
pub const PROTOCOL: u64 = 1;

/// A request is at most this long: an event is at most 64 KiB of body, twice that in hex.
pub const REQUEST_LIMIT: u64 = 1 << 20;

/// How long a sign request may wait: a ruling may wait on a person to confirm it. Unix only, as the signer is.
#[cfg(unix)]
const WAIT: std::time::Duration = std::time::Duration::from_secs(600);

/// The signer's directory: `<config>/signer`, which only the user may open.
pub fn dir(env: &Env) -> Result<PathBuf> {
    Ok(keys::config_dir(env)?.join("signer"))
}

/// The socket `--signer`, `RATCHET_SIGNER` or a key file names: `default` (or nothing) for
/// `<config>/signer/socket`, else a path.
pub fn socket_path(env: &Env, named: Option<&str>) -> Result<PathBuf> {
    match named.map(str::trim) {
        None | Some("") | Some("default") => Ok(dir(env)?.join("socket")),
        Some(p) => {
            let p = Path::new(p);
            Ok(if p.is_absolute() {
                p.to_path_buf()
            } else {
                env.cwd.join(p)
            })
        }
    }
}

/// A key the signer process holds.
pub struct Remote {
    socket: PathBuf,
    name: String,
    public: PublicKey,
}

impl Remote {
    /// The key `name` of the signer at `socket`; with no name, its `default` or its only key.
    pub fn connect(socket: &Path, name: Option<&str>) -> Result<Remote> {
        let answer = call(
            socket,
            &json!({ "v": PROTOCOL, "op": "public", "key": name }),
        )?;
        let name = answer
            .get("key")
            .and_then(Json::as_str)
            .ok_or_else(|| Error::new("the signer named no key"))?
            .to_string();
        let public = keys::parse_public(
            answer
                .get("public")
                .and_then(Json::as_str)
                .unwrap_or_default(),
        )?;
        Ok(Remote {
            socket: socket.to_path_buf(),
            name,
            public,
        })
    }

    /// Where the signer listens.
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    fn sign(&self, purpose: &str, body: &[u8]) -> Result<Signature> {
        let answer = call(
            &self.socket,
            &json!({
                "v": PROTOCOL, "op": "sign", "key": self.name, "purpose": purpose,
                "bytes": hex::encode(body),
            }),
        )?;
        let sig: Signature = answer
            .get("sig")
            .and_then(Json::as_str)
            .and_then(hex::decode)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| Error::new("the signer answered with no signature"))?;
        // A signer that answers for another key, or with garbage, is caught here, not by a reader later.
        if !self.public.verify(purpose, body, &sig) {
            return Err(Error::new(format!(
                "the signer at {} answered with a signature that isn't `{}`'s",
                self.socket.display(),
                self.name
            )));
        }
        Ok(sig)
    }
}

impl KeyHolder for Remote {
    fn name(&self) -> &str {
        &self.name
    }

    fn public(&self) -> Result<PublicKey> {
        Ok(self.public)
    }

    fn sign_event(&self, body: &[u8]) -> Result<Signature> {
        self.sign(EVENT, body)
    }

    fn sign_for(&self, purpose: &str, body: &[u8]) -> Result<Signature> {
        if purpose == EVENT {
            return Err(Error::new(
                "events are signed with `sign_event`, not `sign_for`",
            ));
        }
        self.sign(purpose, body)
    }

    fn held(&self) -> String {
        format!("the signer at {}", self.socket.display())
    }
}

/// One request to the signer at `socket`, and its answer when `ok`; its refusal as the error.
#[cfg(unix)]
pub fn call(socket: &Path, request: &Json) -> Result<Json> {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(socket).map_err(|e| {
        Error::new(format!(
            "no signer at {} ({e}): start one with `ratchet signer serve`",
            socket.display()
        ))
    })?;
    stream.set_read_timeout(Some(WAIT))?;
    stream.set_write_timeout(Some(std::time::Duration::from_secs(10)))?;
    let mut line = request.to_string();
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    let mut answer = String::new();
    BufReader::new((&stream).take(REQUEST_LIMIT)).read_line(&mut answer)?;
    let answer: Json = serde_json::from_str(answer.trim())
        .map_err(|_| Error::new(format!("the signer at {} gave no answer", socket.display())))?;
    if answer.get("ok").and_then(Json::as_bool) == Some(true) {
        return Ok(answer);
    }
    Err(Error::new(format!(
        "the signer refused: {}",
        answer
            .get("error")
            .and_then(Json::as_str)
            .unwrap_or("no reason given")
    )))
}

/// One request to the signer: it needs a Unix socket, which this system lacks.
#[cfg(not(unix))]
pub fn call(socket: &Path, _request: &Json) -> Result<Json> {
    Err(Error::new(format!(
        "no signer at {}: the signer listens on a Unix socket, which this system lacks",
        socket.display()
    )))
}
