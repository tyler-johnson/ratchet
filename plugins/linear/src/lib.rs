//! `ratchet-linear`: Linear as context. Proposals link to issues by key (`ENG-123`), found by the domain
//! or linked by hand; `sync` keeps one comment per issue and proposal, and moves an issue to a configured
//! state once its proposal lands. Its hooks keep comments current as states change, close the loop on a
//! landing, and, if asked, open or find an issue for each new signal. Nothing read from Linear is signed,
//! and nothing in Linear changes a ruling.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod ask;
pub mod intake;
pub mod issues;
pub mod key;
pub mod render;
mod ui;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use client::{Error, Result};
use ratchet_http::{Http, Request};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const API: &str = "https://api.linear.app/graphql";

const ISSUE: &str = "query Issue($id: String!) { issue(id: $id) { id identifier title description priority url \
                     state { name } team { states { nodes { id name } } } comments(first: 100) { nodes { id body } } } }";
const CREATE: &str = "mutation CommentCreate($input: CommentCreateInput!) { commentCreate(input: $input) { success } }";
const UPDATE: &str = "mutation CommentUpdate($id: String!, $input: CommentUpdateInput!) { commentUpdate(id: $id, input: $input) { success } }";
const MOVE: &str = "mutation IssueUpdate($id: String!, $input: IssueUpdateInput!) { issueUpdate(id: $id, input: $input) { success } }";
const OPEN: &str = "mutation IssueCreate($input: IssueCreateInput!) { issueCreate(input: $input) { success issue { id identifier url } } }";

/// Serves one request, with the real client.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    serve_with(io, env, &ratchet_http::Ureq::new());
}

/// Serves one request with an HTTP client: tests pass a fake.
pub fn serve_with(io: &mut dyn Io, env: &BTreeMap<String, String>, http: &dyn Http) {
    plugin::serve(io, env, |p| handle(p, http));
}

fn describe() -> Json {
    let c = |name: &str, about: &str| CommandDef {
        name: name.into(),
        about: about.into(),
    };
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "linear".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![
            c(
                "link",
                "link a proposal to issues: <proposal> KEY... or --from-text T",
            ),
            c(
                "sync",
                "comment each linked issue's status; move landed ones",
            ),
            c(
                "intake",
                "take groomed issues in: claim, start, draft their checks and plan; --once, --issue KEY, --dry-run",
            ),
        ],
        hooks: vec![
            "after-land".into(),
            "status-changed".into(),
            "signal-added".into(),
        ],
        config: Some("linear".into()),
        kinds: vec![KindDef {
            name: "linear.link".into(),
            schema: json!({
                "type": "object", "required": ["proposal", "key"], "additionalProperties": false,
                "properties": {
                    "proposal": { "type": "string", "maxLength": 66 },
                    "key": { "type": "string", "maxLength": 40 }
                }
            }),
            trust: Some("member".into()),
            requires: None,
            about: "a proposal linked to a Linear issue, by hand".into(),
        }],
        emits: vec![
            "linear.link".into(),
            "flow.link".into(),
            "work.claim".into(),
            "work.done".into(),
        ],
        queries: vec![
            "issue".into(),
            "intake".into(),
            "issue-text".into(),
            "ask.post".into(),
            "ask.poll".into(),
            "ask.answered".into(),
            "ui".into(),
        ],
    })
}

/// Linear's GraphQL API, with the key this member's machine has.
pub struct Linear<'a> {
    http: &'a dyn Http,
    key: String,
    url: String,
}

