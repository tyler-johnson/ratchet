//! A session's record, and the machine's room for sessions.
//!
//! Each session has a directory, `<git common dir>/ratchet/session/<id>/`: `record.json` (its role,
//! agent, item, state, worktree, the question or gate it waits on, its hold), `reports.jsonl` (what it
//! reported), the files rendered for it, and `run.lock`, which the runner holds while it drives the
//! session. A record whose lock nobody holds and that isn't held or done is orphaned: its runner went
//! away, and `ratchet session resume <id>` drives it again.
//!
//! **Room.** At most `max_sessions` local sessions run at once (starting, running, or blocked on a
//! question with the agent waiting), `max_worktrees` worktrees exist (held ones included), and
//! `max_hosted` hosted agents work. A runner takes its place under `capacity.lock`, so two runners
//! never take the last one; one that doesn't fit waits for the next. `ratchet work` asks the query
//! `capacity` before it claims, so an item this machine has no room for, or no agent for, isn't claimed.

use crate::config::Config;
use crate::{now_ms, s, state_dir, write_atomic};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

/// States a session is in.
pub const STATES: [&str; 6] = [
    "starting", "running", "blocked", "deferred", "held", "ready",
];

/// A session's directory and record.
#[derive(Clone, Debug)]
pub struct Record {
    /// Its directory.
    pub dir: PathBuf,
    /// What `record.json` holds.
    pub data: Json,
}

impl Record {
    /// Its id.
    pub fn id(&self) -> String {
        s(&self.data, "/id").to_string()
    }

    /// Its state.
    pub fn state(&self) -> String {
        s(&self.data, "/state").to_string()
    }

    /// Sets a field.
    pub fn set(&mut self, key: &str, value: Json) {
        if let Some(o) = self.data.as_object_mut() {
            o.insert(key.to_string(), value);
        }
    }

    /// Writes it.
    pub fn save(&self) -> Result<()> {
        write_atomic(&self.dir.join("record.json"), &self.data.to_string())
    }

    /// Sets its state, and writes it.
    pub fn to(&mut self, state: &str) -> Result<()> {
        self.set("state", json!(state));
        self.set("changed", json!(now_ms()));
        self.save()
    }

    /// Its worktree's path, if it has one that exists.
    pub fn worktree(&self) -> Option<PathBuf> {
        self.data
            .pointer("/worktree/path")
            .and_then(Json::as_str)
            .map(PathBuf::from)
            .filter(|p| p.exists())
    }

    /// Whether it is local (a mux session) or hosted.
    pub fn hosted(&self) -> bool {
        s(&self.data, "/kind") == "hosted"
    }

    /// Whether a runner holds its lock now.
    pub fn driven(&self) -> bool {
        match File::open(self.dir.join("run.lock")) {
            Ok(f) => matches!(f.try_lock(), Err(TryLockError::WouldBlock)),
            Err(_) => false,
        }
    }
}

/// An id is a label `ratchet mux` takes, and a directory name.
pub fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Every session's record here, by id.
pub fn all(p: &Plugin) -> Result<Vec<Record>> {
    let root = state_dir(p)?;
    let mut out = Vec::new();
    for e in std::fs::read_dir(&root)?.flatten() {
        let dir = e.path();
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !dir.is_dir() || !id_ok(name) {
            continue;
        }
        if let Some(data) = std::fs::read_to_string(dir.join("record.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Json>(&t).ok())
        {
            out.push(Record { dir, data });
        }
    }
    out.sort_by_key(Record::id);
    Ok(out)
}

/// One session's record, by its id or a prefix that names one.
pub fn find(p: &Plugin, given: &str) -> Result<Record> {
    let hits: Vec<Record> = all(p)?
        .into_iter()
        .filter(|r| r.id() == given || r.id().starts_with(given))
        .collect();
    match hits.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(Error::new(format!("no session `{given}` here"))),
        _ => Err(Error::new(format!(
            "`{given}` names {} sessions",
            hits.len()
        ))),
    }
}

/// Holds a session's run lock while it is driven.
pub fn lock(dir: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("run.lock"))?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(TryLockError::WouldBlock) => {
            Err(Error::new("another runner drives this session already"))
        }
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}

/// What uses room now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Use {
    /// Local sessions open.
    pub sessions: u64,
    /// Worktrees there.
    pub worktrees: u64,
    /// Hosted agents at work.
    pub hosted: u64,
}

