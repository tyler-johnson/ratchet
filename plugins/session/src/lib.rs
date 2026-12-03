//! `ratchet-session`: everything between "a work item is claimed" and "its agent ran unattended and was
//! cleaned up". It is the `[work.run]` command (`ratchet session run`): it waits for room on this
//! machine, makes the role's worktree, renders the settings and charter the session can't edit, asks the
//! role's agent plugin how to start it (an argv run in a `ratchet mux` session, or a hand-over to an
//! agent hosted elsewhere), watches it, re-prompts and restarts it, carries its questions to a person and
//! back, waits for named gates, and tears it all down, holding whatever would lose work.
//!
//! The runner knows no agent. Every agent is a plugin with the `agent` role (`docs/plugins.md` §8a), and
//! `[session.role.<role>] agents` names which do a role; a role naming none is a person's to do.
//!
//! What it keeps is in `<git common dir>/ratchet/session/`, the clone's own and never synced: a
//! directory per session (its record, its reports, its rendered files), local gates, kept results.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts, times and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod agent;
pub mod answers;
pub mod ask;
pub mod config;
pub mod gate;
pub mod holds;
pub mod manage;
pub mod record;
pub mod report;
pub mod resources;
pub mod rounds;
pub mod runner;
mod ui;
pub mod values;
pub mod worktree;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

/// What a session reports, as `ratchet session report <what>`.
pub const REPORTS: [&str; 5] = ["started", "ready", "blocked", "answered", "deferred"];

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "session".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![
            CommandDef {
                name: "session".into(),
                about: "session run|report|list|release|resume|doctor|gate: run a work item's agent unattended"
                    .into(),
            },
            CommandDef {
                name: "answer".into(),
                about: "answer [<question> <text...>]: answer a session's question, or list the open ones; answer --open <proposal> [--wait]: a session for the person a line waits on; answer --apply <proposal> [--sign] [--skip F1,F2]: sign its answers"
                    .into(),
            },
            CommandDef {
                name: "holds".into(),
                about: "holds [--json]: everything holding work for a person, across work and sessions"
                    .into(),
            },
            CommandDef {
                name: "hold".into(),
                about: "hold release <id> [--force]: let a hold go; safe to run again".into(),
            },
        ],
        hooks: Vec::new(),
        config: Some("session".into()),
        kinds: vec![
            KindDef {
                name: "session.question".into(),
                schema: json!({
                    "type": "object",
                    "required": ["session", "item", "machine", "question"],
                    "additionalProperties": false,
                    "properties": {
                        "session": { "type": "string", "minLength": 1, "maxLength": 100 },
                        "item": { "type": "string", "maxLength": 200 },
                        "machine": { "type": "string", "maxLength": 64 },
                        "question": { "type": "string", "minLength": 1, "maxLength": 2000 }
                    }
                }),
                trust: Some("member".into()),
                requires: None,
                about: "an unattended session's question for a person".into(),
            },
            KindDef {
                name: "session.answer".into(),
                schema: json!({
                    "type": "object",
                    "required": ["question", "answer"],
                    "additionalProperties": false,
                    "properties": {
                        "question": { "type": "string", "maxLength": 66 },
                        "answer": { "type": "string", "minLength": 1, "maxLength": 2000 }
                    }
                }),
                trust: Some("member".into()),
                requires: None,
                about: "a person's answer to a session's question".into(),
            },
        ],
        emits: vec![
            "session.question".into(),
            "session.answer".into(),
            "work.done".into(),
        ],
        queries: vec![
            "capacity".into(),
            "roles".into(),
            "holds".into(),
            "sessions".into(),
            "ui".into(),
        ],
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "query" => match p.field("method") {
            Some("capacity") => {
                let params = p.request.get("params").cloned().unwrap_or(Json::Null);
                record::capacity_query(p, &params)
            }
            // The agents a role names, for another plugin that runs a role (`ratchet-flow`'s drafter):
            // one place says who does what.
            Some("roles") => {
                let cfg = config::Config::load(p)?;
                let role = s(&p.request, "/params/role").to_string();
                Ok(json!({ "role": role, "agents": cfg.role(&role).agents() }))
            }
            Some("holds") => holds::query(p),
            Some("sessions") => Ok(json!({ "sessions": manage::rows(p)? })),
            Some("ui") => ui::panels(p),
            _ => Ok(Json::Null),
        },
        "command" => {
            let mut args = p.args();
            let mut command = p.field("command").unwrap_or("").to_string();
            if command == "answer" {
                if args.iter().any(|a| {
                    a == "--open"
                        || a == "--apply"
                        || a.starts_with("--open=")
                        || a.starts_with("--apply=")
                }) {
                    return answers::run(p, &args);
                }
                return manage::answer(p, &args);
            }
            if command == "holds" {
                return holds::list(p, &args);
            }
            if command == "hold" {
                return holds::release(p, &args);
            }
            if command == "session" {
                command = if args.is_empty() {
                    "list".into()
                } else {
                    args.remove(0)
                };
            }
            match command.as_str() {
                "run" => runner::run(p, &args),
                "report" => report::report(p, &args),
                "list" => manage::list(p, &args),
                "release" => manage::release(p, &args),
                "resume" => runner::resume(p, &args),
                "doctor" => manage::doctor(p, &args),
                "gate" => gate::command(p, &args),
                other => Err(Error::new(format!(
                    "no `session {other}`: run, report, list, release, resume, doctor or gate"
                ))),
            }
        }
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!(
            "ratchet-session doesn't answer `{other}`"
        ))),
    }
}

