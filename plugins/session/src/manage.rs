//! What a person does with sessions: `session list`, `session release`, `session doctor`, and
//! `ratchet answer`.

use crate::agent::{Agent, usage_line};
use crate::config::Config;
use crate::record::{all, caps, find, usage};
use crate::{repo, s};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::process::{Command, Stdio};

/// `session list [--json]`: every session here, with its state, and why a held one is held.
pub fn list(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (_, opts) = plugin::flags(args, &["json"]);
    let rows = rows(p)?;
    if opts.contains_key("json") {
        p.say(Json::Array(rows.clone()).to_string())?;
    } else if rows.is_empty() {
        p.say("session: none here")?;
    } else {
        for row in &rows {
            let mut line = format!(
                "{:<40} {:<9} {:<10} {}",
                s(row, "/session"),
                s(row, "/state"),
                s(row, "/agent"),
                s(row, "/item")
            );
            for (k, label) in [
                ("why", "held: "),
                ("question", "asks: "),
                ("gate", "waits on "),
                ("url", "at "),
            ] {
                let v = s(row, &format!("/{k}"));
                if !v.is_empty() {
                    line.push_str(&format!("  {label}{v}"));
                }
            }
            p.say(line)?;
        }
    }
    Ok(json!({ "sessions": rows }))
}

/// Every session here as `session list --json` gives it; the query `sessions`.
pub fn rows(p: &mut Plugin) -> Result<Vec<Json>> {
    let mut rows = Vec::new();
    for r in all(p)? {
        let state = r.state();
        let orphaned = matches!(
            state.as_str(),
            "starting" | "running" | "blocked" | "deferred"
        ) && !r.driven();
        rows.push(json!({
            "session": r.id(), "role": s(&r.data, "/role"), "agent": s(&r.data, "/agent"),
            "kind": s(&r.data, "/kind"), "state": if orphaned { "orphaned".to_string() } else { state },
            "item": s(&r.data, "/item/item"), "worktree": r.worktree().map(|w| w.to_string_lossy().into_owned()),
            "why": r.data.pointer("/hold/why"), "question": r.data.pointer("/question/text"),
            "gate": r.data.get("gate"), "url": r.data.get("url"), "usage": r.data.get("usage"),
            "restarts": r.data.get("restarts"),
        }));
    }
    Ok(rows)
}

/// Ends this signer's latest claim of an item with an outcome, as `ratchet work run` would have.
pub fn end_claim(p: &mut Plugin, item: &str, outcome: &str) -> Result<Option<String>> {
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let grant = s(&me, "/grant").to_string();
    let claims = p.ask("events", json!({ "kind": "work.claim", "trusted": true }))?;
    let latest = claims
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| s(c, "/body/item") == item && s(c, "/grant") == grant)
        .max_by_key(|c| c.get("time").and_then(Json::as_i64).unwrap_or(0));
    let Some(claim) = latest else {
        return Ok(None);
    };
    let id = s(&claim, "/id").to_string();
    p.sign(vec![
        json!({ "kind": "work.done", "body": { "claim": id, "outcome": outcome } }),
    ])?;
    Ok(Some(id))
}

/// `session release <session> [--force]`: lets a held session go. Its worktree is removed only when
/// nothing would be lost, unless `--force`; the cleanup commands run; its item's claim is given back,
/// so the work can be taken again.
pub fn release(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["force"]);
    let given = pos
        .first()
        .ok_or_else(|| Error::new("session release <session> [--force]"))?;
    let force = opts.contains_key("force");
    let cfg = Config::load(p)?;
    let mut rec = find(p, given)?;
    if rec.driven() {
        return Err(Error::new(format!(
            "session {} is being driven by its runner ({}); it isn't held",
            rec.id(),
            rec.state()
        )));
    }
    let id = rec.id();
    let was = rec.state();
    if rec.hosted() {
        if let Ok(a) = Agent::open(p, s(&rec.data, "/agent"))
            && a.can("stop")
            && was != "held"
        {
            let _ = a.call(
                p,
                "stop",
                json!({ "session": id, "handle": rec.data.get("handle") }),
            );
        }
    } else {
        let argv = cfg.ratchet();
        let _ = Command::new(argv.first().map_or("ratchet", String::as_str))
            .args(argv.get(1..).unwrap_or_default())
            .args(["mux", "close", &id])
            .current_dir(repo(p)?)
            .env_clear()
            .envs(&p.env)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let role = cfg.role(s(&rec.data, "/role"));
    if let Some(why) = crate::runner::teardown(p, &cfg, &role, &mut rec, force)? {
        return Err(Error::new(format!(
            "session {id} still holds work: {why}; look at {}, or `ratchet session release {id} --force` drops it",
            rec.worktree()
                .map_or_else(String::new, |w| w.to_string_lossy().into_owned())
        )));
    }
    let item = s(&rec.data, "/item/item").to_string();
    let claim = if item.is_empty() {
        None
    } else {
        end_claim(p, &item, "released")?
    };
    p.say(format!(
        "session {id}: released{}",
        if claim.is_some() {
            "; its item may be taken again"
        } else {
            ""
        }
    ))?;
    Ok(json!({ "released": id, "claim": claim }))
}

