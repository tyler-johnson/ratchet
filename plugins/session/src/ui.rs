//! The board's panels (`docs/plugins.md`, "Writing a board panel"): this machine's sessions, the ones
//! held for a person and why, the questions sessions asked that nobody has answered, and what each
//! session's agent reported it used. A held session can be released (`ratchet session release`, which
//! refuses one its runner still drives) and a question answered (`ratchet answer`), each as typed.

use crate::record::all;
use crate::s;
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};

fn tone(state: &str) -> &'static str {
    match state {
        "starting" | "running" | "deferred" => "agent",
        "held" | "blocked" | "orphaned" => "person",
        "ready" | "done" => "ok",
        "failed" => "fail",
        _ => "neutral",
    }
}

/// `query ui`: `{ panels: [...] }`.
pub fn panels(p: &mut Plugin) -> Result<Json> {
    let viewer = p
        .request
        .pointer("/params/viewer")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let mut sessions = Vec::new();
    let mut holds = Vec::new();
    let mut usage = Vec::new();
    for r in all(p).unwrap_or_default() {
        let mut state = r.state();
        if matches!(
            state.as_str(),
            "starting" | "running" | "blocked" | "deferred"
        ) && !r.driven()
        {
            state = "orphaned".into();
        }
        let id = r.id();
        let item = s(&r.data, "/item/item").to_string();
        let why = [
            ("/hold/why", "held: "),
            ("/question/text", "asks: "),
            ("/gate", "waits on "),
        ]
        .iter()
        .find_map(|(k, label)| {
            let v = r.data.pointer(k).and_then(Json::as_str).unwrap_or("");
            (!v.is_empty()).then(|| format!("{label}{v}"))
        })
        .unwrap_or_default();
        let mut links = vec![];
        if let Some(u) = r.data.get("url").and_then(Json::as_str) {
            links.push(json!({ "label": "agent", "url": u }));
        }
        let people = if viewer.is_empty() {
            json!([])
        } else {
            json!([viewer])
        };
        sessions.push(json!({
            "title": id, "tone": tone(&state), "people": people, "links": links,
            "cells": {
                "session": id, "role": s(&r.data, "/role"), "agent": s(&r.data, "/agent"),
                "state": { "text": state, "tone": tone(&state) }, "item": item, "why": why,
            },
        }));
        if matches!(state.as_str(), "held" | "orphaned") {
            holds.push(json!({
                "title": format!("{id}: {}", if item.is_empty() { "no item" } else { item.as_str() }),
                "detail": if why.is_empty() { "held for a person".to_string() } else { why.clone() },
                "tone": "person", "people": people,
                "waits": [{ "on": "person", "who": people, "text": "a person to look, then release it" }],
                "fields": r.worktree().map(|w| vec![json!({ "label": "worktree", "value": w.to_string_lossy() })]).unwrap_or_default(),
                "actions": [{ "action": "release", "values": { "session": id } }],
            }));
        }
        if let Some(u) = r.data.get("usage").filter(|u| !u.is_null()) {
            let n = |k: &str| {
                u.get(k)
                    .and_then(Json::as_u64)
                    .map_or_else(String::new, |v| v.to_string())
            };
            usage.push(json!({
                "title": id, "people": people,
                "cells": {
                    "session": id, "agent": s(&r.data, "/agent"), "input": n("input_tokens"),
                    "output": n("output_tokens"), "cost": u.get("cost").and_then(Json::as_str).unwrap_or(""),
                },
            }));
        }
    }
    let mut questions = Vec::new();
    for q in p
        .ask(
            "events",
            json!({ "kind": "session.question", "trusted": true }),
        )?
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        let id = s(&q, "/id").to_string();
        if crate::ask::ledger_answer(p, &id)?.is_some() {
            continue;
        }
        questions.push(json!({
            "title": format!("{} on {}", s(&q, "/body/session"), s(&q, "/body/machine")),
            "detail": s(&q, "/body/question"), "tone": "person", "people": [s(&q, "/seat")],
            "waits": [{ "on": "person", "text": "an answer" }],
            "actions": [{ "action": "answer", "values": { "question": id } }],
        }));
    }
    // Work's own holds (`ratchet holds`): a claim held with no session here, an item that failed too
    // often, a session waiting on a gate a person opens; each let go by `ratchet hold release`.
    for h in crate::holds::rows(p).unwrap_or_default() {
        if !matches!(s(&h, "/cause"), "claim" | "failed" | "gate") {
            continue;
        }
        holds.push(json!({
            "title": format!("{}: {}", s(&h, "/cause"), s(&h, "/item")),
            "detail": format!("{}; released by {}", s(&h, "/why"), s(&h, "/releases")),
            "tone": "person",
            "fields": [{ "label": "machine", "value": s(&h, "/machine") }],
            "waits": [{ "on": "person", "text": "a person to let it go" }],
            "actions": [{ "action": "hold-release", "values": { "hold": s(&h, "/id") } }],
        }));
    }
    let hold_release = json!({
        "id": "hold-release", "label": "Release", "command": ["hold", "release", "{hold}"],
        "args": { "hold": { "type": "id", "maxLength": 100 } },
        "confirm": "Let this hold go? An item that failed too often is tried again.",
        "tone": "person",
    });
    let release = json!({
        "id": "release", "label": "Release", "command": ["session", "release", "{session}"],
        "args": { "session": { "type": "id", "maxLength": 100 } },
        "confirm": "Release this session? Its worktree goes only if nothing would be lost, and its item may be taken again.",
        "tone": "person",
    });
    let mut panels = vec![
        json!({
            "id": "sessions", "type": "table", "title": "Sessions", "order": 45,
            "about": "the agents' sessions on this machine, and what each waits on",
            "empty": "no sessions here",
            "columns": [
                { "id": "session", "title": "Session" }, { "id": "role", "title": "Role" },
                { "id": "agent", "title": "Agent" }, { "id": "state", "title": "State" },
                { "id": "item", "title": "Item" }, { "id": "why", "title": "Why" },
            ],
            "items": sessions,
        }),
        json!({
            "id": "holds", "type": "list", "title": "Holds", "order": 46,
            "about": "what holds work for a person: sessions held here, claims held, items that failed too often, gates",
            "empty": "nothing held", "actions": [release, hold_release], "items": holds,
        }),
        json!({
            "id": "questions", "type": "list", "title": "Questions", "order": 47,
            "about": "what unattended sessions asked a person, not yet answered",
            "empty": "no question waits",
            "actions": [{
                "id": "answer", "label": "Answer", "command": ["answer", "{question}", "{text}"],
                "args": { "question": { "type": "id", "maxLength": 66 },
                          "text": { "type": "text", "input": true, "maxLength": 2000, "label": "Your answer" } },
                "tone": "person",
            }],
            "items": questions,
        }),
    ];
    if !usage.is_empty() {
        panels.push(json!({
            "id": "usage", "type": "table", "title": "Session usage", "order": 61,
            "about": "what each session's agent reported it used, where it reports it",
            "columns": [
                { "id": "session", "title": "Session" }, { "id": "agent", "title": "Agent" },
                { "id": "input", "title": "Tokens in" }, { "id": "output", "title": "Tokens out" },
                { "id": "cost", "title": "Cost" },
            ],
            "items": usage,
        }));
    }
    Ok(json!({ "panels": panels }))
}
