//! The brief: the review pipeline, for a `review` work item.
//!
//! 1. **Reviewers, in parallel.** Each role of `[pipeline.review] reviewers` is a session of its own
//!    on a detached checkout of the revision, given the proposal, the scope (the whole change on the
//!    line's first round; on a later one only the delta since the round before), the line's findings
//!    and the frozen criteria, and writes its findings as JSON. The pipeline waits for every one:
//!    one held or failed holds or fails the pass, and nothing is signed, so the author is never asked
//!    about one reviewer's answer before another's.
//! 2. **One list.** The answers are read, their paths placed on the tree, merged (one finding two
//!    reviewers raised is one), deduplicated against every finding the line has, and nits dropped by
//!    `drop`'s rules.
//! 3. **The verifier**, an independent role, checks each one and answers confirmed, refuted or
//!    unverified, with a reproduction it ran where a test can show it; with `rerun`, the pipeline runs a
//!    confirmed finding's reproduction itself on the revision, and one that doesn't fail is unverified.
//! 4. **Where, blocking, asked** ([`crate::findings`]): against the delta and the first round; a
//!    first-round miss is counted, and reaches the author only at or above `late`.
//! 5. **Signed** through `ratchet finding add` (findings only escalate: a blocking one adds an
//!    obligation only a member other than the author, CI's reproduction or a waiver gets past) and
//!    `ratchet review done`, whose round says the pass, what it asks the author, how many were misses,
//!    and, when the brief passed and a second opinion is configured, that the pass `second` is due.
//!
//! A pass `second` is the same with `[pipeline.review.second]`'s reviewers, its findings verified by
//! its own verifier, which is never one of its reviewers.

use crate::config::Settings;
use crate::findings::{self, Candidate, Changes};
use crate::step::{self, Step};
use crate::{Outcome, git, now_ms, query, repo, s, state_dir, status, strs};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The diff between two revisions, by line where git can say, else by file.
fn changes(p: &Plugin, from: &str, to: &str, names: &[String]) -> Changes {
    let Ok(root) = repo(p) else {
        return Changes::whole(names);
    };
    if from.is_empty() || to.is_empty() || from == to {
        return if from == to && !from.is_empty() {
            Changes::default()
        } else {
            Changes::whole(names)
        };
    }
    match git(
        p,
        &root,
        &["diff", "-U0", "--no-color", "--no-renames", from, to],
    ) {
        Ok(d) => Changes::parse(&d),
        Err(_) => Changes::whole(names),
    }
}

fn revision_of(p: &mut Plugin, proposal: &str) -> String {
    let st = status(p, proposal);
    s(&st, "/revision").to_string()
}

/// The frozen criteria of the intent a proposal works under, as `ratchet-flow` gives them.
fn criteria(p: &mut Plugin, proposal: &str) -> Vec<Json> {
    query(p, "flow", "criteria", json!({ "proposal": proposal }))
        .get("criteria")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|c| json!({ "id": s(c, "/id"), "method": s(c, "/method"), "about": s(c, "/about") }))
        .collect()
}