/// `session doctor [--json]`: for each role, the agents that do it and whether each is ready, or that
/// a person does it; and the room this machine has.
pub fn doctor(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (_, opts) = plugin::flags(args, &["json"]);
    let cfg = Config::load(p)?;
    let mut rows = Vec::new();
    for role in cfg.roles() {
        let r = cfg.role(&role);
        let agents = r.agents();
        if agents.is_empty() {
            rows.push(json!({ "role": role, "agents": [], "person": true }));
            continue;
        }
        let mut seen = Vec::new();
        for a in &agents {
            let row = match Agent::open(p, a) {
                Ok(agent) => {
                    let check = agent
                        .check(p)
                        .unwrap_or_else(|e| json!({ "ok": false, "why": e.0 }));
                    json!({ "agent": a, "kind": s(&agent.caps, "/kind"), "caps": agent.caps, "check": check })
                }
                Err(e) => json!({ "agent": a, "check": { "ok": false, "why": e.0 } }),
            };
            seen.push(row);
        }
        rows.push(json!({ "role": role, "agents": seen, "person": false }));
    }
    let records = all(p)?;
    let now = usage(&records);
    let cap = caps(&cfg);
    let room = json!({
        "sessions": [now.sessions, cap.sessions], "worktrees": [now.worktrees, cap.worktrees],
        "hosted": [now.hosted, cap.hosted],
        "held": records.iter().filter(|r| r.state() == "held").count(),
    });
    if opts.contains_key("json") {
        p.say(json!({ "roles": rows, "room": room }).to_string())?;
    } else {
        for row in &rows {
            let role = s(row, "/role");
            if row.get("person").and_then(Json::as_bool) == Some(true) {
                p.say(format!(
                    "{role:<14} no agent: a person does it (set [session.role.{role}] agents)"
                ))?;
                continue;
            }
            for a in row
                .get("agents")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default()
            {
                let ok = a.pointer("/check/ok").and_then(Json::as_bool) == Some(true);
                let spent =
                    a.pointer("/check/limits/exhausted").and_then(Json::as_bool) == Some(true);
                p.say(format!(
                    "{role:<14} {:<16} {:<7} {}",
                    s(&a, "/agent"),
                    s(&a, "/kind"),
                    if !ok {
                        format!("not ready: {}", s(&a, "/check/why"))
                    } else if spent {
                        "ready, limits spent: work waits".to_string()
                    } else {
                        "ready".to_string()
                    }
                ))?;
            }
        }
        p.say(format!(
            "room: {}/{} sessions, {}/{} worktrees, {}/{} hosted; {} held",
            now.sessions,
            cap.sessions,
            now.worktrees,
            cap.worktrees,
            now.hosted,
            cap.hosted,
            s(&room, "/held")
        ))?;
        for r in records.iter().filter(|r| r.data.get("usage").is_some()) {
            if let Some(u) = r.data.get("usage") {
                p.say(format!("{}: {}", r.id(), usage_line(u)))?;
            }
        }
    }
    Ok(json!({ "roles": rows, "room": room }))
}

/// `answer`: lists the questions no person has answered; `answer <question> <text...>` answers one.
pub fn answer(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, _) = plugin::flags(args, &[]);
    let questions = p
        .ask(
            "events",
            json!({ "kind": "session.question", "trusted": true }),
        )?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let Some(given) = pos.first() else {
        let mut open = Vec::new();
        for q in &questions {
            let id = s(q, "/id").to_string();
            if crate::ask::ledger_answer(p, &id)?.is_none() {
                p.say(format!(
                    "{}  {} on {} ({}): {}",
                    s(q, "/short"),
                    s(q, "/body/session"),
                    s(q, "/body/machine"),
                    s(q, "/seat"),
                    s(q, "/body/question")
                ))?;
                open.push(id);
            }
        }
        if open.is_empty() {
            p.say("answer: no question waits")?;
        }
        return Ok(json!({ "open": open }));
    };
    let given = given.to_ascii_lowercase();
    let hits: Vec<&Json> = questions
        .iter()
        .filter(|q| {
            let id = s(q, "/id");
            id == given
                || id.starts_with(&given)
                || id.get(2..).is_some_and(|h| h.starts_with(&given))
        })
        .collect();
    let [q] = hits.as_slice() else {
        return Err(Error::new(format!(
            "`{given}` names {} questions",
            hits.len()
        )));
    };
    let text = pos.get(1..).unwrap_or_default().join(" ");
    if text.trim().is_empty() {
        return Err(Error::new("answer <question> <text...>"));
    }
    let id = s(q, "/id").to_string();
    p.say(format!(
        "answering {}'s question: {}",
        s(q, "/body/session"),
        s(q, "/body/question")
    ))?;
    Ok(json!({ "drafts": [
        { "kind": "session.answer", "body": { "question": id, "answer": text.chars().take(2000).collect::<String>() }, "refs": [id] }
    ] }))
}
