//! `ratchet session report <what> ...`: what an unattended session tells its runner. The session is
//! `RATCHET_SESSION`, which the runner sets in the agent's environment, or `--session <id>`, for a
//! person or a relay reporting for a hosted agent.
//!
//! | Report | Carries | The runner |
//! | --- | --- | --- |
//! | `started` | nothing | stops re-sending the prompt |
//! | `ready [summary]` | a line of summary; refused unless the worktree's HEAD is what its push ref holds, for a role that pushes | closes the session and tears it down: done |
//! | `blocked <question>` | the question, at most 2,000 characters | posts it through the ask channel, and holds the session until an answer comes; then types the answer in, or starts the agent again with it |
//! | `answered [note]` | what the session took from the answer | records it where the channel keeps such things (a threaded reply on Linear) |
//! | `deferred <gate> [why]` | a gate's name | stops the session, and starts it again when the gate opens |
//!
//! **Local, not on the ledger.** A report is a line in the session's own `reports.jsonl`. Who needs
//! one is the runner on this machine and the person attached to the session; every other machine
//! learns what matters another way: who holds the item from its `work.claim`, how it ended from its
//! `work.done` (done, failed, or held), the work itself from the proposal or review it made, and a
//! question, which a person anywhere must see, from the ask channel (a `session.question` event by
//! default). Signing every `started` would put an event per run on the ledger for good, and contend on
//! the agent's chain, for something no other machine reads.

use crate::record::{Record, id_ok};
use crate::{REPORTS, now_ms, s, worktree};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::io::Write;
use std::path::Path;

/// Appends a report to a session's file.
pub fn append(dir: &Path, line: &Json) -> Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("reports.jsonl"))?;
    writeln!(f, "{line}")?;
    Ok(())
}

/// Reports after `offset` bytes of the file, and the new offset.
pub fn since(dir: &Path, offset: usize) -> (Vec<Json>, usize) {
    let text = std::fs::read_to_string(dir.join("reports.jsonl")).unwrap_or_default();
    let Some(rest) = text.get(offset..) else {
        return (Vec::new(), offset);
    };
    // Only whole lines: a report being written is read at the next look.
    let upto = rest.rfind('\n').map_or(0, |i| i + 1);
    let lines = rest
        .get(..upto)
        .unwrap_or("")
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    (lines, offset + upto)
}

/// `session report <what> [text...] [--session <id>]`.
pub fn report(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &[]);
    let what = pos
        .first()
        .cloned()
        .ok_or_else(|| Error::new(format!("session report {}", REPORTS.join("|"))))?;
    if !REPORTS.contains(&what.as_str()) {
        return Err(Error::new(format!(
            "no report `{what}`: {}",
            REPORTS.join(", ")
        )));
    }
    let id = opts
        .get("session")
        .cloned()
        .or_else(|| p.var("RATCHET_SESSION").map(str::to_string))
        .ok_or_else(|| {
            Error::new("not in a session: RATCHET_SESSION isn't set; pass --session <id>")
        })?;
    if !id_ok(&id) {
        return Err(Error::new(format!("`{id}` isn't a session")));
    }
    let rec = crate::record::find(p, &id)?;
    if rec.id() != id {
        return Err(Error::new(format!("no session `{id}` here")));
    }
    let state = rec.state();
    if matches!(state.as_str(), "held" | "ready") {
        return Err(Error::new(format!(
            "session {id} is {state}: its runner takes no more reports"
        )));
    }
    let rest: Vec<String> = pos.get(1..).unwrap_or_default().to_vec();
    let text = rest.join(" ");
    let mut line = json!({ "what": what, "time": now_ms() });
    match what.as_str() {
        "blocked" => {
            if text.trim().is_empty() {
                return Err(Error::new("session report blocked \"<question>\""));
            }
            if text.chars().count() > 2000 {
                return Err(Error::new("a question is at most 2,000 characters"));
            }
            crate::put(&mut line, "text", json!(text));
        }
        "deferred" => {
            let gate = rest
                .first()
                .ok_or_else(|| Error::new("session report deferred <gate> [why]"))?;
            if !crate::gate::name_ok(gate) {
                return Err(Error::new(format!("`{gate}` isn't a gate's name")));
            }
            crate::put(&mut line, "gate", json!(gate));
            crate::put(
                &mut line,
                "text",
                json!(rest.get(1..).unwrap_or_default().join(" ")),
            );
        }
        "ready" => {
            if let Some(head) = ready_check(p, &rec)? {
                crate::put(&mut line, "head", json!(head));
            }
            crate::put(&mut line, "text", json!(text));
        }
        _ => crate::put(&mut line, "text", json!(text)),
    }
    append(&rec.dir, &line)?;
    p.say(format!("session {id}: reported {what}"))?;
    Ok(json!({ "session": id, "reported": what }))
}

/// `ready` for a role that pushes: the worktree's HEAD must be what its push ref holds. Gives the HEAD.
fn ready_check(p: &Plugin, rec: &Record) -> Result<Option<String>> {
    let Some(wt) = rec.data.get("worktree").filter(|w| !w.is_null()) else {
        return Ok(None);
    };
    let head = worktree::head(p, wt)?;
    if wt.get("push").and_then(Json::as_bool) != Some(true) {
        return Ok(Some(head));
    }
    let pushed = worktree::pushed(p, wt)?;
    if pushed.as_deref() != Some(head.as_str()) {
        return Err(Error::new(format!(
            "not ready: HEAD is {}, and {} {} holds {}; push first: git push {} HEAD:{}",
            head.get(..10).unwrap_or(&head),
            s(wt, "/remote"),
            s(wt, "/push_ref"),
            pushed.as_deref().map_or("nothing".to_string(), |x| x
                .get(..10)
                .unwrap_or(x)
                .to_string()),
            s(wt, "/remote"),
            s(wt, "/push_ref"),
        )));
    }
    Ok(Some(head))
}