/// The brief, or a later pass, for the work item.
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
    let pass = match s(&detail, "/pass") {
        "" => "brief".to_string(),
        x => x.to_string(),
    };
    let (reviewers, verifier) = if pass == "brief" {
        (cfg.review.reviewers.clone(), cfg.review.verifier.clone())
    } else {
        match cfg.pass(&pass) {
            Some(x) => (x.reviewers.clone(), x.verifier.clone()),
            None => {
                return Ok(Outcome::Failed(format!(
                    "the pass `{pass}` is due, and [pipeline.review.{pass}] names no reviewers"
                )));
            }
        }
    };
    if reviewers.is_empty() {
        return Ok(Outcome::Held(
            "[pipeline.review] reviewers names no role: a person reviews".into(),
        ));
    }
    let revision = s(&summary, "/revision").to_string();
    let short = s(&summary, "/short").to_string();
    // What the line has: its findings and rounds.
    let history = query(p, "review", "findings", json!({ "proposal": id }));
    let existing: Vec<Json> = history
        .get("findings")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let rounds: Vec<Json> = history
        .get("rounds")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let earlier: Vec<&Json> = rounds.iter().filter(|r| s(r, "/proposal") != id).collect();
    let first_round = earlier.is_empty();
    let changed = strs(summary.get("changed"));
    let (delta, since_first) = match (earlier.first(), earlier.last()) {
        (Some(first), Some(prev)) => {
            let (first_rev, prev_rev) = (
                revision_of(p, s(first, "/proposal")),
                revision_of(p, s(prev, "/proposal")),
            );
            (
                changes(p, &prev_rev, &revision, &changed),
                changes(p, &first_rev, &revision, &changed),
            )
        }
        _ => (Changes::whole(&changed), Changes::whole(&changed)),
    };
    let mut delta_names: Vec<String> = delta.files.keys().cloned().collect();
    // A round for decided rules looks at the delta and everything the rules reach.
    let decisions: Vec<Json> = detail
        .get("decisions")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let by_rule = s(&detail, "/size") == "rule";
    if by_rule {
        for n in strs(detail.get("rule_names")) {
            if !delta_names.contains(&n) {
                delta_names.push(n);
            }
        }
    }
    let scope = if first_round || s(&detail, "/size") == "full" {
        "full"
    } else if by_rule {
        "rule"
    } else {
        "delta"
    };
    let known: BTreeSet<String> = changed.iter().chain(&delta_names).cloned().collect();
    let mut input = findings::input_doc(
        &summary,
        &pass,
        scope,
        if scope == "full" { &[] } else { &delta_names },
        &existing,
        &criteria(p, &id),
    );
    if !decisions.is_empty()
        && let Ok(mut doc) = serde_json::from_str::<Json>(&input)
        && let Some(o) = doc.as_object_mut()
    {
        o.insert("decisions".into(), json!(decisions));
        input = serde_json::to_string_pretty(&doc).unwrap_or(input);
    }
    let dir = state_dir(p)?.join(format!("review-{short}-{pass}-{}", now_ms()));
    let mut steps = Vec::new();
    for role in &reviewers {
        steps.push(Step {
            role: role.clone(),
            task: crate::prompts::task(p, "reviewer", role)?,
            input: input.clone(),
        });
    }
    p.say(format!(
        "pipeline: {pass} on {short}: {} at once, scope {scope}",
        reviewers.join(", ")
    ))?;
    let done = step::run_all(p, cfg, &dir, &steps)?;
    if let Some(o) = step::unready(&done) {
        return Ok(o);
    }
    let answers: Vec<Vec<Candidate>> = done
        .iter()
        .map(|d| findings::read_answer(&d.output, &findings::reviewer_of(&d.role), &known))
        .collect();
    let (mut cands, dropped) = findings::merge(answers, &existing, &cfg.review);
    for d in &dropped {
        p.say(format!("pipeline: dropped {d}"))?;
    }
    // The verifier, on every finding at once.
    if !cands.is_empty() && !verifier.is_empty() {
        let list: Vec<Json> = cands
            .iter()
            .map(|c| {
                json!({
                    "id": c.id, "summary": c.summary, "severity": c.severity, "path": c.path,
                    "lines": c.lines, "detail": c.claim, "repro": c.repro.join(" "),
                    "criterion": c.criterion, "reviewers": c.reviewers,
                })
            })
            .collect();
        let vinput = serde_json::to_string_pretty(&json!({
            "proposal": id, "short": short, "revision": revision, "findings": list,
        }))
        .unwrap_or_default();
        let vdone = step::run_all(
            p,
            cfg,
            &dir.join("verify"),
            &[Step {
                role: verifier.clone(),
                task: crate::prompts::task(p, "verifier", &verifier)?,
                input: vinput,
            }],
        )?;
        if let Some(o) = step::unready(&vdone) {
            return Ok(o);
        }
        if let Some(v) = vdone.first() {
            findings::apply_verdicts(&mut cands, &v.output);
        }
    }
    if cfg.review.rerun {
        rerun(p, cfg, &revision, &mut cands)?;
    }
    for c in &mut cands {
        c.found_where = findings::found_where(first_round, c, &delta, &since_first).to_string();
        findings::judge(c, &cfg.review);
    }
    // Signed, every one, then the round.
    let mut signed: Vec<(String, &Candidate)> = Vec::new();
    for c in &cands {
        let name = sign(p, cfg, &id, c)?;
        signed.push((name, c));
    }
    let asks: Vec<&str> = signed
        .iter()
        .filter(|(_, c)| c.ask)
        .map(|(n, _)| n.as_str())
        .collect();
    let misses = cands.iter().filter(|c| c.found_where == "miss").count();
    let open_before = existing
        .iter()
        .filter(|f| {
            f.get("blocking").and_then(Json::as_bool) == Some(true)
                && !matches!(s(f, "/state"), "met" | "waived" | "not bound here")
        })
        .count();
    let blocking = cands.iter().filter(|c| c.blocking).count();
    let then = (pass == "brief" && open_before + blocking == 0 && cfg.pass("second").is_some())
        .then_some("second");
    let reviewer_names: Vec<String> = reviewers.iter().map(|r| findings::reviewer_of(r)).collect();
    let round_scope = match s(&detail, "/size") {
        x @ ("full" | "scoped" | "mechanical" | "rule") => x.to_string(),
        _ if first_round => "full".to_string(),
        _ => "scoped".to_string(),
    };
    let misses_s = misses.to_string();
    let joined_asks = asks.join(",");
    let joined_reviewers = reviewer_names.join(",");
    let mut args: Vec<&str> = vec![
        "review",
        "done",
        &id,
        "--scope",
        &round_scope,
        "--reviewers",
        &joined_reviewers,
        "--pass",
        &pass,
        "--misses",
        &misses_s,
    ];
    if !asks.is_empty() {
        args.extend(["--asks", &joined_asks]);
    }
    let checked = decisions
        .iter()
        .map(|d| s(d, "/finding").to_string())
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    if !checked.is_empty() {
        args.extend(["--decisions", &checked]);
    }
    if let Some(t) = then {
        args.extend(["--then", t]);
    }
    step::ratchet(p, cfg, &args)?;
    let said = format!(
        "{pass} on {short}: {} finding(s) signed, {blocking} blocking, {} put to the author, {misses} first-round miss(es), {} dropped{}",
        signed.len(),
        asks.len(),
        dropped.len(),
        then.map(|t| format!("; the pass `{t}` is due"))
            .unwrap_or_default()
    );
    p.say(format!("pipeline: {said}"))?;
    Ok(Outcome::Done(said))
}

