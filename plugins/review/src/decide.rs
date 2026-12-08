//! The author's decisions on findings that don't block: fix, defer, or won't fix, with a reason. Each
//! is asked once and decided once.
//!
//! A brief puts some non-blocking findings to the author (a round's `asks`). The author's answer is a
//! `review.decision`: the finding's event, its name, the proposal it was decided on, the decision and a
//! reason of at most 140 characters. A decision clears nothing and judges nothing: a blocking finding is
//! settled only by an answer from a member other than the author, CI's reproduction, or a waiver, so
//! deciding a blocking finding is refused. Readers trust a decision only from the voice of the
//! finding's line of work (the author's seat, or a share under it, as an agent's), and only the first
//! such one per finding: a decision is made once, and a later round never asks it again. A finding in a
//! category `[review] person_answers` names is decided only by the seat's own key, never a share.
//!
//! Why a signed event, not an answer: an answer is `evidence` on a blocking finding's obligation, given
//! by a member other than the author, and it clears the obligation. A non-blocking finding has no
//! obligation, and giving it one would block the proposal on it; the author's own answer couldn't
//! count anyway (`apart: author`). The author's decision is a record of what they chose, for the next
//! round and the human reviewer, which must never move the kernel's decision: an event the kernel
//! gives no effect is exactly that.

use crate::{events, line_of, proposal, s};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

/// The kind.
pub const KIND: &str = "review.decision";

/// What the author may decide.
pub const DECISIONS: [&str; 3] = ["fix", "defer", "wontfix"];

/// The schema of a decision.
pub fn schema() -> Json {
    json!({
        "type": "object",
        "required": ["finding", "name", "proposal", "decision"],
        "additionalProperties": false,
        "properties": {
            "finding": { "type": "string", "maxLength": 66, "description": "the finding's event" },
            "name": { "type": "string", "minLength": 2, "maxLength": 16 },
            "proposal": { "type": "string", "maxLength": 66, "description": "the proposal it was decided on" },
            "decision": { "enum": DECISIONS },
            "reason": { "type": "string", "maxLength": 140, "description": "why, in the author's words: no names, no customer text" },
            "rule": { "type": "string", "minLength": 1, "maxLength": 140, "description": "what the decision makes true, wherever it reaches" },
            "applies_to": { "type": "array", "maxItems": 32, "items": { "type": "string", "minLength": 1, "maxLength": 200 }, "description": "name patterns the rule reaches, as a share's names are written" }
        }
    })
}

/// The decisions that count on a line's findings, by finding event: from the voice of the finding's
/// proposal's author, the first one per finding in ledger order.
pub fn decisions_of(
    p: &mut Plugin,
    line: &[Json],
    findings: &[Json],
) -> Result<BTreeMap<String, Json>> {
    let author_of: BTreeMap<&str, &str> = line
        .iter()
        .map(|x| (s(x, "/id"), s(x, "/author")))
        .collect();
    let by_event: BTreeMap<&str, &Json> = findings.iter().map(|f| (s(f, "/id"), f)).collect();
    let person = crate::ready::person_categories(p.config());
    let mut out: BTreeMap<String, Json> = BTreeMap::new();
    for d in events(p, KIND)? {
        let fid = s(&d, "/body/finding");
        let Some(f) = by_event.get(fid) else {
            continue;
        };
        let author = author_of.get(s(f, "/body/proposal")).copied().unwrap_or("");
        if author.is_empty() || s(&d, "/seat") != author {
            continue;
        }
        // A finding only the line's person answers counts their seat's own key, never a share.
        if crate::ready::for_person(f, &person)
            && d.get("share").and_then(Json::as_bool) == Some(true)
        {
            continue;
        }
        out.entry(fid.to_string()).or_insert(d);
    }
    Ok(out)
}

/// The findings rounds put to the author that are still undecided, by name, in the order asked: each
/// exists on the line, doesn't block (a blocking one is the author's work through its obligation) and
/// wasn't refuted.
pub fn pending_asks(
    p: &mut Plugin,
    line: &[Json],
    findings: &[Json],
    decided: &BTreeMap<String, Json>,
) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for r in crate::queue::rounds_of(p, line)? {
        for name in strs(r.pointer("/body/asks")) {
            if !seen.insert(name.clone()) {
                continue;
            }
            let Some(f) = findings.iter().find(|f| s(f, "/body/name") == name) else {
                continue;
            };
            if crate::blocking(f)
                || s(f, "/body/verdict") == "refuted"
                || decided.contains_key(s(f, "/id"))
            {
                continue;
            }
            out.push(name);
        }
    }
    Ok(out)
}

