//! `ratchet-flow`: the process layer of `docs/building-on.md`, kept small. It defines three kinds:
//! `signal` (something seen outside, brought in by a source), `intent` (an issue refined by a member who
//! holds `refine`, granting an agent the work) and `flow.link` (a signal tied to an issue or a proposal).
//! Its commands are `ratchet signal list|show|link` and `ratchet intent ready|show`, and on a landing it
//! asks each linked signal's source to report it addressed.
//!
//! `intent ready` is the refinement gate. It drafts a share for the agent's key holding only `propose`
//! on the configured names and ending after a number of events, listing the obligations its frozen
//! checks become, and an `intent` naming that share. The kernel enforces the share: with no refined
//! intent there is no grant, and the agent can't propose; under kernel version 3 every proposal made
//! under it carries the checks from admission. That the signer holds `refine` is the client's check,
//! from the kind's `requires`.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod adopt;
pub mod criteria;
pub mod draft;
pub mod roles;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

/// The schema of a signal. By default it holds an opaque external id, a digest of the content and a
/// short summary the source chooses; `content` only if the source's settings set `store_content`.
pub fn signal_schema() -> Json {
    json!({
        "type": "object",
        "required": ["source", "external_id", "digest", "summary", "observed"],
        "additionalProperties": false,
        "properties": {
            "source": { "type": "string", "minLength": 1, "maxLength": 64 },
            "external_id": { "type": "string", "minLength": 1, "maxLength": 200 },
            "digest": { "type": "string", "maxLength": 100, "description": "of the content the source keeps, as sha256:<hex>" },
            "summary": { "type": "string", "minLength": 1, "maxLength": 140, "description": "chosen by the source: no customer text" },
            "severity": { "enum": ["low", "medium", "high", "critical"] },
            "tags": { "type": "array", "maxItems": 8, "items": { "type": "string", "maxLength": 32 } },
            "key": { "type": "string", "maxLength": 120, "description": "repeated signals with one key gather on one issue" },
            "observed": { "type": "string", "maxLength": 40 },
            "about": { "type": "string", "maxLength": 64, "description": "what it is about: a product area, a surface, a component" },
            "replay": { "enum": ["exact", "partial", "none"], "description": "whether the scenario can be replayed: exact can become a check" },
            "sensitivity": { "enum": ["public", "internal", "personal"], "description": "how sensitive the content it digests is; personal is diagnosed only where the source keeps it" },
            "content": { "type": "object", "x-ratchet-opt-in": "store_content" }
        }
    })
}

/// Verdicts a problem's framing reaches.
pub const VERDICTS: [&str; 5] = [
    "confirmed",
    "suspected",
    "not-a-bug",
    "duplicate",
    "unclear",
];

/// The schema of a problem: what signals were framed as, in typed fields only. Whatever the signals'
/// content says stays where the source keeps it; what crosses into delivery is a verdict, where it
/// lies, whether and how it replays, and a reference to a minimized reproduction.
pub fn problem_schema() -> Json {
    json!({
        "type": "object",
        "required": ["key", "signals", "summary", "verdict"],
        "additionalProperties": false,
        "properties": {
            "key": { "type": "string", "minLength": 1, "maxLength": 120 },
            "signals": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 66 } },
            "summary": { "type": "string", "minLength": 1, "maxLength": 140, "description": "written by whoever framed it: no customer text" },
            "verdict": { "enum": VERDICTS },
            "layer": { "type": "string", "maxLength": 32, "description": "where it lies: a component, a layer, a service" },
            "replay": { "enum": ["exact", "partial", "none"] },
            "reproduction": { "type": "string", "maxLength": 200, "description": "where a minimized reproduction lives: a test, a fixture; never the original content" },
            "reproduction_digest": { "type": "string", "maxLength": 100 },
            "issue": { "type": "string", "maxLength": 40 },
            "duplicate_of": { "type": "string", "maxLength": 120 }
        }
    })
}

