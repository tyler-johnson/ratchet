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

pub mod decide;
pub mod queue;
pub mod ready;
pub mod recurring;
mod ui;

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
pub const SCOPES: [&str; 4] = ["full", "scoped", "mechanical", "rule"];

fn finding_schema() -> Json {
    json!({
        "type": "object",
        "required": ["proposal", "name", "severity", "verdict", "blocking", "summary", "claim"],
        "additionalProperties": false,
        "properties": {
            "proposal": { "type": "string", "maxLength": 66 },
            "name": { "type": "string", "minLength": 2, "maxLength": 16, "description": "F and hex from the finding, as F3a9c" },
            "severity": { "enum": SEVERITIES },
            "verdict": { "enum": VERDICTS },
            "blocking": { "type": "boolean" },
            "category": { "type": "string", "maxLength": 32 },
            "path": { "type": "string", "maxLength": 300 },
            "lines": { "type": "string", "maxLength": 32 },
            "sites": { "type": "array", "maxItems": 64, "description": "every place the finding is about, its path and lines first where given",
                       "items": { "type": "object", "required": ["path"], "additionalProperties": false,
                                  "properties": { "path": { "type": "string", "minLength": 1, "maxLength": 300 },
                                                  "lines": { "type": "string", "maxLength": 32 } } } },
            "summary": { "type": "string", "minLength": 1, "maxLength": 140 },
            "claim": { "type": "string", "maxLength": 100, "description": "a digest of the whole finding, kept where the review is" },
            "repro": { "type": "array", "maxItems": 32, "items": { "type": "string", "maxLength": 400 }, "description": "a command that passes once it is fixed" },
            "reviewer": { "type": "string", "maxLength": 32, "description": "which reviewer found it: code, security, intent" },
            "clears": { "type": "array", "maxItems": 2, "items": { "enum": ["answer", "repro"] }, "description": "the evidence kinds its obligation takes" },
            "where": { "enum": WHERE, "description": "where it was found against the line's earlier rounds: the first round, the delta, code an earlier round changed, code unchanged since the first round (a first-round miss), or nowhere a diff places" },
            "decision": { "type": "string", "maxLength": 16, "description": "the finding whose decided rule this one says is broken" }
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
            "cost": { "type": "string", "maxLength": 64 },
            "cause": { "type": "array", "maxItems": 6, "items": { "enum": CAUSES }, "description": "why the round happened" },
            "pass": { "type": "string", "minLength": 1, "maxLength": 32, "description": "which review pass this was, as brief or second" },
            "then": { "type": "string", "minLength": 1, "maxLength": 32, "description": "the pass due next on this proposal, as a second opinion once a brief passed" },
            "asks": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 16 }, "description": "the findings this round puts to the author for a decision" },
            "misses": { "type": "integer", "minimum": 0, "maximum": 1000, "description": "findings on code unchanged since the line's first round" },
            "decisions": { "type": "array", "maxItems": 64, "items": { "type": "string", "maxLength": 16 }, "description": "the findings whose decided rules this round checked where they reach" }
        }
    })
}

/// Where a finding was found against its line's earlier rounds: `first` (the first round), `delta` (what
/// changed since the round before), `earlier` (code an earlier round changed, not this delta), `miss`
/// (code unchanged since the first round: the first round missed it), `unplaced` (no diff places it).
pub const WHERE: [&str; 5] = ["first", "delta", "earlier", "miss", "unplaced"];

/// What a signals event asks of its proposal's author: a round, a sweep of the whole change, only a
/// reply with no push, or a mechanical round that applies suggested edits as they are.
pub const ACTIONS: [&str; 4] = ["respond", "recheck", "reply", "mechanical"];

/// Why a round happens, on its signals event and its `round` record: a person's review, an agent's
/// finding, a failed check, a conflict with the base, the author's own push, a request for a sweep, a
/// decision whose rule reaches past the delta.
pub const CAUSES: [&str; 7] = [
    "review", "finding", "ci", "conflict", "push", "request", "decision",
];

