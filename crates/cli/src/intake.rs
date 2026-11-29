//! `ratchet intake serve`: a tiny HTTP receiver for sources that push. Each request's body is checked
//! against an HMAC-SHA256 signature header made with a shared secret, handed to the source's plugin as an
//! `intake` request, and what the plugin drafts is signed with the source's own key. It is optional: a
//! team runs it in its own infrastructure, behind its own TLS, and nothing else needs it.

use crate::Ctx;
use crate::args::Args;
use crate::core::{Core, Signing};
use client::{Error, Result, hex, hmac};
use serde_json::{Value as Json, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

/// The header a sender signs with: `sha256=<hex of HMAC-SHA256(secret, body)>`.
pub(crate) const HEADER: &str = "x-ratchet-signature";
const LIMIT: usize = 1024 * 1024;

pub(crate) fn run(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["source", "listen", "secret-env", "max"])?;
    match a.take().as_deref() {
        Some("serve") => {}
        _ => {
            return Err(Error::new(
                "intake serve --source S --listen ADDR --secret-env VAR",
            ));
        }
    }
    let source = a
        .opt("source")
        .ok_or_else(|| Error::new("--source <name>"))?
        .to_string();
    let listen = a.opt("listen").unwrap_or("127.0.0.1:8787").to_string();
    let var = a
        .opt("secret-env")
        .ok_or_else(|| Error::new("--secret-env <VAR>"))?
        .to_string();
    let max: Option<usize> = a.opt("max").and_then(|m| m.parse().ok());
    let mut core = Core::open(ctx, &a)?;
    let config = core
        .toml
        .source
        .get(&source)
        .cloned()
        .ok_or_else(|| Error::new(format!("no [source.{source}] in ratchet.toml")))?;
    let plugin = config.plugin.clone().unwrap_or_else(|| source.clone());
    let secret = core
        .ctx
        .env
        .var(&var)
        .ok_or_else(|| Error::new(format!("{var} isn't set")))?
        .as_bytes()
        .to_vec();
    let d = core.describe(&plugin)?;
    if !d.is("source") {
        return Err(Error::new(format!("`{plugin}` isn't a source plugin")));
    }
    let listener = TcpListener::bind(&listen)
        .map_err(|e| Error::new(format!("can't listen on {listen}: {e}")))?;
    core.say(format!(
        "intake for `{source}` listening on {}",
        listener.local_addr()?
    ))?;
    let mut served = 0;
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let reply = match read(&mut stream) {
            // A connection that sent nothing, as a probe of whether the port is open: no request.
            Ok(None) => continue,
            Err(e) => (400, json!({ "error": e.0 })),
            Ok(Some((path, signature, body))) => {
                if path != "/intake" && path != format!("/intake/{source}") {
                    (404, json!({ "error": "post to /intake" }))
                } else if !signed(&secret, signature.as_deref(), &body) {
                    (401, json!({ "error": format!("bad or missing {HEADER}") }))
                } else {
                    match serde_json::from_slice::<Json>(&body) {
                        Err(e) => (400, json!({ "error": format!("not JSON: {e}") })),
                        Ok(payload) => {
                            let before = core.snapshot();
                            match core.call(
                                &plugin,
                                "intake",
                                json!({ "payload": payload }),
                                &Signing::Source(source.clone()),
                            ) {
                                Ok(done) => {
                                    core.fire(before, None, None)?;
                                    (202, json!({ "ok": true, "result": done }))
                                }
                                Err(e) => (422, json!({ "error": e.0 })),
                            }
                        }
                    }
                }
            }
        };
        respond(&mut stream, reply.0, &reply.1);
        served += 1;
        if max.is_some_and(|m| served >= m) {
            break;
        }
    }
    Ok(())
}

/// Whether a body carries a good signature.
pub(crate) fn signed(secret: &[u8], header: Option<&str>, body: &[u8]) -> bool {
    let Some(given) = header
        .and_then(|h| h.trim().strip_prefix("sha256="))
        .and_then(hex::decode)
    else {
        return false;
    };
    hmac::equal(&given, &hmac::sha256(secret, body))
}

/// A request: its path, its signature header, and its body.
type Received = (String, Option<String>, Vec<u8>);

fn read(stream: &mut TcpStream) -> Result<Option<Received>> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let (method, path) = (
        parts.next().unwrap_or(""),
        parts.next().unwrap_or("").to_string(),
    );
    if method != "POST" {
        return Err(Error::new("only POST"));
    }
    let mut length = 0usize;
    let mut signature = None;
    loop {
        let mut h = String::new();
        reader.read_line(&mut h)?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            if k == "content-length" {
                length = v
                    .trim()
                    .parse()
                    .map_err(|_| Error::new("bad content-length"))?;
            } else if k == HEADER {
                signature = Some(v.trim().to_string());
            }
        }
    }
    if length > LIMIT {
        return Err(Error::new("too large"));
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    Ok(Some((path, signature, body)))
}

fn respond(stream: &mut TcpStream, status: u16, body: &Json) {
    let text = body.to_string();
    let reason = match status {
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Unprocessable Entity",
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
}
