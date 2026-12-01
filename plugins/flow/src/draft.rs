//! Drafts: acceptance checks and a plan an agent wrote for an issue, kept on the ledger as drafts and
//! frozen only when a member holding `refine` accepts one (`intent accept <draft>`, or `intent ready
//! <ISSUE> --draft <draft>`).
//!
//! A `flow.draft` records a version: the issue, which role and agent wrote it, the round, the version
//! it revised, and each check as a criterion has it (id, method, a digest of its text, its first words,
//! its command), with digests of the whole checks text and of the plan. The text itself stays in this
//! clone (`kv`), and in the tracker if its plugin posts it: the ledger holds what it needs to check a
//! freeze against, not the conversation. A `flow.review` records one plan reviewer's answer to one
//! version: approved, revised (naming the new version), refused (naming what it weakened), or failed.
//!
//! **A review never weakens a check.** Weakening is read mechanically, check by check against the
//! version reviewed: every check stays, by its id; its text may only grow at its end, so its tag (its
//! method) and its command, which come first, stay as they were. New checks may be added. A revision
//! that drops or edits a check is refused whole and the version stays. A drafter's first version is held
//! to the checks the issue's own description states, the same way. Only the member who freezes may drop
//! or edit a check, and says so (`--allow-removal`); the intent names the draft and what was dropped.

use crate::criteria::{self, Check};
use crate::roles::{self, Answer, Runner, Task};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// A draft's document: its checks and its plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    /// The checks, as a checks file has them.
    pub checks: Vec<Check>,
    /// The plan, as written.
    pub plan: String,
}

impl Doc {
    /// The checks as a checks file: one item a check, which reads back as the same checks.
    pub fn checks_text(&self) -> String {
        self.checks
            .iter()
            .map(|c| format!("- **{}** {}\n", c.id, c.text))
            .collect()
    }

    /// The whole document, as an agent is given it.
    pub fn text(&self) -> String {
        format!("{}\n# Plan\n\n{}\n", self.checks_text(), self.plan.trim())
    }
}

/// Reads a document: the checks, then a heading whose text starts with "Plan", then the plan.
pub fn parse_doc(text: &str) -> Result<Doc> {
    let mut checks = String::new();
    let mut plan = String::new();
    let mut in_plan = false;
    for line in text.lines() {
        let t = line.trim_start();
        if !in_plan && t.starts_with('#') {
            let heading = t.trim_start_matches('#').trim().to_ascii_lowercase();
            if heading.starts_with("plan") {
                in_plan = true;
                continue;
            }
        }
        let into = if in_plan { &mut plan } else { &mut checks };
        into.push_str(line);
        into.push('\n');
    }
    Ok(Doc {
        checks: criteria::parse(&checks)?,
        plan: plan.trim().to_string(),
    })
}

/// What a revision weakens, against the checks before it: each check dropped, or whose text changed
/// other than by words added at its end. Empty when it only adds and tightens.
pub fn weakenings(before: &[Check], after: &[Check]) -> Vec<String> {
    let mut out = Vec::new();
    for b in before {
        match after.iter().find(|a| a.id == b.id) {
            None => out.push(format!("{} dropped", b.id)),
            Some(a) if !a.text.starts_with(&b.text) => {
                out.push(format!("{} edited, not only added to", b.id));
            }
            Some(a) if a.method != b.method || a.command != b.command => {
                out.push(format!("{} changed its method or command", b.id));
            }
            Some(_) => {}
        }
    }
    out
}

