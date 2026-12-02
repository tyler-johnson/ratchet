//! Where a blocked session's question goes, and where its answer comes from: `[session] ask`, or a
//! role's own `ask`.
//!
//! - **`ledger`** (the default): a `session.question` event, signed by the runner's key (on an agent's
//!   machine, the agent's share), which every member's clone receives. A member answers with `ratchet
//!   answer <question> <text>`, a `session.answer` event. The answer taken is the first trusted one
//!   from a seat's own grant (a person's, not a share's) other than the one that asked. The question
//!   is in the ledger for good, so it is at most 2,000 characters, and the charter should tell an
//!   agent to keep names and customers' words out of it.
//! - **any other name**: the plugin of that name, through three queries, so a team's own system can
//!   carry questions: `ask.post` with `{ session, item, issue, role, question }` answers a handle (any
//!   JSON); `ask.poll` with `{ handle }` answers `{ answer }`, a string or null; `ask.answered` with
//!   `{ handle, text }` records that the session took it. `ratchet-linear` is one.

use crate::s;
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};

/// A channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Channel {
    /// The ledger.
    Ledger,
    /// A plugin's `ask.*` queries.
    Plugin(String),
}

impl Channel {
    /// From its name.
    pub fn named(name: &str) -> Channel {
        if name.is_empty() || name == "ledger" {
            Channel::Ledger
        } else {
            Channel::Plugin(name.to_string())
        }
    }

    /// Its name.
    pub fn name(&self) -> &str {
        match self {
            Channel::Ledger => "ledger",
            Channel::Plugin(n) => n,
        }
    }

    /// Posts a question; gives the handle to poll for its answer.
    pub fn post(&self, p: &mut Plugin, params: &Json) -> Result<Json> {
        match self {
            Channel::Ledger => {
                let body = json!({
                    "session": s(params, "/session"),
                    "item": s(params, "/item").chars().take(200).collect::<String>(),
                    "machine": s(params, "/machine"),
                    "question": s(params, "/question").chars().take(2000).collect::<String>(),
                });
                let made = p.sign(vec![json!({ "kind": "session.question", "body": body })])?;
                let id = s(&made, "/0/id").to_string();
                if id.is_empty() {
                    return Err(Error::new("the question wasn't signed"));
                }
                Ok(json!({ "id": id }))
            }
            Channel::Plugin(name) => {
                let h = query(p, name, "ask.post", params.clone())?;
                if h.is_null() {
                    return Err(Error::new(format!(
                        "the ask channel `{name}` isn't installed, or posted nothing"
                    )));
                }
                Ok(h)
            }
        }
    }

    /// The answer to a question, once there is one.
    pub fn poll(&self, p: &mut Plugin, handle: &Json) -> Result<Option<String>> {
        match self {
            Channel::Ledger => ledger_answer(p, s(handle, "/id")),
            Channel::Plugin(name) => {
                let a = query(p, name, "ask.poll", json!({ "handle": handle }))?;
                Ok(a.get("answer")
                    .and_then(Json::as_str)
                    .filter(|t| !t.trim().is_empty())
                    .map(str::to_string))
            }
        }
    }

    /// Records that the session took the answer, where the channel keeps such a thing.
    pub fn answered(&self, p: &mut Plugin, handle: &Json, text: &str) -> Result<()> {
        match self {
            Channel::Ledger => Ok(()),
            Channel::Plugin(name) => {
                query(
                    p,
                    name,
                    "ask.answered",
                    json!({ "handle": handle, "text": text }),
                )?;
                Ok(())
            }
        }
    }
}

fn query(p: &mut Plugin, plugin: &str, method: &str, params: Json) -> Result<Json> {
    p.ask(
        "query",
        json!({ "plugin": plugin, "method": method, "params": params }),
    )
}

/// The first answer to a ledger question from a person other than the one that asked.
pub fn ledger_answer(p: &mut Plugin, question: &str) -> Result<Option<String>> {
    if question.is_empty() {
        return Ok(None);
    }
    let asked = p.ask("event-info", json!({ "id": question }))?;
    let asker = s(&asked, "/grant").to_string();
    let answers = p.ask(
        "events",
        json!({ "kind": "session.answer", "trusted": true }),
    )?;
    for a in answers.as_array().cloned().unwrap_or_default() {
        if s(&a, "/body/question") != question || s(&a, "/grant") == asker {
            continue;
        }
        let who = p.ask("event-info", json!({ "id": s(&a, "/id") }))?;
        if who.get("share").and_then(Json::as_bool) == Some(true) {
            continue;
        }
        return Ok(Some(s(&a, "/body/answer").to_string()));
    }
    Ok(None)
}
