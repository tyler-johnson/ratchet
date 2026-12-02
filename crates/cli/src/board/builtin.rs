//! The core's own panels, in the same schema as any plugin's and checked the same way:
//!
//! - **Lines of work** (`ratchet.lines`), one card per open line, in a column by what it waits on
//!   first, every wait named: blue when it waits on agents or CI, amber when it waits on a person, and
//!   which. The waits are the `queue` query's, from whichever plugin answers it (`ratchet-review`); with
//!   none, the core's own summaries say which proposals may land and which wait on a decision.
//! - **Machines and peers** (`ratchet.machines`), from the daemon's status file.
//! - **Recent history** (`ratchet.history`), the ledger's latest events.
//! - **Usage** (`ratchet.usage`), what review rounds recorded they cost, where they did.
//!
//! Sessions and holds are `ratchet-session`'s to show, from its own records: the core knows no session.

use super::{Settings, s};
use crate::core::{Core, Signing};
use client::hex;
use client::state::State;
use kernel::{Body, Target};
use serde_json::{Value as Json, json};

pub(crate) fn panels(
    core: &mut Core,
    state: &State,
    cfg: &Settings,
    people: &[String],
    notes: &mut Vec<String>,
) -> Vec<Json> {
    let mut out = Vec::new();
    match lines(core, state, cfg, people) {
        Ok(p) => out.push(p),
        Err(e) => notes.push(format!("ratchet.lines: {e}")),
    }
    match machines(core) {
        Ok(p) => out.push(p),
        Err(e) => notes.push(format!("ratchet.machines: {e}")),
    }
    out.push(history(state, cfg.history));
    if let Some(p) = usage(state) {
        out.push(p);
    }
    out
}

/// The first plugin of `[plugins]` that declares a query, or the one named.
fn answering(core: &mut Core, query: &str, named: Option<&str>) -> Option<String> {
    if let Some(n) = named {
        return Some(n.to_string());
    }
    let names: Vec<String> = core.toml.plugins.keys().cloned().collect();
    names.into_iter().find(|n| {
        core.describe(n)
            .is_ok_and(|d| d.queries.iter().any(|q| q == query))
    })
}

fn ask(core: &mut Core, plugin: &str, method: &str, params: Json) -> client::Result<Json> {
    core.call(
        plugin,
        "query",
        json!({ "method": method, "params": params }),
        &Signing::User,
    )
}

/// A person's operations on a line of work, as `ratchet-ops` has them: each a command taking the line's
/// latest proposal, offered on every card.
const OPS: [(&str, &str, &str); 4] = [
    (
        "recheck",
        "Recheck",
        "Ask the author's voice to sweep every open item of this line?",
    ),
    (
        "take",
        "Take",
        "Take this line's work by hand? No machine takes it until you give it back.",
    ),
    (
        "skip",
        "Skip",
        "Skip this line's queued items? Nobody takes them until they change.",
    ),
    ("now", "Now", "Let this line's items past their waits now?"),
];

const COLUMNS: &[(&str, &str)] = &[
    ("implement", "Implement"),
    ("review", "Review"),
    ("respond", "Respond"),
    ("evidence", "Evidence"),
    ("decide", "Decide"),
    ("land", "Land"),
];

fn column(wait: &str) -> &'static str {
    match wait {
        "implement" => "implement",
        "review" => "review",
        "respond" | "recheck" | "reply" | "mechanical" => "respond",
        "evidence" => "evidence",
        "land" => "land",
        _ => "decide",
    }
}

fn list(v: &Json, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Who a wait is on: agents or CI, or a person, and which.
fn wait_of(
    wait: &str,
    item: &Json,
    people: &[String],
    agents_review: bool,
    agents_respond: bool,
) -> Json {
    let author = s(item, "/author");
    let others: Vec<String> = people.iter().filter(|p| *p != author).cloned().collect();
    let agent_work = item.get("share").is_some_and(|v| !v.is_null());
    let joined = |k: &str| list(item, k).join(", ");
    match wait {
        "implement" => json!({ "on": "agents", "text": "its agent to propose" }),
        "review" if agents_review => json!({ "on": "agents", "text": format!(
            "a review by agents ({})", s(item, "/size")) }),
        "review" => json!({ "on": "person", "who": others, "text": format!(
            "a {} review by someone other than {author}", s(item, "/size")) }),
        "respond" | "recheck" | "reply" | "mechanical" if agent_work || agents_respond => {
            json!({ "on": "agents", "text": format!("its agent to {wait}{}",
                paren(&if wait == "respond" { joined("respond") } else { joined("signals") })) })
        }
        "respond" | "recheck" | "reply" | "mechanical" => {
            json!({ "on": "person", "who": [author], "text": format!("{author} to {wait}{}",
                paren(&if wait == "respond" { joined("respond") } else { joined("signals") })) })
        }
        "evidence" => {
            json!({ "on": "agents", "text": format!("CI's evidence{}", paren(&joined("evidence"))) })
        }
        "land" => json!({ "on": "person", "who": [author], "text": "landing: it may land" }),
        _ => {
            let mut what = list(item, "decide");
            if !list(item, "approvals").is_empty() {
                what.push("an approval".into());
            }
            json!({ "on": "person", "who": others, "text": format!(
                "a decision by someone other than {author}{}", paren(&what.join(", "))) })
        }
    }
}

fn paren(s: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        format!(": {s}")
    }
}

