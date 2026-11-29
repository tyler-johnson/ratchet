//! The plugin's end of the protocol, for plugins written in Rust: read the request, say things, ask the
//! core, draft events, and finish. Python and TypeScript plugins have the same in `plugins/sdk`.
//!
//! A plugin never holds a member's key. To make an event it drafts one (`kind`, `body`, and which events
//! it refers to); the core checks the draft against the plugin's declared schema and the constitution,
//! shows it, and signs it with the user's key, or a source's own, or refuses.

use crate::protocol::{Describe, VERSION};
use crate::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};

/// A plugin's end of the line.
pub trait Io: Send {
    /// Writes one message.
    fn send(&mut self, msg: &Json) -> Result<()>;
    /// Reads one message, or none when the core has closed.
    fn recv(&mut self) -> Result<Option<Json>>;
}

/// Stdin and stdout.
pub struct Stdio;

impl Io for Stdio {
    fn send(&mut self, msg: &Json) -> Result<()> {
        let mut out = std::io::stdout().lock();
        writeln!(out, "{msg}")?;
        out.flush()?;
        Ok(())
    }

    fn recv(&mut self) -> Result<Option<Json>> {
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line)? == 0 {
            return Ok(None);
        }
        serde_json::from_str(&line)
            .map(Some)
            .map_err(|e| Error::new(format!("the core wrote a line that isn't JSON: {e}")))
    }
}

/// One request being served.
pub struct Plugin<'a> {
    io: &'a mut dyn Io,
    next: u64,
    /// The request.
    pub request: Json,
    /// The environment the plugin was started with.
    pub env: BTreeMap<String, String>,
}

impl Plugin<'_> {
    /// The request's op: `describe`, `command`, `hook`, `domain`, `query`, `intake`, `signal-resolved`.
    pub fn op(&self) -> &str {
        self.request.get("op").and_then(Json::as_str).unwrap_or("")
    }

    /// A string field of the request.
    pub fn field(&self, name: &str) -> Option<&str> {
        self.request.get(name).and_then(Json::as_str)
    }

    /// The plugin's section of `ratchet.toml`.
    pub fn config(&self) -> &Json {
        self.request.get("config").unwrap_or(&Json::Null)
    }

    /// A command's arguments.
    pub fn args(&self) -> Vec<String> {
        self.request
            .get("args")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// An environment variable, if set and not empty.
    pub fn var(&self, name: &str) -> Option<&str> {
        self.env
            .get(name)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// Writes a line for the user.
    pub fn say(&mut self, text: impl Into<String>) -> Result<()> {
        self.io.send(&json!({ "say": text.into() }))
    }

    /// Asks the core, and waits for its answer.
    pub fn ask(&mut self, method: &str, params: Json) -> Result<Json> {
        self.next += 1;
        let id = self.next;
        self.io
            .send(&json!({ "ask": method, "id": id, "params": params }))?;
        let reply = self
            .io
            .recv()?
            .ok_or_else(|| Error::new("the core closed before answering"))?;
        if reply.get("id").and_then(Json::as_u64) != Some(id) {
            return Err(Error::new("the core answered another question"));
        }
        if let Some(e) = reply.get("error").and_then(Json::as_str) {
            return Err(Error::new(e));
        }
        Ok(reply.get("result").cloned().unwrap_or(Json::Null))
    }

    /// Asks the core to check and sign drafts now. A draft's body may name an earlier draft of the same
    /// call as `"$draft:N"`, which the core replaces with its id.
    pub fn sign(&mut self, drafts: Vec<Json>) -> Result<Json> {
        self.ask("sign", json!({ "drafts": drafts }))
    }
}

/// Serves one request on `io`: `handler` answers it, or fails. `describe` comes first in every
/// conversation the core opens, so a plugin should answer it whatever else it does.
pub fn serve(
    io: &mut dyn Io,
    env: &BTreeMap<String, String>,
    handler: impl FnOnce(&mut Plugin) -> Result<Json>,
) {
    let request = match io.recv() {
        Ok(Some(r)) => r,
        _ => return,
    };
    let mut p = Plugin {
        io,
        next: 0,
        request,
        env: env.clone(),
    };
    let answer = match p.request.get("protocol").and_then(Json::as_u64) {
        Some(VERSION) => handler(&mut p),
        other => Err(Error::new(format!(
            "this plugin speaks protocol {VERSION}, and the core wrote {other:?}"
        ))),
    };
    let msg = match answer {
        Ok(result) => json!({ "done": result }),
        Err(e) => json!({ "error": e.0 }),
    };
    let _ = p.io.send(&msg);
}

/// A plugin's `describe` answer.
pub fn describe(d: &Describe) -> Json {
    serde_json::to_value(d).unwrap_or(Json::Null)
}

/// Positionals and `--flag value` options of a plugin command's arguments. `switches` take no value.
pub fn flags(args: &[String], switches: &[&str]) -> (Vec<String>, BTreeMap<String, String>) {
    let mut pos = Vec::new();
    let mut opts = BTreeMap::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if let Some(name) = a.strip_prefix("--") {
            let (n, v) = match name.split_once('=') {
                Some((n, v)) => (n.to_string(), v.to_string()),
                None if switches.contains(&name) => (name.to_string(), "true".to_string()),
                None => (name.to_string(), it.next().cloned().unwrap_or_default()),
            };
            opts.insert(n, v);
        } else {
            pos.push(a.clone());
        }
    }
    (pos, opts)
}
