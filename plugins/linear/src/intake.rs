//! Intake: from a groomed Linear issue to a draft of its acceptance checks and plan, which a member then
//! freezes. `ratchet linear intake --once` makes one pass; without `--once` it keeps passing every
//! `interval` seconds; `ratchet serve` runs it as the work action `intake` (`[serve.work] intake = 1`,
//! `[work.run] intake = ["ratchet", "linear", "intake", "--issue", "{issue}"]`).
//!
//! A pass:
//!
//! 1. **Finds** candidates by `[linear.intake]`'s query: labels (every one), an assignee rule (`me`,
//!    `unassigned`, `any`), state types, a team, a project; and passes over each issue an open issue
//!    blocks, by Linear's relations. Starts this member left half done come first.
//! 2. **Claims** one on the ledger (`work.claim`, through `ratchet-work`), so two machines never both
//!    start it, then **starts** it: moves it to the started state, assigns it if asked, and posts the
//!    "picked up" comment. Each step looks first, so a start cut short is finished, not redone.
//! 3. **Drafts**: renders the issue for the `drafter` role and has `ratchet-flow` draft and review it
//!    (`flow.draft`, `flow.review`; nothing is frozen), then posts the draft as a comment.
//! 4. **Mirrors approvals**, if `[linear.intake.approve]` is set: a comment (or a reaction) on an issue
//!    this member owns, by this member's own Linear user, naming the latest draft, freezes it, signed
//!    by this machine's key, as `intent accept` would.

use crate::{Linear, issues, key, render};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use ratchet_http::Http;
use ratchet_work::Standing;
use serde_json::{Value as Json, json};

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn cfg(p: &Plugin) -> Json {
    p.config().get("intake").cloned().unwrap_or(json!({}))
}