// ---- small things every module uses

/// A string at a JSON pointer, or "".
pub fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// Milliseconds since the epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The repository's root, as the core sent it.
pub fn repo(p: &Plugin) -> Result<PathBuf> {
    p.field("repo")
        .map(PathBuf::from)
        .ok_or_else(|| Error::new("the core sent no repository"))
}

/// Runs git in `dir` with the plugin's environment, and gives its output, trimmed.
pub fn git(p: &Plugin, dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("can't run git: {e}")))?;
    if !out.status.success() {
        return Err(Error::new(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `<git common dir>/ratchet/session`, shared by every worktree of the clone.
pub fn state_dir(p: &Plugin) -> Result<PathBuf> {
    let root = repo(p)?;
    let dir = PathBuf::from(git(p, &root, &["rev-parse", "--git-common-dir"])?);
    let dir = if dir.is_absolute() {
        dir
    } else {
        root.join(dir)
    };
    let dir = dir.join("ratchet").join("session");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// This machine's name: `RATCHET_MACHINE`, `[session] machine`, the host's name; letters, digits, `-`,
/// `_` and `.`.
pub fn machine(p: &Plugin, cfg: &config::Config) -> String {
    let raw = p
        .var("RATCHET_MACHINE")
        .map(str::to_string)
        .or_else(|| cfg.str_opt("machine"))
        .or_else(|| p.var("HOSTNAME").map(str::to_string))
        .or_else(|| p.var("COMPUTERNAME").map(str::to_string))
        .unwrap_or_else(|| "machine".into());
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(64)
        .collect();
    if clean.is_empty() {
        "machine".into()
    } else {
        clean
    }
}

/// Writes a file atomically.
pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Writes a file that its user may read and nobody may write: what a session must not edit.
pub fn write_read_only(path: &Path, text: &str) -> Result<()> {
    if path.exists() {
        set_mode(path, 0o600)?;
        std::fs::remove_file(path)?;
    }
    std::fs::write(path, text)?;
    set_mode(path, 0o400)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_mode(path: &Path, mode: u32) -> Result<()> {
    let mut perm = std::fs::metadata(path)?.permissions();
    perm.set_readonly(mode & 0o200 == 0);
    std::fs::set_permissions(path, perm)?;
    Ok(())
}

/// A list of strings.
pub fn strs(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Sets a field of a JSON object; anything else is left as it is.
pub fn put(v: &mut Json, key: &str, value: Json) {
    if let Some(o) = v.as_object_mut() {
        o.insert(key.to_string(), value);
    }
}