/// Lines of work: one card for each, in the column of what it waits on first.
fn lines(
    core: &mut Core,
    state: &State,
    cfg: &Settings,
    people: &[String],
) -> client::Result<Json> {
    let commons = core.toml.default_commons();
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    let mut summaries = std::collections::BTreeMap::new();
    for (id, _, _) in state.proposals(&commons) {
        let sum = crate::onto::summary(&core.toml, state, &view, &chain, &commons, &id)?.json();
        summaries.insert(hex::digest(&id), sum);
    }
    let queue = answering(core, "queue", cfg.queue.as_deref());
    let items: Vec<Json> = match &queue {
        Some(q) => ask(core, q, "queue", json!({}))?
            .get("items")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default(),
        // No queue: what the core alone can say of each open proposal.
        None => summaries
            .values()
            .filter(|x| {
                x.get("landed").is_none_or(Json::is_null) && x.get("based") != Some(&json!(false))
            })
            .map(|x| {
                let open = x.get("open").and_then(Json::as_bool) == Some(true);
                json!({
                    "proposal": s(x, "/id"), "short": s(x, "/short"), "author": s(x, "/author"),
                    "share": x.get("share"), "issues": x.get("issues"),
                    "waits": if open { json!(["land"]) } else { json!(["decide"]) },
                    "approvals": x.get("missing"),
                })
            })
            .collect(),
    };
    let roles = answering(core, "roles", None);
    let mut agents_for = |role: &str| -> bool {
        roles.clone().is_some_and(|r| {
            ask(core, &r, "roles", json!({ "role": role }))
                .ok()
                .and_then(|a| {
                    a.get("agents")
                        .and_then(Json::as_array)
                        .map(|x| !x.is_empty())
                })
                .unwrap_or(false)
        })
    };
    let (agents_review, agents_respond) = (agents_for("reviewer"), agents_for("responder"));
    // A person's operations on a line (`ratchet-ops`, the plugin that answers `admit`), where installed.
    let ops = answering(core, "admit", None).is_some();
    let mut cards = Vec::new();
    for i in &items {
        let waits = list(i, "waits");
        let Some(first) = waits.first() else { continue };
        let ws: Vec<Json> = waits
            .iter()
            .map(|w| wait_of(w, i, people, agents_review, agents_respond))
            .collect();
        let on_person = ws.iter().any(|w| w["on"] == "person");
        let mut who: Vec<String> = Vec::new();
        for w in &ws {
            for p in list(w, "who") {
                if !who.contains(&p) {
                    who.push(p);
                }
            }
        }
        let author = s(i, "/author").to_string();
        let mut card_people = vec![];
        if !author.is_empty() {
            card_people.push(author.clone());
        }
        for p in &who {
            if !card_people.contains(p) {
                card_people.push(p.clone());
            }
        }
        if *first == "implement" {
            let issue = s(i, "/issue");
            cards.push(json!({
                "id": format!("intent {issue}"), "column": "implement",
                "title": format!("intent {issue}"), "detail": format!("names {}", s(i, "/names")),
                "tone": "agent", "waits": ws, "people": [s(i, "/refined_by")],
                "fields": [{ "label": "refined by", "value": s(i, "/refined_by") }],
            }));
            continue;
        }
        let id = s(i, "/proposal");
        let sum = summaries.get(id).cloned().unwrap_or(Json::Null);
        let branch = s(&sum, "/context/branch");
        let short = s(i, "/short");
        let mut badges = vec![];
        if i.get("share").is_some_and(|v| !v.is_null()) {
            badges.push(json!({ "text": "agent's work", "tone": "agent" }));
        }
        for issue in list(i, "issues") {
            badges.push(json!({ "text": issue, "tone": "neutral" }));
        }
        let mut actions = vec![];
        if waits.iter().any(|w| w == "decide") {
            actions.push(json!({ "action": "approve", "values": { "proposal": id } }));
        }
        if waits.iter().any(|w| w == "land") {
            actions.push(json!({ "action": "land", "values": { "proposal": id } }));
        }
        if ops {
            for (op, _, _) in OPS {
                actions.push(json!({ "action": op, "values": { "proposal": id } }));
            }
        }
        let mut fields = vec![json!({ "label": "author", "value": author })];
        if let Some(n) = i.get("revisions").and_then(Json::as_u64) {
            fields.push(json!({ "label": "revisions", "value": n }));
        }
        if let Some(n) = sum.get("files").and_then(Json::as_u64) {
            fields.push(json!({ "label": "files", "value": n }));
        }
        cards.push(json!({
            "id": id, "column": column(first),
            "title": if branch.is_empty() { short.to_string() } else { format!("{short} {branch}") },
            "detail": ws.iter().map(|w| s(w, "/text").to_string()).collect::<Vec<_>>().join("; "),
            "tone": if on_person { "person" } else { "agent" },
            "waits": ws, "people": card_people, "badges": badges, "fields": fields, "actions": actions,
        }));
    }
    let mut declared = vec![
        json!({ "id": "approve", "label": "Approve", "command": ["approve", "{proposal}"],
                "args": { "proposal": { "type": "id", "maxLength": 66 } },
                "confirm": "Sign an approval of this proposal with your key?", "tone": "person" }),
        json!({ "id": "land", "label": "Land", "command": ["land", "{proposal}"],
                "args": { "proposal": { "type": "id", "maxLength": 66 } },
                "confirm": "Land this proposal?", "tone": "person" }),
    ];
    if ops {
        for (id, label, confirm) in OPS {
            declared.push(
                json!({ "id": id, "label": label, "command": [id, "{proposal}"],
                "args": { "proposal": { "type": "id", "maxLength": 66 } },
                "confirm": confirm, "tone": "person" }),
            );
        }
    }
    Ok(json!({
        "id": "lines", "type": "board", "title": "Lines of work", "order": 10,
        "about": match &queue {
            Some(q) => format!("what each open line of work waits on, from {q}'s queue: blue on agents or CI, amber on a person"),
            None => "open proposals by the core's decision (no plugin answers `queue`): amber on a person".into(),
        },
        "empty": "nothing waits",
        "columns": COLUMNS.iter().map(|(id, t)| json!({ "id": id, "title": t })).collect::<Vec<_>>(),
        "items": cards,
        "actions": declared,
    }))
}

