//! The board's panels (`docs/plugins.md`, "Writing a board panel"): the issues open proposals are
//! linked to, each linked to Linear and with its state there, and, with `[linear.intake]`, the issues
//! intake would take in next. Links come from `[linear] web` (the workspace's address, as
//! `https://linear.app/<workspace>`) with no request, else from Linear with this machine's key; with
//! neither, an issue shows by its key alone.

use crate::{intake, key};
use client::Result;
use client::plugin::Plugin;
use ratchet_http::Http;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// Issues looked up in Linear, at most.
const LOOKUPS: usize = 20;

/// `query ui`: `{ panels: [...] }`.
pub fn panels(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    let web = p
        .config()
        .get("web")
        .and_then(Json::as_str)
        .map(|w| w.trim_end_matches('/').to_string())
        .filter(|w| w.starts_with("https://") || w.starts_with("http://"));
    let open = p
        .ask("proposals", json!({}))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    // Each issue, with the proposals linked to it: by the domain's issue keys, and `linear.link`.
    let mut issues: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    let mut by_id: BTreeMap<String, &Json> = BTreeMap::new();
    for x in &open {
        by_id.insert(s(x, "/id").to_string(), x);
        for k in x
            .get("issues")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            if let Some(k) = k.as_str() {
                let e = issues.entry(k.to_string()).or_default();
                e.0.push(s(x, "/short").to_string());
                e.1.push(s(x, "/author").to_string());
            }
        }
    }
    for l in p
        .ask("events", json!({ "kind": "linear.link", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        if let Some(x) = by_id.get(s(&l, "/body/proposal")) {
            let e = issues.entry(s(&l, "/body/key").to_string()).or_default();
            let short = s(x, "/short").to_string();
            if !e.0.contains(&short) {
                e.0.push(short);
                e.1.push(s(x, "/author").to_string());
            }
        }
    }
    let api = key::configured(p)
        .then(|| crate::linear(p, http))
        .transpose()?;
    let mut rows = Vec::new();
    for (i, (k, (proposals, authors))) in issues.iter().enumerate() {
        let found = match (&web, &api) {
            (None, Some(l)) if i < LOOKUPS => l.issue(k).ok().flatten(),
            _ => None,
        };
        let url = web.as_ref().map_or_else(
            || {
                found
                    .as_ref()
                    .map_or_else(String::new, |f| s(f, "/url").to_string())
            },
            |w| format!("{w}/issue/{k}"),
        );
        let state = found
            .as_ref()
            .map_or_else(String::new, |f| s(f, "/state/name").to_string());
        let title = found
            .as_ref()
            .map_or_else(String::new, |f| s(f, "/title").to_string());
        rows.push(json!({
            "title": k, "people": authors,
            "links": if url.is_empty() { json!([]) } else { json!([{ "label": k, "url": url }]) },
            "cells": {
                "issue": if url.is_empty() { json!(k) } else { json!({ "text": k, "url": url }) },
                "title": title, "state": state, "proposals": proposals.join(", "),
            },
        }));
    }
    let mut panels = vec![json!({
        "id": "issues", "type": "table", "title": "Linked issues", "order": 36,
        "about": "the issues open proposals are linked to",
        "empty": "no open proposal names an issue",
        "columns": [
            { "id": "issue", "title": "Issue" }, { "id": "title", "title": "Title" },
            { "id": "state", "title": "State" }, { "id": "proposals", "title": "Proposals" },
        ],
        "items": rows,
    })];
    if p.config().get("intake").is_some() {
        let offered = intake::query_intake(p, http)
            .ok()
            .and_then(|v| v.get("items").and_then(Json::as_array).cloned())
            .unwrap_or_default();
        let items: Vec<Json> = offered
            .iter()
            .map(|o| {
                let k = s(o, "/issue");
                let mut item = json!({ "title": k, "detail": s(o, "/title"), "tone": "agent" });
                if let (Some(w), Some(obj)) = (&web, item.as_object_mut()) {
                    obj.insert(
                        "links".into(),
                        json!([{ "label": k, "url": format!("{w}/issue/{k}") }]),
                    );
                }
                item
            })
            .collect();
        panels.push(json!({
            "id": "intake", "type": "list", "title": "Intake", "order": 37,
            "about": "groomed issues intake would take in next, by [linear.intake]'s query",
            "empty": "nothing to take in", "items": items,
        }));
    }
    Ok(json!({ "panels": panels }))
}
