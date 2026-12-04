//! The author's ready, and answers only a person gives (`docs/ready.md` §4 and §5).
//!
//! With `[review] ready = true`, a line of work whose review rounds are done waits on `ready` until the
//! seat whose voice the line is says so: `ratchet ready <proposal>` signs a `review.ready` naming the
//! line's latest proposal, by that seat's own key, never a share under it, so an agent working for
//! the author can't say it for them. `ratchet ready <proposal> --undo` signs one with `undo` set. Of the
//! marks on a line, the last one in ledger order counts.
//!
//! - `[review] ready_requires`: what must be settled first, any of `asks`, `blocking`, `evidence` and
//!   `review`. Nothing by default.
//! - `[review] ready_on_push`: what a new proposal of the line does to a ready. `drop` (the default): the
//!   new one needs its own. `keep`: it holds until undone. `keep-mechanical`: it holds over proposals
//!   whose round is `none` or `mechanical`, and drops at any other.
//! - `[review] ready_obligation = true`: each proposal of the line is bound to an obligation `ready`, met
//!   only by `ready` evidence from the line's seat, which `ratchet ready` records. Landing then waits on
//!   it in the kernel, not only in readers.
//!
//! `[review] person_answers` names finding categories whose decisions count only from the line's seat
//! by its own key. A pending ask in one of them is `answer` in the queue, the person's, and not among
//! the asks the author's agent is given.
//!
//! None of it changes anything while it is off: the defaults take no side.

use crate::{decide, events, findings_of, line_of, proposal, queue, s};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// The kind.
pub const KIND: &str = "review.ready";

/// What `[review] ready_requires` may name.
pub const REQUIRES: [&str; 4] = ["asks", "blocking", "evidence", "review"];

/// What `[review] ready_on_push` may be.
pub const ON_PUSH: [&str; 3] = ["drop", "keep", "keep-mechanical"];

/// The name of the obligation `[review] ready_obligation` binds.
pub const OBLIGATION: &str = "ready";

/// The schema of a ready mark.
pub fn schema() -> Json {
    json!({
        "type": "object",
        "required": ["proposal"],
        "additionalProperties": false,
        "properties": {
            "proposal": { "type": "string", "maxLength": 66, "description": "the line's latest proposal when it was signed" },
            "undo": { "type": "boolean", "description": "takes an earlier ready back" },
            "asks": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 16 }, "description": "the asks still open when it was signed" },
            "note": { "type": "string", "maxLength": 280, "description": "the author's words: no names, no customer text" }
        }
    })
}

/// `[review] ready = true`.
pub fn on(cfg: &Json) -> bool {
    cfg.get("ready").and_then(Json::as_bool) == Some(true)
}

/// `[review] ready_obligation = true`, which counts only where `ready` is on.
pub fn obligation_on(cfg: &Json) -> bool {
    on(cfg) && cfg.get("ready_obligation").and_then(Json::as_bool) == Some(true)
}

fn strings(v: Option<&Json>) -> Vec<String> {
    decide::strs(v)
}

/// `[review] ready_requires`, checked.
pub fn requires(cfg: &Json) -> Result<Vec<String>> {
    let r = strings(cfg.get("ready_requires"));
    if let Some(bad) = r.iter().find(|x| !REQUIRES.contains(&x.as_str())) {
        return Err(Error::new(format!(
            "[review] ready_requires is some of {REQUIRES:?}, not `{bad}`"
        )));
    }
    Ok(r)
}

/// `[review] ready_on_push`, checked; `drop` by default.
pub fn on_push(cfg: &Json) -> Result<String> {
    let v = cfg
        .get("ready_on_push")
        .and_then(Json::as_str)
        .unwrap_or("drop");
    if !ON_PUSH.contains(&v) {
        return Err(Error::new(format!(
            "[review] ready_on_push is one of {ON_PUSH:?}, not `{v}`"
        )));
    }
    Ok(v.to_string())
}

/// `[review] person_answers`: the finding categories only the line's person decides.
pub fn person_categories(cfg: &Json) -> Vec<String> {
    strings(cfg.get("person_answers"))
}

/// Whether a finding is one only the line's person decides.
pub fn for_person(f: &Json, categories: &[String]) -> bool {
    let c = s(f, "/body/category");
    !c.is_empty() && categories.iter().any(|x| x == c)
}

/// The ready marks that count on a line, in ledger order: each names a proposal of the line and was
/// signed by that proposal's author's seat with its own key, never a share.
pub fn marks(p: &mut Plugin, line: &[Json]) -> Result<Vec<Json>> {
    let author_of: BTreeMap<&str, &str> = line
        .iter()
        .map(|x| (s(x, "/id"), s(x, "/author")))
        .collect();
    Ok(events(p, KIND)?
        .into_iter()
        .filter(|m| {
            let author = author_of.get(s(m, "/body/proposal")).copied().unwrap_or("");
            !author.is_empty()
                && s(m, "/seat") == author
                && m.get("share").and_then(Json::as_bool) != Some(true)
        })
        .collect())
}

