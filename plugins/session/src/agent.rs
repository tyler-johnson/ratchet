//! The runner's end of the agent interface (`docs/plugins.md` §8a). Every call goes through the core
//! (`ask agent`), which forwards it to the plugin named, if that plugin declares the `agent` role. The
//! runner treats every agent the same: what differs is what its `describe` method says it can do.

use crate::s;
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};

/// An agent plugin, and what it said it can do.
#[derive(Clone, Debug)]
pub struct Agent {
    /// The plugin's name.
    pub name: String,
    /// Its `describe` answer: `kind` (`local` or `hosted`), and `resume`, `status`, `usage`, `prompt`,
    /// `asks`, `stop`, each true when it does that.
    pub caps: Json,
}

/// What an agent says a session is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Working.
    Running,
    /// Waiting on a person, with its question if it gave one.
    Waiting(Option<String>),
    /// Doing nothing, and asking for nothing.
    Idle,
    /// Finished, with its result: `{ branch, remote, ref }` or `{ text }`.
    Done(Json),
    /// Failed, with why.
    Failed(String),
    /// It can't say: the runner falls back to how long the screen has been still.
    Unknown,
}

/// Calls an agent's method through the core.
pub fn call(p: &mut Plugin, agent: &str, method: &str, params: Json) -> Result<Json> {
    p.ask(
        "agent",
        json!({ "plugin": agent, "method": method, "params": params }),
    )
}

impl Agent {
    /// Asks a plugin what it can do.
    pub fn open(p: &mut Plugin, name: &str) -> Result<Agent> {
        let caps = call(p, name, "describe", json!({}))?;
        match s(&caps, "/kind") {
            "local" | "hosted" => Ok(Agent {
                name: name.to_string(),
                caps,
            }),
            other => Err(Error::new(format!(
                "agent `{name}` says it is of kind `{other}`: local or hosted"
            ))),
        }
    }

    /// Whether it works elsewhere, handed work rather than run here.
    pub fn hosted(&self) -> bool {
        s(&self.caps, "/kind") == "hosted"
    }

    /// Whether it does one of the optional methods.
    pub fn can(&self, what: &str) -> bool {
        self.caps.get(what).and_then(Json::as_bool) == Some(true)
    }

    /// Calls one of its methods.
    pub fn call(&self, p: &mut Plugin, method: &str, params: Json) -> Result<Json> {
        call(p, &self.name, method, params)
    }

    /// Its `check`: `{ ok, installed, logged_in, why, limits: { exhausted, resets, ... } }`.
    pub fn check(&self, p: &mut Plugin) -> Result<Json> {
        self.call(p, "check", json!({}))
    }

    /// Its `status` of a session, or `Unknown` when it doesn't report one.
    pub fn status(&self, p: &mut Plugin, params: Json) -> Result<Status> {
        if !self.can("status") {
            return Ok(Status::Unknown);
        }
        let st = self.call(p, "status", params)?;
        let question = st
            .get("question")
            .and_then(Json::as_str)
            .map(str::to_string);
        Ok(match s(&st, "/state") {
            "running" => Status::Running,
            "waiting" => Status::Waiting(question),
            "idle" => Status::Idle,
            "done" => Status::Done(st.get("result").cloned().unwrap_or(Json::Null)),
            "failed" => Status::Failed(s(&st, "/why").to_string()),
            _ => Status::Unknown,
        })
    }

    /// Its `usage` of a session, if it records one.
    pub fn usage(&self, p: &mut Plugin, params: Json) -> Option<Json> {
        if !self.can("usage") {
            return None;
        }
        self.call(p, "usage", params).ok().filter(|u| !u.is_null())
    }
}

/// A usage answer as a line: tokens in and out, and cost where given.
pub fn usage_line(u: &Json) -> String {
    let mut parts = Vec::new();
    if let Some(i) = u.get("input_tokens").and_then(Json::as_u64) {
        parts.push(format!("{i} tokens in"));
    }
    if let Some(o) = u.get("output_tokens").and_then(Json::as_u64) {
        parts.push(format!("{o} out"));
    }
    if let Some(c) = u.get("cost").and_then(Json::as_str) {
        parts.push(format!("cost {c}"));
    }
    if parts.is_empty() {
        "no usage recorded".into()
    } else {
        parts.join(", ")
    }
}
