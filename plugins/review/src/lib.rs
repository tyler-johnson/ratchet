//! `ratchet-review`: review on the record, kept to what a reviewer may do.
//!
//! A reviewer, a person or an agent under a member's grant, can only escalate. `finding add` signs a
//! `finding`, and a blocking one also adds an obligation to the proposal it is about: the decision stays
//! closed until a member other than the author answers it (`answer` evidence) or CI shows its
//! reproduction now passes (`repro` evidence), or a member waives it, which is marked. A reviewer's
//! judgment never clears anything: its grant holds `oblige` and nothing else.
//!
//! `review done` records a round: that a reviewer looked at a proposal, how widely, and since which
//! earlier proposal of the same work. `review queue` reads the record and says what each open piece of
//! work waits on, and how large its next round should be, for a daemon to act on or a person to read.
//! When an agent revises its work, the new proposal is bound again to every blocking finding the last
//! one left open, by the same definition, so evidence that carries carries.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod queue;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

/// How bad a finding is.
pub const SEVERITIES: [&str; 4] = ["low", "medium", "high", "critical"];

/// What checking a finding found.
pub const VERDICTS: [&str; 3] = ["confirmed", "unverified", "refuted"];

/// How much a round covered.
pub const SCOPES: [&str; 3] = ["full", "scoped", "mechanical"];

fn finding_schema() -> Json {
    json!({
        "type": "object",
        "required": ["proposal", "name", "severity", "verdict", "blocking", "summary", "claim"],
        "additionalProperties": false,
        "properties": {
            "proposal": { "type": "string", "maxLength": 66 },
            "name": { "type": "string", "minLength": 2, "maxLength": 16, "description": "F1, F2, ... in its line of work" },
            "severity": { "enum": SEVERITIES },
            "verdict": { "enum": VERDICTS },
            "blocking": { "type": "boolean" },
            "category": { "type": "string", "maxLength": 32 },
            "path": { "type": "string", "maxLength": 300 },
            "lines": { "type": "string", "maxLength": 32 },
            "summary": { "type": "string", "minLength": 1, "maxLength": 140 },
            "claim": { "type": "string", "maxLength": 100, "description": "a digest of the whole finding, kept where the review is" },
            "repro": { "type": "array", "maxItems": 32, "items": { "type": "string", "maxLength": 400 }, "description": "a command that passes once it is fixed" },
            "reviewer": { "type": "string", "maxLength": 32, "description": "which reviewer found it: code, security, intent" }
        }
    })
}

fn round_schema() -> Json {
    json!({
        "type": "object",
        "required": ["proposal", "scope", "findings", "blocking"],
        "additionalProperties": false,
        "properties": {
            "proposal": { "type": "string", "maxLength": 66 },
            "scope": { "enum": SCOPES },
            "since": { "type": "string", "maxLength": 66, "description": "the earlier proposal of the same work this round looked from" },
            "delta": { "type": "integer", "minimum": 0, "maximum": 100000 },
            "findings": { "type": "integer", "minimum": 0, "maximum": 1000 },
            "blocking": { "type": "integer", "minimum": 0, "maximum": 1000 },
            "reviewers": { "type": "array", "maxItems": 8, "items": { "type": "string", "maxLength": 32 } },
            "cost": { "type": "string", "maxLength": 64 }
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
        name: "review".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["process".into()],
        commands: vec![
            c(
                "finding",
                "finding add <proposal> --severity S --summary T [--verdict V] [--blocking] [--repro CMD]; finding list|repro [<proposal>]",
            ),
            c(
                "review",
                "review grant --agent <key>; review done <proposal> --scope full|scoped|mechanical; review queue [--json]",
            ),
        ],
        hooks: vec!["status-changed".into()],
        config: Some("review".into()),
        kinds: vec![
            KindDef {
                name: "finding".into(),
                schema: finding_schema(),
                trust: Some("member".into()),
                requires: None,
                about: "what a reviewer found in a proposal; a blocking one adds an obligation"
                    .into(),
            },
            KindDef {
                name: "round".into(),
                schema: round_schema(),
                trust: Some("member".into()),
                requires: None,
                about: "a reviewer looked at a proposal: how widely, and since which".into(),
            },
        ],
        emits: vec![
            "finding".into(),
            "round".into(),
            "obligation".into(),
            "evidence".into(),
            "share".into(),
        ],
        queries: vec!["queue".into()],
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            let (mut pos, opts) =
                plugin::flags(&p.args(), &["blocking", "no-block", "json", "own"]);
            // `ratchet review <sub>` comes as the command `<sub>`, the plugin being named `review`.
            let mut command = p.field("command").unwrap_or("").to_string();
            if matches!(command.as_str(), "grant" | "done" | "queue") {
                pos.insert(0, command);
                command = "review".into();
            }
            match (command.as_str(), pos.first().map(String::as_str)) {
                ("finding", Some("add")) => add(p, pos.get(1), &opts),
                ("finding", Some("list") | None) => list(p, pos.get(1), &opts),
                ("finding", Some("repro")) => repro(p, pos.get(1)),
                ("review", Some("grant")) => grant(p, &opts),
                ("review", Some("done")) => done(p, pos.get(1), &opts),
                ("review", Some("queue") | None) => queue::run(p, opts.contains_key("json")),
                (c, s) => Err(Error::new(format!("no `{c} {}`", s.unwrap_or("")))),
            }
        }
        "hook" if p.field("hook") == Some("status-changed") => status_changed(p),
        "query" if p.field("method") == Some("queue") => Ok(json!({ "items": queue::items(p)? })),
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!(
            "ratchet-review doesn't answer `{other}`"
        ))),
    }
}