/// Folds a revision that weakens nothing into a version: each of its checks added, or tightened where
/// it extends the version's; a check two reviewers tightened in ways neither extends is a conflict.
pub fn fold(into: &mut Vec<Check>, revision: &[Check]) -> std::result::Result<(), String> {
    let mut next = into.clone();
    for c in revision {
        match next.iter_mut().find(|x| x.id == c.id) {
            None => next.push(c.clone()),
            Some(x) if c.text.starts_with(&x.text) => *x = c.clone(),
            Some(x) if x.text.starts_with(&c.text) => {}
            Some(_) => return Err(format!("{} tightened two ways", c.id)),
        }
    }
    *into = next;
    Ok(())
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn g(v: &Json, k: &str) -> Json {
    v.get(k).cloned().unwrap_or(Json::Null)
}

fn set(v: &mut Json, k: &str, x: Json) {
    if let Some(o) = v.as_object_mut() {
        o.insert(k.into(), x);
    }
}

/// The schema of a draft.
pub fn draft_schema() -> Json {
    let check = criteria::schema();
    let props = check.get("properties").cloned().unwrap_or(json!({}));
    let item = json!({
        "type": "object", "additionalProperties": false,
        "required": ["id", "method", "statement"],
        "properties": {
            "id": g(&props, "id"), "method": g(&props, "method"), "statement": g(&props, "statement"),
            "about": g(&props, "about"), "command": g(&props, "command")
        }
    });
    json!({
        "type": "object",
        "required": ["issue", "role", "agent", "round", "checks", "checks_digest", "plan_digest"],
        "additionalProperties": false,
        "properties": {
            "issue": { "type": "string", "maxLength": 40 },
            "role": { "enum": ["drafter", "plan-reviewer"] },
            "agent": { "type": "string", "minLength": 1, "maxLength": 200, "description": "the agent or agents, as config names them" },
            "round": { "type": "integer", "minimum": 0, "maximum": 16, "description": "0 for the drafter's, else the plan review round" },
            "previous": { "type": "string", "maxLength": 66, "description": "the version it revised" },
            "checks": { "type": "array", "maxItems": 64, "items": item },
            "checks_digest": { "type": "string", "maxLength": 100, "description": "of the checks as a checks file" },
            "plan_digest": { "type": "string", "maxLength": 100 },
            "source": { "type": "string", "maxLength": 100, "description": "a digest of the issue as the drafter read it" }
        }
    })
}

/// The schema of a plan review.
pub fn review_schema() -> Json {
    json!({
        "type": "object",
        "required": ["issue", "draft", "agent", "round", "outcome"],
        "additionalProperties": false,
        "properties": {
            "issue": { "type": "string", "maxLength": 40 },
            "draft": { "type": "string", "maxLength": 66, "description": "the version reviewed" },
            "agent": { "type": "string", "minLength": 1, "maxLength": 64 },
            "round": { "type": "integer", "minimum": 1, "maximum": 16 },
            "outcome": { "enum": ["approved", "revised", "refused", "failed"] },
            "revision": { "type": "string", "maxLength": 66, "description": "the version it led to" },
            "weakened": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 120 } }
        }
    })
}

