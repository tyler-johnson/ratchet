//! Implement: for an `implement` work item, an intent whose agent hasn't proposed yet.
//!
//! 1. **The plan.** The `[pipeline.implement] planner` role, given the intent and its frozen criteria,
//!    writes a plan; skipped when the role names no agent (`[session.role.<planner>] agents`), and
//!    then the author plans as it goes.
//! 2. **The change.** The author role, on its private branch, given the intent, the criteria and the
//!    plan, makes the change with tests, pushes it and proposes it. Its `ready` waits for the session
//!    runner's self-check: the frozen checks that name a command, run at the pushed head.
//! 3. **The proposal.** If the session pushed a head no proposal names, the pipeline proposes it
//!    (`ratchet propose <head> --if-missing`), with this machine's key: the agent's share, which holds
//!    `propose` only on the intent's names.

use crate::config::Settings;
use crate::step::{self, Step};
use crate::{Outcome, now_ms, query, s, state_dir, status, strs};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};

/// The agents a session role names, from `ratchet-session`'s query `roles`.
pub fn agents(p: &mut Plugin, role: &str) -> Vec<String> {
    strs(query(p, "session", "roles", json!({ "role": role })).get("agents"))
}

/// The intent a share works under and its frozen criteria: the first trusted intent naming the share,
/// and the criteria it names.
fn intent_of(p: &mut Plugin, share: &str) -> Result<(Json, Vec<Json>)> {
    let intents = p.ask("events", json!({ "kind": "intent", "trusted": true }))?;
    let Some(intent) = intents
        .as_array()
        .and_then(|a| a.iter().find(|e| s(e, "/body/share") == share))
        .cloned()
    else {
        return Ok((Json::Null, Vec::new()));
    };
    let ids = strs(intent.pointer("/body/checks"));
    let all = p.ask("events", json!({ "kind": "criterion", "trusted": true }))?;
    let criteria = all
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| ids.iter().any(|i| i == s(c, "/id")))
        .map(|c| {
            json!({
                "id": s(&c, "/body/id"), "method": s(&c, "/body/method"),
                "about": s(&c, "/body/about"), "command": c.pointer("/body/command"),
            })
        })
        .collect();
    Ok((intent, criteria))
}

/// Implement, for the work item.
pub fn run(p: &mut Plugin, cfg: &Settings, work: &Json) -> Result<Outcome> {
    let detail = work.get("detail").cloned().unwrap_or(Json::Null);
    let share = match s(&detail, "/share") {
        "" => s(work, "/target").to_string(),
        x => x.to_string(),
    };
    let (intent, criteria) = intent_of(p, &share)?;
    let issue = match s(&intent, "/body/issue") {
        "" => s(&detail, "/issue").to_string(),
        x => x.to_string(),
    };
    let mut doc = json!({
        "issue": issue, "share": share, "names": s(&intent, "/body/names"),
        "refined_by": s(&intent, "/seat"), "criteria": criteria,
    });
    let dir = state_dir(p)?.join(format!(
        "implement-{}-{}",
        crate::findings::reviewer_of(&issue.replace('.', "-")),
        now_ms()
    ));
    let im = &cfg.implement;
    if !im.planner.is_empty() && !agents(p, &im.planner).is_empty() {
        let done = step::run_all(
            p,
            cfg,
            &dir.join("plan"),
            &[Step {
                role: im.planner.clone(),
                task: crate::prompts::task(p, "planner", &im.planner)?,
                input: serde_json::to_string_pretty(&doc).unwrap_or_default(),
            }],
        )?;
        if let Some(o) = step::unready(&done) {
            return Ok(o);
        }
        let plan = done
            .first()
            .map(|d| d.output.trim().to_string())
            .unwrap_or_default();
        if plan.is_empty() {
            return Ok(Outcome::Held(format!(
                "the {} wrote no plan for {issue}",
                im.planner
            )));
        }
        crate::put(&mut doc, "plan", json!(plan));
        p.say(format!("pipeline: {} planned {issue}", im.planner))?;
    }
    let done = step::run_all(
        p,
        cfg,
        &dir.join("change"),
        &[Step {
            role: im.role.clone(),
            task: crate::prompts::task(p, "author", &im.role)?,
            input: serde_json::to_string_pretty(&doc).unwrap_or_default(),
        }],
    )?;
    if let Some(o) = step::unready(&done) {
        return Ok(o);
    }
    let head = done.first().map(step::Done::head).unwrap_or_default();
    if head.is_empty() {
        return Ok(Outcome::Done(format!(
            "{issue}: the {} was ready, with no head to propose",
            im.role
        )));
    }
    let proposed = status(p, &head);
    if proposed.is_null() && im.propose {
        let out = step::ratchet(p, cfg, &["propose", &head, "--if-missing"])?;
        p.say(format!("pipeline: {}", out.trim()))?;
    }
    let said = format!(
        "{issue}: the {} pushed {}{}",
        im.role,
        head.get(..10).unwrap_or(&head),
        match (proposed.is_null(), im.propose) {
            (true, true) => ", proposed here",
            (true, false) => ", not proposed ([pipeline.implement] propose = false)",
            (false, _) => ", which it proposed",
        }
    );
    p.say(format!("pipeline: {said}"))?;
    Ok(Outcome::Done(said))
}
