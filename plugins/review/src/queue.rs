//! The work queue: what each open line of work waits on, read from the record alone.
//!
//! One item per line of work, for its latest proposal, with every thing it waits on:
//!
//! | Waits on | When | Who acts |
//! | --- | --- | --- |
//! | `implement` | An intent whose share has made no proposal yet | The agent it granted |
//! | `review` | No round on the latest proposal | A reviewer who didn't make it, at the size `size` says |
//! | `respond` | A blocking finding open, or a check refuted or disputed | The author |
//! | `evidence` | An obligation unmet whose kinds CI gives | CI |
//! | `decide` | An obligation unmet that a person answers, or an approval missing | A member other than the author |
//! | `respond`, `recheck`, `reply`, `mechanical` | The last `review.signals` naming the latest proposal lists items | The author |
//! | `land` | The decision is open | Whoever lands it |
//!
//! A round's size comes from the delta since the last round: the names either proposal changes whose
//! content differs between them. None reviewed yet, or a delta past `[review] scoped_max` (20), or the
//! drift since the last full round past `[review] drift_budget` (60): full. Otherwise scoped, or `none`
//! when nothing either one changes differs, so only evidence is needed. Sizing decides effort, never
//! acceptance: the kernel still needs evidence valid for the final version on every obligation.

use crate::{events, findings_of, line_of, s};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

/// The rounds on any proposal of a line of work, in record order. A round its proposal's own author's
/// voice recorded isn't one.
pub fn rounds_of(p: &mut Plugin, line: &[Json]) -> Result<Vec<Json>> {
    Ok(events(p, "round")?
        .into_iter()
        .filter(|r| {
            line.iter()
                .any(|x| s(x, "/id") == s(r, "/body/proposal") && s(x, "/author") != s(r, "/seat"))
        })
        .collect())
}

fn manifest(p: &mut Plugin, revision: &str) -> Result<BTreeMap<String, String>> {
    let m = p.ask(
        "domain",
        json!({ "method": "manifest", "params": { "revision": revision } }),
    )?;
    Ok(m.get("entries")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    let n = e.get(0)?.as_str()?;
                    let d = e.get(1)?.as_str()?;
                    Some((n.to_string(), d.to_string()))
                })
                .collect()
        })
        .unwrap_or_default())
}

fn hex_name(name: &str) -> String {
    name.bytes().map(|b| format!("{b:02x}")).collect()
}

/// The names either proposal changes whose content differs between the two: what a round after `from`
/// has to look at in `to`.
pub fn delta(p: &mut Plugin, from: &Json, to: &Json) -> Result<Vec<String>> {
    let (Some(ra), Some(rb)) = (
        from.get("revision").and_then(Json::as_str),
        to.get("revision").and_then(Json::as_str),
    ) else {
        // Without both trees, everything either changes is in the delta.
        let mut all: BTreeSet<String> = BTreeSet::new();
        for x in [from, to] {
            all.extend(names(x));
        }
        return Ok(all.into_iter().collect());
    };
    let (ma, mb) = (manifest(p, ra)?, manifest(p, rb)?);
    let mut touched: BTreeSet<String> = names(from).into_iter().collect();
    touched.extend(names(to));
    Ok(touched
        .into_iter()
        .filter(|n| {
            let h = hex_name(n);
            ma.get(&h) != mb.get(&h)
        })
        .collect())
}