pub(crate) fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

pub(crate) fn events(p: &mut Plugin, kind: &str) -> Result<Vec<Json>> {
    Ok(p.ask("events", json!({ "kind": kind, "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// A proposal's summary, by id or revision.
pub(crate) fn proposal(p: &mut Plugin, given: &str) -> Result<Json> {
    let st = p.ask("status", json!({ "proposal": given }))?;
    if !st.is_null() {
        return Ok(st);
    }
    let st = p.ask("status", json!({ "revision": given }))?;
    if st.is_null() {
        return Err(Error::new(format!("`{given}` names no proposal here")));
    }
    Ok(st)
}

/// What makes two proposals one line of work: the share they work under, else the author and the
/// branch the domain found.
pub(crate) fn line_key(summary: &Json) -> String {
    match summary.get("share").and_then(Json::as_str) {
        Some(share) => format!("share {share}"),
        None => format!(
            "{} {}",
            s(summary, "/author"),
            s(summary, "/context/branch")
        ),
    }
}

/// Every proposal of a line of work, oldest first, by when its revision was first recorded.
pub(crate) fn line_of(p: &mut Plugin, summary: &Json) -> Result<Vec<Json>> {
    let key = line_key(summary);
    let all = p
        .ask("proposals", json!({ "all": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut first: BTreeMap<String, i64> = BTreeMap::new();
    for e in events_any(p, "ratchet.revision")? {
        let id = s(&e, "/body/proposal").to_string();
        let t = e.get("time").and_then(Json::as_i64).unwrap_or(0);
        first
            .entry(id)
            .and_modify(|x| *x = (*x).min(t))
            .or_insert(t);
    }
    let mut line: Vec<Json> = all.into_iter().filter(|x| line_key(x) == key).collect();
    line.sort_by_key(|x| {
        (
            first.get(s(x, "/id")).copied().unwrap_or(0),
            s(x, "/id").to_string(),
        )
    });
    Ok(line)
}

fn events_any(p: &mut Plugin, kind: &str) -> Result<Vec<Json>> {
    Ok(p.ask("events", json!({ "kind": kind }))?
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// The findings on any proposal of a line of work, oldest first.
pub(crate) fn findings_of(p: &mut Plugin, line: &[Json]) -> Result<Vec<Json>> {
    let ids: Vec<&str> = line.iter().map(|x| s(x, "/id")).collect();
    Ok(events(p, "finding")?
        .into_iter()
        .filter(|f| ids.contains(&s(f, "/body/proposal")))
        .collect())
}

/// The obligation a blocking finding adds: answered by a member other than the author, or shown fixed
/// by its reproduction on CI. Its question is the finding's id, so every proposal it binds gets the same
/// definition, and evidence that carries carries.
pub(crate) fn obligation(proposal: &str, finding_id: &str, name: &str, summary: &str) -> Json {
    json!({
        "kind": "obligation",
        "proposal": proposal,
        "name": name,
        "about": summary,
        "obligation": {
            "kinds": ["answer", "repro"],
            "apart": "author",
            "question": finding_id,
            "keep_question": true,
        },
    })
}

/// The state of a named obligation in a summary.
pub(crate) fn state_of<'a>(summary: &'a Json, name: &str) -> Option<&'a str> {
    summary
        .get("obligations")
        .and_then(Json::as_array)?
        .iter()
        .find(|o| s(o, "/name") == name)
        .map(|o| s(o, "/state"))
}

fn add(p: &mut Plugin, given: Option<&String>, opts: &BTreeMap<String, String>) -> Result<Json> {
    let given =
        given.ok_or_else(|| Error::new("finding add <proposal> --severity S --summary T"))?;
    let summary = proposal(p, given)?;
    let commons = s(&summary, "/commons").to_string();
    let severity = opts.get("severity").map_or("medium", String::as_str);
    if !SEVERITIES.contains(&severity) {
        return Err(Error::new(format!("--severity is one of {SEVERITIES:?}")));
    }
    let verdict = opts.get("verdict").map_or("unverified", String::as_str);
    if !VERDICTS.contains(&verdict) {
        return Err(Error::new(format!("--verdict is one of {VERDICTS:?}")));
    }
    let text = opts
        .get("summary")
        .ok_or_else(|| Error::new("--summary <at most 140 characters, no customer text>"))?;
    if text.chars().count() > 140 {
        return Err(Error::new(
            "--summary is at most 140 characters; put the rest in --claim",
        ));
    }
    let blocking = if opts.contains_key("no-block") {
        false
    } else {
        opts.contains_key("blocking")
            || (verdict == "confirmed" && matches!(severity, "high" | "critical"))
    };
    let may = p.ask("may", json!({ "action": "oblige", "commons": commons }))?;
    if s(&may, "/seat") == s(&summary, "/author") && !opts.contains_key("own") {
        return Err(Error::new(format!(
            "{} is `{}`'s work, and so is this review: whoever verifies didn't make the change (pass --own to record it anyway)",
            s(&summary, "/short"),
            s(&may, "/seat")
        )));
    }
    if blocking && may.get("may").and_then(Json::as_bool) != Some(true) {
        return Err(Error::new(format!(
            "`{}` doesn't hold `oblige {commons}`, so it can't add a blocking finding; record it with --no-block",
            s(&may, "/seat")
        )));
    }
    let line = line_of(p, &summary)?;
    let n = findings_of(p, &line)?.len() + 1;
    let name = format!("F{n}");
    let claim_text = opts.get("claim").cloned().unwrap_or_else(|| text.clone());
    let mut body = json!({
        "proposal": s(&summary, "/id"),
        "name": name,
        "severity": severity,
        "verdict": verdict,
        "blocking": blocking,
        "summary": text,
        "claim": client::hmac::content_digest(claim_text.as_bytes()),
    });
    if let Some(o) = body.as_object_mut() {
        for k in ["category", "path", "lines", "reviewer"] {
            if let Some(v) = opts.get(k) {
                o.insert(k.into(), json!(v));
            }
        }
        if let Some(cmd) = opts.get("repro") {
            let argv: Vec<&str> = cmd.split_whitespace().collect();
            if !argv.is_empty() {
                o.insert("repro".into(), json!(argv));
            }
        }
    }
    let mut drafts = vec![json!({ "kind": "finding", "body": body, "refs": [s(&summary, "/id")] })];
    if blocking {
        drafts.push(obligation(s(&summary, "/id"), "$draft:0", &name, text));
    }
    p.say(format!(
        "finding {name} on {}: {severity}, {verdict}{}",
        s(&summary, "/short"),
        if blocking { ", blocking" } else { "" }
    ))?;
    Ok(json!({ "drafts": drafts }))
}

fn list(p: &mut Plugin, given: Option<&String>, opts: &BTreeMap<String, String>) -> Result<Json> {
    let tops: Vec<Json> = match given {
        Some(g) => vec![proposal(p, g)?],
        None => p
            .ask("proposals", json!({}))?
            .as_array()
            .cloned()
            .unwrap_or_default(),
    };
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for top in &tops {
        let line = line_of(p, top)?;
        let latest = line.last().cloned().unwrap_or_else(|| top.clone());
        if !seen.insert(s(&latest, "/id").to_string()) {
            continue;
        }
        for f in findings_of(p, &line)? {
            let name = s(&f, "/body/name").to_string();
            let blocking = f.pointer("/body/blocking").and_then(Json::as_bool) == Some(true);
            let state = if blocking {
                state_of(&latest, &name)
                    .unwrap_or("not bound here")
                    .to_string()
            } else {
                "not blocking".to_string()
            };
            if !opts.contains_key("json") {
                p.say(format!(
                    "{} {name:<4} {:<8} {:<10} {:<14} {}{}  by {}",
                    s(&latest, "/short"),
                    s(&f, "/body/severity"),
                    s(&f, "/body/verdict"),
                    state,
                    s(&f, "/body/summary"),
                    match (s(&f, "/body/path"), s(&f, "/body/lines")) {
                        ("", _) => String::new(),
                        (path, "") => format!("  ({path})"),
                        (path, l) => format!("  ({path}:{l})"),
                    },
                    s(&f, "/seat")
                ))?;
            }
            out.push(json!({
                "proposal": s(&latest, "/id"), "found_on": s(&f, "/body/proposal"), "name": name,
                "severity": s(&f, "/body/severity"), "verdict": s(&f, "/body/verdict"),
                "blocking": blocking, "state": state, "summary": s(&f, "/body/summary"),
                "path": s(&f, "/body/path"), "lines": s(&f, "/body/lines"), "by": s(&f, "/seat"),
                "event": s(&f, "/id"),
            }));
        }
    }
    if out.is_empty() && !opts.contains_key("json") {
        p.say("no findings")?;
    }
    if opts.contains_key("json") {
        p.say(Json::Array(out.clone()).to_string())?;
    }
    Ok(json!({ "findings": out }))
}

/// `finding repro [<proposal>]`: on a seat that may give `repro` evidence, runs each open blocking
/// finding's reproduction in a checkout, if its program is one `[review] repro_programs` allows, and
/// signs the result: a pass means it is fixed.
fn repro(p: &mut Plugin, given: Option<&String>) -> Result<Json> {
    let allowed: Vec<String> = p
        .config()
        .get("repro_programs")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let tops: Vec<Json> = match given {
        Some(g) => vec![proposal(p, g)?],
        None => p
            .ask("proposals", json!({}))?
            .as_array()
            .cloned()
            .unwrap_or_default(),
    };
    let mut drafts = Vec::new();
    for top in &tops {
        let line = line_of(p, top)?;
        let Some(latest) = line.last().cloned() else {
            continue;
        };
        if s(&latest, "/id") != s(top, "/id") {
            continue;
        }
        let open: Vec<Json> = findings_of(p, &line)?
            .into_iter()
            .filter(|f| f.pointer("/body/blocking").and_then(Json::as_bool) == Some(true))
            .filter(|f| f.pointer("/body/repro").is_some())
            .filter(|f| {
                matches!(
                    state_of(&latest, s(f, "/body/name")),
                    Some("unmet" | "refuted" | "disputed")
                )
            })
            .collect();
        if open.is_empty() {
            continue;
        }
        let Some(revision) = latest
            .get("revision")
            .and_then(Json::as_str)
            .map(str::to_string)
        else {
            continue;
        };
        let out = p.ask(
            "domain",
            json!({ "method": "checkout", "params": { "revision": revision } }),
        )?;
        let dir = s(&out, "/dir").to_string();
        for f in open {
            let argv: Vec<String> = f
                .pointer("/body/repro")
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
            let name = s(&f, "/body/name").to_string();
            if !allowed.iter().any(|a| a == program) {
                p.say(format!(
                    "review: {name}'s reproduction runs `{program}`, which [review] repro_programs doesn't allow: not run"
                ))?;
                continue;
            }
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
                "review: {name} on {}: reproduction {}",
                s(&latest, "/short"),
                if result == "pass" {
                    "passes: fixed"
                } else {
                    result
                }
            ))?;
            let mut d = json!({
                "kind": "evidence", "obligation": name, "proposal": s(&latest, "/id"),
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
    Ok(json!({ "ran": n }))
}

fn grant(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let agent = opts
        .get("agent")
        .cloned()
        .ok_or_else(|| Error::new("review grant --agent <the reviewer's public key>"))?;
    let commons = p.field("commons").unwrap_or("main").to_string();
    let n: i64 = opts
        .get("events")
        .and_then(|n| n.parse().ok())
        .or_else(|| p.config().get("reviewer_events").and_then(Json::as_i64))
        .unwrap_or(200);
    p.say(format!(
        "granting reviewer {agent} `oblige {commons}` for {n} events: it can add findings and obligations, and clear nothing"
    ))?;
    Ok(json!({ "drafts": [
        { "kind": "share", "key": agent, "caps": [format!("oblige {commons}")], "max_events": n },
    ] }))
}

fn done(p: &mut Plugin, given: Option<&String>, opts: &BTreeMap<String, String>) -> Result<Json> {
    let given =
        given.ok_or_else(|| Error::new("review done <proposal> --scope full|scoped|mechanical"))?;
    let summary = proposal(p, given)?;
    let scope = opts.get("scope").map_or("full", String::as_str);
    if !SCOPES.contains(&scope) {
        return Err(Error::new(format!("--scope is one of {SCOPES:?}")));
    }
    let line = line_of(p, &summary)?;
    let rounds = queue::rounds_of(p, &line)?;
    let since = rounds
        .iter()
        .rev()
        .map(|r| s(r, "/body/proposal").to_string())
        .find(|id| id != s(&summary, "/id"));
    let found: Vec<Json> = findings_of(p, &line)?
        .into_iter()
        .filter(|f| s(f, "/body/proposal") == s(&summary, "/id"))
        .collect();
    let blocking = found
        .iter()
        .filter(|f| f.pointer("/body/blocking").and_then(Json::as_bool) == Some(true))
        .count();
    let mut body = json!({
        "proposal": s(&summary, "/id"),
        "scope": scope,
        "findings": found.len(),
        "blocking": blocking,
    });
    if let Some(o) = body.as_object_mut() {
        if let Some(since) = &since {
            o.insert("since".into(), json!(since));
            if let Some(prev) = line.iter().find(|x| s(x, "/id") == since) {
                o.insert(
                    "delta".into(),
                    json!(queue::delta(p, prev, &summary)?.len()),
                );
            }
        }
        if let Some(r) = opts.get("reviewers") {
            o.insert(
                "reviewers".into(),
                json!(
                    r.split(',')
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                ),
            );
        }
        if let Some(c) = opts.get("cost") {
            o.insert("cost".into(), json!(c));
        }
    }
    p.say(format!(
        "round on {}: {scope}, {} finding(s), {blocking} blocking",
        s(&summary, "/short"),
        found.len()
    ))?;
    Ok(json!({ "drafts": [ { "kind": "round", "body": body, "refs": [s(&summary, "/id")] } ] }))
}

/// A new proposal in a line of work: bind it to each blocking finding the one before left open, if the
/// signer may. Quietly otherwise.
fn status_changed(p: &mut Plugin) -> Result<Json> {
    let summary = p
        .request
        .pointer("/data/proposal")
        .cloned()
        .unwrap_or(Json::Null);
    let fresh = p.request.pointer("/data/from").is_none_or(Json::is_null);
    if !fresh || summary.get("landed").is_some_and(|l| !l.is_null()) {
        return Ok(json!({}));
    }
    let n = rebind(p, &summary)?;
    Ok(json!({ "bound": n }))
}

/// Binds a proposal to the blocking findings still open on the proposal before it in its line.
pub fn rebind(p: &mut Plugin, summary: &Json) -> Result<usize> {
    let commons = s(summary, "/commons").to_string();
    let may = p.ask("may", json!({ "action": "oblige", "commons": commons }))?;
    if may.get("may").and_then(Json::as_bool) != Some(true) {
        return Ok(0);
    }
    let line = line_of(p, summary)?;
    let id = s(summary, "/id").to_string();
    let Some(at) = line.iter().position(|x| s(x, "/id") == id) else {
        return Ok(0);
    };
    let Some(prev) = at.checked_sub(1).and_then(|i| line.get(i)) else {
        return Ok(0);
    };
    let mut drafts = Vec::new();
    for f in findings_of(p, &line)? {
        if f.pointer("/body/blocking").and_then(Json::as_bool) != Some(true) {
            continue;
        }
        let name = s(&f, "/body/name");
        let open = match state_of(prev, name) {
            Some(st) => !matches!(st, "met" | "waived"),
            None => line
                .iter()
                .find(|x| s(x, "/id") == s(&f, "/body/proposal"))
                .and_then(|x| state_of(x, name))
                .is_some_and(|st| !matches!(st, "met" | "waived")),
        };
        if open && state_of(summary, name).is_none() {
            drafts.push(obligation(&id, s(&f, "/id"), name, s(&f, "/body/summary")));
        }
    }
    let n = drafts.len();
    if n > 0 {
        p.sign(drafts)?;
        p.say(format!(
            "review: {} bound to {n} open blocking finding(s) from {}",
            s(summary, "/short"),
            s(prev, "/short")
        ))?;
    }
    Ok(n)
}
