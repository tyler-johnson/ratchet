//! Respond: for a `respond`, `recheck`, `reply` or `mechanical` work item, the author's round.
//!
//! 1. **The items, in order.** What the queue item names, sorted into kinds and handed over in
//!    `[pipeline.respond] order` (by default conflicts, CI, blockers, unanswered threads, the brief's
//!    asks, then people's comments): each outside signal by its kind (`conflict:`, `ci:`, `thread:`,
//!    `comment:`, `review:`, `reply:`, `suggest:`, `label:`), each open blocking finding and failed
//!    check, and each finding a round put to the author that no decision answers yet.
//! 2. **The responder role**, on the author's branch, fixes and pushes, and answers in JSON: replies,
//!    and a decision for each ask. Its `ready` waits for the session runner's self-check.
//! 3. **Through the existing commands.** Each reply through the forge's reply command
//!    (`ratchet github reply`, on the thread it answers or the pull request), each decision through
//!    `ratchet finding decide` (once: a decided finding is never asked again), the pushed head proposed
//!    if the session didn't, and the signals watermark moved (`ratchet github signals --mark`) once the
//!    round answered something.
//! 4. **Progress.** A round that shrinks neither the open findings (open blocking findings, undecided
//!    asks and the outside signals it was given) nor the delta (what it pushed, against the delta the
//!    line's last round looked at) is held for a person: another round would go the same way.

use crate::config::{BUCKETS, Settings};
use crate::step::{self, Step};
use crate::{Outcome, git, now_ms, query, repo, s, state_dir, status, strs};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// The kind of item a signal is, by its prefix.
pub fn bucket_of_signal(item: &str) -> &'static str {
    match item.split(':').next().unwrap_or("") {
        "conflict" => "conflict",
        "ci" => "ci",
        "thread" => "threads",
        "label" => "requests",
        _ => "comments",
    }
}

/// The items in the configured order: the order's kinds first, then any it leaves out.
pub fn ordered(
    order: &[String],
    buckets: &BTreeMap<String, Vec<Json>>,
) -> Vec<(String, Vec<Json>)> {
    let mut out = Vec::new();
    let rest = BUCKETS
        .iter()
        .map(|b| (*b).to_string())
        .filter(|b| !order.contains(b));
    for b in order.iter().cloned().chain(rest) {
        if let Some(items) = buckets.get(&b).filter(|v| !v.is_empty()) {
            out.push((b, items.clone()));
        }
    }
    out
}

/// What a round is measured by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Measure {
    /// Open blocking findings, undecided asks, and the outside signals still listed.
    pub open: usize,
}

fn settled(state: &str) -> bool {
    matches!(state, "met" | "waived")
}

/// The line's open findings, by name: blocking ones not met or waived, by their state on the latest
/// proposal; one not bound there yet counts as it stood before (`before`).
fn open_blocking(history: &Json, before: &BTreeMap<String, String>) -> Vec<String> {
    history
        .get("findings")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|f| f.get("blocking").and_then(Json::as_bool) == Some(true))
        .filter(|f| {
            let st = s(f, "/state");
            match st {
                "not bound here" => before
                    .get(s(f, "/name"))
                    .is_some_and(|b| !settled(b) && b != "not bound here"),
                other => !settled(other),
            }
        })
        .map(|f| s(f, "/name").to_string())
        .collect()
}

fn states(history: &Json) -> BTreeMap<String, String> {
    history
        .get("findings")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|f| (s(f, "/name").to_string(), s(f, "/state").to_string()))
        .collect()
}

/// The signals the queue still lists for the line's latest proposal.
fn signals_listed(p: &mut Plugin, latest: &str) -> usize {
    query(p, "review", "queue", json!({}))
        .get("items")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .find(|i| s(i, "/proposal") == latest)
        .map_or(0, |i| strs(i.get("signals")).len())
}

/// The pull request a signals reference names: `owner/name#12` is 12.
pub fn pr_of(reference: &str) -> String {
    reference
        .rsplit_once('#')
        .map(|(_, n)| n)
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or("")
        .to_string()
}

fn fill(argv: &[String], holes: &[(&str, &str)]) -> Vec<String> {
    argv.iter()
        .map(|a| {
            holes
                .iter()
                .fold(a.clone(), |acc, (k, v)| acc.replace(&format!("{{{k}}}"), v))
        })
        .collect()
}

