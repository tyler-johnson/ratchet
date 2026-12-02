//! Adoption: a proposal a person wrote, brought into the flow, with checks frozen from its issue.
//!
//! An agent's proposals carry their intent's checks from admission because the share they work under
//! lists them (kernel version 3). A member's own proposal works under no share, so `flow.adopt` names
//! its **line of work** instead: the author's seat and the branch the domain found, as `ratchet-review`
//! groups proposals. Its criteria are frozen as an intent's are, by a member holding `refine`, from a
//! draft the `drafter` role wrote from the issue's text, or a checks file. Then every proposal of that
//! line, the adopted one and every revision after, is bound to them by `obligation` events ([`bind`]),
//! signed by the first clone holding `oblige` that sees it: `adopt` itself for the adopted one, and this
//! plugin's `status-changed` hook for the rest. That binding after admission is adoption's alone, as
//! no share carries a member's own work (gap 37). The queries `checks` and `criteria`, `intent check`
//! and the self-check read an adopted line's criteria as they read an intent's, so CI, `ratchet live`
//! and the session runner run them.
//!
//! An adoption counts from a seat's own grant (never a share) holding `refine`, and its criteria only
//! from that same grant; of several for one line, the first. Obligations only close a decision, so a
//! member adopting their own proposal makes it harder to land, never easier; what they drop from the
//! draft is named in `dropped`, as a freeze of an intent names it. What the kernel can't enforce: the
//! line is the client's grouping, so a revision proposed from another branch is another line, and
//! carries no adoption (gap 37 in the trial's README).

use crate::{criteria, draft, s};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// The schema of `flow.adopt`.
pub fn schema() -> Json {
    json!({
        "type": "object",
        "required": ["proposal", "author", "branch", "issue", "commons", "checks"],
        "additionalProperties": false,
        "properties": {
            "proposal": { "type": "string", "maxLength": 66, "description": "the proposal adopted" },
            "author": { "type": "string", "maxLength": 64, "description": "the line's author, its seat" },
            "branch": { "type": "string", "maxLength": 200, "description": "the line's branch, as the domain found it" },
            "issue": { "type": "string", "maxLength": 40 },
            "commons": { "type": "string", "maxLength": 64 },
            "checks": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 66 }, "description": "the criterion events frozen with it" },
            "checks_digest": { "type": "string", "maxLength": 100 },
            "draft": { "type": "string", "maxLength": 66 },
            "dropped": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 16 } }
        }
    })
}

fn branch_of(summary: &Json) -> String {
    s(summary, "/context/branch").to_string()
}