fn describe() -> Json {
    let c = |name: &str, about: &str| CommandDef {
        name: name.into(),
        about: about.into(),
    };
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "flow".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["process".into()],
        commands: vec![
            c(
                "signal",
                "list, show, or link a signal: signal list|show <id>|link <signal> <proposal or issue>",
            ),
            c(
                "problem",
                "problem open <KEY> --signals a,b --summary T --verdict V [--issue ISSUE]; problem list|show <KEY>",
            ),
            c(
                "intent",
                "intent ready <ISSUE> --agent <key> [--checks FILE | --draft D]: refine an issue, freeze its checks, grant an agent the work; intent draft|drafts|accept|show|check",
            ),
            c(
                "adopt",
                "adopt <proposal> [--issue K]; adopt <proposal> --accept <draft> | --checks FILE: bring a person's proposal into the flow",
            ),
        ],
        hooks: vec!["after-land".into(), "status-changed".into()],
        config: Some("flow".into()),
        kinds: vec![
            KindDef {
                name: "signal".into(),
                schema: signal_schema(),
                trust: Some("source".into()),
                requires: None,
                about: "something seen outside, brought in by a source".into(),
            },
            KindDef {
                name: "intent".into(),
                schema: json!({
                    "type": "object",
                    "required": ["issue", "criteria", "share", "agent", "names", "events", "commons"],
                    "additionalProperties": false,
                    "properties": {
                        "issue": { "type": "string", "maxLength": 40 },
                        "signals": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 66 } },
                        "criteria": { "type": "string", "maxLength": 100, "description": "a digest of the issue's criteria, value and taste, as Linear has them" },
                        "notes": { "type": "string", "maxLength": 100 },
                        "share": { "type": "string", "maxLength": 66 },
                        "agent": { "type": "string", "maxLength": 80 },
                        "names": { "type": "string", "maxLength": 200 },
                        "events": { "type": "integer", "minimum": 1, "maximum": 1000 },
                        "commons": { "type": "string", "maxLength": 64 },
                        "checks": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 66 }, "description": "the criterion events frozen with it" },
                        "checks_digest": { "type": "string", "maxLength": 100, "description": "of the checks file as given" },
                        "draft": { "type": "string", "maxLength": 66, "description": "the flow.draft its checks were frozen from" },
                        "dropped": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 16 }, "description": "the draft's checks the member dropped or edited" }
                    }
                }),
                trust: Some("member".into()),
                requires: Some("refine".into()),
                about: "an issue refined by a member, and the agent granted its work".into(),
            },
            KindDef {
                name: "problem".into(),
                schema: problem_schema(),
                trust: Some("member".into()),
                requires: None,
                about:
                    "signals framed as one problem: a verdict, where it lies, and how it reproduces"
                        .into(),
            },
            KindDef {
                name: "criterion".into(),
                schema: criteria::schema(),
                trust: Some("member".into()),
                requires: Some("refine".into()),
                about: "an acceptance check, frozen with its intent, and the obligation it becomes"
                    .into(),
            },
            KindDef {
                name: "flow.draft".into(),
                schema: draft::draft_schema(),
                trust: Some("member".into()),
                requires: None,
                about: "acceptance checks and a plan an agent drafted for an issue: not frozen"
                    .into(),
            },
            KindDef {
                name: "flow.review".into(),
                schema: draft::review_schema(),
                trust: Some("member".into()),
                requires: None,
                about: "a plan reviewer's answer to a draft: approved, revised, refused or failed"
                    .into(),
            },
            KindDef {
                name: "flow.adopt".into(),
                schema: adopt::schema(),
                trust: Some("member".into()),
                requires: Some("refine".into()),
                about: "a member's line of work brought into the flow, with checks frozen from its issue"
                    .into(),
            },
            KindDef {
                name: "flow.link".into(),
                schema: json!({
                    "type": "object", "required": ["signal", "target"], "additionalProperties": false,
                    "properties": {
                        "signal": { "type": "string", "maxLength": 66 },
                        "target": { "type": "string", "maxLength": 80 }
                    }
                }),
                trust: Some("member".into()),
                requires: None,
                about: "a signal tied to an issue or a proposal".into(),
            },
        ],
        emits: vec![
            "signal".into(),
            "intent".into(),
            "criterion".into(),
            "problem".into(),
            "flow.link".into(),
            "flow.draft".into(),
            "flow.review".into(),
            "flow.adopt".into(),
            "share".into(),
            "obligation".into(),
            "evidence".into(),
        ],
        queries: vec![
            "checks".into(),
            "criteria".into(),
            "draft".into(),
            "accept".into(),
            "adoptions".into(),
        ],
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            let (pos, opts) = plugin::flags(&p.args(), &["all", "again", "allow-removal"]);
            match (
                p.field("command").unwrap_or(""),
                pos.first().map(String::as_str),
            ) {
                ("signal", Some("list") | None) => list(p, opts.contains_key("all")),
                ("signal", Some("show")) => show(p, pos.get(1)),
                ("signal", Some("link")) => link(p, pos.get(1), pos.get(2)),
                ("problem", Some("open")) => problem_open(p, pos.get(1), &opts),
                ("problem", Some("list") | None) => problem_list(p),
                ("problem", Some("show")) => problem_show(p, pos.get(1)),
                ("intent", Some("ready")) => ready(p, pos.get(1), &opts),
                ("intent", Some("show")) => intent_show(p, pos.get(1)),
                ("intent", Some("draft")) => draft::draft_cmd(p, pos.get(1), &opts),
                ("intent", Some("drafts")) => draft::list(p, pos.get(1)),
                ("intent", Some("accept")) => draft::accept(p, pos.get(1), &opts),
                ("intent", Some("check")) => intent_check(p, pos.get(1)),
                ("adopt", _) => adopt::adopt(p, pos.first(), &opts),
                (c, s) => Err(Error::new(format!("no `{c} {}`", s.unwrap_or("")))),
            }
        }
        "query" if p.field("method") == Some("checks") => query_checks(p),
        "query" if p.field("method") == Some("draft") => draft::draft_query(p),
        "query" if p.field("method") == Some("accept") => draft::accept_query(p),
        "query" if p.field("method") == Some("criteria") => query_criteria(p),
        "query" if p.field("method") == Some("adoptions") => adopt::adoptions(p),
        "hook" if p.field("hook") == Some("after-land") => after_land(p),
        "hook" if p.field("hook") == Some("status-changed") => status_changed(p),
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!("ratchet-flow doesn't answer `{other}`"))),
    }
}

