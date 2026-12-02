//! Gates: what a deferred session waits for. A session that reports `deferred <gate>` is stopped, and
//! started again (its agent's `resume`, with the `gate` prompt) once the gate is open. The interface is
//! one question, whether a gate of a name is open now, answered by the first of these that knows it:
//!
//! | A gate named | Open when |
//! | --- | --- |
//! | `agent:<plugin>` | That agent's `check` says it is ready and its limits aren't spent, so work an agent has no budget for waits instead of failing |
//! | a resource of `ratchet-gate` (`[gate.<name>]`) | `ratchet gate check <name>` says it would open: a free slot, memory, its conditions. Resources are `ratchet-gate`'s, and the runner keeps no second mechanism for them |
//! | anything else | A person opened it: `ratchet session gate open <name>`, until `ratchet session gate close <name>` |
//!
//! A gate's name is 1 to 64 letters, digits, `-`, `_`, `.` and `:`.

use crate::config::Config;
use crate::{repo, state_dir};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Whether a gate's name is one.
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

fn flag(p: &Plugin, name: &str) -> Result<PathBuf> {
    let dir = state_dir(p)?.join("gates");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(name.replace(':', "~")))
}

/// The gate a session stopped by a pause waits on: open once no pause says stop.
pub const PAUSE: &str = "ops:pause";

/// Whether a pause of this machine or the fleet says running sessions stop (`ratchet pause --stop`),
/// from `ratchet-ops`'s query `paused`; not, where it isn't installed.
pub fn pause_stops(p: &mut Plugin) -> bool {
    p.ask(
        "query",
        json!({ "plugin": "ops", "method": "paused", "params": {} }),
    )
    .ok()
    .is_some_and(|st| {
        st.get("paused").and_then(Json::as_bool) == Some(true)
            && st.get("stop").and_then(Json::as_bool) == Some(true)
    })
}

/// Whether a gate is open now.
pub fn open(p: &mut Plugin, cfg: &Config, name: &str) -> Result<bool> {
    if !name_ok(name) {
        return Err(Error::new(format!("`{name}` isn't a gate's name")));
    }
    if name == PAUSE {
        return Ok(!pause_stops(p));
    }
    if let Some(agent) = name.strip_prefix("agent:") {
        let a = crate::agent::Agent::open(p, agent)?;
        let c = a.check(p)?;
        return Ok(c.get("ok").and_then(Json::as_bool) == Some(true)
            && c.pointer("/limits/exhausted").and_then(Json::as_bool) != Some(true));
    }
    let known = p
        .ask("query", json!({ "plugin": "gate", "method": "config" }))
        .unwrap_or(Json::Null);
    if known.pointer(&format!("/section/{name}")).is_some() {
        let argv = cfg.ratchet();
        let ok = Command::new(argv.first().map_or("ratchet", String::as_str))
            .args(argv.get(1..).unwrap_or_default())
            .args(["gate", "check", name])
            .current_dir(repo(p)?)
            .env_clear()
            .envs(&p.env)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|st| st.success());
        return Ok(ok);
    }
    Ok(flag(p, name)?.exists())
}

/// `session gate open|close <name>`, `session gate list`: the gates a person opens.
pub fn command(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, _) = plugin::flags(args, &[]);
    let verb = pos.first().map_or("list", String::as_str);
    if verb == "list" {
        let dir = state_dir(p)?.join("gates");
        let mut open: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| e.file_name().to_str().map(|n| n.replace('~', ":")))
                    .collect()
            })
            .unwrap_or_default();
        open.sort();
        if open.is_empty() {
            p.say("session: no gate a person opens is open")?;
        } else {
            p.say(format!("session: open: {}", open.join(", ")))?;
        }
        return Ok(json!({ "open": open }));
    }
    let name = pos
        .get(1)
        .ok_or_else(|| Error::new("session gate open|close <name>"))?;
    if !name_ok(name) {
        return Err(Error::new(format!(
            "`{name}` isn't a gate's name: 1 to 64 letters, digits, `-`, `_`, `.` and `:`"
        )));
    }
    let f = flag(p, name)?;
    match verb {
        "open" => std::fs::write(&f, b"")?,
        "close" => {
            let _ = std::fs::remove_file(&f);
        }
        other => return Err(Error::new(format!("no `session gate {other}`"))),
    }
    p.say(format!("session: gate {name} {verb}"))?;
    Ok(json!({ "gate": name, "open": verb == "open" }))
}