/// The adoption a member's line of work is under, and its criteria: the first `flow.adopt` naming the
/// line from a seat's own grant holding `refine`, whose criteria that grant signed.
pub fn of_line(p: &mut Plugin, summary: &Json) -> Result<Option<(Json, Vec<Json>)>> {
    if summary.get("share").and_then(Json::as_str).is_some() {
        return Ok(None);
    }
    let (author, branch) = (s(summary, "/author").to_string(), branch_of(summary));
    if branch.is_empty() {
        return Ok(None);
    }
    let all = p
        .ask("events", json!({ "kind": "flow.adopt", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    for a in all {
        if s(&a, "/body/author") != author || s(&a, "/body/branch") != branch {
            continue;
        }
        let info = p.ask(
            "event-info",
            json!({ "id": s(&a, "/id"), "action": "refine", "commons": s(&a, "/body/commons") }),
        )?;
        if info.get("share").and_then(Json::as_bool) != Some(false)
            || info.get("holds").and_then(Json::as_bool) != Some(true)
        {
            continue;
        }
        let named = crate::criteria::named(&a);
        let crit = p
            .ask("events", json!({ "kind": "criterion", "trusted": true }))?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let by_id: BTreeMap<&str, &Json> = crit.iter().map(|e| (s(e, "/id"), e)).collect();
        let mut out = Vec::new();
        for id in &named {
            match by_id.get(id.as_str()) {
                Some(e) if s(e, "/grant") == s(&a, "/grant") => out.push((*e).clone()),
                _ => {
                    return Err(Error::new(format!(
                        "adoption {} names a criterion {} its signer didn't sign",
                        s(&a, "/short"),
                        id.get(2..12).unwrap_or(id)
                    )));
                }
            }
        }
        return Ok(Some((a, out)));
    }
    Ok(None)
}

/// The query `adoptions`: every line adopted, as `{ line, proposal, issue, adoption, seat }`, the line
/// keyed as `ratchet-review` keys it (`<author> <branch>`).
pub fn adoptions(p: &mut Plugin) -> Result<Json> {
    let all = p
        .ask("events", json!({ "kind": "flow.adopt", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for a in all {
        let line = format!("{} {}", s(&a, "/body/author"), s(&a, "/body/branch"));
        if seen.contains(&line) {
            continue;
        }
        let info = p.ask(
            "event-info",
            json!({ "id": s(&a, "/id"), "action": "refine", "commons": s(&a, "/body/commons") }),
        )?;
        if info.get("share").and_then(Json::as_bool) != Some(false)
            || info.get("holds").and_then(Json::as_bool) != Some(true)
        {
            continue;
        }
        seen.push(line.clone());
        out.push(json!({
            "line": line, "proposal": s(&a, "/body/proposal"), "issue": s(&a, "/body/issue"),
            "adoption": s(&a, "/id"), "seat": s(&a, "/seat"),
        }));
    }
    Ok(json!({ "adoptions": out }))
}

/// Drafts of the obligations that bind one proposal of an adopted line to its criteria, each named by its
/// check's id.
fn binding(proposal: &str, criteria: &[Json]) -> Vec<Json> {
    criteria
        .iter()
        .map(|c| {
            json!({
                "kind": "obligation",
                "proposal": proposal,
                "name": s(c, "/body/id"),
                "about": s(c, "/body/about"),
                "obligation": criteria::definition(c),
            })
        })
        .collect()
}

/// Binds a proposal of an adopted line to the adoption's criteria, if the signer holds `oblige`. Returns
/// how many were new. A proposal under a share is on no line: it carries its intent's checks already.
pub fn bind(p: &mut Plugin, summary: &Json, quiet: bool) -> Result<usize> {
    let Some((adoption, crit)) = of_line(p, summary)? else {
        return Ok(0);
    };
    if crit.is_empty() {
        return Ok(0);
    }
    let commons = s(summary, "/commons").to_string();
    let may = p.ask("may", json!({ "action": "oblige", "commons": commons }))?;
    if may.get("may").and_then(Json::as_bool) != Some(true) {
        if !quiet {
            return Err(Error::new(format!(
                "`{}` doesn't hold `oblige {commons}`: a member or CI binds an adopted line's checks",
                s(&may, "/seat")
            )));
        }
        return Ok(0);
    }
    let made = p.sign(binding(s(summary, "/id"), &crit))?;
    let new = made
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|r| r.get("skipped").and_then(Json::as_bool) == Some(false))
                .count()
        })
        .unwrap_or(0);
    if new > 0 || !quiet {
        p.say(format!(
            "flow: {} bound to {}'s adopted {} check(s), {new} new",
            s(summary, "/short"),
            s(&adoption, "/body/issue"),
            crit.len()
        ))?;
    }
    Ok(new)
}

fn read_checks(p: &Plugin, path: &str) -> Result<String> {
    let full = std::path::Path::new(path);
    let full = if full.is_relative() && !full.exists() {
        std::path::Path::new(p.field("repo").unwrap_or(".")).join(full)
    } else {
        full.to_path_buf()
    };
    std::fs::read_to_string(&full)
        .map_err(|e| Error::new(format!("can't read the checks at {path}: {e}")))
}

/// `adopt <proposal> [--issue K] [--text FILE] [--again]`, then `adopt <proposal> --accept <draft|latest>
/// [--checks FILE] [--allow-removal]` (or `--checks FILE` alone, with no draft).
///
/// The first form has the `drafter` role draft the issue's checks and plan (and the `plan-reviewer` role
/// review them), as `intent draft` does, and says how a member freezes them. The second freezes them:
/// criteria and a `flow.adopt` naming the line, and the proposal bound to each. Run again on a line
/// already adopted, it binds what isn't bound yet and signs nothing else.
pub fn adopt(
    p: &mut Plugin,
    given: Option<&String>,
    opts: &BTreeMap<String, String>,
) -> Result<Json> {
    let given = given.ok_or_else(|| {
        Error::new("adopt <proposal> [--issue K]; then adopt <proposal> --accept <draft>")
    })?;
    let mut summary = p.ask("status", json!({ "proposal": given }))?;
    if summary.is_null() {
        summary = p.ask("status", json!({ "revision": given }))?;
    }
    if summary.is_null() {
        return Err(Error::new(format!("`{given}` names no proposal here")));
    }
    let short = s(&summary, "/short").to_string();
    if summary.get("share").and_then(Json::as_str).is_some() {
        return Err(Error::new(format!(
            "{short} works under an intent's share: it is in the flow already"
        )));
    }
    if summary.get("landed").is_some_and(|l| !l.is_null()) {
        return Err(Error::new(format!("{short} has landed")));
    }
    if branch_of(&summary).is_empty() {
        return Err(Error::new(format!(
            "{short}'s domain names no branch, so no line of work to adopt"
        )));
    }
    if let Some((a, crit)) = of_line(p, &summary)? {
        let bound = bind(p, &summary, true)?;
        p.say(format!(
            "flow: {short}'s line was adopted for {} by {} ({} check(s)); {bound} new binding(s)",
            s(&a, "/body/issue"),
            s(&a, "/seat"),
            crit.len()
        ))?;
        return Ok(json!({ "adoption": s(&a, "/id"), "bound": bound, "new": false }));
    }
    let issue = opts
        .get("issue")
        .cloned()
        .or_else(|| {
            summary
                .get("issues")
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(Json::as_str)
                .map(str::to_string)
        })
        .ok_or_else(|| {
            Error::new(format!(
                "{short} names no issue: `ratchet adopt {short} --issue <KEY>`"
            ))
        })?
        .to_ascii_uppercase();
    let freeze: Option<(String, Option<String>, Vec<String>)> = match opts.get("accept") {
        Some(d) => {
            let f = draft::for_freeze(p, d, Some(&issue), opts)?;
            Some((f.text, Some(f.draft), f.dropped))
        }
        None => match opts.get("checks") {
            Some(path) => Some((read_checks(p, path)?, None, Vec::new())),
            None => None,
        },
    };
    let Some((text, from_draft, dropped)) = freeze else {
        // No checks yet: the drafter writes them from the issue, and a member freezes them.
        let have = draft::drafts_of(p, &issue)?;
        let out = if have.is_empty() || opts.contains_key("again") {
            draft::draft_cmd(p, Some(&issue), opts)?
        } else {
            json!({})
        };
        let drafts = draft::drafts_of(p, &issue)?;
        match drafts.last() {
            Some(d) => p.say(format!(
                "flow: {issue}'s draft {} waits for a member to freeze it for {short}: `ratchet adopt {short} --accept {}`",
                s(d, "/short"),
                s(d, "/short")
            ))?,
            None => p.say(format!(
                "flow: no draft of {issue}: a member writes its checks, then `ratchet adopt {short} --checks <file>`"
            ))?,
        }
        return Ok(
            json!({ "adoption": Json::Null, "draft": out.get("draft").cloned().unwrap_or(Json::Null) }),
        );
    };
    let commons = s(&summary, "/commons").to_string();
    for action in ["refine", "oblige"] {
        let may = p.ask("may", json!({ "action": action, "commons": commons }))?;
        if may.get("may").and_then(Json::as_bool) != Some(true)
            || may.get("share").and_then(Json::as_bool) == Some(true)
        {
            return Err(Error::new(format!(
                "`{}` can't adopt: freezing checks takes a seat's own `refine {commons}`, and binding them `oblige`",
                s(&may, "/seat")
            )));
        }
    }
    let checks = criteria::parse(&text)?;
    if checks.is_empty() {
        return Err(Error::new("no checks to freeze: a checks file lists them"));
    }
    let cfg = p.config().clone();
    let mut drafts = criteria::drafts(&cfg, &issue, &checks);
    let bodies: Vec<Json> = drafts
        .iter()
        .map(|d| json!({ "body": d.get("body").cloned().unwrap_or(Json::Null) }))
        .collect();
    let refs: Vec<String> = (0..checks.len()).map(|n| format!("$draft:{n}")).collect();
    let mut body = json!({
        "proposal": s(&summary, "/id"), "author": s(&summary, "/author"),
        "branch": branch_of(&summary), "issue": issue, "commons": commons, "checks": refs,
        "checks_digest": client::hmac::content_digest(text.as_bytes()),
    });
    if let Some(o) = body.as_object_mut() {
        if let Some(d) = &from_draft {
            o.insert("draft".into(), json!(d));
        }
        if !dropped.is_empty() {
            o.insert("dropped".into(), json!(dropped));
        }
    }
    drafts.push(json!({ "kind": "flow.adopt", "body": body }));
    drafts.extend(binding(s(&summary, "/id"), &bodies));
    p.say(format!(
        "flow: adopting {short}'s line for {issue}: {} frozen check(s), bound to it and to every revision after{}",
        checks.len(),
        if dropped.is_empty() {
            String::new()
        } else {
            format!("; dropped from the draft: {}", dropped.join(", "))
        }
    ))?;
    Ok(json!({ "drafts": drafts }))
}