/// A list of strings.
pub(crate) fn strs(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// `finding decide <F> fix|defer|wontfix [--reason T] [--rule T [--applies-to P,Q]] [--proposal P]`:
/// the author's decision on a non-blocking finding, signed once. A `rule` says what the decision makes
/// true, and `applies_to` the names it reaches, so the next round checks it there (`docs/ready.md` §3).
pub fn run(p: &mut Plugin, pos: &[String], opts: &BTreeMap<String, String>) -> Result<Json> {
    let usage = "finding decide <finding> fix|defer|wontfix [--reason T] [--rule T [--applies-to P,Q]] [--proposal P]";
    let (Some(name), Some(decision)) = (pos.get(1), pos.get(2)) else {
        return Err(Error::new(usage));
    };
    let decision = decision.as_str();
    if !DECISIONS.contains(&decision) {
        return Err(Error::new(format!(
            "a decision is one of {DECISIONS:?}: {usage}"
        )));
    }
    let reason = opts
        .get("reason")
        .map(|r| r.trim().to_string())
        .unwrap_or_default();
    if decision != "fix" && reason.is_empty() {
        return Err(Error::new(format!(
            "`{decision}` needs --reason: the human reviewer reads why"
        )));
    }
    if reason.chars().count() > 140 {
        return Err(Error::new(
            "--reason is at most 140 characters, with no names or customer text",
        ));
    }
    let rule = opts
        .get("rule")
        .map(|r| r.trim().to_string())
        .unwrap_or_default();
    let applies_to: Vec<String> = opts
        .get("applies-to")
        .map(|a| {
            a.split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if !applies_to.is_empty() && rule.is_empty() {
        return Err(Error::new(
            "--applies-to needs --rule: what the decision makes true where it reaches",
        ));
    }
    if rule.chars().count() > 140 {
        return Err(Error::new(
            "--rule is at most 140 characters, with no names or customer text",
        ));
    }
    if applies_to.len() > 32 || applies_to.iter().any(|a| a.len() > 200) {
        return Err(Error::new(
            "--applies-to takes at most 32 name patterns, each at most 200 characters",
        ));
    }
    // The finding, by name or event id, on the line given or wherever it is.
    let all = events(p, "finding")?;
    let mut found: Vec<Json> = all
        .into_iter()
        .filter(|f| {
            s(f, "/body/name") == name.as_str()
                || (name.len() >= 8 && s(f, "/id").starts_with(name.as_str()))
        })
        .collect();
    if let Some(given) = opts.get("proposal") {
        let top = proposal(p, given)?;
        let ids: Vec<String> = line_of(p, &top)?
            .iter()
            .map(|x| s(x, "/id").to_string())
            .collect();
        found.retain(|f| ids.iter().any(|i| i == s(f, "/body/proposal")));
    }
    let f = match found.len() {
        0 => return Err(Error::new(format!("no finding `{name}` here"))),
        1 => found.remove(0),
        _ => {
            return Err(Error::new(format!(
                "`{name}` names findings on more than one line of work: pass --proposal"
            )));
        }
    };
    if crate::blocking(&f) {
        return Err(Error::new(format!(
            "{name} blocks: an answer from a member other than the author, CI's reproduction or a waiver settles it, not a decision"
        )));
    }
    let on = proposal(p, s(&f, "/body/proposal"))?;
    let line = line_of(p, &on)?;
    let latest = line.last().cloned().unwrap_or_else(|| on.clone());
    let may = p.ask(
        "may",
        json!({ "action": "propose", "commons": s(&on, "/commons") }),
    )?;
    if s(&may, "/seat") != s(&on, "/author") {
        return Err(Error::new(format!(
            "{name} is on `{}`'s work: deciding it is the author's, not `{}`'s",
            s(&on, "/author"),
            s(&may, "/seat")
        )));
    }
    let person = crate::ready::person_categories(p.config());
    if crate::ready::for_person(&f, &person)
        && may.get("share").and_then(Json::as_bool) == Some(true)
    {
        return Err(Error::new(format!(
            "{name} is a `{}`, which [review] person_answers leaves to the line's person: they decide it with their seat's own key, not a share",
            s(&f, "/body/category")
        )));
    }
    let decided = decisions_of(p, &line, std::slice::from_ref(&f))?;
    if let Some(d) = decided.get(s(&f, "/id")) {
        p.say(format!(
            "{name} was decided already: {}{}",
            s(d, "/body/decision"),
            match s(d, "/body/reason") {
                "" => String::new(),
                r => format!(" ({r})"),
            }
        ))?;
        return Ok(json!({ "decided": false, "decision": s(d, "/body/decision") }));
    }
    let mut body = json!({
        "finding": s(&f, "/id"),
        "name": s(&f, "/body/name"),
        "proposal": s(&latest, "/id"),
        "decision": decision,
    });
    if let Some(o) = body.as_object_mut() {
        if !reason.is_empty() {
            o.insert("reason".into(), json!(reason));
        }
        if !rule.is_empty() {
            o.insert("rule".into(), json!(rule));
        }
        if !applies_to.is_empty() {
            o.insert("applies_to".into(), json!(applies_to));
        }
    }
    p.say(format!(
        "decision on {name}: {decision}{}",
        if reason.is_empty() {
            String::new()
        } else {
            format!(" ({reason})")
        }
    ))?;
    Ok(json!({ "decided": true, "drafts": [
        { "kind": KIND, "body": body, "refs": [s(&f, "/id")], "dedupe": ["finding"] }
    ] }))
}