fn undone(m: &Json) -> bool {
    m.pointer("/body/undo").and_then(Json::as_bool) == Some(true)
}

/// Whether the line is ready at its latest proposal, by `[review] ready_on_push`.
pub fn is_ready(p: &mut Plugin, line: &[Json], latest: &Json, signals: &[Json]) -> Result<bool> {
    let marks = marks(p, line)?;
    let latest_id = s(latest, "/id");
    match on_push(p.config())?.as_str() {
        "keep" => Ok(marks.last().is_some_and(|m| !undone(m))),
        "keep-mechanical" => {
            let Some(m) = marks.last() else {
                return Ok(false);
            };
            if undone(m) {
                return Ok(false);
            }
            let from = s(m, "/body/proposal");
            if from == latest_id {
                return Ok(true);
            }
            // Every proposal after the one it named, up to the latest, made by a mechanical round or
            // changing nothing the one before it didn't.
            let Some(start) = line.iter().position(|x| s(x, "/id") == from) else {
                return Ok(false);
            };
            let Some(end) = line.iter().position(|x| s(x, "/id") == latest_id) else {
                return Ok(false);
            };
            for i in start + 1..=end {
                let (Some(before), Some(x)) = (line.get(i - 1), line.get(i)) else {
                    return Ok(false);
                };
                let same = queue::delta(p, before, x)?.is_empty();
                if !same && !queue::made_mechanically(line, x, signals) {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ => Ok(marks
            .iter()
            .rev()
            .find(|m| s(m, "/body/proposal") == latest_id)
            .is_some_and(|m| !undone(m))),
    }
}

/// The definition of the `ready` obligation for a line whose voice is `seat`: met by that seat's
/// `ready` evidence alone.
pub fn definition(seat: &str) -> Json {
    json!({ "kinds": ["ready"], "by": seat, "question": OBLIGATION, "keep_question": true })
}

/// The id of a line's `ready` obligation on a commons.
pub fn obligation_id(p: &mut Plugin, commons: &str, seat: &str) -> Result<String> {
    let r = p.ask(
        "obligation-id",
        json!({ "commons": commons, "obligation": definition(seat) }),
    )?;
    Ok(s(&r, "/id").to_string())
}

/// The draft binding a proposal to its line's `ready` obligation.
pub fn obligation(proposal: &str, seat: &str) -> Json {
    json!({
        "kind": "obligation",
        "proposal": proposal,
        "name": OBLIGATION,
        "about": "the author says the change is ready for review",
        "obligation": definition(seat),
    })
}

/// What `[review] ready_requires` says is still open on a line's latest proposal, each as
/// `<condition>:<name>`: `asks:F3a9c`, `blocking:F1b2c`, `evidence:tests`, `review:scoped`.
pub fn open(
    p: &mut Plugin,
    line: &[Json],
    latest: &Json,
    signals: &[Json],
    requires: &[String],
) -> Result<Vec<String>> {
    let mut out = Vec::new();
    if requires.is_empty() {
        return Ok(out);
    }
    let findings = findings_of(p, line)?;
    let commons = s(latest, "/commons").to_string();
    let mut finding_obligations = Vec::new();
    for f in findings.iter().filter(|f| crate::blocking(f)) {
        finding_obligations.push((crate::obligation_id(p, &commons, f)?, f.clone()));
    }
    let wants = |k: &str| requires.iter().any(|r| r == k);
    if wants("asks") {
        let decided = decide::decisions_of(p, line, &findings)?;
        for name in decide::pending_asks(p, line, &findings, &decided)? {
            out.push(format!("asks:{name}"));
        }
    }
    if wants("blocking") {
        for (id, f) in &finding_obligations {
            if !matches!(crate::state_by_id(latest, id), Some("met" | "waived")) {
                out.push(format!("blocking:{}", s(f, "/body/name")));
            }
        }
    }
    if wants("evidence") {
        let ready_id = obligation_id(p, &commons, s(latest, "/author"))?;
        for o in latest
            .get("obligations")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let id = s(&o, "/id");
            if id == ready_id || finding_obligations.iter().any(|(f, _)| f == id) {
                continue;
            }
            if !matches!(s(&o, "/state"), "met" | "waived") {
                out.push(format!("evidence:{}", s(&o, "/name")));
            }
        }
    }
    if wants("review") {
        let rounds = queue::rounds_of(p, line)?;
        let (detail, due) = queue::review_due(p, line, latest, &rounds, signals)?;
        if due {
            let what = detail
                .get("pass")
                .and_then(Json::as_str)
                .or_else(|| detail.get("size").and_then(Json::as_str))
                .unwrap_or("due");
            out.push(format!("review:{what}"));
        }
    }
    Ok(out)
}

/// `ready <proposal> [--note T] [--undo]`, or `ready --list [--json]`.
pub fn run(p: &mut Plugin, pos: &[String], opts: &BTreeMap<String, String>) -> Result<Json> {
    let usage = "ready <proposal> [--note T] [--undo]; ready --list [--json]";
    if !on(p.config()) {
        return Err(Error::new(
            "[review] ready is off here, so no line waits on its author's ready: set [review] ready = true",
        ));
    }
    if opts.contains_key("list") {
        return list(p, opts.contains_key("json"));
    }
    let given = pos.first().ok_or_else(|| Error::new(usage))?;
    let summary = proposal(p, given)?;
    let line = line_of(p, &summary)?;
    let latest = line.last().cloned().unwrap_or_else(|| summary.clone());
    if s(&latest, "/id") != s(&summary, "/id") {
        return Err(Error::new(format!(
            "{} isn't its line's latest proposal: {} is, and ready names that one",
            s(&summary, "/short"),
            s(&latest, "/short")
        )));
    }
    let may = p.ask(
        "may",
        json!({ "action": "propose", "commons": s(&latest, "/commons") }),
    )?;
    if may.get("share").and_then(Json::as_bool) == Some(true) {
        return Err(Error::new(
            "a share can't say a line is ready: its person says it, with their seat's own key",
        ));
    }
    let author = s(&latest, "/author").to_string();
    if s(&may, "/seat") != author {
        return Err(Error::new(format!(
            "{} is `{author}`'s work: only they say it's ready, not `{}`",
            s(&latest, "/short"),
            s(&may, "/seat")
        )));
    }
    let note = opts
        .get("note")
        .map(|n| n.trim().to_string())
        .unwrap_or_default();
    if note.chars().count() > 280 {
        return Err(Error::new(
            "--note is at most 280 characters, with no names or customer text",
        ));
    }
    let signals = events(p, "review.signals")?;
    let ready = is_ready(p, &line, &latest, &signals)?;
    let id = s(&latest, "/id").to_string();
    let mut body = json!({ "proposal": id });
    if !note.is_empty()
        && let Some(o) = body.as_object_mut()
    {
        o.insert("note".into(), json!(note));
    }
    if opts.contains_key("undo") {
        if !ready {
            p.say(format!(
                "{} isn't ready: nothing to take back",
                s(&latest, "/short")
            ))?;
            return Ok(json!({ "ready": false }));
        }
        if let Some(o) = body.as_object_mut() {
            o.insert("undo".into(), json!(true));
        }
        p.say(format!("{}: no longer ready", s(&latest, "/short")))?;
        return Ok(json!({ "ready": false, "drafts": [
            { "kind": KIND, "body": body, "refs": [id] }
        ] }));
    }
    if ready {
        p.say(format!("{} is ready already", s(&latest, "/short")))?;
        return Ok(json!({ "ready": true }));
    }
    let requires = requires(p.config())?;
    let left = open(p, &line, &latest, &signals, &requires)?;
    if !left.is_empty() {
        return Err(Error::new(format!(
            "{} isn't ready by [review] ready_requires: {} still open",
            s(&latest, "/short"),
            left.join(", ")
        )));
    }
    let findings = findings_of(p, &line)?;
    let decided = decide::decisions_of(p, &line, &findings)?;
    let asks = decide::pending_asks(p, &line, &findings, &decided)?;
    if !asks.is_empty()
        && let Some(o) = body.as_object_mut()
    {
        o.insert("asks".into(), json!(asks));
    }
    let mut drafts = vec![json!({ "kind": KIND, "body": body, "refs": [id] })];
    if obligation_on(p.config()) {
        let ob = obligation_id(p, s(&latest, "/commons"), &author)?;
        if crate::state_by_id(&latest, &ob).is_none() {
            drafts.push(obligation(&id, &author));
        }
        drafts.push(json!({
            "kind": "evidence", "obligation": ob, "proposal": id, "result": "pass",
            "revision": s(&latest, "/revision"), "note": "the author says it's ready",
        }));
    }
    p.say(format!(
        "{}: ready{}",
        s(&latest, "/short"),
        if asks.is_empty() {
            String::new()
        } else {
            format!(", with {} ask(s) still open", asks.len())
        }
    ))?;
    Ok(json!({ "ready": true, "drafts": drafts }))
}

/// `ready --list`: the lines this seat must say ready, and what each still has open.
fn list(p: &mut Plugin, as_json: bool) -> Result<Json> {
    let may = p.ask("may", json!({ "action": "propose" }))?;
    let me = s(&may, "/seat").to_string();
    let mine: Vec<Json> = queue::items(p)?
        .into_iter()
        .filter(|i| {
            s(i, "/author") == me
                && i.get("waits")
                    .and_then(Json::as_array)
                    .is_some_and(|w| w.iter().any(|x| x == "ready"))
        })
        .collect();
    if as_json {
        p.say(Json::Array(mine.clone()).to_string())?;
    } else if mine.is_empty() {
        p.say("nothing waits on your ready")?;
    } else {
        for i in &mine {
            let left = strings(i.get("ready_open"));
            p.say(format!(
                "{}: waits on your ready{}",
                s(i, "/short"),
                if left.is_empty() {
                    String::new()
                } else {
                    format!(" ({} open)", left.join(", "))
                }
            ))?;
        }
    }
    Ok(json!({ "lines": mine }))
}