fn events(p: &mut Plugin, kind: &str) -> Result<Vec<Json>> {
    Ok(p.ask("events", json!({ "kind": kind, "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// The drafts of an issue, in ledger order.
pub fn drafts_of(p: &mut Plugin, issue: &str) -> Result<Vec<Json>> {
    Ok(events(p, "flow.draft")?
        .into_iter()
        .filter(|e| s(e, "/body/issue") == issue)
        .collect())
}

/// The latest version: one no other draft revised, the last such in ledger order.
fn latest(drafts: &[Json]) -> Option<&Json> {
    drafts
        .iter()
        .rev()
        .find(|d| !drafts.iter().any(|x| s(x, "/body/previous") == s(d, "/id")))
}

fn body_of(issue: &str, role: &str, agent: &str, round: i64, doc: &Doc, config: &Json) -> Json {
    let keep_text = config.get("check_text").and_then(Json::as_bool) != Some(false);
    let checks: Vec<Json> = criteria::drafts(config, issue, &doc.checks)
        .into_iter()
        .map(|d| {
            let b = d.get("body").cloned().unwrap_or(json!({}));
            let mut c =
                json!({ "id": g(&b, "id"), "method": g(&b, "method"), "statement": g(&b, "statement") });
            if let Some(o) = c.as_object_mut() {
                if keep_text && let Some(a) = b.get("about") {
                    o.insert("about".into(), a.clone());
                }
                if let Some(cmd) = b.get("command") {
                    o.insert("command".into(), cmd.clone());
                }
            }
            c
        })
        .collect();
    let agent: String = agent.chars().take(200).collect();
    json!({
        "issue": issue, "role": role, "agent": agent, "round": round, "checks": checks,
        "checks_digest": client::hmac::content_digest(doc.checks_text().as_bytes()),
        "plan_digest": client::hmac::content_digest(doc.plan.as_bytes()),
    })
}

/// Keeps a version's text in this clone, by its digests.
fn keep(p: &mut Plugin, doc: &Doc) -> Result<()> {
    let checks = doc.checks_text();
    p.ask(
        "kv-set",
        json!({ "key": format!("text:{}", client::hmac::content_digest(checks.as_bytes())), "value": checks }),
    )?;
    p.ask(
        "kv-set",
        json!({ "key": format!("text:{}", client::hmac::content_digest(doc.plan.as_bytes())), "value": doc.plan }),
    )?;
    Ok(())
}

/// A version's text, from this clone, checked against its digests.
fn text_of(p: &mut Plugin, d: &Json) -> Result<Option<Doc>> {
    let mut get = |digest: &str| -> Result<Option<String>> {
        let v = p.ask("kv-get", json!({ "key": format!("text:{digest}") }))?;
        Ok(v.as_str()
            .filter(|t| client::hmac::content_digest(t.as_bytes()) == digest)
            .map(str::to_string))
    };
    let (Some(checks), Some(plan)) = (
        get(s(d, "/body/checks_digest"))?,
        get(s(d, "/body/plan_digest"))?,
    ) else {
        return Ok(None);
    };
    Ok(Some(Doc {
        checks: criteria::parse(&checks)?,
        plan,
    }))
}

fn task(p: &Plugin, role: &str, issue: &str, input: String) -> Result<Task> {
    Ok(Task {
        role: role.into(),
        issue: issue.into(),
        prompt: roles::prompt(p, role)?,
        input,
    })
}

fn approved(answer: &str) -> bool {
    let t = answer.trim().trim_matches(|c: char| c == '*' || c == '.');
    t.eq_ignore_ascii_case("approved") || t.eq_ignore_ascii_case("approve")
}

/// Drafts an issue's checks and plan, and has the plan reviewed: what `intent draft` and a tracker's
/// intake run. Idempotent: a draft already on the ledger is kept, and reviews go on from the last
/// round recorded. Signs as it goes; answers what stands.
pub fn run(
    p: &mut Plugin,
    issue: &str,
    text: &str,
    description: &str,
    again: bool,
) -> Result<Json> {
    let cfg = p.config().clone();
    let have = drafts_of(p, issue)?;
    if have.is_empty() || again {
        let drafters = roles::runners(p, &cfg, "drafter")?;
        if drafters.is_empty() {
            p.say(format!(
                "flow: no agent does the drafter role ([session.role.drafter] agents): a person writes {issue}'s checks, then \
                 `ratchet intent ready {issue} --checks <file>`"
            ))?;
            return Ok(json!({ "issue": issue, "draft": Json::Null, "waits": "person" }));
        }
        // The checks the issue states itself, if it states any, are the drafter's floor.
        let floor = criteria::parse(description).unwrap_or_default();
        let mut made = None;
        let mut failures = Vec::new();
        for r in &drafters {
            let wait_key = format!("waiting:drafter:{issue}:{}", r.name());
            let resume = p
                .ask("kv-get", json!({ "key": wait_key }))?
                .as_str()
                .map(str::to_string);
            let t = task(p, "drafter", issue, text.to_string())?;
            let answer = roles::ask_all(p, &[(r.as_ref(), t, resume)]).pop();
            match answer {
                Some(Ok(Answer::Waiting(handle))) => {
                    p.ask("kv-set", json!({ "key": wait_key, "value": handle }))?;
                    p.say(format!("flow: {issue}: waiting on drafter `{}`", r.name()))?;
                    return Ok(json!({ "issue": issue, "draft": Json::Null, "waits": r.name() }));
                }
                Some(Ok(Answer::Ready(doc))) => {
                    p.ask("kv-set", json!({ "key": wait_key, "value": Json::Null }))?;
                    match parse_doc(&doc) {
                        Ok(d) => {
                            let weak = weakenings(&floor, &d.checks);
                            if weak.is_empty() {
                                made = Some((r.name().to_string(), d));
                                break;
                            }
                            failures.push(format!(
                                "`{}` weakened the issue's own checks: {}",
                                r.name(),
                                weak.join(", ")
                            ));
                        }
                        Err(e) => failures.push(format!("`{}`: {e}", r.name())),
                    }
                }
                Some(Err(e)) => failures.push(e.0),
                None => failures.push(format!("`{}` gave no answer", r.name())),
            }
        }
        let Some((agent, doc)) = made else {
            return Err(Error::new(format!(
                "no draft for {issue}: {}",
                failures.join("; ")
            )));
        };
        keep(p, &doc)?;
        let mut body = body_of(issue, "drafter", &agent, 0, &doc, &cfg);
        if let Some(o) = body.as_object_mut() {
            o.insert(
                "source".into(),
                json!(client::hmac::content_digest(text.as_bytes())),
            );
        }
        p.sign(vec![json!({ "kind": "flow.draft", "body": body })])?;
        p.say(format!(
            "flow: {issue}: `{agent}` drafted {} check(s) and a plan",
            doc.checks.len()
        ))?;
    }
    review(p, issue)?;
    let all = drafts_of(p, issue)?;
    let last = latest(&all)
        .cloned()
        .ok_or_else(|| Error::new(format!("no draft of {issue} on the ledger")))?;
    let doc = text_of(p, &last)?;
    Ok(json!({
        "issue": issue,
        "draft": s(&last, "/id"),
        "short": s(&last, "/short"),
        "checks": last.pointer("/body/checks").and_then(Json::as_array).map_or(0, Vec::len),
        "text": doc.map(|d| d.text()),
    }))
}

/// Plan review: rounds of the `plan-reviewer` role, at most `[flow.draft] review_rounds` (2), each
/// reviewer in turn on the version the last one left (`review_mode = "turn"`, the default) or all on
/// one version (`"parallel"`). A round in which nobody revised ends it. Each round is signed whole, so
/// a review cut short goes on from the last round recorded.
fn review(p: &mut Plugin, issue: &str) -> Result<()> {
    let cfg = p.config().clone();
    let reviewers = roles::runners(p, &cfg, "plan-reviewer")?;
    if reviewers.is_empty() {
        return Ok(());
    }
    let dcfg = cfg.get("draft").cloned().unwrap_or(json!({}));
    let max = dcfg
        .get("review_rounds")
        .and_then(Json::as_i64)
        .unwrap_or(2)
        .clamp(0, 16);
    let parallel = dcfg.get("review_mode").and_then(Json::as_str) == Some("parallel");
    loop {
        let drafts = drafts_of(p, issue)?;
        let ids: Vec<String> = drafts.iter().map(|d| s(d, "/id").to_string()).collect();
        let reviews: Vec<Json> = events(p, "flow.review")?
            .into_iter()
            .filter(|r| ids.iter().any(|i| i == s(r, "/body/draft")))
            .collect();
        let done = reviews
            .iter()
            .filter_map(|r| r.pointer("/body/round").and_then(Json::as_i64))
            .max()
            .unwrap_or(0);
        let last_revised = reviews.iter().any(|r| {
            r.pointer("/body/round").and_then(Json::as_i64) == Some(done)
                && s(r, "/body/outcome") == "revised"
        });
        if done >= max || (done > 0 && !last_revised) {
            return Ok(());
        }
        let Some(base) = latest(&drafts).cloned() else {
            return Ok(());
        };
        let Some(doc) = text_of(p, &base)? else {
            p.say(format!(
                "flow: {issue}: draft {}'s text isn't in this clone; its plan review goes on where it was drafted",
                s(&base, "/short")
            ))?;
            return Ok(());
        };
        let round = done + 1;
        let signed = if parallel {
            round_parallel(p, issue, &reviewers, &base, &doc, round)?
        } else {
            round_turn(p, issue, &reviewers, &base, &doc, round)?
        };
        if !signed {
            return Ok(());
        }
    }
}

/// How one answer stands against a version: approved, a revision that weakens nothing, or refused.
enum Verdict {
    Approved,
    Revised(Doc),
    Refused(Vec<String>),
    Failed(String),
}

fn verdict(answer: Result<Answer>, against: &Doc) -> Verdict {
    match answer {
        Ok(Answer::Ready(text)) if approved(&text) => Verdict::Approved,
        Ok(Answer::Ready(text)) => match parse_doc(&text) {
            Ok(d) if d == *against => Verdict::Approved,
            Ok(d) => {
                let weak = weakenings(&against.checks, &d.checks);
                if weak.is_empty() {
                    Verdict::Revised(d)
                } else {
                    Verdict::Refused(weak)
                }
            }
            Err(e) => Verdict::Failed(e.0),
        },
        Ok(Answer::Waiting(_)) => Verdict::Failed("a plan reviewer can't answer later yet".into()),
        Err(e) => Verdict::Failed(e.0),
    }
}

fn review_body(issue: &str, draft: &str, agent: &str, round: i64, outcome: &str) -> Json {
    json!({ "issue": issue, "draft": draft, "agent": agent, "round": round, "outcome": outcome })
}

fn say_verdict(p: &mut Plugin, issue: &str, agent: &str, v: &Verdict) -> Result<()> {
    let what = match v {
        Verdict::Approved => "approved".to_string(),
        Verdict::Revised(d) => format!("revised ({} check(s))", d.checks.len()),
        Verdict::Refused(w) => format!("refused, it weakened: {}", w.join(", ")),
        Verdict::Failed(e) => format!("failed: {e}"),
    };
    p.say(format!("flow: {issue}: plan reviewer `{agent}` {what}"))
}

/// One round with each reviewer in turn. Returns whether it signed anything.
fn round_turn(
    p: &mut Plugin,
    issue: &str,
    reviewers: &[Box<dyn Runner>],
    base: &Json,
    doc: &Doc,
    round: i64,
) -> Result<bool> {
    let cfg = p.config().clone();
    let mut drafts: Vec<Json> = Vec::new();
    let mut current_id = s(base, "/id").to_string();
    let mut current = doc.clone();
    for r in reviewers {
        let t = task(p, "plan-reviewer", issue, current.text())?;
        let answer = roles::ask_all(p, &[(r.as_ref(), t, None)])
            .pop()
            .unwrap_or_else(|| Err(Error::new("no answer")));
        let v = verdict(answer, &current);
        say_verdict(p, issue, r.name(), &v)?;
        let mut body = review_body(issue, &current_id, r.name(), round, "approved");
        match v {
            Verdict::Approved => {}
            Verdict::Revised(d) => {
                let mut checks = current.checks.clone();
                if let Err(e) = fold(&mut checks, &d.checks) {
                    set(&mut body, "outcome", json!("refused"));
                    set(&mut body, "weakened", json!([e]));
                } else {
                    let next = Doc {
                        checks,
                        plan: d.plan,
                    };
                    keep(p, &next)?;
                    let mut db = body_of(issue, "plan-reviewer", r.name(), round, &next, &cfg);
                    set(&mut db, "previous", json!(current_id));
                    let n = drafts.len();
                    drafts.push(json!({ "kind": "flow.draft", "body": db }));
                    set(&mut body, "outcome", json!("revised"));
                    set(&mut body, "revision", json!(format!("$draft:{n}")));
                    current_id = format!("$draft:{n}");
                    current = next;
                }
            }
            Verdict::Refused(w) => {
                set(&mut body, "outcome", json!("refused"));
                set(&mut body, "weakened", json!(w));
            }
            Verdict::Failed(_) => set(&mut body, "outcome", json!("failed")),
        }
        drafts.push(json!({ "kind": "flow.review", "body": body }));
    }
    p.sign(drafts)?;
    Ok(true)
}

/// One round with every reviewer on the same version: the revisions that weaken nothing are folded
/// into one new version, in the reviewers' order.
fn round_parallel(
    p: &mut Plugin,
    issue: &str,
    reviewers: &[Box<dyn Runner>],
    base: &Json,
    doc: &Doc,
    round: i64,
) -> Result<bool> {
    let cfg = p.config().clone();
    let mut jobs = Vec::new();
    for r in reviewers {
        jobs.push((
            r.as_ref(),
            task(p, "plan-reviewer", issue, doc.text())?,
            None,
        ));
    }
    let answers = roles::ask_all(p, &jobs);
    let base_id = s(base, "/id").to_string();
    let mut folded = doc.checks.clone();
    let mut plan = doc.plan.clone();
    let mut revisers: Vec<String> = Vec::new();
    let mut reviews: Vec<Json> = Vec::new();
    for (r, answer) in reviewers.iter().zip(answers) {
        let v = verdict(answer, doc);
        say_verdict(p, issue, r.name(), &v)?;
        let mut body = review_body(issue, &base_id, r.name(), round, "approved");
        match v {
            Verdict::Approved => {}
            Verdict::Revised(d) => match fold(&mut folded, &d.checks) {
                Ok(()) => {
                    if d.plan != doc.plan {
                        plan = d.plan;
                    }
                    set(&mut body, "outcome", json!("revised"));
                    revisers.push(r.name().to_string());
                }
                Err(e) => {
                    set(&mut body, "outcome", json!("refused"));
                    set(&mut body, "weakened", json!([e]));
                }
            },
            Verdict::Refused(w) => {
                set(&mut body, "outcome", json!("refused"));
                set(&mut body, "weakened", json!(w));
            }
            Verdict::Failed(_) => set(&mut body, "outcome", json!("failed")),
        }
        reviews.push(body);
    }
    let mut drafts: Vec<Json> = Vec::new();
    if !revisers.is_empty() {
        let next = Doc {
            checks: folded,
            plan,
        };
        keep(p, &next)?;
        let mut db = body_of(
            issue,
            "plan-reviewer",
            &revisers.join("+"),
            round,
            &next,
            &cfg,
        );
        set(&mut db, "previous", json!(base_id));
        drafts.push(json!({ "kind": "flow.draft", "body": db }));
    }
    for mut b in reviews {
        if s(&b, "/outcome") == "revised" {
            set(&mut b, "revision", json!("$draft:0"));
        }
        drafts.push(json!({ "kind": "flow.review", "body": b }));
    }
    p.sign(drafts)?;
    Ok(true)
}

/// What a freeze takes from a draft: the checks text, the draft's id, and the checks the member dropped
/// or edited.
pub struct Freeze {
    /// The draft's issue.
    pub issue: String,
    /// The draft's id.
    pub draft: String,
    /// The checks to freeze, as a checks file.
    pub text: String,
    /// Ids of the draft's checks the member dropped or edited.
    pub dropped: Vec<String>,
}

/// Finds a draft by id (or a prefix of one), or `latest` of an issue.
pub fn find(p: &mut Plugin, given: &str, issue: Option<&str>) -> Result<Json> {
    let all = events(p, "flow.draft")?;
    if given == "latest" {
        let issue = issue.ok_or_else(|| Error::new("`latest` needs the issue"))?;
        let mine: Vec<Json> = all
            .into_iter()
            .filter(|d| s(d, "/body/issue") == issue)
            .collect();
        return latest(&mine)
            .cloned()
            .ok_or_else(|| Error::new(format!("no draft of {issue}")));
    }
    let lower = given.to_ascii_lowercase();
    let hits: Vec<&Json> = all
        .iter()
        .filter(|e| {
            s(e, "/id") == lower
                || s(e, "/short").starts_with(&lower)
                || s(e, "/id").get(2..).is_some_and(|h| h.starts_with(&lower))
        })
        .collect();
    match hits.as_slice() {
        [one] => Ok((*one).clone()),
        _ => Err(Error::new(format!("`{given}` names {} drafts", hits.len()))),
    }
}

/// The checks a freeze of a draft takes. With `--checks <file>`, the member's own: a file the same as
/// the draft's checks is the draft, and one that drops or edits a check of it freezes only with
/// `--allow-removal`, the member in charge saying so. Without, the draft's text from this clone.
pub fn for_freeze(
    p: &mut Plugin,
    given: &str,
    issue: Option<&str>,
    opts: &BTreeMap<String, String>,
) -> Result<Freeze> {
    let d = find(p, given, issue)?;
    let issue_of = s(&d, "/body/issue").to_string();
    if let Some(i) = issue
        && i != issue_of
    {
        return Err(Error::new(format!(
            "draft {} is {issue_of}'s, not {i}'s",
            s(&d, "/short")
        )));
    }
    let draft_text = text_of(p, &d)?.map(|doc| doc.checks_text());
    let text = match opts.get("checks") {
        Some(path) => {
            let full = std::path::Path::new(path);
            let full = if full.is_relative() && !full.exists() {
                std::path::Path::new(p.field("repo").unwrap_or(".")).join(full)
            } else {
                full.to_path_buf()
            };
            let raw = std::fs::read_to_string(&full)
                .map_err(|e| Error::new(format!("can't read the checks at {path}: {e}")))?;
            Doc {
                checks: criteria::parse(&raw)?,
                plan: String::new(),
            }
            .checks_text()
        }
        None => draft_text.clone().ok_or_else(|| {
            Error::new(format!(
                "draft {}'s text isn't in this clone: pass --checks <file> with its checks, as the issue's draft comment has them",
                s(&d, "/short")
            ))
        })?,
    };
    let checks = criteria::parse(&text)?;
    let dropped = changed_from(&d, draft_text.as_deref(), &checks)?;
    if !dropped.is_empty() && !opts.contains_key("allow-removal") {
        return Err(Error::new(format!(
            "these checks drop or edit draft {}'s {}: pass --allow-removal to freeze them so",
            s(&d, "/short"),
            dropped.join(", ")
        )));
    }
    Ok(Freeze {
        issue: issue_of,
        draft: s(&d, "/id").to_string(),
        text,
        dropped,
    })
}

/// The draft's checks that `checks` drops or edits: by id and the digest the draft holds, or, where
/// this clone has the draft's text, by the same rule a review is held to.
fn changed_from(d: &Json, draft_text: Option<&str>, checks: &[Check]) -> Result<Vec<String>> {
    if let Some(t) = draft_text {
        let before = criteria::parse(t)?;
        let mut ids: Vec<String> = Vec::new();
        for b in &before {
            if !weakenings(std::slice::from_ref(b), checks).is_empty() {
                ids.push(b.id.clone());
            }
        }
        return Ok(ids);
    }
    let mut ids = Vec::new();
    for c in d
        .pointer("/body/checks")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let id = s(&c, "/id");
        let same = checks.iter().any(|x| {
            x.id == id && client::hmac::content_digest(x.text.as_bytes()) == s(&c, "/statement")
        });
        if !same {
            ids.push(id.to_string());
        }
    }
    Ok(ids)
}

/// `intent draft <ISSUE> [--text FILE] [--again]`: drafts an issue's checks and plan with the configured
/// drafter, then has the plan reviewed. The issue's text comes from the tracker (`linear`'s
/// `issue-text` query), or from a file.
pub fn draft_cmd(
    p: &mut Plugin,
    issue: Option<&String>,
    opts: &BTreeMap<String, String>,
) -> Result<Json> {
    let issue = issue
        .ok_or_else(|| Error::new("intent draft <ISSUE> [--text FILE]"))?
        .to_ascii_uppercase();
    let (text, description) = match opts.get("text") {
        Some(path) => {
            let t = std::fs::read_to_string(path)
                .map_err(|e| Error::new(format!("can't read {path}: {e}")))?;
            (t.clone(), t)
        }
        None => {
            let from = p
                .config()
                .pointer("/draft/tracker")
                .and_then(Json::as_str)
                .unwrap_or("linear")
                .to_string();
            let r = p.ask(
                "query",
                json!({ "plugin": from, "method": "issue-text", "params": { "key": issue } }),
            )?;
            if r.is_null() {
                return Err(Error::new(format!(
                    "`{from}` doesn't answer for {issue}: pass --text <file>"
                )));
            }
            (
                s(&r, "/text").to_string(),
                s(&r, "/description").to_string(),
            )
        }
    };
    run(p, &issue, &text, &description, opts.contains_key("again"))
}

/// `intent drafts [<ISSUE>]`: each issue's drafts and their reviews.
pub fn list(p: &mut Plugin, issue: Option<&String>) -> Result<Json> {
    let want = issue.map(|i| i.to_ascii_uppercase());
    let drafts = events(p, "flow.draft")?;
    let reviews = events(p, "flow.review")?;
    let intents = events(p, "intent")?;
    let mut shown = 0;
    for d in &drafts {
        let i = s(d, "/body/issue");
        if want.as_deref().is_some_and(|w| w != i) {
            continue;
        }
        let frozen = intents.iter().any(|e| s(e, "/body/draft") == s(d, "/id"));
        p.say(format!(
            "draft {} of {i}: {} check(s), {} `{}`, round {}{}{}",
            s(d, "/short"),
            d.pointer("/body/checks")
                .and_then(Json::as_array)
                .map_or(0, Vec::len),
            s(d, "/body/role"),
            s(d, "/body/agent"),
            d.pointer("/body/round").and_then(Json::as_i64).unwrap_or(0),
            if s(d, "/body/previous").is_empty() {
                String::new()
            } else {
                format!(
                    ", revising {}",
                    s(d, "/body/previous").get(2..12).unwrap_or("")
                )
            },
            if frozen { ", frozen" } else { "" }
        ))?;
        for r in reviews
            .iter()
            .filter(|r| s(r, "/body/draft") == s(d, "/id"))
        {
            p.say(format!(
                "  round {}: `{}` {}{}",
                r.pointer("/body/round").and_then(Json::as_i64).unwrap_or(0),
                s(r, "/body/agent"),
                s(r, "/body/outcome"),
                r.pointer("/body/weakened")
                    .and_then(Json::as_array)
                    .filter(|a| !a.is_empty())
                    .map(|a| format!(
                        " ({})",
                        a.iter()
                            .filter_map(Json::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                    .unwrap_or_default()
            ))?;
        }
        shown += 1;
    }
    if shown == 0 {
        p.say("no drafts")?;
    }
    Ok(json!({ "drafts": shown }))
}

/// `intent accept <draft> --agent <key> [--names P] [--events N] [--checks FILE] [--allow-removal]`:
/// freezes a draft's checks into an intent, as `intent ready <its issue> --draft <draft>` does.
pub fn accept(
    p: &mut Plugin,
    given: Option<&String>,
    opts: &BTreeMap<String, String>,
) -> Result<Json> {
    let given = given.ok_or_else(|| Error::new("intent accept <draft> --agent <key>"))?;
    let d = find(p, given, None)?;
    let issue = s(&d, "/body/issue").to_string();
    let mut opts = opts.clone();
    opts.insert("draft".into(), s(&d, "/id").to_string());
    crate::ready(p, Some(&issue), &opts)
}

/// The query `accept`, for a tracker's plugin mirroring an approval made there, on the approving
/// member's own machine: `{ draft, agent, names?, events? }`. Signs, as a command would.
pub fn accept_query(p: &mut Plugin) -> Result<Json> {
    let params = p.request.get("params").cloned().unwrap_or(json!({}));
    let mut opts = BTreeMap::new();
    for k in ["agent", "names", "events"] {
        if let Some(v) = params.get(k) {
            let v = v.as_str().map_or_else(|| v.to_string(), str::to_string);
            opts.insert(k.to_string(), v);
        }
    }
    let given = s(&params, "/draft").to_string();
    let out = accept(p, Some(&given), &opts)?;
    let drafts = out
        .get("drafts")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let signed = p.sign(drafts)?;
    Ok(json!({ "signed": signed }))
}

/// The query `draft`, for a tracker's intake: `{ issue, text, description, again? }`.
pub fn draft_query(p: &mut Plugin) -> Result<Json> {
    let params = p.request.get("params").cloned().unwrap_or(json!({}));
    let issue = s(&params, "/issue").to_ascii_uppercase();
    if issue.is_empty() {
        return Err(Error::new("draft: which issue?"));
    }
    run(
        p,
        &issue,
        s(&params, "/text"),
        s(&params, "/description"),
        params.get("again").and_then(Json::as_bool) == Some(true),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    const DOC: &str = "# Acceptance checks\n\n\
        - **C1** (unit test) Logging in works, run: `cargo test login`\n\
        - **C2** (inspection) The page reads well\n\n\
        ## Plan\n\n1. Fix it.\n2. Test it.\n";

    #[test]
    fn a_document_is_checks_then_a_plan() {
        let d = parse_doc(DOC).unwrap();
        assert_eq!(d.checks.len(), 2);
        assert_eq!(d.plan, "1. Fix it.\n2. Test it.");
        assert_eq!(parse_doc(&d.text()).unwrap(), d);
        assert_eq!(criteria::parse(&d.checks_text()).unwrap(), d.checks);
        assert!(parse_doc("# Plan\n\nonly a plan").is_err());
    }

    #[test]
    fn a_review_may_add_and_tighten_but_never_weaken() {
        let before = parse_doc(DOC).unwrap().checks;
        let added = criteria::parse(
            "- **C1** (unit test) Logging in works, run: `cargo test login`, and on 2.3\n\
             - **C2** (inspection) The page reads well\n- **C3** (unit test) Logging out works\n",
        )
        .unwrap();
        assert!(weakenings(&before, &added).is_empty());
        let dropped =
            criteria::parse("- **C1** (unit test) Logging in works, run: `cargo test login`\n")
                .unwrap();
        assert_eq!(weakenings(&before, &dropped), ["C2 dropped"]);
        let edited = criteria::parse(
            "- **C1** (unit test) Logging in mostly works, run: `cargo test login`\n- **C2** (inspection) The page reads well\n",
        )
        .unwrap();
        assert_eq!(
            weakenings(&before, &edited),
            ["C1 edited, not only added to"]
        );
        let retagged = criteria::parse(
            "- **C1** (inspection) Logging in works, run: `cargo test login`\n- **C2** (inspection) The page reads well\n",
        )
        .unwrap();
        assert_eq!(weakenings(&before, &retagged).len(), 1);
    }

    #[test]
    fn parallel_revisions_fold_or_conflict() {
        let mut v = parse_doc(DOC).unwrap().checks;
        let a = criteria::parse(
            "- **C1** (unit test) Logging in works, run: `cargo test login`, fast\n- **C3** x\n",
        )
        .unwrap();
        let b = criteria::parse("- **C4** y\n").unwrap();
        fold(&mut v, &a).unwrap();
        fold(&mut v, &b).unwrap();
        assert_eq!(
            v.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["C1", "C2", "C3", "C4"]
        );
        assert!(v[0].text.ends_with("fast"));
        let other = criteria::parse(
            "- **C1** (unit test) Logging in works, run: `cargo test login`, slow\n",
        )
        .unwrap();
        assert!(fold(&mut v, &other).is_err());
        assert!(approved(" APPROVED.\n"));
        assert!(!approved("approved, but"));
    }
}
