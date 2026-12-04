//! Review threads: a finding's thread resolved once the ledger shows it fixed (`resolveReviewThread`),
//! after a short marked reply saying so; and `reply`, a marked reply on a thread or the pull request,
//! keyed so that running it again edits it rather than posting it twice.

use crate::brief::Record;
use crate::surface::{
    Marks, Pr, Writer, cap, graphql, key_of, list, number, owner_name, pages, section, text,
};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!, $after: String) { \
    repository(owner: $owner, name: $name) { pullRequest(number: $number) { \
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor } \
    nodes { id isResolved comments(first: 50) { nodes { databaseId body } } } } } } }";

const RESOLVE: &str = "mutation($id: ID!) { resolveReviewThread(input: { threadId: $id }) { thread { id isResolved } } }";

/// A review thread: its node id, whether it is resolved, and its comments, first first.
struct Thread {
    id: String,
    resolved: bool,
    comments: Vec<(u64, String)>,
}

fn threads(pr: &Pr, w: &Writer<'_>) -> Result<Vec<Thread>> {
    let (owner, name) = owner_name(w.gh);
    let mut out = Vec::new();
    let mut after = Json::Null;
    for _ in 0..10 {
        let data = graphql(
            w.gh,
            THREADS,
            json!({ "owner": owner, "name": name, "number": pr.number, "after": after }),
        )?;
        let page = data
            .pointer("/repository/pullRequest/reviewThreads")
            .cloned()
            .unwrap_or(Json::Null);
        for t in page
            .get("nodes")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            out.push(Thread {
                id: t.get("id").and_then(Json::as_str).unwrap_or("").to_string(),
                resolved: t.get("isResolved").and_then(Json::as_bool) == Some(true),
                comments: t
                    .pointer("/comments/nodes")
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|c| {
                                (
                                    c.get("databaseId").and_then(Json::as_u64).unwrap_or(0),
                                    c.get("body")
                                        .and_then(Json::as_str)
                                        .unwrap_or("")
                                        .to_string(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }
        match (
            page.pointer("/pageInfo/hasNextPage")
                .and_then(Json::as_bool),
            page.pointer("/pageInfo/endCursor"),
        ) {
            (Some(true), Some(c)) if !c.is_null() => after = c.clone(),
            _ => break,
        }
    }
    Ok(out)
}

const REPLY: &str = "`{name}` is {state} in the ledger, so this thread is resolved.";

/// `threads --pr N`: each unresolved thread that starts with a finding's comment, where the ledger
/// shows that finding in a state of `[github.threads] resolve_on` (`met` by default), gets a marked
/// reply (`[github.threads] reply`, empty for none) and is resolved.
pub(crate) fn resolve(
    p: &mut Plugin,
    w: &mut Writer<'_>,
    pr: &Pr,
    rec: &Record,
    marks: &Marks,
) -> Result<Json> {
    let n = pr.number;
    if !rec.has_proposal() {
        p.say(format!("#{n}: no proposal, so no thread to resolve"))?;
        return Ok(json!({ "resolved": [] }));
    }
    let cfg = section(p, "threads");
    let on = list(cfg, "resolve_on").unwrap_or_else(|| vec!["met".to_string()]);
    let reply = text(cfg, "reply", REPLY);
    let findings: BTreeMap<&str, &crate::brief::Finding> = rec
        .findings
        .iter()
        .filter(|f| f.blocking)
        .map(|f| (f.name.as_str(), f))
        .collect();
    let mut resolved = Vec::new();
    for t in threads(pr, w)?.iter().filter(|t| !t.resolved) {
        let Some((first, body)) = t.comments.first() else {
            continue;
        };
        let Some(f) = marks.key_in(body, "finding").and_then(|k| findings.get(k)) else {
            continue;
        };
        if !on.contains(&f.state) {
            continue;
        }
        let mark = marks.keyed("resolved", &f.name);
        if !reply.is_empty()
            && !t
                .comments
                .iter()
                .any(|(_, b)| b.lines().next() == Some(mark.as_str()))
        {
            let text = reply
                .replace("{name}", &f.name)
                .replace("{state}", &f.state);
            w.rest(
                p,
                "POST",
                &format!("/pulls/{n}/comments/{first}/replies"),
                Some(json!({ "body": format!("{mark}\n{text}") })),
                &format!("reply on {}'s thread in #{n}", f.name),
            )?;
        }
        w.mutate(
            p,
            RESOLVE,
            json!({ "id": t.id }),
            &format!("resolve {}'s thread in #{n}", f.name),
        )?;
        resolved.push(f.name.clone());
    }
    if resolved.is_empty() {
        p.say(format!("#{n}: no thread to resolve"))?;
    } else {
        p.say(format!("#{n}: resolved {}", resolved.join(", ")))?;
    }
    Ok(json!({ "resolved": resolved }))
}

/// `reply --pr N --body T [--to ID | --finding F] [--key K]`: a reply on a review comment's thread
/// (`--to`, or the inline comment of finding F), or on the pull request itself. It carries
/// `<!-- ratchet:reply K -->`, K by default a digest of where it goes and what it says, so running
/// it again with the same key edits the one reply rather than posting another.
pub(crate) fn reply(
    p: &mut Plugin,
    w: &mut Writer<'_>,
    n: u64,
    opts: &BTreeMap<String, String>,
) -> Result<Json> {
    let marks = Marks::of(p)?;
    let text = opts
        .get("body")
        .filter(|b| !b.trim().is_empty())
        .ok_or_else(|| {
            Error::new("reply --pr N --body <text> [--to <comment id> | --finding F]")
        })?;
    let max = usize::try_from(number(section(p, "threads"), "max_chars", 2000)).unwrap_or(2000);
    let thread: Vec<Json> = if opts.contains_key("to") || opts.contains_key("finding") {
        pages(w.gh, &format!("/pulls/{n}/comments"))?
    } else {
        Vec::new()
    };
    let to: Option<u64> = match (opts.get("to"), opts.get("finding")) {
        (Some(id), _) => Some(
            id.parse()
                .map_err(|_| Error::new("--to takes a review comment's id"))?,
        ),
        (None, Some(name)) => Some(
            thread
                .iter()
                .find(|c| {
                    c.get("body")
                        .and_then(Json::as_str)
                        .and_then(|b| marks.key_in(b, "finding"))
                        == Some(name.as_str())
                })
                .and_then(|c| c.get("id").and_then(Json::as_u64))
                .ok_or_else(|| {
                    Error::new(format!("#{n} has no inline comment for the finding {name}"))
                })?,
        ),
        (None, None) => None,
    };
    // No mention of the pull request's own author (`[github] mention_self = false`): the session
    // speaking runs as them.
    let text = &if p.config().get("mention_self").and_then(Json::as_bool) == Some(false) {
        unmention(text, &crate::surface::Pr::author_of(w.gh, n)?)
    } else {
        text.clone()
    };
    // A top-level reply folded into the brief (`[github.reply] top = "brief"`), where there is one.
    if to.is_none() && crate::surface::text(section(p, "reply"), "top", "post") == "brief" {
        let comments = pages(w.gh, &format!("/issues/{n}/comments"))?;
        if let Some(c) = comments.iter().find(|c| {
            c.get("body")
                .and_then(Json::as_str)
                .is_some_and(|b| Marks::starts(b, &marks.brief))
        }) {
            let id = c
                .get("id")
                .and_then(Json::as_u64)
                .ok_or_else(|| Error::new("a comment without an id"))?;
            let old = c.get("body").and_then(Json::as_str).unwrap_or("");
            let said = cap(text, max.max(1));
            let new = crate::brief::with_author(old, &marks, &said);
            if new == old {
                p.say(format!("#{n}: the author's note in the brief is unchanged"))?;
                return Ok(json!({ "reply": "unchanged", "folded": true }));
            }
            w.rest(
                p,
                "PATCH",
                &format!("/issues/comments/{id}"),
                Some(json!({ "body": new })),
                &format!("fold the reply into the brief on #{n}"),
            )?;
            p.say(format!("#{n}: reply folded into the brief"))?;
            return Ok(json!({ "reply": "folded", "folded": true }));
        }
    }
    let where_ = to.map_or_else(|| "top".to_string(), |id| id.to_string());
    let key = match opts.get("key") {
        Some(k) => crate::surface::url_part(k),
        None => key_of(&format!("{where_}\n{text}")),
    };
    let mark = marks.keyed("reply", &key);
    let body = format!("{mark}\n{}", cap(text, max.max(1)));
    let existing = match to {
        Some(_) => thread,
        None => pages(w.gh, &format!("/issues/{n}/comments"))?,
    };
    let mine = existing.iter().find(|c| {
        c.get("body")
            .and_then(Json::as_str)
            .is_some_and(|b| b.lines().next() == Some(mark.as_str()))
    });
    let did = match (mine, to) {
        (Some(c), _) if c.get("body").and_then(Json::as_str) == Some(body.as_str()) => "unchanged",
        (Some(c), to) => {
            let id = c
                .get("id")
                .and_then(Json::as_u64)
                .ok_or_else(|| Error::new("a comment without an id"))?;
            let path = match to {
                Some(_) => format!("/pulls/comments/{id}"),
                None => format!("/issues/comments/{id}"),
            };
            w.rest(
                p,
                "PATCH",
                &path,
                Some(json!({ "body": body })),
                &format!("edit the reply {key} on #{n}"),
            )?;
            "updated"
        }
        (None, Some(id)) => {
            w.rest(
                p,
                "POST",
                &format!("/pulls/{n}/comments/{id}/replies"),
                Some(json!({ "body": body })),
                &format!("reply on the thread of comment {id} in #{n}"),
            )?;
            "posted"
        }
        (None, None) => {
            w.rest(
                p,
                "POST",
                &format!("/issues/{n}/comments"),
                Some(json!({ "body": body })),
                &format!("reply on #{n}"),
            )?;
            "posted"
        }
    };
    p.say(format!("#{n}: reply {key} {did}"))?;
    Ok(json!({ "reply": did, "key": key }))
}

/// `@login` written as plain `login`, so GitHub notifies nobody: the pull request's author doesn't
/// need telling what a session running as them said.
pub(crate) fn unmention(text: &str, login: &str) -> String {
    if login.is_empty() {
        return text.to_string();
    }
    let at = format!("@{login}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(&at) {
        let after = rest.get(i + at.len()..).unwrap_or("");
        let whole = !after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '-');
        out.push_str(rest.get(..i).unwrap_or(""));
        out.push_str(if whole { login } else { &at });
        rest = after;
    }
    out.push_str(rest);
    out
}