fn names(summary: &Json) -> Vec<String> {
    summary
        .get("changed")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// How large the next round on `latest` should be, and the delta it covers.
pub fn size(
    p: &mut Plugin,
    line: &[Json],
    latest: &Json,
) -> Result<(String, Option<String>, usize)> {
    let cfg = p.config().clone();
    let scoped_max = cfg.get("scoped_max").and_then(Json::as_u64).unwrap_or(20);
    let budget = cfg.get("drift_budget").and_then(Json::as_u64).unwrap_or(60);
    let rounds = rounds_of(p, line)?;
    let Some(last) = rounds.last() else {
        return Ok((
            "full".into(),
            None,
            latest.get("files").and_then(Json::as_u64).unwrap_or(0) as usize,
        ));
    };
    let since_id = s(last, "/body/proposal").to_string();
    let Some(since) = line.iter().find(|x| s(x, "/id") == since_id).cloned() else {
        return Ok(("full".into(), None, 0));
    };
    let d = delta(p, &since, latest)?.len();
    // Drift: every delta since the last full round, this one included.
    let mut drift = d as u64;
    for r in rounds.iter().rev() {
        if s(r, "/body/scope") == "full" {
            break;
        }
        drift += r.pointer("/body/delta").and_then(Json::as_u64).unwrap_or(0);
    }
    let size = if d == 0 {
        "none"
    } else if d as u64 > scoped_max || drift > budget {
        "full"
    } else {
        "scoped"
    };
    Ok((size.into(), Some(since_id), d))
}

/// Kinds a person gives, rather than CI.
fn personal(kinds: &[String]) -> bool {
    kinds.iter().any(|k| k == "inspection" || k == "answer")
}

/// `review queue [--json]`.
pub fn run(p: &mut Plugin, as_json: bool) -> Result<Json> {
    let items = items(p)?;
    show(p, &items, as_json)?;
    Ok(json!({ "items": items }))
}

/// What each open line of work waits on: the queue, as data, for `review queue` and for other plugins'
/// `query`.
pub fn items(p: &mut Plugin) -> Result<Vec<Json>> {
    let mut items: Vec<Json> = Vec::new();
    let signals = events(p, "review.signals")?;
    // Intents whose agent hasn't proposed yet.
    let open = p
        .ask("proposals", json!({ "all": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let shares: BTreeSet<String> = open
        .iter()
        .filter_map(|x| x.get("share").and_then(Json::as_str).map(str::to_string))
        .collect();
    for i in events(p, "intent")? {
        if !shares.contains(s(&i, "/body/share")) {
            items.push(json!({
                "waits": ["implement"], "issue": s(&i, "/body/issue"), "agent": s(&i, "/body/agent"),
                "share": s(&i, "/body/share"), "names": s(&i, "/body/names"),
                "refined_by": s(&i, "/seat"),
            }));
        }
    }
    // Each line of work, by its latest proposal.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let current: Vec<Json> = open
        .iter()
        .filter(|x| {
            x.get("landed").is_none_or(Json::is_null) && x.get("based") != Some(&json!(false))
        })
        .cloned()
        .collect();
    for top in &current {
        let line = line_of(p, top)?;
        let Some(latest) = line
            .iter()
            .rev()
            .find(|x| x.get("landed").is_none_or(Json::is_null))
            .cloned()
        else {
            continue;
        };
        if !seen.insert(s(&latest, "/id").to_string()) {
            continue;
        }
        let mut waits: Vec<&str> = Vec::new();
        let mut detail = serde_json::Map::new();
        let rounds = rounds_of(p, &line)?;
        if !rounds
            .iter()
            .any(|r| s(r, "/body/proposal") == s(&latest, "/id"))
        {
            let (mut size, since, delta) = size(p, &line, &latest)?;
            // A proposal made by a mechanical round, applying suggested edits as they were, is
            // checked for that alone, with no reviewers.
            let before = line
                .iter()
                .rev()
                .skip_while(|x| s(x, "/id") != s(&latest, "/id"))
                .nth(1);
            let mechanical = before.is_some_and(|b| {
                signals
                    .iter()
                    .rev()
                    .find(|e| s(e, "/body/proposal") == s(b, "/id"))
                    .is_some_and(|e| s(e, "/body/action") == "mechanical")
            });
            if mechanical && size != "none" {
                size = "mechanical".into();
            }
            if size != "none" {
                waits.push("review");
            }
            detail.insert("size".into(), json!(size));
            detail.insert("since".into(), json!(since));
            detail.insert("delta".into(), json!(delta));
        }
        let findings = findings_of(p, &line)?;
        let mut blocking: BTreeSet<String> = BTreeSet::new();
        for f in findings.iter().filter(|f| crate::blocking(f)) {
            blocking.insert(crate::obligation_id(p, s(&latest, "/commons"), f)?);
        }
        let mut respond: Vec<String> = Vec::new();
        let mut ci: Vec<String> = Vec::new();
        let mut decide: Vec<String> = Vec::new();
        for o in latest
            .get("obligations")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let name = s(&o, "/name").to_string();
            let st = s(&o, "/state");
            let is_finding = blocking.contains(s(&o, "/id"));
            match st {
                "refuted" | "disputed" => respond.push(name),
                "unmet" if is_finding => {
                    respond.push(name.clone());
                    decide.push(name);
                }
                "unmet" => {
                    let kinds = kinds_of(&o, &findings);
                    if personal(&kinds) {
                        decide.push(name);
                    } else {
                        ci.push(name);
                    }
                }
                _ => {}
            }
        }
        let approvals: Vec<String> = latest
            .get("missing")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .filter(|m| m.contains("`approve`"))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        // Outside events since the last round: work for the author, never a ruling. Only the last
        // signals event naming this proposal counts, so one with no items (a watermark a round left)
        // answers those before it; a newer proposal leaves them behind.
        let outside = signals
            .iter()
            .rev()
            .find(|e| s(e, "/body/proposal") == s(&latest, "/id"))
            .filter(|e| {
                e.pointer("/body/items")
                    .and_then(Json::as_array)
                    .is_some_and(|a| !a.is_empty())
            });
        let mut asked: Option<&str> = None;
        if let Some(e) = outside {
            let short = s(e, "/short");
            match s(e, "/body/action") {
                "respond" => respond.push(format!("signals:{short}")),
                a @ ("recheck" | "reply" | "mechanical") => asked = Some(a),
                _ => {}
            }
            detail.insert(
                "cause".into(),
                e.pointer("/body/causes").cloned().unwrap_or(json!([])),
            );
            detail.insert(
                "signals".into(),
                e.pointer("/body/items").cloned().unwrap_or(json!([])),
            );
            detail.insert("signals_event".into(), json!(s(e, "/id")));
            detail.insert("signals_source".into(), json!(s(e, "/body/source")));
            detail.insert("signals_ref".into(), json!(s(e, "/body/ref")));
        }
        if !respond.is_empty() {
            waits.push("respond");
        }
        if let Some(a) = asked {
            waits.push(a);
        }
        if !ci.is_empty() {
            waits.push("evidence");
        }
        if !decide.is_empty() || !approvals.is_empty() {
            waits.push("decide");
        }
        if latest.get("open").and_then(Json::as_bool) == Some(true) {
            waits.push("land");
        }
        if waits.is_empty() {
            continue;
        }
        detail.insert("waits".into(), json!(waits));
        detail.insert("proposal".into(), json!(s(&latest, "/id")));
        detail.insert("short".into(), json!(s(&latest, "/short")));
        detail.insert("author".into(), json!(s(&latest, "/author")));
        detail.insert(
            "share".into(),
            latest.get("share").cloned().unwrap_or(Json::Null),
        );
        detail.insert(
            "revision".into(),
            latest.get("revision").cloned().unwrap_or(Json::Null),
        );
        detail.insert(
            "issues".into(),
            latest.get("issues").cloned().unwrap_or(json!([])),
        );
        detail.insert("respond".into(), json!(respond));
        detail.insert("evidence".into(), json!(ci));
        detail.insert("decide".into(), json!(decide));
        detail.insert("approvals".into(), json!(approvals));
        detail.insert("revisions".into(), json!(line.len()));
        items.push(Json::Object(detail));
    }
    Ok(items)
}

fn show(p: &mut Plugin, items: &[Json], as_json: bool) -> Result<()> {
    if as_json {
        p.say(Json::Array(items.to_vec()).to_string())?;
    } else if items.is_empty() {
        p.say("nothing waits")?;
    } else {
        for i in items {
            let waits: Vec<&str> = i
                .get("waits")
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            if waits == ["implement"] {
                p.say(format!(
                    "intent {}: waits on its agent to propose ({})",
                    s(i, "/issue"),
                    s(i, "/names")
                ))?;
                continue;
            }
            let list = |k: &str| {
                i.get(k)
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default()
            };
            let mut parts: Vec<String> = Vec::new();
            for w in &waits {
                parts.push(match *w {
                    "review" => format!(
                        "review ({}{})",
                        s(i, "/size"),
                        i.get("delta")
                            .and_then(Json::as_u64)
                            .map(|d| format!(", {d} file(s)"))
                            .unwrap_or_default()
                    ),
                    "respond" => format!("respond ({})", list("respond")),
                    "recheck" | "reply" | "mechanical" => format!("{w} ({})", list("signals")),
                    "evidence" => format!("evidence ({})", list("evidence")),
                    "decide" => {
                        let mut d = list("decide");
                        if !list("approvals").is_empty() {
                            if !d.is_empty() {
                                d.push_str("; ");
                            }
                            d.push_str("approval");
                        }
                        format!("decide ({d})")
                    }
                    other => other.to_string(),
                });
            }
            p.say(format!(
                "{} by {}: waits on {}",
                s(i, "/short"),
                s(i, "/author"),
                parts.join(", ")
            ))?;
        }
    }
    Ok(())
}

/// The evidence kinds an obligation takes, as its summary gives them.
fn kinds_of(o: &Json, _findings: &[Json]) -> Vec<String> {
    o.get("kinds")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}