/// The respond round, for the work item.
pub fn run(p: &mut Plugin, cfg: &Settings, work: &Json) -> Result<Outcome> {
    let detail = work.get("detail").cloned().unwrap_or(Json::Null);
    let given = match s(&detail, "/proposal") {
        "" => s(work, "/target").to_string(),
        g => g.to_string(),
    };
    let summary = status(p, &given);
    let Some(id) = summary.get("id").and_then(Json::as_str).map(str::to_string) else {
        return Ok(Outcome::Failed(format!("`{given}` names no proposal here")));
    };
    let revision = s(&summary, "/revision").to_string();
    let short = s(&summary, "/short").to_string();
    let r = &cfg.respond;
    let history = query(p, "review", "findings", json!({ "proposal": id }));
    let findings: Vec<Json> = history
        .get("findings")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let by_name = |name: &str| findings.iter().find(|f| s(f, "/name") == name).cloned();
    let before_states = states(&history);
    // Sorted into kinds.
    let mut buckets: BTreeMap<String, Vec<Json>> = BTreeMap::new();
    let signals = strs(detail.get("signals"));
    for sig in &signals {
        buckets
            .entry(bucket_of_signal(sig).to_string())
            .or_default()
            .push(json!({ "item": sig }));
    }
    let open = open_blocking(&history, &before_states);
    let mut blockers: Vec<String> = open.clone();
    let mut asks: Vec<String> = strs(history.get("asks"));
    for name in strs(detail.get("respond")) {
        if name.starts_with("signals:") {
            continue;
        }
        match name.strip_prefix("ask:") {
            Some(a) if !asks.iter().any(|x| x == a) => asks.push(a.to_string()),
            Some(_) => {}
            None if !blockers.contains(&name) => blockers.push(name),
            None => {}
        }
    }
    for name in &blockers {
        let item = match by_name(name) {
            Some(f) => json!({
                "finding": name, "severity": s(&f, "/severity"), "summary": s(&f, "/summary"),
                "path": s(&f, "/path"), "lines": s(&f, "/lines"),
            }),
            None => json!({ "check": name }),
        };
        buckets.entry("blocking".into()).or_default().push(item);
    }
    for name in &asks {
        if let Some(f) = by_name(name) {
            buckets.entry("asks".into()).or_default().push(json!({
                "finding": name, "severity": s(&f, "/severity"), "summary": s(&f, "/summary"),
                "path": s(&f, "/path"), "lines": s(&f, "/lines"), "where": s(&f, "/where"),
            }));
        }
    }
    let items = ordered(&r.order, &buckets);
    if items.is_empty() {
        return Ok(Outcome::Done(format!("{short}: nothing to respond to")));
    }
    let pr = pr_of(s(&detail, "/signals_ref"));
    let input = serde_json::to_string_pretty(&json!({
        "proposal": id, "short": short, "revision": revision, "action": s(work, "/action"),
        "pull_request": pr,
        "items": items.iter().map(|(b, v)| json!({ "kind": b, "items": v })).collect::<Vec<_>>(),
    }))
    .unwrap_or_default();
    // Measured as the ledger has it, before and after alike.
    let before = Measure {
        open: open.len() + strs(history.get("asks")).len() + signals_listed(p, &id),
    };
    p.say(format!(
        "pipeline: respond on {short}: {}",
        items
            .iter()
            .map(|(b, v)| format!("{b} ({})", v.len()))
            .collect::<Vec<_>>()
            .join(", ")
    ))?;
    let dir = state_dir(p)?.join(format!("respond-{short}-{}", now_ms()));
    let done = step::run_all(
        p,
        cfg,
        &dir,
        &[Step {
            role: r.role.clone(),
            task: crate::prompts::task(p, "responder", &r.role)?,
            input,
        }],
    )?;
    if let Some(o) = step::unready(&done) {
        return Ok(o);
    }
    let Some(d) = done.first() else {
        return Ok(Outcome::Failed("the responder gave nothing".into()));
    };
    let answer = crate::json_in(&d.output).unwrap_or(Json::Null);
    // Replies, through the forge's reply command.
    let mut replied = 0usize;
    for rep in answer
        .get("replies")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let body = s(&rep, "/body").trim().to_string();
        if body.is_empty() {
            continue;
        }
        if pr.is_empty() {
            p.say("pipeline: a reply, and no pull request to post it on: not posted")?;
            continue;
        }
        let to = s(&rep, "/to");
        let argv = match to.strip_prefix("thread:") {
            Some(n) if n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() => fill(
                &r.reply_to,
                &[("pr", pr.as_str()), ("to", n), ("body", body.as_str())],
            ),
            _ => fill(&r.reply, &[("pr", pr.as_str()), ("body", body.as_str())]),
        };
        match step::command(p, &argv) {
            Ok(_) => replied += 1,
            Err(e) => p.say(format!("pipeline: a reply wasn't posted: {e}"))?,
        }
    }
    // Decisions, once each.
    let mut decided = 0usize;
    for dec in answer
        .get("decisions")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let (name, what, reason) = (
            s(&dec, "/finding"),
            s(&dec, "/decision"),
            crate::findings::clip(s(&dec, "/reason"), 140),
        );
        if !asks.iter().any(|a| a == name) {
            p.say(format!(
                "pipeline: a decision on {name}, which wasn't asked: not recorded"
            ))?;
            continue;
        }
        let mut args = vec!["finding", "decide", name, what, "--proposal", id.as_str()];
        if !reason.is_empty() {
            args.extend(["--reason", reason.as_str()]);
        }
        match step::ratchet(p, cfg, &args) {
            Ok(_) => decided += 1,
            Err(e) => p.say(format!("pipeline: {name}'s decision wasn't recorded: {e}"))?,
        }
    }
    // The pushed head, proposed if the session didn't.
    let head = d.head();
    let pushed = !head.is_empty() && head != revision;
    if pushed && status(p, &head).is_null() {
        let out = step::ratchet(p, cfg, &["propose", &head, "--if-missing"])?;
        p.say(format!("pipeline: {}", out.trim()))?;
    }
    if !pr.is_empty() && (replied > 0 || pushed) && !r.mark.is_empty() {
        let argv = fill(&r.mark, &[("pr", pr.as_str())]);
        if let Err(e) = step::command(p, &argv) {
            p.say(format!("pipeline: the watermark didn't move: {e}"))?;
        }
    }
    // Did the round shrink the open findings, or the delta?
    let after_history = query(p, "review", "findings", json!({ "proposal": id }));
    let latest = match s(&after_history, "/latest") {
        "" => id.clone(),
        l => l.to_string(),
    };
    let open_after = open_blocking(&after_history, &before_states).len()
        + strs(after_history.get("asks")).len()
        + signals_listed(p, &latest);
    let delta = if pushed {
        let root = repo(p)?;
        git(p, &root, &["diff", "--name-only", &revision, &head])
            .map(|t| t.lines().filter(|l| !l.is_empty()).count())
            .unwrap_or(0)
    } else {
        0
    };
    let last_delta = strs_rounds_delta(&history)
        .filter(|d| *d > 0)
        .or_else(|| summary.get("files").and_then(Json::as_u64))
        .map_or(usize::MAX, |d| usize::try_from(d).unwrap_or(usize::MAX));
    let progress = open_after < before.open || (delta > 0 && delta < last_delta);
    let said = format!(
        "respond on {short}: {} item(s) handled, {replied} reply(s), {decided} decision(s), {}; open {} → {open_after}",
        items.iter().map(|(_, v)| v.len()).sum::<usize>(),
        if pushed {
            format!(
                "pushed {} ({delta} file(s))",
                head.get(..10).unwrap_or(&head)
            )
        } else {
            "nothing pushed".to_string()
        },
        before.open
    );
    p.say(format!("pipeline: {said}"))?;
    if r.hold && !progress {
        return Ok(Outcome::Held(format!(
            "{said}: the round shrank neither the open findings nor the delta, so a person looks before another"
        )));
    }
    Ok(Outcome::Done(said))
}

