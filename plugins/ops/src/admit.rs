//! The query `admit`: whether machines may take work items now, which `ratchet-work` asks before it
//! claims (`[work] admit`, this plugin by default).
//!
//! Given `{ items: [{ key, action, target }] }`, it answers `{ paused, why, stop, items: { <key>: {
//! admit, why, now } } }`:
//!
//! - **paused**: a pause of this machine or the fleet is in force, and nothing is admitted;
//! - an item **skipped** isn't admitted;
//! - one whose line is **taken by hand** for its action isn't, on any machine;
//! - an author's round (`respond`, `recheck`, `reply`, `mechanical`) on a **review-only** line isn't;
//! - on a member's own line (no share) that isn't adopted (`ratchet adopt`, `ratchet-flow`'s query
//!   `adoptions`), `[ops] person_lines` says what is: `all` (the default), `review` (reviews only) or
//!   `none`;
//! - **now** is the time of the latest `ratchet now` naming the item or its line, past which its waits
//!   don't hold: a waiting agent is asked again, and failures before it aren't counted.

use crate::line::{AUTHOR_SIDE, Proposals, marks_with};
use crate::{pause, s, strs};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};

/// Lines `ratchet-flow` says were adopted.
fn adopted(p: &mut Plugin) -> Result<Vec<String>> {
    let a = p.ask(
        "query",
        json!({ "plugin": "flow", "method": "adoptions", "params": {} }),
    )?;
    Ok(a.get("adoptions")
        .and_then(Json::as_array)
        .map(|v| v.iter().map(|x| s(x, "/line").to_string()).collect())
        .unwrap_or_default())
}

/// The query.
pub fn query(p: &mut Plugin, params: &Json) -> Result<Json> {
    let paused = pause::state(p)?;
    if paused.get("paused").and_then(Json::as_bool) == Some(true) {
        return Ok(json!({
            "paused": true, "why": paused.get("why"), "stop": paused.get("stop"), "items": {},
        }));
    }
    let props = Proposals::load(p)?;
    let m = marks_with(p, &props)?;
    let person_lines = p
        .config()
        .get("person_lines")
        .and_then(Json::as_str)
        .unwrap_or("all")
        .to_string();
    let adopted = if person_lines == "all" {
        Vec::new()
    } else {
        adopted(p)?
    };
    let mut out = serde_json::Map::new();
    for item in params
        .get("items")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let key = s(&item, "/key").to_string();
        let action = s(&item, "/action");
        let target = s(&item, "/target");
        let line = match action {
            "implement" => Some(format!("share {target}")),
            "intake" => None,
            _ => props.line_of_id(target),
        };
        let mut why: Option<String> = None;
        if let Some(k) = m.skips.iter().find(|k| s(k, "/item") == key) {
            why = Some(format!("skipped by {}", s(k, "/seat")));
        }
        if why.is_none()
            && let Some(l) = &line
        {
            if let Some(t) = m
                .takes
                .iter()
                .find(|t| s(t, "/line") == l && strs(t.get("actions")).iter().any(|a| a == action))
            {
                why = Some(format!(
                    "taken by hand by {} until {}",
                    s(t, "/seat"),
                    crate::when(t.get("until").and_then(Json::as_i64).unwrap_or(0))
                ));
            } else if AUTHOR_SIDE.contains(&action)
                && m.review_only.iter().any(|r| s(r, "/line") == l)
            {
                why = Some("review only: its author answers by hand".into());
            } else if !l.starts_with("share ") && !adopted.contains(l) {
                match person_lines.as_str() {
                    "review" if action != "review" => {
                        why = Some(
                            "a member's own line, not adopted: reviews only ([ops] person_lines)"
                                .into(),
                        );
                    }
                    "none" => {
                        why = Some(
                            "a member's own line, not adopted ([ops] person_lines): `ratchet adopt` brings it in"
                                .into(),
                        );
                    }
                    _ => {}
                }
            }
        }
        let now = [Some(key.clone()), line.clone()]
            .into_iter()
            .flatten()
            .filter_map(|t| m.nows.get(&t).copied())
            .max()
            .unwrap_or(0);
        out.insert(
            key,
            json!({ "admit": why.is_none(), "why": why, "now": now }),
        );
    }
    Ok(json!({ "paused": false, "items": out }))
}
