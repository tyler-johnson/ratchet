//! The board's panel (`docs/plugins.md`, "Writing a board panel"): who holds what. Each claim still
//! live, and each that ended in the last day, with how it ended; a claim held for a person, or waiting
//! on an agent that answers later, can be given back by its own signer (`ratchet work release`, which
//! refuses anyone else's).

use crate::{claims, now_ms, s, units};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};

const DAY_MS: i64 = 86_400_000;
const ROWS: usize = 50;

fn tone(state: &str) -> &'static str {
    match state {
        "holds" | "waiting" | "deferred" => "agent",
        "held" => "person",
        "failed" | "lapsed" => "fail",
        "done" => "ok",
        _ => "neutral",
    }
}

/// `query ui`: `{ panels: [...] }`.
pub fn panels(p: &mut Plugin) -> Result<Json> {
    // Without a queue, every claim counts as signed.
    let queued = units(p, false).unwrap_or_default();
    let c = claims(p, &queued)?;
    let now = now_ms();
    let mut rows = Vec::new();
    for cl in c.claims.iter().rev() {
        let id = s(cl, "/id");
        let item = s(cl, "/body/item");
        let state = match c.ended.get(id) {
            Some(o) => o.clone(),
            None if c.winner(item, now).is_some_and(|w| s(w, "/id") == id) => "holds".into(),
            None if c.live(item, now).iter().any(|x| s(x, "/id") == id) => "deferred".into(),
            None => "lapsed".into(),
        };
        let at = c
            .ended_at
            .get(id)
            .copied()
            .or_else(|| cl.get("time").and_then(Json::as_i64))
            .unwrap_or(0);
        if !matches!(state.as_str(), "holds" | "held" | "waiting")
            && now.saturating_sub(at) > DAY_MS
        {
            continue;
        }
        let mut actions = vec![];
        if matches!(state.as_str(), "holds" | "held" | "waiting") {
            actions.push(json!({ "action": "release", "values": { "claim": id } }));
        }
        rows.push(json!({
            "title": item, "tone": tone(&state), "people": [s(cl, "/seat")],
            "cells": {
                "item": item, "action": s(cl, "/body/action"), "machine": s(cl, "/body/machine"),
                "by": s(cl, "/seat"), "state": { "text": state, "tone": tone(&state) },
            },
            "actions": actions,
        }));
        if rows.len() >= ROWS {
            break;
        }
    }
    Ok(json!({ "panels": [{
        "id": "claims", "type": "table", "title": "Claims", "order": 15,
        "about": "which machine holds which item of the queue, and how the day's claims ended",
        "empty": "no claims",
        "columns": [
            { "id": "item", "title": "Item" }, { "id": "action", "title": "Action" },
            { "id": "machine", "title": "Machine" }, { "id": "by", "title": "By" },
            { "id": "state", "title": "State" },
        ],
        "actions": [{
            "id": "release", "label": "Give back", "command": ["work", "release", "{claim}"],
            "args": { "claim": { "type": "id", "maxLength": 66 } },
            "confirm": "Give this claim back, so the item can be taken again?",
        }],
        "items": rows,
    }] }))
}
