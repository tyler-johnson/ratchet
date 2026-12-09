//! Findings that keep coming back: categories found on several lines of work, landed ones included,
//! which a team can stop catching in review by making them a check (decisions O130). It reads the record
//! and decides nothing: making a category an obligation is a charter change, decided like any other.
//!
//! A category counts when its findings, refuted ones left out, reach `[review] recurring_min` (3) on at
//! least two lines of work. Findings with no `category` aren't grouped.

use crate::{line_key, s};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

/// The least findings a category needs, from `[review] recurring_min`.
fn least(p: &Plugin) -> usize {
    p.config()
        .get("recurring_min")
        .and_then(Json::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(3)
        .max(2)
}

struct Seen {
    findings: usize,
    lines: BTreeSet<String>,
    latest: Json,
}

/// Every recurring category, most findings first: its findings, lines of work, and latest finding.
pub fn categories(p: &mut Plugin) -> Result<Vec<Json>> {
    let all = p
        .ask("proposals", json!({ "all": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let by_id: BTreeMap<String, &Json> = all.iter().map(|x| (s(x, "/id").to_string(), x)).collect();
    let mut seen: BTreeMap<String, Seen> = BTreeMap::new();
    for f in crate::events(p, "finding")? {
        let category = s(&f, "/body/category");
        if category.is_empty() || s(&f, "/body/verdict") == "refuted" {
            continue;
        }
        let Some(on) = by_id.get(s(&f, "/body/proposal")) else {
            continue;
        };
        let entry = seen.entry(category.to_string()).or_insert_with(|| Seen {
            findings: 0,
            lines: BTreeSet::new(),
            latest: Json::Null,
        });
        entry.findings += 1;
        entry.lines.insert(line_key(on));
        entry.latest = json!({
            "finding": s(&f, "/body/name"), "proposal": s(on, "/short"),
            "summary": s(&f, "/body/summary"), "by": s(&f, "/seat"),
        });
    }
    let least = least(p);
    let mut out: Vec<(usize, usize, String, Json)> = seen
        .into_iter()
        .filter(|(_, v)| v.findings >= least && v.lines.len() >= 2)
        .map(|(c, v)| {
            let row = json!({
                "category": c, "findings": v.findings, "lines": v.lines.len(), "latest": v.latest,
            });
            (v.findings, v.lines.len(), c, row)
        })
        .collect();
    out.sort_by(|a, b| (b.0, b.1, &a.2).cmp(&(a.0, a.1, &b.2)));
    Ok(out.into_iter().map(|(_, _, _, row)| row).collect())
}

fn count(v: &Json, path: &str) -> u64 {
    v.pointer(path).and_then(Json::as_u64).unwrap_or(0)
}

/// `finding recurring [--json]`.
pub fn run(p: &mut Plugin, json_out: bool) -> Result<Json> {
    let rows = categories(p)?;
    if json_out {
        p.say(Json::Array(rows.clone()).to_string())?;
    } else if rows.is_empty() {
        p.say("no category recurs")?;
    } else {
        for r in &rows {
            p.say(format!(
                "{}: {} finding(s) on {} lines of work, latest {} on {}: {}",
                s(r, "/category"),
                count(r, "/findings"),
                count(r, "/lines"),
                s(r, "/latest/finding"),
                s(r, "/latest/proposal"),
                s(r, "/latest/summary"),
            ))?;
        }
        p.say(
            "Review keeps catching these. A lint rule or test an obligation runs catches them before review: add \
             [obligation.<name>] to ratchet.toml, then `ratchet charter propose`.",
        )?;
    }
    Ok(json!({ "recurring": rows }))
}