/// The delta the line's last round looked at, in files.
fn strs_rounds_delta(history: &Json) -> Option<u64> {
    history
        .get("rounds")
        .and_then(Json::as_array)?
        .iter()
        .rev()
        .find_map(|r| r.get("delta").and_then(Json::as_u64))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn items_go_in_the_configured_order() {
        let mut b: BTreeMap<String, Vec<Json>> = BTreeMap::new();
        for sig in [
            "comment:9",
            "ci:abc1234:build",
            "thread:5",
            "conflict:0123456789",
            "label:x:abc",
        ] {
            b.entry(bucket_of_signal(sig).into())
                .or_default()
                .push(json!(sig));
        }
        b.entry("blocking".into()).or_default().push(json!("F1"));
        b.entry("asks".into()).or_default().push(json!("F2"));
        let default: Vec<String> = ["conflict", "ci", "blocking", "threads", "asks", "comments"]
            .iter()
            .map(|x| (*x).to_string())
            .collect();
        let kinds: Vec<String> = ordered(&default, &b).into_iter().map(|(k, _)| k).collect();
        assert_eq!(
            kinds,
            [
                "conflict", "ci", "blocking", "threads", "asks", "comments", "requests"
            ]
        );
        let mine = vec!["comments".to_string(), "ci".to_string()];
        let kinds: Vec<String> = ordered(&mine, &b).into_iter().map(|(k, _)| k).collect();
        assert_eq!(kinds[..2], ["comments", "ci"]);
        assert_eq!(kinds.len(), 7, "what the order leaves out comes after");
        assert_eq!(pr_of("team/project#12"), "12");
        assert_eq!(pr_of("team/project"), "");
    }

    #[test]
    fn a_blocking_finding_not_bound_yet_stays_open() {
        let h = json!({ "findings": [
            { "name": "F1", "blocking": true, "state": "not bound here" },
            { "name": "F2", "blocking": true, "state": "met" },
            { "name": "F3", "blocking": true, "state": "unmet" },
            { "name": "F4", "blocking": false, "state": "not blocking" },
            { "name": "F5", "blocking": true, "state": "not bound here" }
        ] });
        let before: BTreeMap<String, String> = [("F1", "unmet"), ("F5", "met")]
            .iter()
            .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
            .collect();
        assert_eq!(open_blocking(&h, &before), vec!["F1", "F3"]);
    }
}
