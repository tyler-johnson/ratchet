//! `[session]` in `ratchet.toml`, with a machine's own overrides on top: a TOML file never committed,
//! `RATCHET_SESSION_CONFIG` or else `<git common dir>/ratchet/session.toml`, whose tables merge over the
//! committed ones key by key. A team commits what it shares (roles, prompts, gates); a machine says
//! which agents it runs and how many sessions it has room for.
//!
//! Every number has a default here, and nothing names an agent: a role names its agents, or none, and
//! then a person does it.

use crate::{s, strs};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The roles the runner knows by name. Any other a team configures works the same way.
pub const KNOWN_ROLES: [&str; 5] = [
    "author",
    "reviewer",
    "responder",
    "drafter",
    "plan-reviewer",
];

/// The merged configuration.
#[derive(Clone, Debug)]
pub struct Config {
    /// `[session]` with the local file merged over it.
    pub raw: Json,
}

fn merge(base: &mut Json, over: &Json) {
    match (base.as_object_mut(), over.as_object()) {
        (Some(b), Some(o)) => {
            for (k, v) in o {
                match b.get_mut(k) {
                    Some(slot) if slot.is_object() && v.is_object() => merge(slot, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        _ => *base = over.clone(),
    }
}

/// The local file: `RATCHET_SESSION_CONFIG`, else `<git common dir>/ratchet/session.toml`.
pub fn local_file(p: &Plugin) -> Option<PathBuf> {
    if let Some(v) = p.var("RATCHET_SESSION_CONFIG") {
        return Some(PathBuf::from(v));
    }
    crate::state_dir(p)
        .ok()
        .and_then(|d| d.parent().map(|r| r.join("session.toml")))
}

impl Config {
    /// The section as the core sent it, with the local file merged over it.
    pub fn load(p: &Plugin) -> Result<Config> {
        let mut raw = p.config().clone();
        if !raw.is_object() {
            raw = json!({});
        }
        if let Some(path) = local_file(p)
            && path.is_file()
        {
            let text = std::fs::read_to_string(&path)?;
            let table: toml::Table = toml::from_str(&text)
                .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
            let over = serde_json::to_value(table)
                .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
            merge(&mut raw, &over);
        }
        Ok(Config { raw })
    }

    /// A number, or its default.
    pub fn num(&self, key: &str, default: u64) -> u64 {
        self.raw.get(key).and_then(Json::as_u64).unwrap_or(default)
    }

    /// A number in a table, or its default.
    pub fn num_in(&self, table: &str, key: &str, default: u64) -> u64 {
        self.raw
            .pointer(&format!("/{table}/{key}"))
            .and_then(Json::as_u64)
            .unwrap_or(default)
    }

    /// A string, if set and not empty.
    pub fn str_opt(&self, key: &str) -> Option<String> {
        self.raw
            .get(key)
            .and_then(Json::as_str)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    }

    /// How the runner calls `ratchet` (for `mux run`, `mux send`, `mux show`): `[session] ratchet`.
    pub fn ratchet(&self) -> Vec<String> {
        let v = strs(self.raw.get("ratchet"));
        if v.is_empty() {
            vec!["ratchet".into()]
        } else {
            v
        }
    }

    /// The role a work action is: `[session.actions]`, else implement is the author, review the
    /// reviewer, respond the responder.
    pub fn role_of_action(&self, action: &str) -> Option<String> {
        if let Some(r) = self
            .raw
            .pointer(&format!("/actions/{action}"))
            .and_then(Json::as_str)
        {
            return Some(r.to_string());
        }
        match action {
            "implement" => Some("author".into()),
            "review" => Some("reviewer".into()),
            "respond" => Some("responder".into()),
            _ => None,
        }
    }

    /// The roles to show: the known ones and any configured.
    pub fn roles(&self) -> Vec<String> {
        let mut out: Vec<String> = KNOWN_ROLES.iter().map(|r| (*r).to_string()).collect();
        if let Some(o) = self.raw.get("role").and_then(Json::as_object) {
            for k in o.keys() {
                if !out.contains(k) {
                    out.push(k.clone());
                }
            }
        }
        out
    }

    /// A role's table. A name with dots, as `reviewer.code`, is `[session.role."reviewer.code"]`, or
    /// the table TOML makes of `[session.role.reviewer.code]`.
    pub fn role(&self, name: &str) -> Role {
        let nested = format!("/role/{}", name.replace('.', "/"));
        Role::from(
            name,
            self.raw
                .pointer(&format!("/role/{name}"))
                .or_else(|| self.raw.pointer(&nested).filter(|_| name.contains('.')))
                .cloned()
                .unwrap_or(Json::Null),
        )
    }

    /// A prompt the runner types or restarts with: `[session.prompts] <name>`, else the default.
    pub fn prompt(&self, name: &str) -> String {
        if let Some(t) = self
            .raw
            .pointer(&format!("/prompts/{name}"))
            .and_then(Json::as_str)
        {
            return t.to_string();
        }
        match name {
            "answer" => "A person answered your question: {answer} Carry on, and report `ratchet session report answered` once you have taken it in.",
            "gate" => "The gate {gate} you waited for is open. Report `ratchet session report started`, and carry on.",
            "continue" => "You were started again after your session stopped. Report `ratchet session report started`, and carry on where you left off.",
            "nudge" => "Nothing has moved for a while. Carry on, or report where you are with `ratchet session report`.",
            "self_check" => "`ready` was refused: at {head} these fail: {failures} Fix them, push, and report `ratchet session report ready` again.",
            _ => "",
        }
        .to_string()
    }

    /// Cleanup commands, each an argv: `[session] cleanup`, and a role's own after them.
    pub fn cleanup(&self, role: &Role) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        for list in [self.raw.get("cleanup"), role.raw.get("cleanup")] {
            for c in list.and_then(Json::as_array).cloned().unwrap_or_default() {
                let argv = strs(Some(&c));
                if !argv.is_empty() {
                    out.push(argv);
                }
            }
        }
        out
    }
}

/// How a role works.
#[derive(Clone, Debug)]
pub struct Role {
    /// Its name.
    pub name: String,
    /// Its table.
    pub raw: Json,
}

/// How a role's worktree is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    /// A private branch, pushed to its own remote ref: work that is proposed.
    Branch,
    /// A detached checkout of a revision: work that reads.
    Detached,
    /// None: the session runs in the repository.
    None,
}

impl Role {
    fn from(name: &str, raw: Json) -> Role {
        Role {
            name: name.to_string(),
            raw,
        }
    }

    /// The agent plugins that do it, in order. None: a person does it.
    pub fn agents(&self) -> Vec<String> {
        strs(self.raw.get("agents"))
    }

    /// Whether a person works in its sessions (`attended = true`): launched as any other, without the
    /// runner's liveness (no prompt typed again, no nudges, no restarts, no stuck check), and done when
    /// the person closes the session (`docs/ready.md` §6).
    pub fn attended(&self) -> bool {
        self.raw.get("attended").and_then(Json::as_bool) == Some(true)
    }

    /// Its worktree: `worktree = "branch" | "detached" | "none"`; by default detached for those that
    /// read (reviewer, plan-reviewer, `reviewer.<any>`, verifier, `verifier.<any>`) and for attended
    /// roles, a branch for the rest.
    pub fn tree(&self) -> Result<Tree> {
        let reads = matches!(
            self.name.as_str(),
            "reviewer" | "plan-reviewer" | "verifier"
        ) || self.name.starts_with("reviewer.")
            || self.name.starts_with("verifier.")
            || self.attended();
        let default = if reads { "detached" } else { "branch" };
        match self
            .raw
            .get("worktree")
            .and_then(Json::as_str)
            .unwrap_or(default)
        {
            "branch" => Ok(Tree::Branch),
            "detached" => Ok(Tree::Detached),
            "none" => Ok(Tree::None),
            other => Err(Error::new(format!(
                "[session.role.{}] worktree `{other}`: branch, detached or none",
                self.name
            ))),
        }
    }

    /// A template, or its default.
    pub fn text(&self, key: &str, default: &str) -> String {
        self.raw
            .get(key)
            .and_then(Json::as_str)
            .unwrap_or(default)
            .to_string()
    }

    /// A path in its table, if set.
    pub fn path(&self, key: &str) -> Option<String> {
        self.raw
            .get(key)
            .and_then(Json::as_str)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    }

    /// Whether its work is pushed, so `ready` and teardown check the push: by default when it has a
    /// branch.
    pub fn pushes(&self) -> bool {
        self.raw
            .get("push")
            .and_then(Json::as_bool)
            .unwrap_or_else(|| self.tree().ok() == Some(Tree::Branch))
    }

    /// What a hosted agent's result is for this role: `result = "branch" | "text" | "none"`; a branch
    /// when it pushes, else text.
    pub fn result(&self) -> String {
        self.raw.get("result").and_then(Json::as_str).map_or_else(
            || {
                if self.pushes() {
                    "branch".into()
                } else {
                    "text".into()
                }
            },
            str::to_string,
        )
    }

    /// Extra environment for its sessions.
    pub fn env(&self) -> BTreeMap<String, String> {
        self.raw
            .get("env")
            .and_then(Json::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether its table says anything at all.
    pub fn configured(&self) -> bool {
        self.raw.is_object()
    }

    /// The text of its `about`, for `doctor`.
    pub fn about(&self) -> &str {
        s(&self.raw, "/about")
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn a_local_table_merges_over_the_committed_one_key_by_key() {
        let mut base = json!({ "max_sessions": 2, "role": { "author": { "agents": ["a"], "branch": "x/{item}" } } });
        merge(
            &mut base,
            &json!({ "max_sessions": 1, "role": { "author": { "agents": ["b", "c"] } } }),
        );
        let c = Config { raw: base };
        assert_eq!(c.num("max_sessions", 9), 1);
        let r = c.role("author");
        assert_eq!(r.agents(), vec!["b".to_string(), "c".to_string()]);
        assert_eq!(r.text("branch", ""), "x/{item}");
        assert_eq!(r.tree().unwrap(), Tree::Branch);
        assert!(r.pushes());
        assert_eq!(c.role("reviewer").tree().unwrap(), Tree::Detached);
        assert!(c.role("reviewer").agents().is_empty(), "no default agent");
        assert_eq!(c.role_of_action("review").as_deref(), Some("reviewer"));
    }
}