/// What the records here use.
pub fn usage(records: &[Record]) -> Use {
    let mut u = Use::default();
    for r in records {
        if r.worktree().is_some() {
            u.worktrees += 1;
        }
        let state = r.state();
        let live = matches!(state.as_str(), "starting" | "running" | "blocked") && r.driven();
        if live && r.hosted() {
            u.hosted += 1;
        } else if live && r.data.get("open").and_then(Json::as_bool) != Some(false) {
            u.sessions += 1;
        }
    }
    u
}

/// The caps: `[session] max_sessions` (2), `max_worktrees` (4), `max_hosted` (4).
pub fn caps(cfg: &Config) -> Use {
    Use {
        sessions: cfg.num("max_sessions", 2),
        worktrees: cfg.num("max_worktrees", 4),
        hosted: cfg.num("max_hosted", 4),
    }
}

/// Why a session of this kind has no room, if it hasn't.
pub fn no_room(now: Use, caps: Use, hosted: bool, needs_tree: bool) -> Option<String> {
    if hosted {
        return (now.hosted >= caps.hosted)
            .then(|| format!("{} of {} hosted agents at work", now.hosted, caps.hosted));
    }
    if now.sessions >= caps.sessions {
        return Some(format!(
            "{} of {} sessions open",
            now.sessions, caps.sessions
        ));
    }
    if needs_tree && now.worktrees >= caps.worktrees {
        return Some(format!(
            "{} of {} worktrees in use",
            now.worktrees, caps.worktrees
        ));
    }
    None
}

/// Takes a place under `capacity.lock` if there is room: writes the record as `starting` and takes its
/// run lock before letting go. `None` when there is no room, with why.
pub fn reserve(
    p: &Plugin,
    cfg: &Config,
    rec: &mut Record,
    needs_tree: bool,
) -> Result<std::result::Result<File, String>> {
    let root = state_dir(p)?;
    let cap = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("capacity.lock"))?;
    cap.lock()?;
    let records = all(p)?;
    let now = usage(&records);
    if let Some(why) = no_room(now, caps(cfg), rec.hosted(), needs_tree) {
        return Ok(Err(why));
    }
    std::fs::create_dir_all(&rec.dir)?;
    let held = lock(&rec.dir)?;
    rec.to("starting")?;
    drop(cap);
    Ok(Ok(held))
}

/// The query `capacity`: whether this machine has room and an agent for a work item's role.
pub fn capacity_query(p: &mut Plugin, params: &Json) -> Result<Json> {
    let cfg = Config::load(p)?;
    let action = s(params, "/action");
    // A role given by name, as a pipeline asks for each of its steps' roles.
    let named = Some(s(params, "/role"))
        .filter(|r| !r.is_empty())
        .map(str::to_string);
    let Some(role) = named.or_else(|| cfg.role_of_action(action)) else {
        return Ok(json!({ "free": true }));
    };
    let r = cfg.role(&role);
    let agents = r.agents();
    let Some(first) = agents.first() else {
        return Ok(json!({ "free": false, "person": true,
            "why": format!("no agent does the {role} role here: a person does it") }));
    };
    let caps_of = crate::agent::Agent::open(p, first)?;
    let needs_tree = !caps_of.hosted() && r.tree()? != crate::config::Tree::None;
    let records = all(p)?;
    match no_room(usage(&records), caps(&cfg), caps_of.hosted(), needs_tree) {
        Some(why) => Ok(json!({ "free": false, "why": why })),
        None => Ok(json!({ "free": true })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_is_counted_by_kind() {
        let caps = Use {
            sessions: 1,
            worktrees: 2,
            hosted: 1,
        };
        let none = Use::default();
        assert_eq!(no_room(none, caps, false, true), None);
        let one = Use {
            sessions: 1,
            worktrees: 1,
            hosted: 0,
        };
        assert!(
            no_room(one, caps, false, true)
                .unwrap_or_default()
                .contains("1 of 1 sessions")
        );
        assert_eq!(
            no_room(one, caps, true, false),
            None,
            "a hosted agent opens no session here"
        );
        let trees = Use {
            sessions: 0,
            worktrees: 2,
            hosted: 0,
        };
        assert!(no_room(trees, caps, false, true).is_some());
        assert_eq!(no_room(trees, caps, false, false), None);
        assert!(id_ok("author-implement-ENG-9-1a2b") && !id_ok("../x") && !id_ok("-x"));
    }
}