impl Linear<'_> {
    /// One GraphQL request: its `data`, or Linear's refusal.
    pub fn call(&self, query: &str, variables: Json) -> Result<Json> {
        let request = Request {
            method: "POST".into(),
            url: self.url.clone(),
            headers: vec![
                ("Authorization".into(), self.key.clone()),
                ("Content-Type".into(), "application/json".into()),
                ("User-Agent".into(), "ratchet-linear".into()),
            ],
            body: Some(json!({ "query": query, "variables": variables }).to_string()),
        };
        let v = ratchet_http::json(self.http, &request).map_err(Error::new)?;
        if let Some(errors) = v.get("errors") {
            return Err(Error::new(format!("Linear refused: {errors}")));
        }
        Ok(v.get("data").cloned().unwrap_or(Json::Null))
    }

    fn issue(&self, key: &str) -> Result<Option<Json>> {
        let data = self.call(ISSUE, json!({ "id": key }))?;
        Ok(data.get("issue").filter(|v| !v.is_null()).cloned())
    }
}

/// The client, with the key this machine gets for the plugin's section (`key::api_key`): what
/// `ratchet-agent-linear` reuses.
pub fn linear<'a>(p: &Plugin, http: &'a dyn Http) -> Result<Linear<'a>> {
    Ok(Linear {
        http,
        key: key::api_key(p)?,
        url: p.var("LINEAR_API_URL").unwrap_or(API).to_string(),
    })
}

fn handle(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "query" => {
            let key = p
                .request
                .pointer("/params/key")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            match p.field("method") {
                Some("issue") if key::configured(p) => {
                    Ok(linear(p, http)?.issue(&key)?.unwrap_or(Json::Null))
                }
                Some(m @ ("ask.post" | "ask.poll" | "ask.answered")) => {
                    let m = m.to_string();
                    let params = p.request.get("params").cloned().unwrap_or(Json::Null);
                    crate::ask::query(p, http, &m, &params)
                }
                Some("intake") => intake::query_intake(p, http),
                Some("issue-text") => intake::query_issue_text(p, http),
                Some("ui") => ui::panels(p, http),
                _ => Ok(Json::Null),
            }
        }
        "command" => match p.field("command").unwrap_or("") {
            "link" => link(p),
            "intake" => intake::command(p, http),
            "sync" => {
                let (_, opts) = plugin::flags(&p.args(), &["dry-run", "no-move"]);
                let all = p.ask("proposals", json!({ "all": true }))?;
                sync(
                    p,
                    http,
                    all.as_array().cloned().unwrap_or_default(),
                    opts.contains_key("dry-run"),
                    opts.contains_key("no-move"),
                )
            }
            other => Err(Error::new(format!("no `linear {other}`"))),
        },
        "hook" => {
            let data = p.request.get("data").cloned().unwrap_or(Json::Null);
            let hook = p.field("hook").unwrap_or("").to_string();
            // A landing comes as `after-land`, then as a state that moved to `landed`: answer it once.
            let landed_again =
                hook == "status-changed" && data.get("to").and_then(Json::as_str) == Some("landed");
            match hook.as_str() {
                _ if landed_again => Ok(json!({})),
                "after-land" | "status-changed" if key::configured(p) => {
                    let s = data.get("proposal").cloned().unwrap_or(Json::Null);
                    sync(p, http, vec![s], false, false)
                }
                "signal-added" => signal_added(p, http, &data),
                _ => Ok(json!({})),
            }
        }
        other => Err(Error::new(format!(
            "ratchet-linear doesn't answer `{other}`"
        ))),
    }
}

/// Issue keys for the given prefixes, in any case, uppercased.
pub fn keys_in(text: &str, teams: &[String]) -> Vec<String> {
    let upper = text.to_ascii_uppercase();
    let mut out = Vec::new();
    for word in upper.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        for team in teams {
            let team = team.to_ascii_uppercase();
            if let Some(digits) = word.strip_prefix(&format!("{team}-"))
                && !digits.is_empty()
                && digits.chars().all(|c| c.is_ascii_digit())
                && !out.contains(&word.to_string())
            {
                out.push(word.to_string());
            }
        }
    }
    out
}