/// What `review.signals` holds: outside events since a pull request's (or a forge's equivalent's) last
/// round, which give its proposal's author work. Any service plugin may draft it; the queue reads it
/// only to make work, and nothing judges by it. No text and no names: an item is a type and an opaque
/// id, as `ci:<head>:<check>`, `conflict:<base>`, `comment:<id>`, `thread:<id>`.
fn signals_schema() -> Json {
    json!({
        "type": "object",
        "required": ["proposal", "source", "ref", "action", "items", "read_to"],
        "additionalProperties": false,
        "properties": {
            "proposal": { "type": "string", "maxLength": 66 },
            "source": { "type": "string", "minLength": 1, "maxLength": 32, "description": "the plugin that read them, as github" },
            "ref": { "type": "string", "minLength": 1, "maxLength": 200, "description": "what they are about in the source, as owner/name#12" },
            "action": { "enum": ACTIONS },
            "causes": { "type": "array", "maxItems": 6, "items": { "enum": CAUSES }, "description": "why the round happens" },
            "items": { "type": "array", "maxItems": 64, "items": { "type": "string", "minLength": 1, "maxLength": 160 } },
            "read_to": { "type": "integer", "minimum": 0, "maximum": 100_000_000_000_000_i64, "description": "the watermark: milliseconds since the epoch the source was read up to" },
            "base": { "type": "string", "maxLength": 64, "description": "the base's revision when read" }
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
                "finding add <proposal> --severity S --summary T [--verdict V] [--blocking] [--repro CMD] [--site P:L ...]; finding list|repro [<proposal>]; finding recurring [--json]; finding decide <F> fix|defer|wontfix [--reason T] [--rule T --applies-to P,Q]",
            ),
            c(
                "review",
                "review grant --agent <key>; review done <proposal> --scope full|scoped|mechanical|rule [--cause C] [--pass P] [--then Q] [--asks F1,F2] [--misses N] [--decisions F1,F2]; review queue [--json]",
            ),
            c(
                "ready",
                "ready <proposal> [--note T] [--undo]: the line's person says it is ready for review; ready --list [--json]",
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
                name: "review.signals".into(),
                schema: signals_schema(),
                trust: Some("member".into()),
                requires: None,
                about: "outside events since the last round that give a proposal's author work; none judges anything"
                    .into(),
            },
            KindDef {
                name: decide::KIND.into(),
                schema: decide::schema(),
                trust: Some("member".into()),
                requires: None,
                about: "the author's decision on a non-blocking finding: fix, defer or won't fix; it clears nothing"
                    .into(),
            },
            KindDef {
                name: ready::KIND.into(),
                schema: ready::schema(),
                trust: Some("member".into()),
                requires: None,
                about: "the line's person says it is ready for review, or takes that back; from their seat's own key"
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
            "review.signals".into(),
            decide::KIND.into(),
            ready::KIND.into(),
            "obligation".into(),
            "evidence".into(),
            "share".into(),
        ],
        queries: vec![
            "queue".into(),
            "repros".into(),
            "findings".into(),
            "recurring".into(),
            "ui".into(),
        ],
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            let (mut pos, opts) = plugin::flags(
                &p.args(),
                &["blocking", "no-block", "json", "own", "undo", "list"],
            );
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
                ("finding", Some("recurring")) => recurring::run(p, opts.contains_key("json")),
                ("finding", Some("decide")) => decide::run(p, &pos, &opts),
                ("review", Some("grant")) => grant(p, &opts),
                ("review", Some("done")) => done(p, pos.get(1), &opts),
                ("review", Some("queue") | None) => queue::run(p, opts.contains_key("json")),
                ("ready", _) => ready::run(p, &pos, &opts),
                (c, s) => Err(Error::new(format!("no `{c} {}`", s.unwrap_or("")))),
            }
        }
        "hook" if p.field("hook") == Some("status-changed") => status_changed(p),
        "query" if p.field("method") == Some("queue") => Ok(json!({ "items": queue::items(p)? })),
        "query" if p.field("method") == Some("repros") => query_repros(p),
        "query" if p.field("method") == Some("findings") => query_findings(p),
        "query" if p.field("method") == Some("recurring") => {
            Ok(json!({ "recurring": recurring::categories(p)? }))
        }
        "query" if p.field("method") == Some("ui") => ui::panels(p),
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

/// Every proposal of a line of work, oldest first: by where its first `ratchet.revision` was admitted,
/// which follows what each event had seen, never a time its signer claims.
pub(crate) fn line_of(p: &mut Plugin, summary: &Json) -> Result<Vec<Json>> {
    let key = line_key(summary);
    let all = p
        .ask("proposals", json!({ "all": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut first: BTreeMap<String, usize> = BTreeMap::new();
    for (i, e) in events_any(p, "ratchet.revision")?.iter().enumerate() {
        first.entry(s(e, "/body/proposal").to_string()).or_insert(i);
    }
    let mut line: Vec<Json> = all.into_iter().filter(|x| line_key(x) == key).collect();
    line.sort_by_key(|x| {
        (
            first.get(s(x, "/id")).copied().unwrap_or(usize::MAX),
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

/// What clears a finding's obligation: a member's `answer`, and CI's `repro` only where the team turned
/// reproductions on and the finding has one. Fixed when the finding is signed.
fn clears(f: &Json) -> Vec<String> {
    f.pointer("/body/clears")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| vec!["answer".into()])
}

/// The definition of a blocking finding's obligation: kept from the author, cleared by the kinds the
/// finding names. Its question is the finding's id, so every proposal it binds gets the same
/// definition, and evidence that carries carries.
fn definition(finding_id: &str, kinds: &[String]) -> Json {
    json!({ "kinds": kinds, "apart": "author", "question": finding_id, "keep_question": true })
}

/// The draft of a blocking finding's obligation on a proposal.
pub(crate) fn obligation(
    proposal: &str,
    finding_id: &str,
    kinds: &[String],
    name: &str,
    summary: &str,
) -> Json {
    json!({
        "kind": "obligation",
        "proposal": proposal,
        "name": name,
        "about": summary,
        "obligation": definition(finding_id, kinds),
    })
}

/// The id of a finding's obligation on a commons, from the core.
pub(crate) fn obligation_id(p: &mut Plugin, commons: &str, f: &Json) -> Result<String> {
    let r = p.ask(
        "obligation-id",
        json!({ "commons": commons, "obligation": definition(s(f, "/id"), &clears(f)) }),
    )?;
    Ok(s(&r, "/id").to_string())
}

/// The state of an obligation in a summary, by its id.
pub(crate) fn state_by_id<'a>(summary: &'a Json, id: &str) -> Option<&'a str> {
    summary
        .get("obligations")
        .and_then(Json::as_array)?
        .iter()
        .find(|o| s(o, "/id") == id)
        .map(|o| s(o, "/state"))
}

pub(crate) fn blocking(f: &Json) -> bool {
    f.pointer("/body/blocking").and_then(Json::as_bool) == Some(true)
}

/// A value safe as a reproduction's argument: no option, no shell, no path out.
fn safe_arg(a: &str) -> bool {
    !a.is_empty()
        && !a.starts_with('-')
        && !a.contains("..")
        && a.len() <= 200
        && a.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '/' | '='))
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
    let is_blocking = if opts.contains_key("no-block") {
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
    if is_blocking && may.get("may").and_then(Json::as_bool) != Some(true) {
        return Err(Error::new(format!(
            "`{}` doesn't hold `oblige {commons}`, so it can't add a blocking finding; record it with --no-block",
            s(&may, "/seat")
        )));
    }
    let repro: Option<Vec<String>> = match opts.get("repro") {
        Some(cmd) => {
            let argv: Vec<String> = cmd.split_whitespace().map(str::to_string).collect();
            if argv.is_empty() || !argv.iter().all(|a| safe_arg(a)) {
                return Err(Error::new(
                    "--repro is a program and plain arguments: no options, no shell, no `..`",
                ));
            }
            Some(argv)
        }
        None => None,
    };
    let repro_on = p.config().get("repro").and_then(Json::as_bool) == Some(true);
    let kinds: Vec<String> = if repro_on && repro.is_some() {
        vec!["answer".into(), "repro".into()]
    } else {
        vec!["answer".into()]
    };
    let sites = sites_of(&p.args(), opts)?;
    let claim_text = opts.get("claim").cloned().unwrap_or_else(|| text.clone());
    let claim = client::hmac::content_digest(claim_text.as_bytes());
    // A name from the finding itself, so two reviewers who didn't see each other don't both make F1.
    let line = line_of(p, &summary)?;
    let taken: Vec<String> = findings_of(p, &line)?
        .iter()
        .map(|f| s(f, "/body/name").to_string())
        .collect();
    let seed = client::hmac::content_digest(
        format!("{} {} {}", s(&summary, "/id"), s(&may, "/grant"), claim).as_bytes(),
    );
    let hexpart = seed.get(7..).unwrap_or("0000000000");
    let name = [4, 6, 8, 10]
        .iter()
        .map(|n| format!("F{}", hexpart.get(..*n).unwrap_or(hexpart)))
        .find(|n| !taken.contains(n))
        .ok_or_else(|| Error::new("this finding is recorded already"))?;
    let mut body = json!({
        "proposal": s(&summary, "/id"),
        "name": name,
        "severity": severity,
        "verdict": verdict,
        "blocking": is_blocking,
        "summary": text,
        "claim": claim,
        "clears": kinds,
    });
    if let Some(o) = body.as_object_mut() {
        for k in ["category", "path", "lines", "reviewer", "decision"] {
            if let Some(v) = opts.get(k) {
                o.insert(k.into(), json!(v));
            }
        }
        if let Some(w) = opts.get("where") {
            if !WHERE.contains(&w.as_str()) {
                return Err(Error::new(format!("--where is one of {WHERE:?}")));
            }
            o.insert("where".into(), json!(w));
        }
        if let Some(argv) = &repro {
            o.insert("repro".into(), json!(argv));
        }
        if !sites.is_empty() {
            o.insert("sites".into(), json!(sites));
        }
    }
    let mut drafts = vec![json!({ "kind": "finding", "body": body, "refs": [s(&summary, "/id")] })];
    if is_blocking {
        drafts.push(obligation(
            s(&summary, "/id"),
            "$draft:0",
            &kinds,
            &name,
            text,
        ));
    }
    p.say(format!(
        "finding {name} on {}: {severity}, {verdict}{}",
        s(&summary, "/short"),
        if is_blocking { ", blocking" } else { "" }
    ))?;
    Ok(json!({ "drafts": drafts }))
}

/// A finding's `sites`: its `--path` and `--lines` first where given, then each `--site P[:L]` in the
/// order given, each once, at most 64.
fn sites_of(args: &[String], opts: &BTreeMap<String, String>) -> Result<Vec<Json>> {
    let mut given: Vec<(String, String)> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = match a.strip_prefix("--site") {
            Some("") => it.next().cloned().unwrap_or_default(),
            Some(rest) if rest.starts_with('=') => rest.get(1..).unwrap_or("").to_string(),
            _ => continue,
        };
        let (path, lines) = match v.rsplit_once(':') {
            Some((path, lines))
                if !lines.is_empty()
                    && lines
                        .chars()
                        .all(|c| c.is_ascii_digit() || matches!(c, '-' | 'L')) =>
            {
                (path.to_string(), lines.to_string())
            }
            _ => (v.clone(), String::new()),
        };
        if path.is_empty() || path.len() > 300 || lines.len() > 32 {
            return Err(Error::new(
                "--site is a path, and optionally `:` and its lines, as src/a.rs:12-18",
            ));
        }
        given.push((path, lines));
    }
    if given.is_empty() {
        return Ok(Vec::new());
    }
    let mut all: Vec<(String, String)> = Vec::new();
    if let Some(path) = opts.get("path") {
        all.push((path.clone(), opts.get("lines").cloned().unwrap_or_default()));
    }
    for g in given {
        if !all.contains(&g) {
            all.push(g);
        }
    }
    if all.len() > 64 {
        return Err(Error::new("a finding names at most 64 sites"));
    }
    Ok(all
        .into_iter()
        .map(|(path, lines)| {
            if lines.is_empty() {
                json!({ "path": path })
            } else {
                json!({ "path": path, "lines": lines })
            }
        })
        .collect())
}

/// A finding's state on a proposal: its obligation's, by id, when it blocks.
fn finding_state(p: &mut Plugin, on: &Json, f: &Json) -> Result<String> {
    if !blocking(f) {
        return Ok("not blocking".into());
    }
    let id = obligation_id(p, s(on, "/commons"), f)?;
    Ok(state_by_id(on, &id).unwrap_or("not bound here").to_string())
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
            let state = finding_state(p, &latest, &f)?;
            if !opts.contains_key("json") {
                p.say(format!(
                    "{} {name:<6} {:<8} {:<10} {:<14} {}{}  by {}",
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
                "blocking": blocking(&f), "state": state, "summary": s(&f, "/body/summary"),
                "path": s(&f, "/body/path"), "lines": s(&f, "/body/lines"), "by": s(&f, "/seat"),
                "event": s(&f, "/id"), "where": s(&f, "/body/where"),
                "sites": f.pointer("/body/sites").cloned().unwrap_or(json!([])),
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

fn run_in(dir: &str, argv: &[String]) -> &'static str {
    let Some((program, args)) = argv.split_first() else {
        return "unable";
    };
    match std::process::Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
    {
        Ok(st) if st.success() => "pass",
        Ok(_) => "fail",
        Err(_) => "unable",
    }
}

fn checkout(p: &mut Plugin, revision: &str) -> Result<String> {
    let out = p.ask(
        "domain",
        json!({ "method": "checkout", "params": { "revision": revision } }),
    )?;
    Ok(s(&out, "/dir").to_string())
}

fn release_dir(p: &mut Plugin, dir: &str) {
    let _ = p.ask(
        "domain",
        json!({ "method": "release", "params": { "dir": dir } }),
    );
}

/// The reproductions a proposal's line of work has to run, if it is the line's latest: each open
/// blocking finding a reproduction can clear, whose program `[review] repro_programs` allows with plain
/// arguments, and whose found-on proposal's revision is known. Each is `{ finding, obligation, proposal,
/// found_on, revision, command }`: what `finding repro` runs, and what `ratchet-github` runs as two jobs
/// per finding on GitHub, the first on `found_on`, where it must fail, the second on the latest.
fn repros_of(p: &mut Plugin, top: &Json) -> Result<Vec<Json>> {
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
    let line = line_of(p, top)?;
    let Some(latest) = line.last().cloned() else {
        return Ok(Vec::new());
    };
    if s(&latest, "/id") != s(top, "/id") {
        return Ok(Vec::new());
    }
    let Some(revision) = latest
        .get("revision")
        .and_then(Json::as_str)
        .map(str::to_string)
    else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for f in findings_of(p, &line)? {
        if !blocking(&f) || !clears(&f).iter().any(|k| k == "repro") {
            continue;
        }
        let ob = obligation_id(p, s(&latest, "/commons"), &f)?;
        if !matches!(
            state_by_id(&latest, &ob),
            Some("unmet" | "refuted" | "disputed")
        ) {
            continue;
        }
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
        let name = s(&f, "/body/name").to_string();
        let Some(program) = argv.first() else {
            continue;
        };
        if !allowed.iter().any(|a| a == program) || !argv.iter().all(|a| safe_arg(a)) {
            p.say(format!(
                "review: {name}'s reproduction runs `{program}`, which [review] repro_programs doesn't allow, or takes options: not run"
            ))?;
            continue;
        }
        let found_on = line
            .iter()
            .find(|x| s(x, "/id") == s(&f, "/body/proposal"))
            .and_then(|x| x.get("revision").and_then(Json::as_str))
            .map(str::to_string);
        let Some(found_on) = found_on else {
            p.say(format!(
                "review: {name}: the proposal it was found on isn't here"
            ))?;
            continue;
        };
        out.push(json!({
            "finding": name, "obligation": ob, "proposal": s(&latest, "/id"),
            "found_on": found_on, "revision": revision, "command": argv,
        }));
    }
    Ok(out)
}

/// The query `repros`, for `{ "proposal": <id> }`: `repros_of` it, or none while reproductions are off.
fn query_repros(p: &mut Plugin) -> Result<Json> {
    if p.config().get("repro").and_then(Json::as_bool) != Some(true) {
        return Ok(json!({ "repros": [] }));
    }
    let given = p
        .request
        .pointer("/params/proposal")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    if given.is_empty() {
        return Ok(json!({ "repros": [] }));
    }
    let top = proposal(p, &given)?;
    Ok(json!({ "repros": repros_of(p, &top)? }))
}

/// The query `findings`, for `{ "proposal": <id> }`: every finding on its line of work, each with its
/// state on the line's latest proposal, and the line's rounds, for a service to show, as
/// `ratchet-github`'s brief does. Null for a proposal that isn't here.
fn query_findings(p: &mut Plugin) -> Result<Json> {
    let given = p
        .request
        .pointer("/params/proposal")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    if given.is_empty() {
        return Ok(Json::Null);
    }
    let Ok(top) = proposal(p, &given) else {
        return Ok(Json::Null);
    };
    let line = line_of(p, &top)?;
    let latest = line.last().cloned().unwrap_or_else(|| top.clone());
    let found = findings_of(p, &line)?;
    let decided = decide::decisions_of(p, &line, &found)?;
    let person = ready::person_categories(p.config());
    let mut out = Vec::new();
    for f in &found {
        let state = finding_state(p, &latest, f)?;
        let d = decided.get(s(f, "/id"));
        out.push(json!({
            "name": s(f, "/body/name"), "found_on": s(f, "/body/proposal"),
            "severity": s(f, "/body/severity"), "verdict": s(f, "/body/verdict"),
            "blocking": blocking(f), "state": state, "summary": s(f, "/body/summary"),
            "path": s(f, "/body/path"), "lines": s(f, "/body/lines"),
            "category": s(f, "/body/category"), "reviewer": s(f, "/body/reviewer"),
            "clears": clears(f), "by": s(f, "/seat"), "event": s(f, "/id"),
            "where": s(f, "/body/where"),
            "decision": d.map(|d| s(d, "/body/decision")),
            "reason": d.map(|d| s(d, "/body/reason")),
            "decided_by": d.map(|d| s(d, "/seat")),
            "rule": d.map(|d| s(d, "/body/rule")),
            "breaks": s(f, "/body/decision"),
            "applies_to": d.map(|d| d.pointer("/body/applies_to").cloned().unwrap_or(json!([]))),
            "sites": f.pointer("/body/sites").cloned().unwrap_or(json!([])),
            "person": ready::for_person(f, &person),
        }));
    }
    let rounds: Vec<Json> = queue::rounds_of(p, &line)?
        .iter()
        .map(|r| {
            let mut body = r.get("body").cloned().unwrap_or(Json::Null);
            if let Some(o) = body.as_object_mut() {
                o.insert("by".into(), json!(s(r, "/seat")));
            }
            body
        })
        .collect();
    let asks = decide::pending_asks(p, &line, &found, &decided)?;
    let ready = if ready::on(p.config()) {
        let signals = events(p, "review.signals")?;
        let requires = ready::requires(p.config())?;
        json!({
            "on": true,
            "ready": ready::is_ready(p, &line, &latest, &signals)?,
            "open": ready::open(p, &line, &latest, &signals, &requires)?,
        })
    } else {
        json!({ "on": false })
    };
    Ok(json!({
        "latest": s(&latest, "/id"), "findings": out, "rounds": rounds, "asks": asks, "ready": ready,
    }))
}

/// `finding repro [<proposal>]`: with `[review] repro = true`, on a seat that may give `repro`
/// evidence, runs each open blocking finding's reproduction, if `[review] repro_programs` allows its
/// program. It must fail on the proposal it was found on, so a reproduction that never reproduced
/// can't pass, and then pass on the latest one: that is the `repro` pass. Never where the signing key is
/// in the environment, since the code it runs could read it.
fn repro(p: &mut Plugin, given: Option<&String>) -> Result<Json> {
    if p.config().get("repro").and_then(Json::as_bool) != Some(true) {
        return Err(Error::new(
            "reproductions are off: set [review] repro = true to let CI clear a finding by its reproduction",
        ));
    }
    if p.var("RATCHET_SIGNING_KEY_IN_ENV").is_some() {
        return Err(Error::new(
            "the signing key is in this process's environment, where the proposal's code could read it: \
             run reproductions where no key is, not with --key-env",
        ));
    }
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
        for r in repros_of(p, top)? {
            let argv: Vec<String> = r
                .get("command")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let (name, revision) = (s(&r, "/finding"), s(&r, "/revision"));
            let dir = checkout(p, s(&r, "/found_on"))?;
            let before = run_in(&dir, &argv);
            release_dir(p, &dir);
            if before != "fail" {
                p.say(format!(
                    "review: {name}'s reproduction doesn't fail where it was found ({before}): it shows nothing; a member answers it"
                ))?;
                continue;
            }
            let dir = checkout(p, revision)?;
            let result = run_in(&dir, &argv);
            release_dir(p, &dir);
            p.say(format!(
                "review: {name} on {}: reproduction {}",
                s(top, "/short"),
                if result == "pass" {
                    "passes: fixed"
                } else {
                    result
                }
            ))?;
            let mut d = json!({
                "kind": "evidence", "obligation": s(&r, "/obligation"), "proposal": s(&r, "/proposal"),
                "result": result, "revision": revision, "note": argv.join(" "),
            });
            if result == "unable"
                && let Some(o) = d.as_object_mut()
            {
                let program = argv.first().map_or("", String::as_str);
                o.insert("reason".into(), json!(format!("couldn't start {program}")));
            }
            drafts.push(d);
        }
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
    let me = p.ask(
        "may",
        json!({ "action": "oblige", "commons": s(&summary, "/commons") }),
    )?;
    if s(&me, "/seat") == s(&summary, "/author") && !opts.contains_key("own") {
        return Err(Error::new(format!(
            "{} is `{}`'s work: its review is someone else's to record",
            s(&summary, "/short"),
            s(&me, "/seat")
        )));
    }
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
    let blocking = found.iter().filter(|f| blocking(f)).count();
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
        for k in ["pass", "then"] {
            if let Some(v) = opts.get(k).filter(|v| !v.is_empty()) {
                o.insert(k.into(), json!(v));
            }
        }
        if let Some(a) = opts.get("asks") {
            let asks: Vec<&str> = a
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            o.insert("asks".into(), json!(asks));
        }
        if let Some(d) = opts.get("decisions") {
            let names: Vec<&str> = d
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            o.insert("decisions".into(), json!(names));
        }
        if let Some(m) = opts.get("misses") {
            let n: u64 = m
                .parse()
                .map_err(|_| Error::new("--misses takes a number"))?;
            o.insert("misses".into(), json!(n));
        }
        if let Some(c) = opts.get("cause") {
            let causes: Vec<&str> = c
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            if let Some(bad) = causes.iter().find(|x| !CAUSES.contains(x)) {
                return Err(Error::new(format!(
                    "--cause is some of {CAUSES:?}, not `{bad}`"
                )));
            }
            o.insert("cause".into(), json!(causes));
        }
    }
    p.say(format!(
        "round on {}: {scope}, {} finding(s), {blocking} blocking",
        s(&summary, "/short"),
        found.len()
    ))?;
    Ok(json!({ "drafts": [ { "kind": "round", "body": body, "refs": [s(&summary, "/id")] } ] }))
}

/// A new proposal in a line of work: bind it to each blocking finding still open, if the signer may.
/// Quietly otherwise.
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

/// Binds a proposal to every blocking finding of its line that no proposal settled: one whose
/// obligation is met or waived on some proposal of the line is answered, and every other binds. It
/// doesn't depend on the order of the line, which an author could shape.
pub fn rebind(p: &mut Plugin, summary: &Json) -> Result<usize> {
    let commons = s(summary, "/commons").to_string();
    let may = p.ask("may", json!({ "action": "oblige", "commons": commons }))?;
    if may.get("may").and_then(Json::as_bool) != Some(true) {
        return Ok(0);
    }
    let line = line_of(p, summary)?;
    let id = s(summary, "/id").to_string();
    let mut drafts = Vec::new();
    for f in findings_of(p, &line)? {
        if !blocking(&f) {
            continue;
        }
        let ob = obligation_id(p, &commons, &f)?;
        let settled = line
            .iter()
            .any(|x| matches!(state_by_id(x, &ob), Some("met" | "waived")));
        if !settled && state_by_id(summary, &ob).is_none() {
            drafts.push(obligation(
                &id,
                s(&f, "/id"),
                &clears(&f),
                s(&f, "/body/name"),
                s(&f, "/body/summary"),
            ));
        }
    }
    let n = drafts.len();
    // The author's ready, as an obligation, where `[review] ready_obligation` says so.
    let mut bound_ready = false;
    if ready::obligation_on(p.config()) {
        let seat = s(summary, "/author").to_string();
        let ob = ready::obligation_id(p, &commons, &seat)?;
        if !seat.is_empty() && state_by_id(summary, &ob).is_none() {
            drafts.push(ready::obligation(&id, &seat));
            bound_ready = true;
        }
    }
    if !drafts.is_empty() {
        p.sign(drafts)?;
    }
    if n > 0 {
        p.say(format!(
            "review: {} bound to {n} open blocking finding(s)",
            s(summary, "/short")
        ))?;
    }
    if bound_ready {
        p.say(format!(
            "review: {} bound to its author's ready",
            s(summary, "/short")
        ))?;
    }
    Ok(n + usize::from(bound_ready))
}