fn size(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{} KiB", n / 1024),
        _ => format!("{} MiB", n / 1_048_576),
    }
}

/// This machine's daemon and its peers, from the status file it rewrites every second.
fn machines(core: &Core) -> client::Result<Json> {
    let dir = crate::serve::serve_dir(core)?;
    let running = crate::serve::running(&dir);
    let status = crate::serve::read_status(&dir).filter(|_| running);
    let columns = json!([
        { "id": "machine", "title": "Machine" }, { "id": "seat", "title": "Seat" },
        { "id": "via", "title": "Over" }, { "id": "state", "title": "State" },
        { "id": "traffic", "title": "Sent / received" },
    ]);
    let Some(st) = status else {
        return Ok(json!({
            "id": "machines", "type": "table", "title": "Machines and peers", "order": 30,
            "about": "this machine's daemon and the machines it is connected to",
            "columns": columns,
            "items": [{ "title": "this machine", "tone": "neutral", "cells": {
                "machine": "this machine", "state": "not serving (`ratchet serve`)" } }],
        }));
    };
    let mut rows = vec![json!({
        "title": "this machine", "tone": "ok", "people": [],
        "cells": {
            "machine": "this machine", "seat": s(&st, "/seat"),
            "via": st.get("listen").and_then(Json::as_str).unwrap_or("dial only"),
            "state": format!("serving{}", if st.get("warnings").and_then(Json::as_array).is_some_and(|w| !w.is_empty()) { ", with warnings" } else { "" }),
            "traffic": format!("{} items held", st.pointer("/ledger/items").and_then(Json::as_u64).unwrap_or(0)),
        },
    })];
    for p in st
        .get("peers")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let sent = p.pointer("/bytes/sent").and_then(Json::as_u64).unwrap_or(0);
        let got = p
            .pointer("/bytes/received")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        rows.push(json!({
            "title": s(&p, "/seat"), "tone": "ok", "people": [s(&p, "/seat")],
            "cells": {
                "machine": s(&p, "/addr"), "seat": s(&p, "/seat"),
                "via": s(&p, "/transport"), "state": "connected",
                "traffic": format!("{} / {}", size(sent), size(got)),
            },
        }));
    }
    for d in st
        .get("dialing")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let err = s(&d, "/error");
        rows.push(json!({
            "title": s(&d, "/addr"), "tone": if err.is_empty() { "neutral" } else { "fail" },
            "cells": { "machine": s(&d, "/addr"), "state": if err.is_empty() { "dialing".to_string() } else { format!("dialing: {err}") } },
        }));
    }
    let mut fields = vec![];
    if let Some(r) = st.pointer("/remote/name").and_then(Json::as_str) {
        let last = st.pointer("/remote/last").and_then(Json::as_u64);
        let err = s(&st, "/remote/error");
        fields.push(json!({ "label": format!("remote {r}"), "value": {
            "text": if !err.is_empty() { format!("failed: {err}") } else if last.is_some() { "synced".into() } else { "not yet synced".to_string() },
            "tone": if err.is_empty() { "ok" } else { "fail" } } }));
    }
    if let Some(work) = st.get("work").and_then(Json::as_object) {
        for (action, w) in work {
            let busy = w
                .get("running")
                .and_then(Json::as_array)
                .map_or(0, Vec::len);
            let slots = w.get("slots").and_then(Json::as_u64).unwrap_or(0);
            fields.push(json!({ "label": format!("{action} slots"), "value": format!("{busy} of {slots} running") }));
        }
    }
    for w in st
        .get("warnings")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        fields.push(json!({ "label": "warning", "value": { "text": w, "tone": "fail" } }));
    }
    Ok(json!({
        "id": "machines", "type": "table", "title": "Machines and peers", "order": 30,
        "about": "this machine's daemon and the machines it is connected to, from its status",
        "columns": columns, "items": rows, "fields": fields,
    }))
}

