//! The board's panels (`docs/plugins.md`, "Writing a board panel"): the findings on each open line of
//! work, with what each needs, the categories that keep recurring, and the review queue with the size
//! of each line's next round.

use crate::{blocking, finding_state, findings_of, line_of, queue, s};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

fn tone_of(state: &str, is_blocking: bool) -> &'static str {
    match state {
        "met" | "waived" => "ok",
        "refuted" | "disputed" => "fail",
        _ if is_blocking => "person",
        _ => "neutral",
    }
}

/// `query ui`: `{ panels: [...] }`.
pub fn panels(p: &mut Plugin) -> Result<Json> {
    let open = p
        .ask("proposals", json!({}))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for top in &open {
        let line = line_of(p, top)?;
        let latest = line.last().cloned().unwrap_or_else(|| top.clone());
        if !seen.insert(s(&latest, "/id").to_string()) {
            continue;
        }
        let author = s(&latest, "/author").to_string();
        for f in findings_of(p, &line)? {
            let state = finding_state(p, &latest, &f)?;
            let b = blocking(&f);
            rows.push(json!({
                "title": format!("{} {}", s(&latest, "/short"), s(&f, "/body/name")),
                "tone": tone_of(&state, b),
                "people": [author, s(&f, "/seat")],
                "cells": {
                    "proposal": s(&latest, "/short"),
                    "finding": s(&f, "/body/name"),
                    "severity": { "text": s(&f, "/body/severity"),
                                  "tone": if matches!(s(&f, "/body/severity"), "high" | "critical") { "fail" } else { "neutral" } },
                    "state": { "text": if b { state.clone() } else { "not blocking".into() }, "tone": tone_of(&state, b) },
                    "summary": s(&f, "/body/summary"),
                    "by": s(&f, "/seat"),
                },
            }));
        }
    }
    // An Answer button opens a session for the person a line waits on, where a session plugin has an
    // agent for the person's role (`docs/ready.md` §6).
    let roles = p
        .ask(
            "query",
            json!({ "plugin": "session", "method": "roles", "params": { "role": "person" } }),
        )
        .unwrap_or(Json::Null);
    let can_answer = roles
        .get("agents")
        .and_then(Json::as_array)
        .is_some_and(|a| !a.is_empty());
    let mut queue_rows = Vec::new();
    for i in queue::items(p)? {
        let waits: Vec<String> = i
            .get("waits")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if waits == ["implement"] {
            queue_rows.push(json!({
                "title": format!("intent {}", s(&i, "/issue")),
                "detail": format!("waits on its agent to propose ({})", s(&i, "/names")),
                "tone": "agent", "people": [s(&i, "/refined_by")],
                "badges": [{ "text": "implement", "tone": "agent" }],
            }));
            continue;
        }
        let mut fields = vec![];
        if let Some(size) = i.get("size").and_then(Json::as_str) {
            fields.push(json!({ "label": "next round", "value": size }));
        }
        if let Some(d) = i.get("delta").and_then(Json::as_u64) {
            fields.push(json!({ "label": "delta", "value": format!("{d} file(s)") }));
        }
        if let Some(n) = i.get("revisions").and_then(Json::as_u64) {
            fields.push(json!({ "label": "revisions", "value": n }));
        }
        let personal = waits
            .iter()
            .any(|w| matches!(w.as_str(), "decide" | "land" | "answer" | "ready"));
        let mut row = json!({
            "title": format!("{} by {}", s(&i, "/short"), s(&i, "/author")),
            "tone": if personal { "person" } else { "agent" },
            "people": [s(&i, "/author")],
            "badges": waits.iter().map(|w| json!({ "text": w,
                "tone": if matches!(w.as_str(), "decide" | "land" | "answer" | "ready") { "person" } else { "agent" } })).collect::<Vec<_>>(),
            "fields": fields,
        });
        if can_answer
            && waits
                .iter()
                .any(|w| matches!(w.as_str(), "answer" | "ready" | "decide"))
            && let Some(o) = row.as_object_mut()
        {
            o.insert(
                "actions".into(),
                json!([{ "action": "answer", "values": { "proposal": s(&i, "/short") } }]),
            );
        }
        queue_rows.push(row);
    }
    let recurring_rows: Vec<Json> = crate::recurring::categories(p)?
        .iter()
        .map(|r| {
            json!({
                "title": s(r, "/category"),
                "detail": format!("latest {} on {}: {}", s(r, "/latest/finding"),
                                  s(r, "/latest/proposal"), s(r, "/latest/summary")),
                "tone": "person",
                "fields": [
                    { "label": "findings", "value": r.get("findings").cloned().unwrap_or(Json::Null) },
                    { "label": "lines of work", "value": r.get("lines").cloned().unwrap_or(Json::Null) },
                ],
            })
        })
        .collect();
    Ok(json!({ "panels": [
        {
            "id": "findings", "type": "table", "title": "Findings", "order": 20,
            "about": "what reviewers found on each open line of work; a blocking one needs a member other than the author, or its reproduction passing",
            "empty": "no findings on open work",
            "columns": [
                { "id": "proposal", "title": "Proposal" }, { "id": "finding", "title": "Finding" },
                { "id": "severity", "title": "Severity" }, { "id": "state", "title": "State" },
                { "id": "summary", "title": "Summary" }, { "id": "by", "title": "By" },
            ],
            "items": rows,
        },
        {
            "id": "recurring", "type": "list", "title": "Recurring findings", "order": 22,
            "about": "categories review keeps finding across lines of work; a lint rule or test an obligation runs would catch them before review",
            "empty": "no category recurs", "items": recurring_rows,
        },
        {
            "id": "queue", "type": "list", "title": "Review queue", "order": 25,
            "about": "each open line of work, what it waits on, and how large its next round is",
            "empty": "nothing waits", "items": queue_rows,
            "actions": if can_answer { json!([{
                "id": "answer", "label": "Answer", "command": ["answer", "--open", "{proposal}"],
                "args": { "proposal": { "type": "id", "maxLength": 66 } }, "tone": "person",
            }]) } else { json!([]) },
        },
    ] }))
}
