//! `ratchet-flow`: the process layer of `docs/building-on.md`, kept small. It defines three kinds:
//! `signal` (something seen outside, brought in by a source), `intent` (an issue refined by a member who
//! holds `refine`, granting an agent the work) and `flow.link` (a signal tied to an issue or a proposal).
//! Its commands are `ratchet signal list|show|link` and `ratchet intent ready|show`, and on a landing it
//! asks each linked signal's source to report it addressed.
//!
//! `intent ready` is the refinement gate. It drafts a share for the agent's key holding only `propose`
//! on the configured names and ending after a number of events, and an `intent` naming that share. The
//! kernel enforces the share: with no refined intent there is no grant, and the agent can't propose.
//! That the signer holds `refine` is the client's check, from the kind's `requires`.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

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
            "content": { "type": "object", "x-ratchet-opt-in": "store_content" }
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
                "intent",
                "intent ready <ISSUE> --agent <key>: refine an issue and grant an agent the work",
            ),
        ],
        hooks: vec!["after-land".into()],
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
                        "commons": { "type": "string", "maxLength": 64 }
                    }
                }),
                trust: Some("member".into()),
                requires: Some("refine".into()),
                about: "an issue refined by a member, and the agent granted its work".into(),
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
            "flow.link".into(),
            "share".into(),
        ],
        queries: Vec::new(),
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            let (pos, opts) = plugin::flags(&p.args(), &["all"]);
            match (
                p.field("command").unwrap_or(""),
                pos.first().map(String::as_str),
            ) {
                ("signal", Some("list") | None) => list(p, opts.contains_key("all")),
                ("signal", Some("show")) => show(p, pos.get(1)),
                ("signal", Some("link")) => link(p, pos.get(1), pos.get(2)),
                ("intent", Some("ready")) => ready(p, pos.get(1), &opts),
                ("intent", Some("show")) => intent_show(p, pos.get(1)),
                (c, s) => Err(Error::new(format!("no `{c} {}`", s.unwrap_or("")))),
            }
        }
        "hook" if p.field("hook") == Some("after-land") => after_land(p),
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

fn ready(p: &mut Plugin, issue: Option<&String>, opts: &BTreeMap<String, String>) -> Result<Json> {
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
    p.say(format!(
        "intent {issue}: granting {agent} `propose {commons} {names}` for {events_n} events, with {} linked signal(s)",
        signals.len()
    ))?;
    Ok(json!({ "drafts": [
        { "kind": "share", "key": agent, "caps": [format!("propose {commons} {names}")], "max_events": events_n },
        { "kind": "intent", "body": intent },
    ] }))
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
    if mine.is_empty() {
        p.say(format!("no intent for {issue}"))?;
    }
    Ok(json!({ "intents": mine.len() }))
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
