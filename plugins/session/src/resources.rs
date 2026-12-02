//! Per-machine resources a session holds while it runs, from `ratchet-gate`: `[session.role.<role>]
//! resources` (else `[session] resources`), as `["agent", "browser"]`, names of `[gate.<name>]`
//! resources. The runner takes a slot of each with `ratchet gate acquire <names> --pid <its own pid>`
//! before the agent starts, so the slots are freed if the runner goes away, and releases them when the
//! pass ends, held or not. A resource that won't open (exit 75) makes the session wait for it, as for
//! room; the slots' values reach the agent as `RATCHET_GATE_<NAME>_VALUE` and `_SLOT`.
//!
//! The runner's own caps (`max_sessions`, `max_worktrees`, `max_hosted`) stay its own: a held session
//! keeps its worktree after its runner has exited, which a slot freed with its process can't count.

use crate::config::{Config, Role};
use crate::{repo, strs};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The status `ratchet gate` exits with when a resource won't open in time.
pub const DEFER: i32 = 75;

/// The resources a role's sessions hold.
pub fn of(cfg: &Config, role: &Role) -> Vec<String> {
    let own = strs(role.raw.get("resources"));
    if own.is_empty() {
        strs(cfg.raw.get("resources"))
    } else {
        own
    }
}

/// Slots taken: their tokens, and the environment they give the agent.
#[derive(Clone, Debug, Default)]
pub struct Held {
    /// Each slot's token, for `gate release`.
    pub tokens: Vec<String>,
    /// `RATCHET_GATE_<NAME>_VALUE` and `_SLOT` for each.
    pub env: BTreeMap<String, String>,
}

fn ratchet(p: &Plugin, cfg: &Config, args: &[&str]) -> Result<std::process::Output> {
    let argv = cfg.ratchet();
    Command::new(argv.first().map_or("ratchet", String::as_str))
        .args(argv.get(1..).unwrap_or_default())
        .args(args)
        .current_dir(repo(p)?)
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("can't run ratchet gate: {e}")))
}

/// Takes a slot of each resource for this process, waiting while one won't open. `None` when the
/// session needs none.
pub fn take(p: &mut Plugin, cfg: &Config, names: &[String], label: &str) -> Result<Option<Held>> {
    if names.is_empty() {
        return Ok(None);
    }
    let joined = names.join(",");
    let pid = std::process::id().to_string();
    let mut said: Option<Instant> = None;
    loop {
        let out = ratchet(
            p,
            cfg,
            &[
                "gate", "acquire", &joined, "--pid", &pid, "--label", label, "--json",
            ],
        )?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        match out.status.code() {
            Some(0) => {
                let holds = text
                    .lines()
                    .filter_map(|l| serde_json::from_str::<Json>(l).ok())
                    .find(Json::is_array)
                    .unwrap_or(Json::Null);
                let mut held = Held::default();
                for h in holds.as_array().cloned().unwrap_or_default() {
                    if let Ok(hold) = serde_json::from_value::<ratchet_gate::slots::Hold>(h) {
                        held.tokens.push(hold.token.clone());
                        held.env.extend(hold.env());
                    }
                }
                return Ok(Some(held));
            }
            Some(DEFER) => {
                if said.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
                    let why: Vec<&str> = text
                        .lines()
                        .filter_map(|l| l.strip_prefix("gate: deferred: "))
                        .collect();
                    p.say(format!(
                        "session {label}: waits for {joined}: {}",
                        if why.is_empty() {
                            "no slot free".to_string()
                        } else {
                            why.join("; ")
                        }
                    ))?;
                    said = Some(Instant::now());
                }
                std::thread::sleep(Duration::from_millis(cfg.num("poll_ms", 1000).max(50)));
            }
            _ => {
                return Err(Error::new(format!(
                    "couldn't take {joined}: {}{}",
                    text.trim(),
                    String::from_utf8_lossy(&out.stderr).trim()
                )));
            }
        }
    }
}

/// Releases slots by token.
pub fn release(p: &Plugin, cfg: &Config, tokens: &[String]) {
    if tokens.is_empty() {
        return;
    }
    let mut args = vec!["gate", "release"];
    args.extend(tokens.iter().map(String::as_str));
    let _ = ratchet(p, cfg, &args);
}
