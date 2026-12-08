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
//! | `answer` | An ask in a category `[review] person_answers` names, undecided | The line's person, by their seat's own key |
//! | `respond`, `recheck`, `reply`, `mechanical` | The last `review.signals` naming the latest proposal lists items | The author |
//! | `ready` | With `[review] ready = true`: the line's rounds are done, and its seat hasn't said ready | The line's person |
//! | `land` | The decision is open | Whoever lands it |
//!
//! A round may name a pass due next on the same proposal (`then`, as a second opinion once a brief
//! passed): `review` waits again, with that `pass`, until a round of it is recorded. Findings a round
//! put to the author (`asks`) and no decision answers are `ask:<name>` in what the author responds to.
//! While a review pass on the latest proposal is due, the author's work from findings waits for it
//! (`[review] batch`, on by default; `"all"` holds outside signals too), so every reviewer's answer on
//! a head reaches the author in one round.
//!
//! A decision whose rule names what it reaches (`applies_to`) and that no round has checked (a round's
//! `decisions`) makes a review due with cause `decision`, sized `rule`: the delta and every name on the
//! latest proposal its patterns take (`[review] decision_scope`: `rule`, `full`, or `delta` to only list
//! them in `decisions`).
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
        let rounds = rounds_of(p, &line)?;
        let (mut detail, due) = review_due(p, &line, &latest, &rounds, &signals)?;
        if due {
            waits.push("review");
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
        // Findings a round put to the author that no decision answers yet: the author's to decide,
        // once each.
        // An ask in a category `[review] person_answers` names is the line's person's (`answer`),
        // not among what the author's agent is given.
        let person = crate::ready::person_categories(p.config());
        let mut answer: Vec<String> = Vec::new();
        let decided = crate::decide::decisions_of(p, &line, &findings)?;
        for name in crate::decide::pending_asks(p, &line, &findings, &decided)? {
            let theirs = findings
                .iter()
                .find(|f| s(f, "/body/name") == name)
                .is_some_and(|f| crate::ready::for_person(f, &person));
            if theirs {
                answer.push(name);
            } else {
                respond.push(format!("ask:{name}"));
            }
        }
        // Batching: while a review pass on the latest proposal is still due, the author is asked
        // nothing its findings would give them, so every reviewer's answer on a head reaches the
        // author in one round. With `batch = "all"`, outside signals wait for it too.
        let batch = batching(p.config());
        let review_due = waits.contains(&"review");
        if review_due && batch != Batch::Off && !respond.is_empty() {
            detail.insert("batched".into(), json!(respond));
            respond = Vec::new();
        }
        if review_due && batch != Batch::Off && !answer.is_empty() {
            detail.insert("batched_answer".into(), json!(answer));
            answer = Vec::new();
        }
        let mut asked: Option<&str> = None;
        let outside = if review_due && batch == Batch::All {
            if let Some(e) = outside {
                detail.insert("batched_signals".into(), json!(s(e, "/id")));
            }
            None
        } else {
            outside
        };
        if let Some(e) = outside {
            let short = s(e, "/short");
            match s(e, "/body/action") {
                "respond" => respond.push(format!("signals:{short}")),
                a @ ("recheck" | "reply" | "mechanical") => asked = Some(a),
                _ => {}
            }
            let mut causes = crate::decide::strs(detail.get("cause"));
            for c in crate::decide::strs(e.pointer("/body/causes")) {
                if !causes.contains(&c) {
                    causes.push(c);
                }
            }
            detail.insert("cause".into(), json!(causes));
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
        if !answer.is_empty() {
            waits.push("answer");
        }
        if let Some(a) = asked {
            waits.push(a);
        }
        // The author's ready, where `[review] ready` is on: once the line's rounds are done, until
        // its seat says so.
        if crate::ready::on(p.config()) {
            let ready = crate::ready::is_ready(p, &line, &latest, &signals)?;
            detail.insert("ready".into(), json!(ready));
            if !ready && !review_due && !rounds.is_empty() {
                let requires = crate::ready::requires(p.config())?;
                let left = crate::ready::open(p, &line, &latest, &signals, &requires)?;
                detail.insert("ready_open".into(), json!(left));
                waits.push("ready");
            }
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
        detail.insert("answer".into(), json!(answer));
        detail.insert("evidence".into(), json!(ci));
        detail.insert("decide".into(), json!(decide));
        detail.insert("approvals".into(), json!(approvals));
        detail.insert("revisions".into(), json!(line.len()));
        items.push(Json::Object(detail));
    }
    Ok(items)
}

/// Whether a review is due on a line's latest proposal, and its detail: the size, the proposal it
/// looks from and the delta, and the pass when a round named one due next.
pub(crate) fn review_due(
    p: &mut Plugin,
    line: &[Json],
    latest: &Json,
    rounds: &[Json],
    signals: &[Json],
) -> Result<(serde_json::Map<String, Json>, bool)> {
    let mut detail = serde_json::Map::new();
    let mut due = false;
    if !rounds
        .iter()
        .any(|r| s(r, "/body/proposal") == s(latest, "/id"))
    {
        let (mut size, since, delta) = size(p, line, latest)?;
        // A proposal made by a mechanical round, applying suggested edits as they were, is
        // checked for that alone, with no reviewers.
        if made_mechanically(line, latest, signals) && size != "none" {
            size = "mechanical".into();
        }
        due = size != "none";
        detail.insert("size".into(), json!(size));
        detail.insert("since".into(), json!(since));
        detail.insert("delta".into(), json!(delta));
    } else if let Some((pass, scope)) = pass_due(rounds, s(latest, "/id")) {
        // A pass the last round on this proposal named as due next, as a second opinion once a
        // brief passed: a review again, of the same size.
        due = true;
        detail.insert("size".into(), json!(scope));
        detail.insert("pass".into(), json!(pass));
        detail.insert("since".into(), Json::Null);
        detail.insert("delta".into(), json!(0));
    }
    // Decided rules no round has checked yet reach past the delta (`[review] decision_scope`).
    let pending = pending_decisions(p, line, rounds)?;
    if !pending.is_empty() {
        let mode = decision_scope(p.config())?;
        detail.insert("decisions".into(), json!(pending));
        if mode != "delta" {
            due = true;
            detail.insert("cause".into(), json!(["decision"]));
            let size = detail.get("size").and_then(Json::as_str).unwrap_or("");
            if mode == "full" || size == "full" {
                detail.insert("size".into(), json!("full"));
            } else {
                let mut names: BTreeSet<String> = BTreeSet::new();
                if let Some(since) = detail.get("since").and_then(Json::as_str)
                    && let Some(prev) = line.iter().find(|x| s(x, "/id") == since)
                {
                    names.extend(delta(p, prev, latest)?);
                }
                let patterns: Vec<String> = pending
                    .iter()
                    .flat_map(|d| crate::decide::strs(d.get("applies_to")))
                    .collect();
                if let Some(rev) = latest.get("revision").and_then(Json::as_str) {
                    for hex in manifest(p, rev)?.keys() {
                        let name = unhex(hex);
                        if patterns.iter().any(|pat| matches_pattern(pat, &name)) {
                            names.insert(name);
                        }
                    }
                }
                detail.insert("size".into(), json!("rule"));
                detail.insert("delta".into(), json!(names.len()));
                detail.insert(
                    "rule_names".into(),
                    json!(names.into_iter().take(500).collect::<Vec<_>>()),
                );
            }
        }
    }
    Ok((detail, due))
}

/// `[review] decision_scope`: how a round sizes for decided rules, `rule` by default.
pub(crate) fn decision_scope(cfg: &Json) -> Result<String> {
    let v = cfg
        .get("decision_scope")
        .and_then(Json::as_str)
        .unwrap_or("rule");
    if !matches!(v, "rule" | "full" | "delta") {
        return Err(client::Error::new(format!(
            "[review] decision_scope is one of rule, full, delta, not `{v}`"
        )));
    }
    Ok(v.to_string())
}

/// The decisions on a line whose rules reach names (`applies_to`) and that no round named as checked
/// yet, oldest first: `{ event, finding, rule, applies_to }`.
pub(crate) fn pending_decisions(
    p: &mut Plugin,
    line: &[Json],
    rounds: &[Json],
) -> Result<Vec<Json>> {
    let checked: BTreeSet<String> = rounds
        .iter()
        .flat_map(|r| crate::decide::strs(r.pointer("/body/decisions")))
        .collect();
    let findings = findings_of(p, line)?;
    let decided = crate::decide::decisions_of(p, line, &findings)?;
    let mut out: Vec<(usize, Json)> = Vec::new();
    for (i, f) in findings.iter().enumerate() {
        let Some(d) = decided.get(s(f, "/id")) else {
            continue;
        };
        let applies = crate::decide::strs(d.pointer("/body/applies_to"));
        let name = s(f, "/body/name");
        if applies.is_empty() || checked.contains(name) {
            continue;
        }
        out.push((
            i,
            json!({ "event": s(d, "/id"), "finding": name, "rule": s(d, "/body/rule"), "applies_to": applies }),
        ));
    }
    Ok(out.into_iter().map(|(_, d)| d).collect())
}

fn unhex(hex: &str) -> String {
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .filter_map(|i| {
            hex.get(i..i + 2)
                .and_then(|b| u8::from_str_radix(b, 16).ok())
        })
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether a name pattern, as a share's names are written, takes a name: `*` takes everything, a
/// pattern ending in `*` every name it begins, and any other only itself.
pub(crate) fn matches_pattern(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => pattern == name,
    }
}

/// Whether a proposal was made by a mechanical round: the last signals event naming the proposal
/// before it in its line asked for one.
pub(crate) fn made_mechanically(line: &[Json], proposal: &Json, signals: &[Json]) -> bool {
    let before = line
        .iter()
        .rev()
        .skip_while(|x| s(x, "/id") != s(proposal, "/id"))
        .nth(1);
    before.is_some_and(|b| {
        signals
            .iter()
            .rev()
            .find(|e| s(e, "/body/proposal") == s(b, "/id"))
            .is_some_and(|e| s(e, "/body/action") == "mechanical")
    })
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
                    "answer" => format!("answer ({})", list("answer")),
                    "ready" => match list("ready_open") {
                        l if l.is_empty() => "ready".to_string(),
                        l => format!("ready ({l} open)"),
                    },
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

/// The pass due next on a proposal, and the scope it reviews at: the latest round on it that names a
/// pass `then`, when no round on it is of that pass yet.
fn pass_due(rounds: &[Json], latest: &str) -> Option<(String, String)> {
    let on: Vec<&Json> = rounds
        .iter()
        .filter(|r| s(r, "/body/proposal") == latest)
        .collect();
    let last = on.iter().rev().find(|r| !s(r, "/body/then").is_empty())?;
    let then = s(last, "/body/then");
    if on.iter().any(|r| s(r, "/body/pass") == then) {
        return None;
    }
    let scope = match s(last, "/body/scope") {
        "" => "full",
        sc => sc,
    };
    Some((then.to_string(), scope.to_string()))
}

/// `[review] batch`: whether the author's work from findings waits while a review pass on the latest
/// proposal is due (`true`, the default), and outside signals too (`"all"`), or nothing does (`false`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Batch {
    Off,
    Findings,
    All,
}

fn batching(cfg: &Json) -> Batch {
    match cfg.get("batch") {
        Some(Json::Bool(false)) => Batch::Off,
        Some(Json::String(t)) if t == "all" => Batch::All,
        Some(Json::String(t)) if t == "off" || t == "none" => Batch::Off,
        _ => Batch::Findings,
    }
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