fn events(p: &mut Plugin, kind: &str, trusted: bool) -> Result<Vec<Json>> {
    Ok(
        p.ask("events", json!({ "kind": kind, "trusted": trusted }))?
            .as_array()
            .cloned()
            .unwrap_or_default(),
    )
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn find<'a>(all: &'a [Json], given: &str) -> Result<&'a Json> {
    let lower = given.to_ascii_lowercase();
    let hits: Vec<&Json> = all
        .iter()
        .filter(|e| {
            s(e, "/short").starts_with(&lower)
                || s(e, "/id") == lower
                || s(e, "/id").get(2..).is_some_and(|h| h.starts_with(&lower))
        })
        .collect();
    match hits.as_slice() {
        [one] => Ok(one),
        _ => Err(Error::new(format!(
            "`{given}` names {} signals",
            hits.len()
        ))),
    }
}

fn list(p: &mut Plugin, all: bool) -> Result<Json> {
    let signals = events(p, "signal", false)?;
    let links = events(p, "flow.link", true)?;
    let mut shown = 0;
    for e in &signals {
        let trusted = e.get("trusted").and_then(Json::as_bool) == Some(true);
        if !trusted && !all {
            continue;
        }
        let targets: Vec<&str> = links
            .iter()
            .filter(|l| s(l, "/body/signal") == s(e, "/id"))
            .map(|l| s(l, "/body/target"))
            .collect();
        p.say(format!(
            "{}  {:<10} {:<8} {}{}{}",
            s(e, "/short"),
            s(e, "/body/source"),
            e.pointer("/body/severity")
                .and_then(Json::as_str)
                .unwrap_or("-"),
            s(e, "/body/summary"),
            if targets.is_empty() {
                String::new()
            } else {
                format!("  -> {}", targets.join(", "))
            },
            if trusted {
                String::new()
            } else {
                format!(
                    "  (untrusted: signed by {}, no source of it)",
                    s(e, "/seat")
                )
            }
        ))?;
        shown += 1;
    }
    if shown == 0 {
        p.say("no signals from a configured source")?;
    }
    Ok(json!({ "shown": shown }))
}

fn show(p: &mut Plugin, given: Option<&String>) -> Result<Json> {
    let given = given.ok_or_else(|| Error::new("signal show <id>"))?;
    let all = events(p, "signal", false)?;
    let e = find(&all, given)?.clone();
    p.say(serde_json::to_string_pretty(&e).unwrap_or_default())?;
    Ok(e)
}

fn link(p: &mut Plugin, signal: Option<&String>, target: Option<&String>) -> Result<Json> {
    let (Some(signal), Some(target)) = (signal, target) else {
        return Err(Error::new("signal link <signal> <proposal or issue>"));
    };
    let all = events(p, "signal", true)?;
    let e = find(&all, signal)?.clone();
    let id = s(&e, "/id").to_string();
    // A proposal, by id: link its full id; anything else is an issue key.
    let status = p.ask("status", json!({ "proposal": target }))?;
    let target = status
        .get("id")
        .and_then(Json::as_str)
        .map_or_else(|| target.to_ascii_uppercase(), str::to_string);
    Ok(
        json!({ "drafts": [ { "kind": "flow.link", "body": { "signal": id, "target": target }, "refs": [id] } ] }),
    )
}