/// One line about an event, by what the kernel knows of its kind, else its body's own summary.
fn about(body: &Body) -> String {
    let target = |t: &Target| match t {
        Target::Event(d) | Target::Waive(d, _) | Target::Aside(d) => hex::short(d),
        Target::Region(_) => "a region".into(),
    };
    match body {
        Body::Proposal(p) => format!(
            "proposed on {}, {} name(s)",
            String::from_utf8_lossy(&p.commons),
            p.change.len()
        ),
        Body::Ruling {
            action, target: t, ..
        } => {
            format!("{} {}", String::from_utf8_lossy(action), target(t))
        }
        Body::Evidence(e) => format!(
            "{} {}",
            String::from_utf8_lossy(&e.kind),
            format!("{:?}", e.outcome).to_lowercase()
        ),
        Body::Unknown(v) => {
            let j = client::json::to_json(v);
            let text = j
                .get("summary")
                .or_else(|| j.get("outcome"))
                .or_else(|| j.get("item"))
                .and_then(Json::as_str)
                .unwrap_or("");
            text.chars().take(140).collect()
        }
        Body::Share(_) => "a share".into(),
        Body::Unshare(_) => "a share ended".into(),
        Body::Block(_) => "a block".into(),
        Body::Charter(_) => "the charter".into(),
        _ => String::new(),
    }
}

/// The ledger's latest events, newest first, by the time each signer gave.
fn history(state: &State, n: usize) -> Json {
    let mut events: Vec<&client::state::Loaded> = state.events.iter().collect();
    events.sort_by_key(|l| std::cmp::Reverse(l.time));
    let items: Vec<Json> = events
        .into_iter()
        .take(n)
        .map(|l| {
            let seat = state.who(&l.event.under);
            let tone = match &l.event.body {
                Body::Evidence(e) if e.outcome == kernel::Outcome::Fail => "fail",
                Body::Evidence(e) if e.outcome == kernel::Outcome::Pass => "ok",
                _ => "neutral",
            };
            json!({
                "time": l.time, "title": format!("{} by {seat}", l.event.kind),
                "detail": format!("{} {}", hex::short(&l.id), about(&l.event.body)),
                "tone": tone, "people": [seat],
            })
        })
        .collect();
    json!({
        "id": "history", "type": "timeline", "title": "Recent history", "order": 40,
        "about": "the ledger's latest events, by the time each signer gave",
        "empty": "no events yet", "items": items,
    })
}

/// What review rounds recorded they cost, where they did.
fn usage(state: &State) -> Option<Json> {
    let rows: Vec<Json> = state
        .domain("round")
        .into_iter()
        .filter(|(_, b)| {
            b.get("cost")
                .and_then(Json::as_str)
                .is_some_and(|c| !c.is_empty())
        })
        .map(|(l, b)| {
            let seat = state.who(&l.event.under);
            let proposal = s(&b, "/proposal");
            json!({
                "title": proposal.get(..10).unwrap_or(proposal), "people": [seat],
                "cells": { "proposal": proposal.get(..10).unwrap_or(proposal), "by": seat,
                           "scope": s(&b, "/scope"), "cost": s(&b, "/cost") },
            })
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    Some(json!({
        "id": "usage", "type": "table", "title": "Usage and cost", "order": 60,
        "about": "what each review round recorded it cost",
        "columns": [{ "id": "proposal", "title": "Proposal" }, { "id": "by", "title": "By" },
                    { "id": "scope", "title": "Scope" }, { "id": "cost", "title": "Cost" }],
        "items": rows,
    }))
}
