//! Holds, in one place: `ratchet holds` lists everything that holds work for a person, across this
//! machine's sessions and every machine's claims, and `ratchet hold release <id> [--force]` lets one go.
//!
//! | Cause | What holds | Released by |
//! | --- | --- | --- |
//! | `held` | A session here held for a person: its worktree kept, its item closed (`session list`) | `hold release <session>`, as `session release` |
//! | `claim` | A claim ended `held` with no session of it here: another machine's, or a command's own exit 76 | its own machine's `hold release claim:<id>` |
//! | `failed` | An item that failed `[work] max_failures` times, which no machine takes again | `hold release failed:<id>`, a person's `ratchet now` |
//! | `question` | A session's question, waiting on a person | `ratchet answer <question> <text>` |
//! | `gate` | A session waiting on a gate a person opens | `hold release <session>` opens it |
//! | `budget` | A session waiting for its agent's limits to reset | the agent's limits resetting |
//! | `taken` | A line a person took by hand (`ratchet take`) | `ratchet give-back` by them, or the lease's end |
//! | `pause` | This machine or the fleet is paused | `ratchet resume` |
//!
//! Releasing is retry-safe: a hold already let go is released, said so, and nothing is signed twice; a
//! session's release writes what it is releasing first, so one cut short finishes on the next try.

use crate::config::Config;
use crate::record::{all, find};
use crate::{now_ms, s, state_dir, write_atomic};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};

fn q(p: &mut Plugin, plugin: &str, method: &str, params: Json) -> Json {
    p.ask(
        "query",
        json!({ "plugin": plugin, "method": method, "params": params }),
    )
    .unwrap_or(Json::Null)
}

fn failed_id(item: &str) -> String {
    let d = client::hmac::content_digest(item.as_bytes());
    format!("failed:{}", d.get(7..19).unwrap_or(""))
}

fn row(
    id: &str,
    cause: &str,
    item: &str,
    machine: &str,
    since: Json,
    why: &str,
    releases: String,
) -> Json {
    json!({ "id": id, "cause": cause, "item": item, "machine": machine, "since": since,
            "why": why, "releases": releases })
}

/// Every hold, as rows of `{ id, cause, item, machine, since, why, releases }`, with `seat` where a
/// person signed what holds (a question's asker, a take's taker).
pub fn rows(p: &mut Plugin) -> Result<Vec<Json>> {
    let cfg = Config::load(p)?;
    let here = crate::machine(p, &cfg);
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let mut out: Vec<Json> = Vec::new();
    let records = all(p)?;
    let mut held_items: Vec<String> = Vec::new();
    for r in &records {
        let id = r.id();
        let item = s(&r.data, "/item/item").to_string();
        match r.state().as_str() {
            "held" => {
                held_items.push(item.clone());
                out.push(row(
                    &id,
                    "held",
                    &item,
                    &here,
                    r.data.pointer("/hold/since").cloned().unwrap_or(Json::Null),
                    s(&r.data, "/hold/why"),
                    format!(
                        "`ratchet hold release {id}` (`--force` drops what its worktree holds)"
                    ),
                ));
            }
            "deferred" => {
                let gate = s(&r.data, "/gate").to_string();
                let since = r.data.get("changed").cloned().unwrap_or(Json::Null);
                if gate == "ops:pause" {
                    continue;
                }
                if gate.starts_with("agent:") {
                    out.push(row(
                        &id,
                        "budget",
                        &item,
                        &here,
                        since,
                        &format!("waits on {gate}: its limits are spent"),
                        "its limits resetting (`ratchet session doctor` says when)".into(),
                    ));
                } else {
                    out.push(row(
                        &id,
                        "gate",
                        &item,
                        &here,
                        since,
                        &format!("waits on the gate {gate}"),
                        format!(
                            "`ratchet hold release {id}`, which opens {gate}, or the gate opening"
                        ),
                    ));
                }
            }
            "blocked" if s(&r.data, "/question/channel") != "ledger" => {
                let mut h = row(
                    &id,
                    "question",
                    &item,
                    &here,
                    r.data.get("changed").cloned().unwrap_or(Json::Null),
                    s(&r.data, "/question/text"),
                    format!("an answer through {}", s(&r.data, "/question/channel")),
                );
                crate::put(&mut h, "seat", json!(s(&me, "/seat")));
                out.push(h);
            }
            _ => {}
        }
    }
    // Questions on the ledger, from any machine, that no person answered.
    for qe in p
        .ask(
            "events",
            json!({ "kind": "session.question", "trusted": true }),
        )?
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        let qid = s(&qe, "/id").to_string();
        if crate::ask::ledger_answer(p, &qid)?.is_some() {
            continue;
        }
        let short = s(&qe, "/short");
        let mut h = row(
            &format!("question:{short}"),
            "question",
            s(&qe, "/body/item"),
            s(&qe, "/body/machine"),
            qe.get("time").cloned().unwrap_or(Json::Null),
            s(&qe, "/body/question"),
            format!("`ratchet answer {short} <text>`"),
        );
        crate::put(&mut h, "seat", json!(s(&qe, "/seat")));
        out.push(h);
    }
    // Work's own: held claims on any machine, and items that failed too often.
    let w = q(p, "work", "held", json!({}));
    for c in w
        .get("held")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let item = s(&c, "/item");
        let mine = s(&c, "/grant") == s(&me, "/grant");
        if mine && held_items.iter().any(|i| i == item) {
            continue;
        }
        let id = format!("claim:{}", s(&c, "/short"));
        out.push(row(
            &id,
            "claim",
            item,
            s(&c, "/machine"),
            c.get("since").cloned().unwrap_or(Json::Null),
            &format!("held on {} for a person", s(&c, "/machine")),
            if mine {
                format!("`ratchet hold release {id}`")
            } else {
                format!("`ratchet hold release {id}` on {}", s(&c, "/machine"))
            },
        ));
    }
    for f in w
        .get("failed")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let item = s(&f, "/item");
        out.push(row(
            &failed_id(item),
            "failed",
            item,
            s(&f, "/machine"),
            f.get("since").cloned().unwrap_or(Json::Null),
            &format!(
                "failed {} time(s); no machine takes it again",
                f.get("failures").and_then(Json::as_u64).unwrap_or(0)
            ),
            format!(
                "`ratchet hold release {}`, or `ratchet now`",
                failed_id(item)
            ),
        ));
    }
    // A person's marks, where `ratchet-ops` is installed.
    let ops = q(p, "ops", "ops", json!({}));
    for t in ops
        .get("takes")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let mut h = row(
            &format!("take:{}", s(&t, "/short")),
            "taken",
            s(&t, "/line"),
            s(&t, "/machine"),
            t.get("since").cloned().unwrap_or(Json::Null),
            &format!("taken by hand by {}", s(&t, "/seat")),
            format!(
                "`ratchet give-back {}` by {}, or its lease ending",
                s(&t, "/proposal").get(2..12).unwrap_or(""),
                s(&t, "/seat")
            ),
        );
        crate::put(&mut h, "seat", t.get("seat").cloned().unwrap_or(Json::Null));
        out.push(h);
    }
    if ops.pointer("/pause/paused").and_then(Json::as_bool) == Some(true) {
        out.push(row(
            "pause",
            "pause",
            "",
            &here,
            Json::Null,
            s(&ops, "/pause/why"),
            "`ratchet resume` (`--fleet` for the fleet's)".into(),
        ));
    }
    Ok(out)
}