fn str_list(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn link(p: &mut Plugin) -> Result<Json> {
    let (pos, opts) = plugin::flags(&p.args(), &[]);
    let (given, keys) = pos
        .split_first()
        .ok_or_else(|| Error::new("linear link <proposal> <KEY>..."))?;
    let s = p.ask("status", json!({ "proposal": given }))?;
    let s = if s.is_null() {
        p.ask("status", json!({ "revision": given }))?
    } else {
        s
    };
    let id = s
        .get("id")
        .and_then(Json::as_str)
        .ok_or_else(|| Error::new(format!("no proposal `{given}`")))?
        .to_string();
    let mut want: Vec<String> = keys.iter().map(|k| k.to_ascii_uppercase()).collect();
    if let Some(text) = opts.get("from-text") {
        want.extend(keys_in(text, &str_list(p.config().get("teams"))));
    }
    let have = linked(p, &s)?;
    want.retain(|k| !have.contains(k));
    want.sort();
    want.dedup();
    if want.is_empty() {
        p.say(format!(
            "nothing new to link to {}",
            s.get("short").and_then(Json::as_str).unwrap_or("?")
        ))?;
        return Ok(json!({ "drafts": [] }));
    }
    p.say(format!(
        "linking {} to {}",
        s.get("short").and_then(Json::as_str).unwrap_or("?"),
        want.join(", ")
    ))?;
    let drafts: Vec<Json> = want
        .iter()
        .map(|k| json!({ "kind": "linear.link", "body": { "proposal": id, "key": k }, "refs": [id] }))
        .collect();
    Ok(json!({ "drafts": drafts }))
}

/// Every issue a proposal links: its domain's keys, `linear.link` events, and its intent's issue.
fn linked(p: &mut Plugin, s: &Json) -> Result<Vec<String>> {
    let mut out = str_list(s.get("issues"));
    let id = s.get("id").and_then(Json::as_str).unwrap_or("").to_string();
    for e in p
        .ask("events", json!({ "kind": "linear.link", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        if e.pointer("/body/proposal").and_then(Json::as_str) == Some(id.as_str())
            && let Some(k) = e.pointer("/body/key").and_then(Json::as_str)
        {
            out.push(k.to_string());
        }
    }
    if let Some(share) = s.get("share").and_then(Json::as_str) {
        for e in p
            .ask("events", json!({ "kind": "intent", "trusted": true }))?
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            if e.pointer("/body/share").and_then(Json::as_str) == Some(share)
                && let Some(k) = e.pointer("/body/issue").and_then(Json::as_str)
            {
                out.push(k.to_string());
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

fn marker(s: &Json) -> String {
    format!(
        "ratchet-proposal:{}",
        s.get("short").and_then(Json::as_str).unwrap_or("?")
    )
}

fn comment(s: &Json, intent: Option<&str>) -> String {
    let get = |k: &str| s.get(k).and_then(Json::as_str).unwrap_or("");
    let mut out = vec![format!(
        "**Ratchet**: proposal `{}` on `{}` by `{}` is **{}**.",
        get("short"),
        get("commons"),
        get("author"),
        get("state")
    )];
    if let Some(i) = intent {
        out.push(format!("- {i}"));
    }
    for o in s
        .get("obligations")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        out.push(format!(
            "- obligation `{}`: {}",
            o.get("name").and_then(Json::as_str).unwrap_or(""),
            o.get("state").and_then(Json::as_str).unwrap_or("")
        ));
    }
    let approvals: Vec<String> = s
        .get("rulings")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter(|r| r.get("action").and_then(Json::as_str) == Some("approve"))
                .map(|r| format!("`{}`", r.get("by").and_then(Json::as_str).unwrap_or("")))
                .collect()
        })
        .unwrap_or_default();
    out.push(format!(
        "- approvals: {}",
        if approvals.is_empty() {
            "none".into()
        } else {
            approvals.join(", ")
        }
    ));
    for m in str_list(s.get("missing")) {
        out.push(format!("- missing: {m}"));
    }
    out.push(String::new());
    out.push(format!(
        "_Context only: the ledger decides, and this issue changes no ruling._ {}",
        marker(s)
    ));
    out.join("\n")
}

fn intent_of(p: &mut Plugin, s: &Json) -> Result<Option<String>> {
    let Some(share) = s.get("share").and_then(Json::as_str) else {
        return Ok(None);
    };
    let all = p.ask("events", json!({ "kind": "intent", "trusted": true }))?;
    Ok(all.as_array().and_then(|a| {
        a.iter()
            .find(|e| e.pointer("/body/share").and_then(Json::as_str) == Some(share))
            .map(|e| {
                format!(
                    "intent {}, refined by `{}`",
                    e.pointer("/body/issue")
                        .and_then(Json::as_str)
                        .unwrap_or("?"),
                    e.get("seat").and_then(Json::as_str).unwrap_or("?")
                )
            })
    }))
}

fn sync(
    p: &mut Plugin,
    http: &dyn Http,
    summaries: Vec<Json>,
    dry: bool,
    no_move: bool,
) -> Result<Json> {
    let landed_state = p
        .config()
        .get("landed_state")
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty() && !no_move)
        .map(str::to_string);
    let mut work: Vec<(String, Json)> = Vec::new();
    for s in summaries {
        for k in linked(p, &s)? {
            work.push((k, s.clone()));
        }
    }
    if work.is_empty() {
        p.say("no proposal links a Linear issue")?;
        return Ok(json!({}));
    }
    if dry {
        for (issue, s) in &work {
            p.say(format!(
                "{issue}: would comment that {} is {}",
                s.get("short").and_then(Json::as_str).unwrap_or("?"),
                s.get("state").and_then(Json::as_str).unwrap_or("?")
            ))?;
        }
        return Ok(json!({}));
    }
    let l = linear(p, http)?;
    for (issue, s) in &work {
        let Some(found) = l.issue(issue)? else {
            p.say(format!("{issue}: no such issue in Linear"))?;
            continue;
        };
        let id = found
            .get("id")
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_string();
        let intent = intent_of(p, s)?;
        let body = comment(s, intent.as_deref());
        let mark = marker(s);
        let mine = found
            .pointer("/comments/nodes")
            .and_then(Json::as_array)
            .and_then(|n| {
                n.iter().find(|c| {
                    c.get("body")
                        .and_then(Json::as_str)
                        .is_some_and(|b| b.contains(&mark))
                })
            });
        let did = match mine {
            Some(c) if c.get("body").and_then(Json::as_str) == Some(body.as_str()) => "unchanged",
            Some(c) => {
                let cid = c.get("id").and_then(Json::as_str).unwrap_or_default();
                l.call(UPDATE, json!({ "id": cid, "input": { "body": body } }))?;
                "updated"
            }
            None => {
                l.call(CREATE, json!({ "input": { "issueId": id, "body": body } }))?;
                "posted"
            }
        };
        let mut line = format!("{issue}: comment {did}");
        if let Some(target) = &landed_state
            && s.get("state").and_then(Json::as_str) == Some("landed")
            && found.pointer("/state/name").and_then(Json::as_str) != Some(target.as_str())
        {
            let to = found
                .pointer("/team/states/nodes")
                .and_then(Json::as_array)
                .and_then(|n| {
                    n.iter()
                        .find(|st| st.get("name").and_then(Json::as_str) == Some(target))
                })
                .and_then(|st| st.get("id").and_then(Json::as_str));
            match to {
                Some(to) => {
                    l.call(MOVE, json!({ "id": id, "input": { "stateId": to } }))?;
                    line.push_str(&format!(", moved to {target}"));
                }
                None => line.push_str(&format!(", no state `{target}` in its team")),
            }
        }
        p.say(line)?;
    }
    Ok(json!({}))
}

const SEVERITY: &[&str] = &["low", "medium", "high", "critical"];

/// A new trusted signal: if `[linear.signals] open = true` and it matches the filter, link it to the issue
/// earlier signals with its key went to, or open one. Off by default.
fn signal_added(p: &mut Plugin, http: &dyn Http, data: &Json) -> Result<Json> {
    let cfg = p.config().get("signals").cloned().unwrap_or(Json::Null);
    if cfg.get("open").and_then(Json::as_bool) != Some(true) || !key::configured(p) {
        return Ok(json!({}));
    }
    let event = data.get("event").cloned().unwrap_or(Json::Null);
    let body = event.get("body").cloned().unwrap_or(Json::Null);
    let id = event
        .get("id")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let tags = str_list(body.get("tags"));
    let want_tags = str_list(cfg.get("tags"));
    if !want_tags.is_empty() && !tags.iter().any(|t| want_tags.contains(t)) {
        return Ok(json!({}));
    }
    let rank = |s: Option<&str>| s.and_then(|s| SEVERITY.iter().position(|x| *x == s));
    if let Some(min) = rank(cfg.get("min_severity").and_then(Json::as_str))
        && rank(body.get("severity").and_then(Json::as_str)).is_none_or(|r| r < min)
    {
        return Ok(json!({}));
    }
    // Repeated feedback gathers on one issue: by the signal's key, through earlier links.
    let key = body.get("key").and_then(Json::as_str).map(str::to_string);
    let mut issue: Option<String> = None;
    if let Some(key) = &key {
        let signals = p.ask("events", json!({ "kind": "signal", "trusted": true }))?;
        let same: Vec<String> = signals
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|s| s.pointer("/body/key").and_then(Json::as_str) == Some(key.as_str()))
                    .filter_map(|s| s.get("id").and_then(Json::as_str).map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let links = p.ask("events", json!({ "kind": "flow.link", "trusted": true }))?;
        issue = links.as_array().and_then(|a| {
            a.iter()
                .find(|l| {
                    l.pointer("/body/signal")
                        .and_then(Json::as_str)
                        .is_some_and(|s| same.iter().any(|x| x == s))
                })
                .and_then(|l| l.pointer("/body/target").and_then(Json::as_str))
                .map(str::to_string)
        });
    }
    let short = event
        .get("short")
        .and_then(Json::as_str)
        .unwrap_or("?")
        .to_string();
    let issue = match issue {
        Some(i) => {
            p.say(format!("linear: signal {short} gathers on {i}"))?;
            i
        }
        None => {
            let team = cfg
                .get("team_id")
                .and_then(Json::as_str)
                .ok_or_else(|| Error::new("[linear.signals] open needs team_id"))?;
            let summary = body
                .get("summary")
                .and_then(Json::as_str)
                .unwrap_or("a signal");
            let description = format!(
                "From the `{}` source, signal `{short}`{}{}.\n\nThe source keeps the content; the ledger holds an id, \
                 a digest and this summary. ratchet-signal:{short}",
                body.get("source").and_then(Json::as_str).unwrap_or("?"),
                body.get("severity")
                    .and_then(Json::as_str)
                    .map(|s| format!(", severity {s}"))
                    .unwrap_or_default(),
                if tags.is_empty() {
                    String::new()
                } else {
                    format!(", tags {}", tags.join(", "))
                },
            );
            let made = linear(p, http)?.call(
                OPEN,
                json!({ "input": { "teamId": team, "title": format!("Signal: {summary}"), "description": description } }),
            )?;
            let i = made
                .pointer("/issueCreate/issue/identifier")
                .and_then(Json::as_str)
                .ok_or_else(|| Error::new("Linear made no issue"))?
                .to_string();
            p.say(format!("linear: opened {i} for signal {short}"))?;
            i
        }
    };
    let draft =
        json!({ "kind": "flow.link", "body": { "signal": id, "target": issue }, "refs": [id] });
    Ok(json!({ "drafts": [draft] }))
}
