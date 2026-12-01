//! The board's panel (`docs/plugins.md`, "Writing a board panel"): each open pull request into the
//! commons' branch, linked, with the proposal its head is, the ledger's word on it and GitHub's
//! statuses on its head. Read with the token this member's machine has; without one, the panel says
//! so. Nothing read here is signed or changes anything.

use crate::{Gh, branch, short};
use client::Result;
use client::plugin::Plugin;
use ratchet_http::Http;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// Pull requests shown, each costing one more request for its statuses.
const SHOWN: usize = 20;

fn tone(state: &str) -> &'static str {
    match state {
        "success" | "landed" | "open" => "ok",
        "failure" | "error" => "fail",
        "pending" => "agent",
        _ => "neutral",
    }
}

fn panel(rows: Vec<Json>, empty: &str) -> Json {
    json!({ "panels": [{
        "id": "pulls", "type": "table", "title": "Pull requests", "order": 35,
        "about": "open pull requests into the commons' branch: the proposal each head is, and GitHub's statuses on it",
        "empty": empty,
        "columns": [
            { "id": "pr", "title": "Pull request" }, { "id": "proposal", "title": "Proposal" },
            { "id": "ledger", "title": "Ledger" }, { "id": "statuses", "title": "Statuses" },
        ],
        "items": rows,
    }] })
}

/// `query ui`: `{ panels: [...] }`.
pub fn panels(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    if p.var("GITHUB_TOKEN").is_none() {
        return Ok(panel(Vec::new(), "GITHUB_TOKEN isn't set on this machine"));
    }
    let gh = match Gh::new(p, http, &BTreeMap::new()) {
        Ok(g) => g,
        Err(e) => return Ok(panel(Vec::new(), &e.0)),
    };
    let base = branch(p)?;
    let list = gh.call("GET", "/pulls?state=open&per_page=50", None)?;
    let mut rows = Vec::new();
    for pr in list.as_array().cloned().unwrap_or_default() {
        if pr.pointer("/base/ref").and_then(Json::as_str) != Some(base.as_str()) {
            continue;
        }
        let (Some(n), Some(sha)) = (
            pr.get("number").and_then(Json::as_u64),
            pr.pointer("/head/sha").and_then(Json::as_str),
        ) else {
            continue;
        };
        let summary = p.ask("status", json!({ "revision": sha }))?;
        let word = summary.get("state").and_then(Json::as_str).unwrap_or("");
        let combined = gh
            .call("GET", &format!("/commits/{sha}/status"), None)
            .unwrap_or(Json::Null);
        let overall = combined.get("state").and_then(Json::as_str).unwrap_or("");
        let contexts: Vec<String> = combined
            .get("statuses")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .map(|st| {
                        format!(
                            "{} {}",
                            st.get("context").and_then(Json::as_str).unwrap_or("?"),
                            st.get("state").and_then(Json::as_str).unwrap_or("?")
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let title = pr.get("title").and_then(Json::as_str).unwrap_or("");
        let url = pr.get("html_url").and_then(Json::as_str).unwrap_or("");
        let author = summary.get("author").and_then(Json::as_str).unwrap_or("");
        rows.push(json!({
            "title": format!("#{n} {title}"),
            "tone": tone(if overall.is_empty() { word } else { overall }),
            "people": if author.is_empty() { json!([]) } else { json!([author]) },
            "links": [{ "label": format!("#{n}"), "url": url }],
            "cells": {
                "pr": { "text": format!("#{n} {title}"), "url": url },
                "proposal": summary.get("short").and_then(Json::as_str).map_or_else(
                    || format!("none for {}", short(sha)), str::to_string),
                "ledger": { "text": if word.is_empty() { "not proposed" } else { word }, "tone": tone(word) },
                "statuses": { "text": if contexts.is_empty() { overall.to_string() } else { contexts.join(", ") },
                              "tone": tone(overall) },
            },
        }));
        if rows.len() >= SHOWN {
            break;
        }
    }
    Ok(panel(rows, "no open pull requests"))
}
