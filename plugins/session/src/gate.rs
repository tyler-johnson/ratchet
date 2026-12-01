//! Gates: named resources a session waits for. A session that reports `deferred <gate>` is stopped, and
//! started again (its agent's `resume`, with the `gate` prompt) once the gate is open. The interface is
//! one question, whether a gate of a name is open now, so richer gates (a stack slot, a budget, a time
//! window) plug in without the runner changing:
//!
//! | `[session.gates.<name>]` | Open when |
//! | --- | --- |
//! | `check = ["cmd", ...]` | The command exits 0. It runs in the repository with the plugin's environment and `RATCHET_GATE` |
//! | `plugin = "<name>"` | That plugin answers the query `gate` with `{ "open": true }`; it is given `{ "name": <gate> }` |
//! | (nothing) | A local flag is set: `ratchet session gate open <name>`, until `ratchet session gate close <name>` |
//!
//! A gate named `agent:<plugin>` is built in: open when that agent's `check` says it is ready and its
//! limits aren't spent, so work an agent has no budget for waits instead of failing.
//!
//! A gate's name is 1 to 64 letters, digits, `-`, `_`, `.` and `:`.

use crate::config::Config;
use crate::{repo, s, state_dir, strs};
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

/// Whether a gate is open now.
pub fn open(p: &mut Plugin, cfg: &Config, name: &str) -> Result<bool> {
    if !name_ok(name) {
        return Err(Error::new(format!("`{name}` isn't a gate's name")));
    }
    if let Some(agent) = name.strip_prefix("agent:") {
        let a = crate::agent::Agent::open(p, agent)?;
        let c = a.check(p)?;
        return Ok(c.get("ok").and_then(Json::as_bool) == Some(true)
            && c.pointer("/limits/exhausted").and_then(Json::as_bool) != Some(true));
    }
    let def = cfg
        .raw
        .pointer(&format!("/gates/{name}"))
        .cloned()
        .unwrap_or(Json::Null);
    let check = strs(def.get("check"));
    if let Some((program, args)) = check.split_first() {
        let ok = Command::new(program)
            .args(args)
            .current_dir(repo(p)?)
            .env_clear()
            .envs(&p.env)
            .env("RATCHET_GATE", name)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|st| st.success());
        return Ok(ok);
    }
    let by = s(&def, "/plugin");
    if !by.is_empty() {
        let a = p.ask(
            "query",
            json!({ "plugin": by, "method": "gate", "params": { "name": name } }),
        )?;
        return Ok(a.get("open").and_then(Json::as_bool) == Some(true));
    }
    Ok(flag(p, name)?.exists())
}

/// `session gate open|close <name>`, `session gate list`.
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
            p.say("session: no local gate is open")?;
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