pub(crate) fn ready(
    p: &mut Plugin,
    issue: Option<&String>,
    opts: &BTreeMap<String, String>,
) -> Result<Json> {
    let issue = issue
        .ok_or_else(|| Error::new("intent ready <ISSUE> --agent <key>"))?
        .to_ascii_uppercase();
    let agent = opts
        .get("agent")
        .cloned()
        .ok_or_else(|| Error::new("--agent <the agent's public key, from `ratchet key show`>"))?;
    let cfg = p.config().clone();
    let names = opts
        .get("names")
        .cloned()
        .or_else(|| {
            cfg.get("agent_names")
                .and_then(Json::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| "*".into());
    let events_n: i64 = opts
        .get("events")
        .and_then(|n| n.parse().ok())
        .or_else(|| cfg.get("agent_events").and_then(Json::as_i64))
        .unwrap_or(20);
    let commons = p.field("commons").unwrap_or("main").to_string();
    // The criteria, value and taste live in Linear; the intent holds their digest.
    let snapshot = p.ask(
        "query",
        json!({ "plugin": "linear", "method": "issue", "params": { "key": issue } }),
    )?;
    let criteria_text = if snapshot.is_null() {
        opts.get("criteria").cloned().ok_or_else(|| {
            Error::new(format!(
                "Linear doesn't answer for {issue} (is ratchet-linear configured, with LINEAR_API_KEY?): pass --criteria"
            ))
        })?
    } else {
        format!(
            "{}\n{}\npriority {}",
            s(&snapshot, "/title"),
            s(&snapshot, "/description"),
            snapshot
                .get("priority")
                .map(Json::to_string)
                .unwrap_or_default()
        )
    };
    // A draft's checks, as the member accepts them; else a checks file.
    let freeze = match opts.get("draft") {
        Some(d) => Some(draft::for_freeze(p, d, Some(&issue), opts)?),
        None => None,
    };
    let checks = match (&freeze, opts.get("checks")) {
        (Some(f), _) => Some((
            criteria::parse(&f.text)?,
            client::hmac::content_digest(f.text.as_bytes()),
        )),
        (None, Some(path)) => {
            let full = std::path::Path::new(path);
            let full = if full.is_relative() && !full.exists() {
                std::path::Path::new(p.field("repo").unwrap_or(".")).join(full)
            } else {
                full.to_path_buf()
            };
            let text = std::fs::read_to_string(&full)
                .map_err(|e| Error::new(format!("can't read the checks at {path}: {e}")))?;
            Some((
                criteria::parse(&text)?,
                client::hmac::content_digest(text.as_bytes()),
            ))
        }
        (None, None) => None,
    };
    let links = events(p, "flow.link", true)?;
    let signals: Vec<String> = links
        .iter()
        .filter(|l| s(l, "/body/target") == issue)
        .map(|l| s(l, "/body/signal").to_string())
        .collect();
    let mut intent = json!({
        "issue": issue,
        "signals": signals,
        "criteria": client::hmac::content_digest(criteria_text.as_bytes()),
        "share": "$draft:0",
        "agent": agent,
        "names": names,
        "events": events_n,
        "commons": commons,
    });
    if let (Some(notes), Some(o)) = (opts.get("notes"), intent.as_object_mut()) {
        o.insert(
            "notes".into(),
            json!(client::hmac::content_digest(notes.as_bytes())),
        );
    }
    if let (Some(f), Some(o)) = (&freeze, intent.as_object_mut()) {
        o.insert("draft".into(), json!(f.draft));
        if !f.dropped.is_empty() {
            o.insert("dropped".into(), json!(f.dropped));
        }
    }
    let mut share = json!({ "kind": "share", "key": agent, "caps": [format!("propose {commons} {names}")], "max_events": events_n });
    let frozen = checks
        .as_ref()
        .map(|(checks, _)| criteria::drafts(&cfg, &issue, checks))
        .unwrap_or_default();
    // The checks are frozen into the share itself: every proposal made under it carries them.
    if !frozen.is_empty()
        && let Some(o) = share.as_object_mut()
    {
        o.insert("obligations".into(), json!(criteria::share_list(&frozen)));
    }
    let mut drafts = vec![share];
    if let Some((checks, digest)) = &checks {
        let refs: Vec<String> = (1..=checks.len()).map(|n| format!("$draft:{n}")).collect();
        drafts.extend(frozen);
        if let Some(o) = intent.as_object_mut() {
            o.insert("checks".into(), json!(refs));
            o.insert("checks_digest".into(), json!(digest));
        }
    }
    p.say(format!(
        "intent {issue}: granting {agent} `propose {commons} {names}` for {events_n} events, with {} linked signal(s) and {} frozen check(s)",
        signals.len(),
        checks.as_ref().map_or(0, |(c, _)| c.len())
    ))?;
    drafts.push(json!({ "kind": "intent", "body": intent }));
    Ok(json!({ "drafts": drafts }))
}

fn intent_show(p: &mut Plugin, issue: Option<&String>) -> Result<Json> {
    let issue = issue
        .ok_or_else(|| Error::new("intent show <ISSUE>"))?
        .to_ascii_uppercase();
    let all = events(p, "intent", true)?;
    let mine: Vec<&Json> = all
        .iter()
        .filter(|e| s(e, "/body/issue") == issue)
        .collect();
    for e in &mine {
        p.say(format!(
            "intent {} for {issue}, refined by {}: share {} for {}, `propose {} {}`, {} event(s)",
            s(e, "/short"),
            s(e, "/seat"),
            s(e, "/body/share").get(2..12).unwrap_or(""),
            s(e, "/body/agent"),
            s(e, "/body/commons"),
            s(e, "/body/names"),
            e.pointer("/body/events")
                .and_then(Json::as_i64)
                .unwrap_or(0)
        ))?;
    }
    if let Some(e) = mine.last() {
        let share = s(e, "/body/share").to_string();
        if let Some(found) = criteria::share_checks(p, &share)? {
            let line = |c: &Json, tag: &str| {
                format!(
                    "  {} ({}) {}{}{tag}",
                    s(c, "/body/id"),
                    s(c, "/body/method"),
                    s(c, "/body/about"),
                    c.pointer("/body/command")
                        .and_then(Json::as_array)
                        .map(|a| format!(
                            "  [runs: {}]",
                            a.iter()
                                .filter_map(Json::as_str)
                                .collect::<Vec<_>>()
                                .join(" ")
                        ))
                        .unwrap_or_default()
                )
            };
            // Under a version other than 3 a share's list binds nothing: say so, never show its checks as
            // binding (P367).
            let ledger = p.ask("ledger", json!({}))?;
            if ledger.get("shares_bind").and_then(Json::as_bool) == Some(false)
                && !found.listed.is_empty()
            {
                p.say(version_note(
                    &issue,
                    found.listed.len(),
                    ledger.get("kernel").and_then(Json::as_u64).unwrap_or(0),
                ))?;
                for c in &found.listed {
                    p.say(line(c, "  [binds nothing under this version]"))?;
                }
            } else {
                for c in &found.listed {
                    p.say(line(c, ""))?;
                }
            }
            // An intent made ready before checks went into shares: say so, never show it as unchecked.
            if !found.unlisted.is_empty() {
                p.say(unlisted_note(&issue, found.unlisted.len()))?;
                for c in &found.unlisted {
                    p.say(line(c, "  [not on the share]"))?;
                }
            }
        }
    }
    if mine.is_empty() {
        p.say(format!("no intent for {issue}"))?;
    }
    Ok(json!({ "intents": mine.len() }))
}

/// `problem open <KEY> --signals a,b --summary T --verdict V [--layer L] [--replay R]
/// [--reproduction REF] [--reproduction-digest D] [--issue ISSUE] [--duplicate-of KEY]`: frames signals
/// as one problem, and with an issue links each signal to it, so the intent for that issue names them.
fn problem_open(
    p: &mut Plugin,
    key: Option<&String>,
    opts: &BTreeMap<String, String>,
) -> Result<Json> {
    let key =
        key.ok_or_else(|| Error::new("problem open <KEY> --signals a,b --summary T --verdict V"))?;
    let verdict = opts.get("verdict").map_or("unclear", String::as_str);
    if !VERDICTS.contains(&verdict) {
        return Err(Error::new(format!("--verdict is one of {VERDICTS:?}")));
    }
    let summary = opts.get("summary").ok_or_else(|| {
        Error::new("--summary <at most 140 characters, your words, no customer text>")
    })?;
    let all = events(p, "signal", true)?;
    let mut ids: Vec<String> = Vec::new();
    for given in opts
        .get("signals")
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
    {
        let id = s(find(&all, given)?, "/id").to_string();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let issue = opts.get("issue").map(|i| i.to_ascii_uppercase());
    let mut body = json!({ "key": key, "signals": ids, "summary": summary, "verdict": verdict });
    if let Some(o) = body.as_object_mut() {
        for (flag, field) in [
            ("layer", "layer"),
            ("replay", "replay"),
            ("reproduction", "reproduction"),
            ("reproduction-digest", "reproduction_digest"),
            ("duplicate-of", "duplicate_of"),
        ] {
            if let Some(v) = opts.get(flag) {
                o.insert(field.into(), json!(v));
            }
        }
        if let Some(i) = &issue {
            o.insert("issue".into(), json!(i));
        }
    }
    let mut drafts = vec![json!({ "kind": "problem", "body": body, "refs": ids })];
    if let Some(i) = &issue {
        let links = events(p, "flow.link", true)?;
        for id in &ids {
            if !links
                .iter()
                .any(|l| s(l, "/body/signal") == id && s(l, "/body/target") == i)
            {
                drafts.push(json!({ "kind": "flow.link", "body": { "signal": id, "target": i }, "refs": [id] }));
            }
        }
    }
    p.say(format!(
        "problem {key}: {verdict}, {} signal(s){}",
        ids.len(),
        issue
            .map(|i| format!(", linked to {i}"))
            .unwrap_or_default()
    ))?;
    Ok(json!({ "drafts": drafts }))
}

fn problem_list(p: &mut Plugin) -> Result<Json> {
    let all = events(p, "problem", true)?;
    let mut latest: BTreeMap<String, Json> = BTreeMap::new();
    for e in all {
        latest.insert(s(&e, "/body/key").to_string(), e);
    }
    for e in latest.values() {
        p.say(format!(
            "{:<24} {:<10} {:<12} {} signal(s){}  {}",
            s(e, "/body/key"),
            s(e, "/body/verdict"),
            e.pointer("/body/layer")
                .and_then(Json::as_str)
                .unwrap_or("-"),
            e.pointer("/body/signals")
                .and_then(Json::as_array)
                .map_or(0, Vec::len),
            e.pointer("/body/issue")
                .and_then(Json::as_str)
                .map(|i| format!(" -> {i}"))
                .unwrap_or_default(),
            s(e, "/body/summary")
        ))?;
    }
    if latest.is_empty() {
        p.say("no problems framed")?;
    }
    Ok(json!({ "problems": latest.len() }))
}

fn problem_show(p: &mut Plugin, key: Option<&String>) -> Result<Json> {
    let key = key.ok_or_else(|| Error::new("problem show <KEY>"))?;
    let e = events(p, "problem", true)?
        .into_iter()
        .rev()
        .find(|e| s(e, "/body/key") == key)
        .ok_or_else(|| Error::new(format!("no problem `{key}`")))?;
    p.say(serde_json::to_string_pretty(&e).unwrap_or_default())?;
    Ok(e)
}

/// Proposals named, or every open one on the commons.
fn targets(p: &mut Plugin, given: Option<&String>) -> Result<Vec<Json>> {
    match given {
        Some(g) => {
            let st = p.ask("status", json!({ "proposal": g }))?;
            if st.is_null() {
                let st = p.ask("status", json!({ "revision": g }))?;
                if st.is_null() {
                    return Err(Error::new(format!("`{g}` names no proposal here")));
                }
                return Ok(vec![st]);
            }
            Ok(vec![st])
        }
        None => Ok(p
            .ask("proposals", json!({}))?
            .as_array()
            .cloned()
            .unwrap_or_default()),
    }
}

/// `intent check [<proposal>]`: runs each frozen check that names its command, in a checkout of the
/// proposal's revision, and signs what it found toward that check's obligation. Only a signer whose
/// seat may give the check's evidence kind can: CI's, for `ci`.
fn intent_check(p: &mut Plugin, given: Option<&String>) -> Result<Json> {
    if p.var("RATCHET_SIGNING_KEY_IN_ENV").is_some() {
        return Err(Error::new(
            "the signing key is in this process's environment, where the proposal's code could read it: \
             run checks where no key is (CI's unprivileged job, or a member's machine with a key file), \
             not with --key-env",
        ));
    }
    let mut drafts = Vec::new();
    for summary in targets(p, given)? {
        let Some((_, checks)) = criteria::of_summary(p, &summary)? else {
            continue;
        };
        let Some(revision) = summary
            .get("revision")
            .and_then(Json::as_str)
            .map(str::to_string)
        else {
            p.say(format!(
                "{}: no revision here; fetch it",
                s(&summary, "/short")
            ))?;
            continue;
        };
        let runnable = runnable(p, &summary, &checks)?;
        if runnable.is_empty() {
            continue;
        }
        let out = p.ask(
            "domain",
            json!({ "method": "checkout", "params": { "revision": revision } }),
        )?;
        let dir = s(&out, "/dir").to_string();
        for c in &runnable {
            let argv: Vec<String> = c
                .get("command")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let Some((program, args)) = argv.split_first() else {
                continue;
            };
            let status = std::process::Command::new(program)
                .args(args)
                .current_dir(&dir)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            let result = match status {
                Ok(st) if st.success() => "pass",
                Ok(_) => "fail",
                Err(_) => "unable",
            };
            p.say(format!(
                "flow: {} {} on {}: {result}",
                s(c, "/id"),
                argv.join(" "),
                s(&summary, "/short")
            ))?;
            let mut d = json!({
                "kind": "evidence", "obligation": s(c, "/obligation"), "proposal": s(&summary, "/id"),
                "result": result, "revision": revision, "note": argv.join(" "),
            });
            if result == "unable"
                && let Some(o) = d.as_object_mut()
            {
                o.insert("reason".into(), json!(format!("couldn't start {program}")));
            }
            drafts.push(d);
        }
        let _ = p.ask(
            "domain",
            json!({ "method": "release", "params": { "dir": dir } }),
        );
    }
    let n = drafts.len();
    if n > 0 {
        p.sign(drafts)?;
    }
    Ok(json!({ "checked": n }))
}

/// The frozen checks of an intent that name a command, live ones aside, each as `{ id, obligation, command }`: the
/// check's id (`C1`), the id of the obligation it becomes on the proposal's commons, and its argv. What
/// `intent check` runs, and what `ratchet-github` runs as one job per check on GitHub.
fn runnable(p: &mut Plugin, summary: &Json, checks: &[Json]) -> Result<Vec<Json>> {
    let mut out = Vec::new();
    for c in checks {
        let Some(command) = c.pointer("/body/command").filter(|v| v.is_array()) else {
            continue;
        };
        // A live check needs a machine's resources, not a clean checkout: `ratchet live check` runs it.
        if criteria::is_live(c) {
            continue;
        }
        let command = command.clone();
        let ob = criteria::obligation_id(p, s(summary, "/commons"), c)?;
        out.push(json!({ "id": s(c, "/body/id"), "obligation": ob, "command": command }));
    }
    Ok(out)
}

/// The query `criteria`, for `{ "proposal": <id> }`: every frozen check of the intent it works under,
/// each with its id, method, first words, command, the id of the obligation it becomes, and for a live
/// check (`live:<tool>`) its tool and the command after the tool. What `ratchet live` reads.
fn query_criteria(p: &mut Plugin) -> Result<Json> {
    let given = p
        .request
        .pointer("/params/proposal")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    if given.is_empty() {
        return Ok(json!({ "criteria": [] }));
    }
    let summary = p.ask("status", json!({ "proposal": given }))?;
    if summary.is_null() {
        return Ok(json!({ "criteria": [] }));
    }
    let Some((intent, checks)) = criteria::of_summary(p, &summary)? else {
        return Ok(json!({ "criteria": [] }));
    };
    let mut out = Vec::new();
    for c in &checks {
        let ob = criteria::obligation_id(p, s(&summary, "/commons"), c)?;
        let argv: Vec<String> = c
            .pointer("/body/command")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut row = json!({
            "id": s(c, "/body/id"), "method": s(c, "/body/method"), "about": s(c, "/body/about"),
            "obligation": ob, "kinds": c.pointer("/body/obligation/kinds").cloned().unwrap_or(json!([])),
            "command": argv,
        });
        if let Some((tool, rest)) = criteria::live_tool(&argv)
            && let Some(o) = row.as_object_mut()
        {
            o.insert("tool".into(), json!(tool));
            o.insert("run".into(), json!(rest));
        }
        out.push(row);
    }
    Ok(json!({ "intent": s(&intent, "/body/issue"), "criteria": out }))
}

/// The query `checks`, for `{ "proposal": <id> }`: the frozen checks of the intent it works under that
/// name a command, as `runnable` gives them; none when it works under no intent.
fn query_checks(p: &mut Plugin) -> Result<Json> {
    let given = p
        .request
        .pointer("/params/proposal")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    if given.is_empty() {
        return Ok(json!({ "checks": [] }));
    }
    let summary = p.ask("status", json!({ "proposal": given }))?;
    if summary.is_null() {
        return Ok(json!({ "checks": [] }));
    }
    let Some((intent, checks)) = criteria::of_summary(p, &summary)? else {
        return Ok(json!({ "checks": [] }));
    };
    let list = runnable(p, &summary, &checks)?;
    Ok(json!({ "intent": s(&intent, "/body/issue"), "checks": list }))
}

/// Why an intent's checks aren't on its share, and what to do: they were frozen before checks went into
/// shares, so they bind an agent's proposal only where an `obligation` event bound it, and nothing binds
/// the agent's new proposals to them (P357).
fn unlisted_note(issue: &str, n: usize) -> String {
    format!(
        "  {n} check(s) of {issue} aren't on its share: the intent was made ready before checks went into \
         shares (kernel version 3), so they bind a proposal only where an `obligation` event bound it, and \
         nothing binds the agent's new proposals to them. Under version 3, `ratchet intent ready {issue}` \
         again freezes them into a new share (decisions P357). The old share stays live: the client signs \
         only under the newest, and a member's sync says when a proposal is under the old one (P399)"
    )
}

/// Why the checks an intent's share lists bind nothing: the version in force isn't 3, as after a charter
/// block moved it down (P352, P367).
fn version_note(issue: &str, n: usize, version: u64) -> String {
    format!(
        "  {n} check(s) of {issue} on its share bind nothing: kernel version {version} is in force, and a \
         share's list binds only under version 3. A member can bind them to a proposal with `obligation` \
         events, or put 3 back in force with the charter's `kernel` entry (decisions P352, P367)"
    )
}

/// A proposal appeared or moved: if it is on a member's adopted line of work, bind it to the adoption's
/// checks if the signer may, quietly. Only adopted lines: an agent's proposal carries its intent's
/// checks from its share, and nobody binds it ([`adopt::bind`]). An agent's proposal under an intent
/// whose checks aren't on its share, and that no `obligation` event bound to them, is said aloud (P357).
fn status_changed(p: &mut Plugin) -> Result<Json> {
    let summary = p
        .request
        .pointer("/data/proposal")
        .cloned()
        .unwrap_or(Json::Null);
    let landed = summary.get("landed").is_some_and(|l| !l.is_null());
    if landed || summary.is_null() {
        return Ok(json!({}));
    }
    let mut said: Vec<String> = Vec::new();
    if let Some((intent, unbound)) = criteria::unbound(p, &summary)? {
        let issue = s(&intent, "/body/issue");
        for why in &unbound {
            let (checks, reason) = match why {
                criteria::Unbound::Unlisted(c) => (
                    c,
                    "they aren't on its share, which was made before checks went into shares (decisions P357)",
                ),
                criteria::Unbound::Version(c) => (
                    c,
                    "its share lists them, but a share's list binds only under kernel version 3, and \
                     another is in force where it was judged (decisions P352, P367)",
                ),
                criteria::Unbound::Region(c) => (
                    c,
                    "its share lists them, but its change touches none of their names (decisions P285, P367)",
                ),
            };
            let ids: Vec<&str> = checks.iter().map(|c| s(c, "/body/id")).collect();
            said.extend(checks.iter().map(|c| s(c, "/id").to_string()));
            p.say(format!(
                "flow: {} is bound to none of {issue}'s check(s) {}: {reason}. See `ratchet intent show {issue}`",
                s(&summary, "/short"),
                ids.join(", "),
            ))?;
        }
    }
    // A proposal carries the checks on its own share's path and no other share's: a proposal under one
    // share whose key holds another live share it might have been meant for, newer, beside it or with events
    // left, or the newest one before it, run out or cut, carries none of that share's checks its own share's
    // path lacks, and nobody should read that share's intent as checked (P399, P414, P421).
    for other in criteria::key_unbound(p, &summary)? {
        let fresh: Vec<&Json> = other
            .checks
            .iter()
            .filter(|c| !said.iter().any(|d| d == s(c, "/id")))
            .collect();
        if fresh.is_empty() && other.others.is_empty() {
            continue;
        }
        said.extend(fresh.iter().map(|c| s(c, "/id").to_string()));
        let mut ids: Vec<String> = fresh.iter().map(|c| s(c, "/body/id").to_string()).collect();
        ids.extend(
            other
                .others
                .iter()
                .map(|d| format!("obligation {}", d.get(2..12).unwrap_or(d))),
        );
        let theirs = other.share.get(2..12).unwrap_or("").to_string();
        let mine = s(&summary, "/share").get(2..12).unwrap_or("").to_string();
        if !other.same_seat && other.live && other.left {
            // Another seat's live share with events left: never newer nor beside the proposal's, which was
            // never to carry its checks, so nothing is "bound to none" of them; said where the key is split by
            // seat (P452). Its newest before the proposal's, run out or cut, is what the key's work leaves
            // behind, whatever its seat, and is said below as its own seat's would be (P421, P455).
            if summary.get("key_split").and_then(Json::as_bool) == Some(true) {
                let whose = match &other.intent {
                    Some(intent) => format!("{}'s share", s(intent, "/body/issue")),
                    None => "share".to_string(),
                };
                p.say(format!(
                    "flow: {} is under share {mine}; its key holds {whose} {theirs} too, from seat {}, which a \
                     share from another seat never supersedes, so its checks bind only what is signed under it. \
                     The key's newest shares are split by seat: where its machine names no seat it speaks for, \
                     the client signs its work under none of them, and `ratchet key seat <seat>` there names one \
                     (decisions P439, P452)",
                    s(&summary, "/short"),
                    other.seat,
                ))?;
            }
            continue;
        }
        let (whose, see) = match &other.intent {
            Some(intent) => {
                let issue = s(intent, "/body/issue");
                (
                    format!("{issue}'s"),
                    format!(". See `ratchet intent show {issue}`"),
                )
            }
            None => (format!("share {theirs}'s"), String::new()),
        };
        let why = if !other.live {
            format!(
                "it is under share {mine}, and its key's share before it, {whose} share {theirs}, was cut, by \
                 an `unshare`, a charter's `ended/` entry or a block ending, carrying them, so the key's work \
                 goes under {mine} and carries none of them: work left for that intent needs a new share \
                 carrying them (decisions P413, P414, P421)"
            )
        } else if other.left || other.newer || other.beside {
            format!(
                "it is under share {mine}, and its key holds {whose} share {theirs} too, whose checks bind \
                 only what is signed under it (decisions P399, P414)"
            )
        } else {
            format!(
                "it is under share {mine}, and its key's share before it, {whose} share {theirs}, has run out \
                 carrying them, so the key's work goes under {mine} and carries none of them: work left for \
                 that intent needs a new share carrying them (decisions P413, P414)"
            )
        };
        p.say(format!(
            "flow: {} is bound to none of {whose} check(s) {}: {why}{see}",
            s(&summary, "/short"),
            ids.join(", "),
        ))?;
    }
    let bound = adopt::bind(p, &summary, true)?;
    Ok(json!({ "bound": bound }))
}

/// A proposal landed: each signal linked to it, or to the issue of the intent it works under, is
/// reported addressed to its source.
fn after_land(p: &mut Plugin) -> Result<Json> {
    let summary = p
        .request
        .pointer("/data/proposal")
        .cloned()
        .unwrap_or(Json::Null);
    let id = s(&summary, "/id").to_string();
    let mut targets = vec![id.clone()];
    let mut signals: Vec<String> = Vec::new();
    if let Some(share) = summary.get("share").and_then(Json::as_str) {
        for e in events(p, "intent", true)? {
            if s(&e, "/body/share") == share {
                targets.push(s(&e, "/body/issue").to_string());
                if let Some(a) = e.pointer("/body/signals").and_then(Json::as_array) {
                    signals.extend(a.iter().filter_map(Json::as_str).map(str::to_string));
                }
            }
        }
    }
    targets.extend(
        summary
            .get("issues")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(str::to_string),
    );
    for l in events(p, "flow.link", true)? {
        if targets.iter().any(|t| t == s(&l, "/body/target")) {
            signals.push(s(&l, "/body/signal").to_string());
        }
    }
    signals.sort();
    signals.dedup();
    let mut resolved = 0;
    for sig in &signals {
        match p.ask(
            "resolve-signal",
            json!({ "signal": sig, "proposal": summary }),
        ) {
            Ok(r) if r.get("resolved").and_then(Json::as_bool) == Some(true) => {
                resolved += 1;
                p.say(format!(
                    "flow: signal {} reported addressed to its source",
                    sig.get(2..12).unwrap_or(sig)
                ))?;
            }
            Ok(_) => {}
            Err(e) => p.say(format!(
                "flow: signal {} not reported: {e}",
                sig.get(2..12).unwrap_or(sig)
            ))?,
        }
    }
    Ok(json!({ "resolved": resolved }))
}