fn list(v: Option<&Json>) -> Vec<String> {
    match v {
        Some(Json::String(one)) => vec![one.clone()],
        Some(Json::Array(a)) => a
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

/// The Linear filter `[linear.intake]` describes.
pub fn filter(c: &Json) -> Result<Json> {
    let mut and: Vec<Json> = Vec::new();
    let labels = list(c.get("labels"));
    for l in &labels {
        and.push(json!({ "labels": { "some": { "name": { "eq": l } } } }));
    }
    let types = {
        let t = list(c.get("state_types"));
        if t.is_empty() {
            vec!["unstarted".to_string()]
        } else {
            t
        }
    };
    and.push(json!({ "state": { "type": { "in": types } } }));
    let team = c.get("team").and_then(Json::as_str);
    if let Some(t) = team {
        and.push(json!({ "team": { "key": { "eq": t } } }));
    }
    let project = c.get("project").and_then(Json::as_str);
    if let Some(pr) = project {
        and.push(json!({ "project": { "name": { "eq": pr } } }));
    }
    match c.get("assignee").and_then(Json::as_str).unwrap_or("me") {
        "me" => and.push(json!({ "assignee": { "isMe": { "eq": true } } })),
        "unassigned" => and.push(json!({ "assignee": { "null": true } })),
        "any" => {
            if labels.is_empty() && team.is_none() && project.is_none() {
                return Err(Error::new(
                    "[linear.intake] assignee = \"any\" needs labels, a team or a project, or it takes every issue",
                ));
            }
        }
        other => {
            return Err(Error::new(format!(
                "[linear.intake] assignee is \"me\", \"unassigned\" or \"any\", not \"{other}\""
            )));
        }
    }
    Ok(json!({ "and": and }))
}

fn rank(issue: &Json) -> (i64, String, String) {
    let pr = issue.get("priority").and_then(Json::as_i64).unwrap_or(0);
    (
        if pr <= 0 { 5 } else { pr },
        s(issue, "/createdAt").to_string(),
        s(issue, "/identifier").to_string(),
    )
}

/// Candidates, most urgent and oldest first, each with the open issues blocking it.
fn discover(p: &Plugin, l: &Linear) -> Result<Vec<(Json, Vec<String>)>> {
    let c = cfg(p);
    let f = filter(&c)?;
    let first = c
        .get("limit")
        .and_then(Json::as_i64)
        .unwrap_or(50)
        .clamp(1, 250);
    let mut found = issues::search(l, &f, first)?;
    found.sort_by_key(rank);
    Ok(found
        .into_iter()
        .map(|i| {
            let b = issues::blockers(&i);
            (i, b)
        })
        .collect())
}

/// What a pass may start: starts this member left half done, then unblocked candidates.
fn offered(p: &mut Plugin, l: &Linear) -> Result<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = ratchet_work::unfinished(p, "intake")?
        .into_iter()
        .map(|k| (k, String::new()))
        .collect();
    for (i, blocked) in discover(p, l)? {
        let k = s(&i, "/identifier").to_string();
        if blocked.is_empty() && !out.iter().any(|(x, _)| *x == k) {
            out.push((k, s(&i, "/title").to_string()));
        }
    }
    Ok(out)
}

/// The query `intake`, for `ratchet-work`: `{ items: [{ issue, title }] }`; none without a key.
pub fn query_intake(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    if !key::configured(p) || p.config().get("intake").is_none() {
        return Ok(json!({ "items": [] }));
    }
    let l = crate::linear(p, http)?;
    let items: Vec<Json> = offered(p, &l)?
        .into_iter()
        .map(|(issue, title)| json!({ "issue": issue, "title": title }))
        .collect();
    Ok(json!({ "items": items }))
}

/// The query `issue-text`, for `ratchet-flow`'s `intent draft`: `{ key }` to `{ text, description,
/// title, owner }`.
pub fn query_issue_text(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    if !key::configured(p) {
        return Ok(Json::Null);
    }
    let k = p
        .request
        .pointer("/params/key")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let l = crate::linear(p, http)?;
    let Some(issue) = issues::full(&l, &k)? else {
        return Ok(Json::Null);
    };
    let users = key::local(p)?.get("users").cloned().unwrap_or(json!({}));
    Ok(json!({
        "text": render::issue_text(&issue, &users),
        "description": s(&issue, "/description"),
        "title": s(&issue, "/title"),
        "owner": render::owner(&issue).and_then(|u| render::login(u, &users)),
    }))
}

fn machine(p: &Plugin) -> String {
    let raw = p
        .var("RATCHET_MACHINE")
        .or_else(|| p.var("HOSTNAME"))
        .or_else(|| p.var("COMPUTERNAME"))
        .unwrap_or("this machine");
    raw.chars().take(64).collect()
}

fn fill(template: &str, fields: &[(&str, &str)]) -> String {
    fields.iter().fold(template.to_string(), |t, (k, v)| {
        t.replace(&format!("{{{k}}}"), v)
    })
}

const PICKED_UP: &str = "Picked up by Ratchet for `{seat}` on {machine}: drafting acceptance checks and a plan. \
Nothing is frozen until a member accepts them.";

const DRAFTED: &str = "**Ratchet draft `{draft}`** for {issue}: acceptance checks and a plan, not frozen. A member \
freezes them with `ratchet intent accept {draft}`{approve}.";

/// Starts an issue and drafts it. Each step looks first, so running it again finishes what was cut
/// short and redoes nothing.
/// Starts an issue and has it drafted. `true` when its drafter will answer later.
fn take(p: &mut Plugin, l: &Linear, issue_key: &str) -> Result<bool> {
    let c = cfg(p);
    let issue = issues::full(l, issue_key)?
        .ok_or_else(|| Error::new(format!("{issue_key}: no such issue in Linear")))?;
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let seat = s(&me, "/seat").to_string();
    let state_type = s(&issue, "/state/type").to_string();
    if issues::FINISHED.contains(&state_type.as_str()) {
        return Err(Error::new(format!(
            "{issue_key} is {}: not started",
            s(&issue, "/state/name")
        )));
    }
    let mut did: Vec<String> = Vec::new();
    if state_type != "started" {
        let named = c.get("started_state").and_then(Json::as_str);
        let (id, name) = issues::started_state(&issue, named).ok_or_else(|| {
            Error::new(format!(
                "{issue_key}: its team has no state {}",
                named.map_or_else(|| "of type started".to_string(), |n| format!("`{n}`"))
            ))
        })?;
        issues::move_to(l, &issue, &id)?;
        did.push(format!("moved to {name}"));
    }
    if c.get("assign").and_then(Json::as_bool) == Some(true)
        && issue.get("assignee").is_none_or(Json::is_null)
    {
        let viewer = issues::viewer(l)?;
        issues::assign(l, &issue, &viewer)?;
        did.push("assigned".into());
    }
    let m = machine(p);
    let picked = fill(
        c.get("picked_up")
            .and_then(Json::as_str)
            .unwrap_or(PICKED_UP),
        &[("issue", issue_key), ("seat", &seat), ("machine", &m)],
    );
    let marker = format!("ratchet-intake:{issue_key}");
    if issues::marked(&issue, &marker).is_none() {
        issues::ensure_comment(l, &issue, &marker, &picked)?;
        did.push("picked-up comment posted".into());
    }
    p.say(format!(
        "linear: {issue_key} started{}",
        if did.is_empty() {
            " already".to_string()
        } else {
            format!(": {}", did.join(", "))
        }
    ))?;
    let users = key::local(p)?.get("users").cloned().unwrap_or(json!({}));
    let text = render::issue_text(&issue, &users);
    let drafted = p.ask(
        "query",
        json!({ "plugin": "flow", "method": "draft", "params": {
            "issue": issue_key, "text": text, "description": s(&issue, "/description") } }),
    )?;
    if drafted.is_null() {
        p.say("linear: ratchet-flow isn't installed, so nothing drafts the checks")?;
        return Ok(false);
    }
    // A drafter that answers later: the issue waits on it, and isn't done.
    if drafted
        .get("waits")
        .and_then(Json::as_str)
        .is_some_and(|w| w != "person")
    {
        return Ok(true);
    }
    let short = s(&drafted, "/short").to_string();
    if let Some(doc) = drafted.get("text").and_then(Json::as_str)
        && !short.is_empty()
        && c.get("post_draft").and_then(Json::as_bool) != Some(false)
    {
        let approve = c
            .pointer("/approve/comment")
            .and_then(Json::as_str)
            .map(|cmd| format!(", or its owner by commenting `{cmd} {short}`"))
            .unwrap_or_default();
        let head = fill(
            c.get("draft_comment")
                .and_then(Json::as_str)
                .unwrap_or(DRAFTED),
            &[
                ("issue", issue_key),
                ("draft", &short),
                ("approve", &approve),
            ],
        );
        let marker = format!("ratchet-draft:{short}");
        let did = issues::ensure_comment(l, &issue, &marker, &format!("{head}\n\n{doc}"))?;
        p.say(format!("linear: {issue_key}: draft {short} comment {did}"))?;
    }
    Ok(false)
}

/// Freezes the latest draft of each issue this member owns whose owner approved it in Linear, as this
/// member, on this machine. Returns how many it froze.
fn mirror(p: &mut Plugin, l: &Linear) -> Result<usize> {
    let c = cfg(p);
    let Some(approve) = c.get("approve").filter(|a| a.is_object()).cloned() else {
        return Ok(0);
    };
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let drafts = p
        .ask("events", json!({ "kind": "flow.draft", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let intents = p
        .ask("events", json!({ "kind": "intent", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut issues_left: Vec<String> = Vec::new();
    for d in &drafts {
        let i = s(d, "/body/issue").to_string();
        let frozen = intents.iter().any(|e| s(e, "/body/issue") == i);
        if s(d, "/seat") == s(&me, "/seat") && !frozen && !issues_left.contains(&i) {
            issues_left.push(i);
        }
    }
    if issues_left.is_empty() {
        return Ok(0);
    }
    let local = key::local(p)?;
    let Some(agent) = local
        .get("agent")
        .and_then(Json::as_str)
        .map(str::to_string)
    else {
        p.say("linear: approvals in Linear aren't mirrored: set `agent` (the agent's public key) in your local file")?;
        return Ok(0);
    };
    let viewer = issues::viewer(l)?;
    let mut froze = 0;
    for i in issues_left {
        let Some(issue) = issues::full(l, &i)? else {
            continue;
        };
        // Only the owner's approval, and only on the owner's machine.
        if s(&issue, "/assignee/id") != viewer || viewer.is_empty() {
            continue;
        }
        let mine: Vec<&Json> = drafts.iter().filter(|d| s(d, "/body/issue") == i).collect();
        let Some(latest) = mine
            .iter()
            .rev()
            .find(|d| !mine.iter().any(|x| s(x, "/body/previous") == s(d, "/id")))
        else {
            continue;
        };
        let short = s(latest, "/short").to_string();
        if !approved(&issue, &approve, &viewer, &short) {
            continue;
        }
        let mut params = json!({ "draft": s(latest, "/id"), "agent": agent });
        for k in ["names", "events"] {
            if let (Some(v), Some(o)) = (approve.get(k), params.as_object_mut()) {
                o.insert(k.into(), v.clone());
            }
        }
        p.say(format!(
            "linear: {i}: its owner approved draft {short} in Linear; freezing it as {}",
            s(&me, "/seat")
        ))?;
        p.ask(
            "query",
            json!({ "plugin": "flow", "method": "accept", "params": params }),
        )?;
        froze += 1;
    }
    Ok(froze)
}

/// Whether the viewer approved a draft: a comment of theirs that is the configured command and the
/// draft's short id, or their configured reaction on the draft's comment.
pub fn approved(issue: &Json, approve: &Json, viewer: &str, short: &str) -> bool {
    let comments: Vec<&Json> = issue
        .pointer("/comments/nodes")
        .and_then(Json::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    if let Some(cmd) = approve.get("comment").and_then(Json::as_str) {
        let want = format!("{cmd} {short}");
        if comments
            .iter()
            .any(|c| s(c, "/user/id") == viewer && s(c, "/body").trim() == want)
        {
            return true;
        }
    }
    if let Some(emoji) = approve.get("reaction").and_then(Json::as_str) {
        let marker = format!("ratchet-draft:{short}");
        return comments
            .iter()
            .filter(|c| s(c, "/body").contains(&marker))
            .any(|c| {
                c.get("reactions")
                    .and_then(Json::as_array)
                    .is_some_and(|r| {
                        r.iter()
                            .any(|x| s(x, "/emoji") == emoji && s(x, "/user/id") == viewer)
                    })
            });
    }
    false
}

/// The status `linear intake --issue` exits with when its drafter answers later: `EX_TEMPFAIL`, which
/// `ratchet work run` records as `waiting` (its `[work] waiting_exit` by default).
const WAITING: u64 = 75;

/// Starts one issue under a claim this run holds, or one `ratchet-work` holds for it
/// (`RATCHET_WORK_CLAIM`), and ends a claim of its own: done, waiting (its drafter answers later), or
/// failed. `None` when it took nothing; `Some(true)` when the issue waits on its drafter.
fn take_claimed(p: &mut Plugin, l: &Linear, issue: &str) -> Result<Option<bool>> {
    let by_work = p.var("RATCHET_WORK_CLAIM").is_some();
    let key = format!("intake {issue}");
    let claim = if by_work {
        None
    } else {
        match ratchet_work::standing(p, &key)? {
            Standing::Free => {}
            Standing::Held(mine) => {
                p.say(format!(
                    "linear: {issue} is held by {}",
                    if mine {
                        "another run of this member's"
                    } else {
                        "another machine"
                    }
                ))?;
                return Ok(None);
            }
            Standing::Closed => {
                p.say(format!("linear: {issue} was taken in already"))?;
                return Ok(None);
            }
            Standing::Waiting(mine) => {
                p.say(format!(
                    "linear: {issue} waits on {} drafter",
                    if mine {
                        "its; it is asked again later"
                    } else {
                        "another machine's"
                    }
                ))?;
                return Ok(None);
            }
        }
        match ratchet_work::claim_item(p, &key, "intake", issue)? {
            Ok(id) => Some(id),
            Err(_) => return Ok(None),
        }
    };
    match take(p, l, issue) {
        Ok(waiting) => {
            if let Some(id) = &claim {
                ratchet_work::end_claim(p, id, if waiting { "waiting" } else { "done" })?;
            }
            Ok(Some(waiting))
        }
        Err(e) => {
            if let Some(id) = &claim {
                ratchet_work::end_claim(p, id, "failed")?;
            }
            Err(e)
        }
    }
}

fn pass(p: &mut Plugin, l: &Linear) -> Result<usize> {
    let per = cfg(p)
        .get("per_pass")
        .and_then(Json::as_u64)
        .unwrap_or(1)
        .clamp(1, 50);
    let froze = mirror(p, l)?;
    let mut started = 0u64;
    for (issue, _) in offered(p, l)? {
        if started >= per {
            break;
        }
        if take_claimed(p, l, &issue)?.is_some() {
            started += 1;
        }
    }
    if started == 0 && froze == 0 {
        p.say("linear: nothing to take in")?;
    }
    Ok(usize::try_from(started).unwrap_or(0))
}

/// `linear intake [--once] [--issue KEY] [--dry-run]`.
pub fn command(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    let (_, opts) = plugin::flags(&p.args(), &["once", "dry-run"]);
    if p.config().get("intake").is_none() {
        return Err(Error::new(
            "set [linear.intake]: the query that finds issues to take in",
        ));
    }
    let l = crate::linear(p, http)?;
    if opts.contains_key("dry-run") {
        let found = discover(p, &l)?;
        for (i, blocked) in &found {
            p.say(format!(
                "{}  {}{}",
                s(i, "/identifier"),
                s(i, "/title"),
                if blocked.is_empty() {
                    String::new()
                } else {
                    format!("  (blocked by {})", blocked.join(", "))
                }
            ))?;
        }
        if found.is_empty() {
            p.say("linear: no issue matches [linear.intake]")?;
        }
        return Ok(json!({ "candidates": found.len() }));
    }
    if let Some(issue) = opts.get("issue") {
        let issue = issue.to_ascii_uppercase();
        let took = take_claimed(p, &l, &issue)?;
        return Ok(match took {
            Some(true) => json!({ "started": 1, "waiting": true, "exit_status": WAITING }),
            other => json!({ "started": usize::from(other.is_some()) }),
        });
    }
    if opts.contains_key("once") {
        let n = pass(p, &l)?;
        return Ok(json!({ "started": n }));
    }
    let every = cfg(p)
        .get("interval")
        .and_then(Json::as_u64)
        .unwrap_or(300)
        .clamp(10, 86400);
    loop {
        pass(p, &l)?;
        p.say(format!("linear: next intake pass in {every} s"))?;
        let mut left = every;
        while left > 0 {
            let step = left.min(60);
            std::thread::sleep(std::time::Duration::from_secs(step));
            left -= step;
            p.say("linear: waiting for the next intake pass")?;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn the_query_comes_from_config() {
        let f =
            filter(&json!({ "labels": ["ready"], "team": "T", "assignee": "unassigned" })).unwrap();
        let and = f["and"].as_array().unwrap();
        assert_eq!(
            and[0],
            json!({ "labels": { "some": { "name": { "eq": "ready" } } } })
        );
        assert_eq!(
            and[1],
            json!({ "state": { "type": { "in": ["unstarted"] } } })
        );
        assert_eq!(and[2], json!({ "team": { "key": { "eq": "T" } } }));
        assert_eq!(and[3], json!({ "assignee": { "null": true } }));
        let me = filter(&json!({})).unwrap();
        assert!(me.to_string().contains("isMe"));
        assert!(filter(&json!({ "assignee": "any" })).is_err());
        assert!(filter(&json!({ "assignee": "someone" })).is_err());
    }

    #[test]
    fn only_the_viewers_own_approval_naming_the_draft_counts() {
        let issue = json!({ "comments": { "nodes": [
            { "body": "/ok 1a2b3c4d5e", "user": { "id": "other" } },
            { "body": "/ok 0000000000", "user": { "id": "me" } },
            { "body": "draft\n\nratchet-draft:1a2b3c4d5e", "user": { "id": "me" },
              "reactions": [{ "emoji": "yes", "user": { "id": "other" } }] }
        ] } });
        let by_comment = json!({ "comment": "/ok" });
        assert!(!approved(&issue, &by_comment, "me", "1a2b3c4d5e"));
        let mut mine = issue.clone();
        mine["comments"]["nodes"][1]["body"] = json!("/ok 1a2b3c4d5e");
        assert!(approved(&mine, &by_comment, "me", "1a2b3c4d5e"));
        let by_reaction = json!({ "reaction": "yes" });
        assert!(!approved(&issue, &by_reaction, "me", "1a2b3c4d5e"));
        assert!(approved(&issue, &by_reaction, "other", "1a2b3c4d5e"));
    }
}