/// The query `holds`.
pub fn query(p: &mut Plugin) -> Result<Json> {
    Ok(json!({ "holds": rows(p)? }))
}

fn ago(ms: &Json) -> String {
    let Some(t) = ms.as_u64() else {
        return String::new();
    };
    let d = now_ms().saturating_sub(t) / 1000;
    match d {
        0..60 => format!("{d}s ago"),
        60..3600 => format!("{}m ago", d / 60),
        3600..86400 => format!("{}h ago", d / 3600),
        _ => format!("{}d ago", d / 86400),
    }
}

/// `holds [--json]`.
pub fn list(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (_, opts) = plugin::flags(args, &["json"]);
    let rows = rows(p)?;
    if opts.contains_key("json") {
        p.say(Json::Array(rows.clone()).to_string())?;
    } else if rows.is_empty() {
        p.say("holds: nothing holds work for a person")?;
    } else {
        for r in &rows {
            p.say(format!(
                "{:<28} {:<9} {}{}{}\n  {}; released by {}",
                s(r, "/id"),
                s(r, "/cause"),
                s(r, "/item"),
                match s(r, "/machine") {
                    "" => String::new(),
                    m => format!(" on {m}"),
                },
                match ago(r.get("since").unwrap_or(&Json::Null)) {
                    a if a.is_empty() => String::new(),
                    a => format!(", since {a}"),
                },
                s(r, "/why"),
                s(r, "/releases")
            ))?;
        }
    }
    Ok(json!({ "holds": rows }))
}

fn marker(p: &Plugin, id: &str) -> Result<std::path::PathBuf> {
    let dir = state_dir(p)?.join("released");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(format!("{id}.json")))
}