/// Signs one finding through `ratchet finding add`, and gives its name.
fn sign(p: &mut Plugin, cfg: &Settings, proposal: &str, c: &Candidate) -> Result<String> {
    let reviewer = c.reviewers.join("+");
    let reviewer: String = reviewer.chars().take(32).collect();
    let category = if c.category.is_empty() && !c.criterion.is_empty() {
        "criterion".to_string()
    } else {
        c.category.clone()
    };
    let repro = c.repro.join(" ");
    let mut args: Vec<&str> = vec![
        "finding",
        "add",
        proposal,
        "--severity",
        &c.severity,
        "--verdict",
        &c.verdict,
        "--summary",
        &c.summary,
        "--claim",
        &c.claim,
        "--reviewer",
        &reviewer,
        "--where",
        &c.found_where,
        if c.blocking {
            "--blocking"
        } else {
            "--no-block"
        },
    ];
    if !c.path.is_empty() {
        args.extend(["--path", &c.path]);
    }
    if !c.lines.is_empty() {
        args.extend(["--lines", &c.lines]);
    }
    if !category.is_empty() {
        args.extend(["--category", &category]);
    }
    if !c.repro.is_empty() && c.repro.iter().all(|a| findings::safe_arg(a)) {
        args.extend(["--repro", &repro]);
    }
    let out = step::ratchet(p, cfg, &args)?;
    let name = out
        .split("finding ")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .filter(|n| n.starts_with('F'))
        .map(str::to_string)
        .ok_or_else(|| Error::new(format!("`finding add` said no name: {}", out.trim())))?;
    p.say(format!(
        "pipeline: {name} {} {}{}: {}",
        c.severity,
        c.verdict,
        if c.blocking { ", blocking" } else { "" },
        c.summary
    ))?;
    Ok(name)
}

/// Runs each confirmed finding's reproduction on a checkout of the revision: one that doesn't fail
/// shows nothing, so the finding is unverified. Never beside the signing key.
fn rerun(p: &mut Plugin, cfg: &Settings, revision: &str, cands: &mut [Candidate]) -> Result<()> {
    let wanted: Vec<usize> = cands
        .iter()
        .enumerate()
        .filter(|(_, c)| c.verdict == "confirmed" && !c.repro.is_empty())
        .map(|(i, _)| i)
        .collect();
    if wanted.is_empty() || revision.is_empty() {
        return Ok(());
    }
    if p.var("RATCHET_SIGNING_KEY_IN_ENV").is_some() {
        p.say("pipeline: the signing key is in this process's environment: reproductions aren't run again here")?;
        return Ok(());
    }
    let allowed = strs(cfg.raw.pointer("/review/rerun_programs"));
    let limit = Duration::from_secs(
        cfg.raw
            .pointer("/review/rerun_timeout")
            .and_then(Json::as_u64)
            .unwrap_or(600),
    );
    let out = p.ask(
        "domain",
        json!({ "method": "checkout", "params": { "revision": revision } }),
    )?;
    let dir = s(&out, "/dir").to_string();
    if dir.is_empty() {
        return Ok(());
    }
    for i in wanted {
        let Some(c) = cands.get_mut(i) else { continue };
        let safe = c.repro.iter().all(|a| findings::safe_arg(a))
            && (allowed.is_empty() || c.repro.first().is_some_and(|x| allowed.contains(x)));
        let ran = if safe {
            run_in(&dir, &c.repro, limit)
        } else {
            "not run"
        };
        if ran != "fail" {
            c.verdict = "unverified".into();
            p.say(format!(
                "pipeline: {}'s reproduction {} here, so it is unverified",
                c.id,
                match ran {
                    "pass" => "passes",
                    other => other,
                }
            ))?;
        }
    }
    let _ = p.ask(
        "domain",
        json!({ "method": "release", "params": { "dir": dir } }),
    );
    Ok(())
}

fn run_in(dir: &str, argv: &[String], limit: Duration) -> &'static str {
    let Some((program, args)) = argv.split_first() else {
        return "not run";
    };
    let child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return "couldn't start";
    };
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) if st.success() => return "pass",
            Ok(Some(_)) => return "fail",
            Ok(None) if began.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return "ran too long";
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return "couldn't start",
        }
    }
}