/// Ends this signer's latest claim of an item as `released`, unless it ended so already. Whether it
/// signed.
fn give_back(p: &mut Plugin, item: &str) -> Result<bool> {
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let grant = s(&me, "/grant").to_string();
    let claims = p
        .ask("events", json!({ "kind": "work.claim", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let Some(latest) = claims
        .into_iter()
        .filter(|c| s(c, "/body/item") == item && s(c, "/grant") == grant)
        .max_by_key(|c| c.get("time").and_then(Json::as_i64).unwrap_or(0))
    else {
        return Ok(false);
    };
    let id = s(&latest, "/id").to_string();
    let last = p
        .ask("events", json!({ "kind": "work.done", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .rev()
        .find(|d| s(d, "/body/claim") == id && s(d, "/grant") == grant);
    if last.is_some_and(|d| s(&d, "/body/outcome") != "held") {
        return Ok(false);
    }
    p.sign(vec![
        json!({ "kind": "work.done", "body": { "claim": id, "outcome": "released" } }),
    ])?;
    Ok(true)
}

/// `hold release <id> [--force]`.
pub fn release(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["force"]);
    let (verb, given) = match pos.as_slice() {
        [v, g, ..] if v == "release" => (v.as_str(), g.clone()),
        _ => return Err(Error::new("hold release <id> [--force]")),
    };
    let _ = verb;
    // A session here: held, or waiting on a gate a person opens.
    if let Ok(rec) = find(p, &given) {
        let id = rec.id();
        if rec.state() == "deferred" {
            let gate = s(&rec.data, "/gate").to_string();
            if gate.starts_with("agent:") || gate == "ops:pause" || gate.is_empty() {
                return Err(Error::new(format!(
                    "session {id} waits on {gate}, which no person opens: it starts again on its own"
                )));
            }
            crate::gate::command(p, &["open".into(), gate.clone()])?;
            return Ok(json!({ "released": id, "gate": gate }));
        }
        if rec.state() != "held" {
            return Err(Error::new(format!(
                "session {id} is {}, not held",
                rec.state()
            )));
        }
        let item = s(&rec.data, "/item/item").to_string();
        write_atomic(
            &marker(p, &id)?,
            &json!({ "item": item, "at": now_ms() }).to_string(),
        )?;
        let mut args = vec![id.clone()];
        if opts.contains_key("force") {
            args.push("--force".into());
        }
        return crate::manage::release(p, &args);
    }
    // A session already let go: finish what a cut-short release left.
    if let Ok(text) = std::fs::read_to_string(marker(p, &given)?) {
        let item = serde_json::from_str::<Json>(&text)
            .ok()
            .map(|m| s(&m, "/item").to_string())
            .unwrap_or_default();
        let signed = !item.is_empty() && give_back(p, &item)?;
        p.say(format!(
            "session {given}: released already{}",
            if signed {
                "; its item's claim given back now"
            } else {
                ""
            }
        ))?;
        return Ok(json!({ "released": given, "again": true }));
    }
    let rows = rows(p)?;
    let hit = rows.iter().find(|r| s(r, "/id") == given).cloned();
    if let Some(short) = given.strip_prefix("claim:") {
        let Some(h) = hit else {
            p.say(format!(
                "hold {given}: not held (released already, or never)"
            ))?;
            return Ok(json!({ "released": given, "again": true }));
        };
        let w = q(p, "work", "held", json!({}));
        let me = p.ask("may", json!({ "action": "propose" }))?;
        let c = w
            .get("held")
            .and_then(Json::as_array)
            .and_then(|a| a.iter().find(|c| s(c, "/short") == short).cloned())
            .unwrap_or(Json::Null);
        if s(&c, "/grant") != s(&me, "/grant") {
            return Err(Error::new(format!(
                "{given} is held on {}: only its own machine gives it back",
                s(&h, "/machine")
            )));
        }
        p.sign(vec![json!({ "kind": "work.done", "body": { "claim": s(&c, "/claim"), "outcome": "released" } })])?;
        p.say(format!(
            "hold {given}: released; {} may be taken again",
            s(&h, "/item")
        ))?;
        return Ok(json!({ "released": given }));
    }
    if given.starts_with("failed:") {
        let Some(h) = hit else {
            p.say(format!(
                "hold {given}: not held (released already, or never)"
            ))?;
            return Ok(json!({ "released": given, "again": true }));
        };
        let made = p.ask(
            "query",
            json!({ "plugin": "ops", "method": "now", "params": { "item": s(&h, "/item") } }),
        )?;
        if made.is_null() {
            return Err(Error::new(
                "a failed item is let go by a person's `now`: install ratchet-ops",
            ));
        }
        p.say(format!(
            "hold {given}: released; {} is tried again, its failures before now forgotten",
            s(&h, "/item")
        ))?;
        return Ok(json!({ "released": given }));
    }
    if let Some(h) = hit {
        return Err(Error::new(format!(
            "{given} is released by {}",
            s(&h, "/releases")
        )));
    }
    if ["question:", "take:", "pause"]
        .iter()
        .any(|x| given.starts_with(x))
    {
        p.say(format!(
            "hold {given}: not held (released already, or never)"
        ))?;
        return Ok(json!({ "released": given, "again": true }));
    }
    Err(Error::new(format!(
        "no hold `{given}` here: `ratchet holds` lists them"
    )))
}
