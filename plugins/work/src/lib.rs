//! `ratchet-work`: takes work from the queue, claims it on the ledger, and runs it.
//!
//! The queue (`ratchet-review`'s `queue` query) says what each piece of work waits on. A machine takes
//! the items it is configured for and allowed: an agent implements only an intent that granted its own
//! key, reviews only work that isn't its own voice's, and responds only on its own. To take one it signs
//! a `work.claim`, published with compare-and-swap, then reads the claims back. Every machine reads the
//! same claims and picks the same winner: a claim that saw another live claim of the same item defers to
//! it, and of claims that didn't see each other the lowest id wins. A claim lives until a `work.done`
//! names it or its lease runs out by its own claimed time, so a machine that went away frees its work.
//!
//! Running an item is the team's command, `[work.run] <action> = [...]`, with the item's fields filled in
//! and the whole item in `RATCHET_WORK_ITEM`: a session runner, an agent's skill, a script. It runs with
//! the plugin's environment, which the core has taken every key out of, and `[work] env`, and nothing
//! else: never the environment of the process this plugin happens to run in. A run longer than half its
//! lease renews its claim, so a long session keeps its item. Claims and their outcomes are on the ledger,
//! so any machine can say who is on what.

mod ui;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

/// What a machine can take. `intake` is an issue a tracker's plugin offers (`[work] intake_from`, its
/// `intake` query): the claim keeps two machines from starting one issue.
pub const ACTIONS: [&str; 8] = [
    "review",
    "respond",
    "implement",
    "evidence",
    "intake",
    "recheck",
    "reply",
    "mechanical",
];

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "work".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![CommandDef {
            name: "work".into(),
            about:
                "work next|claim|run|list|release: take work from the queue, claimed on the ledger"
                    .into(),
        }],
        hooks: Vec::new(),
        config: Some("work".into()),
        kinds: vec![
            KindDef {
                name: "work.claim".into(),
                schema: json!({
                    "type": "object",
                    "required": ["item", "action", "target", "machine", "lease"],
                    "additionalProperties": false,
                    "properties": {
                        "item": { "type": "string", "maxLength": 200 },
                        "action": { "enum": ACTIONS },
                        "target": { "type": "string", "maxLength": 66 },
                        "machine": { "type": "string", "minLength": 1, "maxLength": 64 },
                        "lease": { "type": "integer", "minimum": 60, "maximum": 86400, "description": "seconds, from the claim's own time" }
                    }
                }),
                trust: Some("member".into()),
                requires: None,
                about: "a machine took an item of the queue".into(),
            },
            KindDef {
                name: "work.done".into(),
                schema: json!({
                    "type": "object",
                    "required": ["claim", "outcome"],
                    "additionalProperties": false,
                    "properties": {
                        "claim": { "type": "string", "maxLength": 66 },
                        "outcome": { "enum": ["done", "failed", "released", "held", "waiting"] },
                        "exit": { "type": "integer", "minimum": -1, "maximum": 255 },
                        "minutes": { "type": "integer", "minimum": 0, "maximum": 100000 }
                    }
                }),
                trust: Some("member".into()),
                requires: None,
                about:
                    "a claim ended: done, failed, given back, held on its machine for a person, or waiting on an agent that answers later"
                        .into(),
            },
        ],
        emits: vec!["work.claim".into(), "work.done".into()],
        queries: vec!["held".into(), "ui".into()],
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            let (mut pos, opts) = plugin::flags(&p.args(), &["json", "once"]);
            let mut command = p.field("command").unwrap_or("").to_string();
            if command == "work" {
                command = if pos.is_empty() {
                    "next".into()
                } else {
                    pos.remove(0)
                };
            }
            match command.as_str() {
                "next" => next(p, &opts),
                "claim" => claim_cmd(p, &opts),
                "run" => run(p, &opts),
                "list" => list(p, &opts),
                "release" => release(p, pos.first()),
                other => Err(Error::new(format!("no `work {other}`"))),
            }
        }
        "query" if p.field("method") == Some("ui") => ui::panels(p),
        "hook" => Ok(json!({})),
        "query" => match p.field("method") {
            Some("held") => held(p),
            _ => Ok(Json::Null),
        },
        other => Err(Error::new(format!("ratchet-work doesn't answer `{other}`"))),
    }
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// This machine's name: `--machine`, `RATCHET_MACHINE`, `[work] machine`, the host's name.
fn machine(p: &Plugin, opts: &BTreeMap<String, String>) -> String {
    let raw = opts
        .get("machine")
        .cloned()
        .or_else(|| p.var("RATCHET_MACHINE").map(str::to_string))
        .or_else(|| {
            p.config()
                .get("machine")
                .and_then(Json::as_str)
                .map(str::to_string)
        })
        .or_else(|| p.var("HOSTNAME").map(str::to_string))
        .or_else(|| p.var("COMPUTERNAME").map(str::to_string))
        .unwrap_or_else(|| "machine".into());
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(64)
        .collect();
    if clean.is_empty() {
        "machine".into()
    } else {
        clean
    }
}

/// The actions this machine takes, in the order it prefers them: `--actions`, `RATCHET_WORK_ACTIONS`,
/// `[work] actions`, else review, then respond, then implement.
fn actions(p: &Plugin, opts: &BTreeMap<String, String>) -> Vec<String> {
    let given = opts
        .get("actions")
        .cloned()
        .or_else(|| p.var("RATCHET_WORK_ACTIONS").map(str::to_string));
    let list: Vec<String> = match given {
        Some(g) => g.split(',').map(|x| x.trim().to_string()).collect(),
        None => p
            .config()
            .get("actions")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_else(|| vec!["review".into(), "respond".into(), "implement".into()]),
    };
    list.into_iter()
        .filter(|a| ACTIONS.contains(&a.as_str()))
        .collect()
}

/// Seconds a claim waits before it is read back: `RATCHET_WORK_SETTLE`, else `[work] settle`, else 0. With
/// no git remote to order claims, as between daemons that only talk to each other, another machine's claim
/// reaches this one a moment later; waiting lets the winner be the same on both.
fn settle(p: &Plugin) -> u64 {
    p.var("RATCHET_WORK_SETTLE")
        .and_then(|v| v.parse().ok())
        .or_else(|| p.config().get("settle").and_then(Json::as_u64))
        .unwrap_or(0)
        .min(60)
}

fn lease(p: &Plugin) -> i64 {
    p.config()
        .get("lease")
        .and_then(Json::as_i64)
        .unwrap_or(3600)
        .clamp(60, 86400)
}

/// One unit of work: an action on a target, from a queue item. Its key changes when what it answers
/// does, so a new finding is a new `respond`, and a new proposal a new `review`.
#[derive(Clone, Debug)]
struct Unit {
    key: String,
    action: String,
    target: String,
    item: Json,
}

fn units(p: &mut Plugin, intake: bool) -> Result<Vec<Unit>> {
    let mut out = if intake { intake_units(p)? } else { Vec::new() };
    let q = p.ask(
        "query",
        json!({ "plugin": "review", "method": "queue", "params": {} }),
    )?;
    if q.is_null() {
        return Err(Error::new(
            "the queue comes from ratchet-review: install it and list it in [plugins]",
        ));
    }
    for item in q
        .get("items")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let waits: Vec<String> = item
            .get("waits")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        for w in waits {
            let (target, what) = match w.as_str() {
                "implement" => (s(&item, "/share").to_string(), String::new()),
                // A later pass on one proposal (a second opinion) is work of its own.
                "review" => (
                    s(&item, "/proposal").to_string(),
                    match s(&item, "/pass") {
                        "" => s(&item, "/size").to_string(),
                        pass => format!("{} {pass}", s(&item, "/size")),
                    },
                ),
                "respond" => (s(&item, "/proposal").to_string(), list_of(&item, "respond")),
                "recheck" | "reply" | "mechanical" => {
                    (s(&item, "/proposal").to_string(), list_of(&item, "signals"))
                }
                "evidence" => (
                    s(&item, "/proposal").to_string(),
                    list_of(&item, "evidence"),
                ),
                _ => continue,
            };
            if target.is_empty() {
                continue;
            }
            let key = if what.is_empty() {
                format!("{w} {target}")
            } else {
                let d = client::hmac::content_digest(what.as_bytes());
                format!("{w} {target} {}", d.get(7..19).unwrap_or(""))
            };
            out.push(Unit {
                key,
                action: w,
                target,
                item: item.clone(),
            });
        }
    }
    Ok(out)
}

/// Issues offered for intake by the plugin `[work] intake_from` names (`linear` by default), through
/// its `intake` query: `{ items: [{ issue, title }] }`. None when it isn't installed.
fn intake_units(p: &mut Plugin) -> Result<Vec<Unit>> {
    let from = p
        .config()
        .get("intake_from")
        .and_then(Json::as_str)
        .unwrap_or("linear")
        .to_string();
    let q = p.ask(
        "query",
        json!({ "plugin": from, "method": "intake", "params": {} }),
    )?;
    let mut out = Vec::new();
    for item in q
        .get("items")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let issue = s(&item, "/issue").to_string();
        if issue.is_empty() {
            continue;
        }
        out.push(Unit {
            key: format!("intake {issue}"),
            action: "intake".into(),
            target: issue,
            item,
        });
    }
    Ok(out)
}

fn list_of(item: &Json, k: &str) -> String {
    item.get(k)
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default()
}

/// Whether this signer may take a unit: an agent implements only its own intent, nobody reviews
/// their own voice's work, and only the author's voice responds.
fn eligible(me: &Json, u: &Unit) -> bool {
    match u.action.as_str() {
        "implement" => {
            s(&u.item, "/agent") == s(me, "/key") && s(me, "/grant") == s(&u.item, "/share")
        }
        _ => eligible_signer(me, u),
    }
}

/// The same, from what a claim's signer shows: its seat and grant. An implementation is the intent's
/// share's own.
fn eligible_signer(who: &Json, u: &Unit) -> bool {
    let seat = s(who, "/seat");
    match u.action.as_str() {
        "implement" => s(who, "/grant") == s(&u.item, "/share"),
        "review" => s(&u.item, "/author") != seat,
        "respond" | "recheck" | "reply" | "mechanical" => s(&u.item, "/author") == seat,
        _ => true,
    }
}

struct Claims {
    claims: Vec<Json>,
    /// Each ended claim's latest outcome, and when it was signed.
    ended: BTreeMap<String, String>,
    ended_at: BTreeMap<String, i64>,
}

/// How far ahead of this machine's clock a claim's time may be before it's ignored.
const SKEW_MS: i64 = 300_000;

/// The claims that count. A claim counts only from a signer that may take its item, read the way
/// `eligible` reads it, against the item as the queue has it now; one for an item no longer queued
/// counts as it is. And one dated past this machine's clock and some skew doesn't count at all.
fn claims(p: &mut Plugin, units: &[Unit]) -> Result<Claims> {
    let now = now_ms();
    let mut claims = Vec::new();
    for c in p
        .ask("events", json!({ "kind": "work.claim", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        if c.get("time").and_then(Json::as_i64).unwrap_or(0) > now.saturating_add(SKEW_MS) {
            continue;
        }
        if let Some(u) = units.iter().find(|u| u.key == s(&c, "/body/item")) {
            let signer = p.ask("event-info", json!({ "id": s(&c, "/id") }))?;
            let who = json!({
                "seat": s(&signer, "/seat"),
                "grant": s(&signer, "/grant"),
                "key": Json::Null,
            });
            if !eligible_signer(&who, u) {
                continue;
            }
        }
        claims.push(c);
    }
    let mut ended = BTreeMap::new();
    let mut ended_at = BTreeMap::new();
    for d in p
        .ask("events", json!({ "kind": "work.done", "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        // A claim ends only by its own signer. A later outcome replaces an earlier one: a held claim
        // that its machine gives back is released.
        let claim = s(&d, "/body/claim").to_string();
        if claims
            .iter()
            .any(|c| s(c, "/id") == claim && s(c, "/grant") == s(&d, "/grant"))
        {
            ended_at.insert(
                claim.clone(),
                d.get("time").and_then(Json::as_i64).unwrap_or(0),
            );
            ended.insert(claim, s(&d, "/body/outcome").to_string());
        }
    }
    Ok(Claims {
        claims,
        ended,
        ended_at,
    })
}

impl Claims {
    fn live(&self, key: &str, now: i64) -> Vec<&Json> {
        self.claims
            .iter()
            .filter(|c| s(c, "/body/item") == key)
            .filter(|c| !self.ended.contains_key(s(c, "/id")))
            .filter(|c| {
                let t = c.get("time").and_then(Json::as_i64).unwrap_or(0);
                let l = c.pointer("/body/lease").and_then(Json::as_i64).unwrap_or(0);
                now < t.saturating_add(l.saturating_mul(1000))
            })
            .collect()
    }

    /// The claim every machine agrees holds an item: of the live ones, those that saw no other live
    /// one, and of those the lowest id.
    fn winner(&self, key: &str, now: i64) -> Option<&Json> {
        let live = self.live(key, now);
        let ids: Vec<&str> = live.iter().map(|c| s(c, "/id")).collect();
        let mut first: Vec<&Json> = live
            .iter()
            .copied()
            .filter(|c| {
                !c.get("seen").and_then(Json::as_array).is_some_and(|seen| {
                    seen.iter()
                        .filter_map(Json::as_str)
                        .any(|x| ids.contains(&x))
                })
            })
            .collect();
        if first.is_empty() {
            first = live;
        }
        first
            .into_iter()
            .min_by(|a, b| s(a, "/id").cmp(s(b, "/id")))
    }

    fn outcomes(&self, key: &str) -> Vec<&str> {
        self.claims
            .iter()
            .filter(|c| s(c, "/body/item") == key)
            .filter_map(|c| self.ended.get(s(c, "/id")).map(String::as_str))
            .collect()
    }

    /// Who an item waits for, and since when: the latest ended claim of it, if that one ended
    /// `waiting`. Only its signer asks again, once `[work] wait_retry` has passed.
    fn waiting(&self, key: &str) -> Option<(&str, i64)> {
        self.claims
            .iter()
            .filter(|c| s(c, "/body/item") == key)
            .filter_map(|c| {
                let id = s(c, "/id");
                Some((
                    c,
                    self.ended.get(id)?,
                    self.ended_at.get(id).copied().unwrap_or(0),
                ))
            })
            .max_by_key(|(_, _, t)| *t)
            .filter(|(_, o, _)| o.as_str() == "waiting")
            .map(|(c, _, t)| (s(c, "/grant"), t))
    }

    /// Whether an item is taken, finished, held on a machine for a person, waiting on another
    /// signer's agent or on this one's until it is asked again, or has failed too often to try again.
    /// Waiting is never a failure.
    fn closed(&self, key: &str, now: i64, max_failures: usize, me: &Retry) -> bool {
        self.closed_since(key, now, max_failures, me, 0)
    }

    /// The same, where a person said `now` of the item at `since` (`ratchet now`): a wait that began
    /// before it doesn't hold, and failures before it don't count.
    fn closed_since(
        &self,
        key: &str,
        now: i64,
        max_failures: usize,
        me: &Retry,
        since: i64,
    ) -> bool {
        let outcomes = self.outcomes(key);
        let failures = self
            .claims
            .iter()
            .filter(|c| s(c, "/body/item") == key)
            .filter(|c| {
                let id = s(c, "/id");
                self.ended.get(id).is_some_and(|o| o == "failed")
                    && self.ended_at.get(id).copied().unwrap_or(0) > since
            })
            .count();
        !self.live(key, now).is_empty()
            || outcomes.contains(&"done")
            || outcomes.contains(&"held")
            || self.waiting(key).is_some_and(|(g, t)| {
                g != me.grant || (t > since && now < t.saturating_add(me.after_ms))
            })
            || failures >= max_failures
    }
}

/// Who asks again for an item waiting on an agent, and after how long.
struct Retry {
    grant: String,
    after_ms: i64,
}

/// This signer, and `[work] wait_retry` (300 seconds): how long an item waiting on its agent stays
/// untaken before its signer asks again.
fn retry_of(p: &Plugin, me: &Json) -> Retry {
    let secs = p
        .config()
        .get("wait_retry")
        .and_then(Json::as_i64)
        .unwrap_or(300)
        .clamp(0, 86400);
    Retry {
        grant: s(me, "/grant").to_string(),
        after_ms: secs.saturating_mul(1000),
    }
}

fn max_failures(p: &Plugin) -> usize {
    p.config()
        .get("max_failures")
        .and_then(Json::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(2)
}

/// The plugin asked whether this machine has room for an item before it is claimed: `[work] capacity`,
/// else `session`; `""` asks nobody. It answers the query `capacity` with `{ "free": bool, "why": text }`.
/// One that isn't installed has room for everything.
fn capacity_plugin(p: &Plugin) -> Option<String> {
    let name = p
        .config()
        .get("capacity")
        .and_then(Json::as_str)
        .unwrap_or("session");
    (!name.is_empty()).then(|| name.to_string())
}

/// Whether this machine has room for a unit now, and if not, why.
fn room(p: &mut Plugin, u: &Unit) -> Result<Option<String>> {
    let Some(plugin) = capacity_plugin(p) else {
        return Ok(None);
    };
    let answer = p.ask(
        "query",
        json!({ "plugin": plugin, "method": "capacity",
                "params": { "action": u.action, "item": u.key, "detail": u.item } }),
    )?;
    if answer.get("free").and_then(Json::as_bool) == Some(false) {
        return Ok(Some(
            answer
                .get("why")
                .and_then(Json::as_str)
                .unwrap_or("no room")
                .to_string(),
        ));
    }
    Ok(None)
}

/// The plugin asked whether items may be taken now: `[work] admit`, else `ops`; `""` asks nobody. It
/// answers the query `admit` with `{ paused, why, items: { <key>: { admit, why, now } } }`: a pause, an
/// item taken by hand, skipped or review-only, and when a person last said `now` of it
/// (`plugins/ops`). One that isn't installed admits everything.
fn admit_plugin(p: &Plugin) -> Option<String> {
    let name = p
        .config()
        .get("admit")
        .and_then(Json::as_str)
        .unwrap_or("ops");
    (!name.is_empty()).then(|| name.to_string())
}

/// What the admit plugin says of these units: `Err(why)` when this machine is paused, else each key's
/// answer, by key.
fn admitted(p: &mut Plugin, units: &[&Unit]) -> Result<std::result::Result<Json, String>> {
    let Some(plugin) = admit_plugin(p).filter(|_| !units.is_empty()) else {
        return Ok(Ok(json!({})));
    };
    let items: Vec<Json> = units
        .iter()
        .map(|u| json!({ "key": u.key, "action": u.action, "target": u.target }))
        .collect();
    let a = p.ask(
        "query",
        json!({ "plugin": plugin, "method": "admit", "params": { "items": items } }),
    )?;
    if a.get("paused").and_then(Json::as_bool) == Some(true) {
        return Ok(Err(s(&a, "/why").to_string()));
    }
    Ok(Ok(a.get("items").cloned().unwrap_or(json!({}))))
}

/// The next unit this machine may take, in its order of actions, that it has room for.
fn pick(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Option<(Unit, Json)>> {
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let order = actions(p, opts);
    let all = units(p, order.iter().any(|a| a == "intake"))?;
    let c = claims(p, &all)?;
    let now = now_ms();
    let max = max_failures(p);
    let retry = retry_of(p, &me);
    let mine: Vec<&Unit> = all.iter().filter(|u| eligible(&me, u)).collect();
    let verdicts = match admitted(p, &mine)? {
        Ok(v) => v,
        Err(why) => {
            p.say(format!("work: paused: {why}"))?;
            return Ok(None);
        }
    };
    for action in &order {
        for u in mine.iter().copied().filter(|u| &u.action == action) {
            let verdict = verdicts.get(&u.key).cloned().unwrap_or(Json::Null);
            let since = verdict.get("now").and_then(Json::as_i64).unwrap_or(0);
            if !c.closed_since(&u.key, now, max, &retry, since) {
                if verdict.get("admit").and_then(Json::as_bool) == Some(false) {
                    p.say(format!(
                        "work: {} waits: {}",
                        describe_unit(u),
                        s(&verdict, "/why")
                    ))?;
                    continue;
                }
                if let Some(why) = room(p, u)? {
                    p.say(format!("work: {} waits: {why}", describe_unit(u)))?;
                    continue;
                }
                return Ok(Some((u.clone(), me)));
            }
        }
    }
    Ok(None)
}

fn next(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let found = pick(p, opts)?;
    match &found {
        Some((u, _)) if opts.contains_key("json") => {
            p.say(
                json!({ "item": u.key, "action": u.action, "target": u.target, "detail": u.item })
                    .to_string(),
            )?;
        }
        Some((u, _)) => p.say(format!("next: {}", describe_unit(u)))?,
        None => p.say("work: nothing this machine may take")?,
    }
    Ok(json!({ "item": found.map(|(u, _)| u.key) }))
}

fn describe_unit(u: &Unit) -> String {
    let short = s(&u.item, "/short");
    match u.action.as_str() {
        "implement" => format!("implement intent {}", s(&u.item, "/issue")),
        "review" => format!(
            "review {short} ({}, {} file(s))",
            s(&u.item, "/size"),
            u.item.get("delta").and_then(Json::as_u64).unwrap_or(0)
        ),
        "respond" => format!("respond on {short} ({})", list_of(&u.item, "respond")),
        "evidence" => format!("evidence on {short} ({})", list_of(&u.item, "evidence")),
        "intake" => format!("intake {}", u.target),
        "recheck" | "reply" | "mechanical" => {
            format!("{} {short} ({})", u.action, list_of(&u.item, "signals"))
        }
        _ => u.key.clone(),
    }
}

/// Claims the next unit, and reads the claims back. `Some` when this machine holds it.
fn claim(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Option<(Unit, String)>> {
    let Some((u, me)) = pick(p, opts)? else {
        p.say("work: nothing this machine may take")?;
        return Ok(None);
    };
    Ok(claim_unit(p, &u, &me, opts)?.ok().map(|id| (u, id)))
}

/// Signs a claim of a unit, waits `settle`, and reads the claims back: `Ok(claim)` when this machine
/// holds it, else `Err(holder's machine)`, the claim given back.
fn claim_unit(
    p: &mut Plugin,
    u: &Unit,
    me: &Json,
    opts: &BTreeMap<String, String>,
) -> Result<std::result::Result<String, String>> {
    let body = json!({
        "item": u.key, "action": u.action, "target": u.target,
        "machine": machine(p, opts), "lease": lease(p),
    });
    let made = p.sign(vec![json!({ "kind": "work.claim", "body": body })])?;
    let id = made
        .get(0)
        .and_then(|r| r.get("id"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let wait = settle(p);
    if wait > 0 {
        std::thread::sleep(std::time::Duration::from_secs(wait));
    }
    let queued = units(p, false)?;
    let c = claims(p, &queued)?;
    let winner = c.winner(&u.key, now_ms()).map(|w| s(w, "/id").to_string());
    if winner.as_deref() == Some(id.as_str()) {
        p.say(format!(
            "work: claimed {} as {} on {}",
            describe_unit(u),
            s(me, "/seat"),
            machine(p, opts)
        ))?;
        Ok(Ok(id))
    } else {
        let holder = winner
            .and_then(|w| c.claims.iter().find(|x| s(x, "/id") == w).cloned())
            .map(|w| s(&w, "/body/machine").to_string())
            .unwrap_or_default();
        p.sign(vec![
            json!({ "kind": "work.done", "body": { "claim": id, "outcome": "released" } }),
        ])?;
        p.say(format!(
            "work: {} went to {holder} first; given back",
            describe_unit(u)
        ))?;
        Ok(Err(holder))
    }
}

/// Every item of the queue as `ratchet work` keys them, `{ key, action, target, item }`, for a plugin
/// that acts on items by key (`ratchet skip`).
pub fn queued(p: &mut Plugin) -> Result<Vec<Json>> {
    Ok(units(p, false)?
        .into_iter()
        .map(|u| json!({ "key": u.key, "action": u.action, "target": u.target, "item": u.item }))
        .collect())
}

/// Where an item stands on the ledger, for a plugin that claims items outside the queue, as
/// `ratchet-linear`'s intake does for issues.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// No live claim, never done, and not failed too often: free to claim.
    Free,
    /// A live claim holds it: this signer's grant's (true) or another's.
    Held(bool),
    /// Done, or failed `[work] max_failures` times: not taken again.
    Closed,
    /// Waiting on an agent that answers later: this signer's (true), asked again after `[work]
    /// wait_retry`, or another's.
    Waiting(bool),
}

/// Where the item with this key stands.
pub fn standing(p: &mut Plugin, key: &str) -> Result<Standing> {
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let c = claims(p, &[])?;
    let now = now_ms();
    if let Some(w) = c.winner(key, now) {
        return Ok(Standing::Held(s(w, "/grant") == s(&me, "/grant")));
    }
    let retry = retry_of(p, &me);
    if let Some((grant, _)) = c.waiting(key)
        && c.closed(key, now, max_failures(p), &retry)
    {
        return Ok(Standing::Waiting(grant == retry.grant));
    }
    if c.closed(key, now, max_failures(p), &retry) {
        return Ok(Standing::Closed);
    }
    Ok(Standing::Free)
}

/// Targets of an action this signer's grant claimed and that nobody finished: failed, released or
/// lapsed, and not done. A start left half done looks like this, for its signer to finish.
pub fn unfinished(p: &mut Plugin, action: &str) -> Result<Vec<String>> {
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let c = claims(p, &[])?;
    let mut out: Vec<String> = Vec::new();
    for cl in &c.claims {
        let key = s(cl, "/body/item");
        let target = s(cl, "/body/target").to_string();
        if s(cl, "/body/action") != action
            || s(cl, "/grant") != s(&me, "/grant")
            || c.outcomes(key).contains(&"done")
            || out.contains(&target)
        {
            continue;
        }
        out.push(target);
    }
    Ok(out)
}

/// Claims an item outside the queue by its key (`intake ENG-9`), action and target, as `work claim`
/// claims a queued one: `Ok(claim)` when this machine holds it, else `Err(holder's machine)`.
pub fn claim_item(
    p: &mut Plugin,
    key: &str,
    action: &str,
    target: &str,
) -> Result<std::result::Result<String, String>> {
    if !ACTIONS.contains(&action) {
        return Err(Error::new(format!("no work action `{action}`")));
    }
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let u = Unit {
        key: key.to_string(),
        action: action.to_string(),
        target: target.to_string(),
        item: json!({ "issue": target }),
    };
    match admitted(p, &[&u])? {
        Err(why) => return Ok(Err(format!("nobody: paused: {why}"))),
        Ok(v) => {
            let verdict = v.get(&u.key).cloned().unwrap_or(Json::Null);
            if verdict.get("admit").and_then(Json::as_bool) == Some(false) {
                return Ok(Err(format!("nobody: {}", s(&verdict, "/why"))));
            }
        }
    }
    claim_unit(p, &u, &me, &BTreeMap::new())
}

/// Ends a claim of this signer's: `done`, `failed`, `released`, `held` or `waiting`.
pub fn end_claim(p: &mut Plugin, claim: &str, outcome: &str) -> Result<()> {
    p.sign(vec![
        json!({ "kind": "work.done", "body": { "claim": claim, "outcome": outcome } }),
    ])?;
    Ok(())
}

fn claim_cmd(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let got = claim(p, opts)?;
    Ok(json!({ "claim": got.as_ref().map(|(_, id)| id.clone()), "item": got.map(|(u, _)| u.key) }))
}

/// A value safe to put in a command: ids, keys, sizes. Anything else stops the run.
fn safe(v: &str) -> bool {
    v.len() <= 200
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/' | ','))
}

fn issue_of(item: &Json) -> String {
    let own = s(item, "/issue");
    if !own.is_empty() {
        return own.to_string();
    }
    item.get("issues")
        .and_then(Json::as_array)
        .and_then(|a| a.first())
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string()
}

fn command_for(p: &Plugin, u: &Unit) -> Result<Vec<String>> {
    let argv: Vec<String> = p
        .config()
        .pointer(&format!("/run/{}", u.action))
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .ok_or_else(|| {
            Error::new(format!(
                "set [work.run] {} to the command that does it",
                u.action
            ))
        })?;
    let fields: BTreeMap<&str, String> = [
        ("action", u.action.clone()),
        ("item", u.key.replace(' ', ":")),
        ("target", u.target.clone()),
        ("proposal", s(&u.item, "/proposal").to_string()),
        ("short", s(&u.item, "/short").to_string()),
        ("revision", s(&u.item, "/revision").to_string()),
        ("size", s(&u.item, "/size").to_string()),
        ("since", s(&u.item, "/since").to_string()),
        ("share", s(&u.item, "/share").to_string()),
        ("issue", issue_of(&u.item)),
        ("respond", list_of(&u.item, "respond")),
        ("evidence", list_of(&u.item, "evidence")),
        ("signals", list_of(&u.item, "signals")),
        // Why the round happens, for `review done --cause`: a review is the author's push.
        (
            "cause",
            if u.action == "review" {
                "push".to_string()
            } else {
                list_of(&u.item, "cause")
            },
        ),
    ]
    .into_iter()
    .collect();
    let mut out = Vec::new();
    for a in argv {
        let mut arg = a.clone();
        for (k, v) in &fields {
            let hole = format!("{{{k}}}");
            if arg.contains(&hole) {
                if !safe(v) {
                    return Err(Error::new(format!(
                        "the item's `{k}` isn't safe to pass to a command: not run"
                    )));
                }
                arg = arg.replace(&hole, v);
            }
        }
        out.push(arg);
    }
    if out.is_empty() {
        return Err(Error::new(format!("[work.run] {} is empty", u.action)));
    }
    Ok(out)
}

/// The environment a run's command gets: the plugin's own, which the core made from its own with every
/// key taken out, and `[work] env`. Nothing of the process this plugin runs in, which in a test is the
/// test runner's and on a machine may be a multiplexer's.
pub fn run_env(plugin_env: &BTreeMap<String, String>, config: &Json) -> BTreeMap<String, String> {
    let mut env = plugin_env.clone();
    if let Some(extra) = config.get("env").and_then(Json::as_object) {
        for (k, v) in extra {
            if let Some(v) = v.as_str() {
                env.insert(k.clone(), v.to_string());
            }
        }
    }
    env
}

/// The status a run's command exits with to say it is held on this machine for a person (a session
/// runner's hold): `[work] held_exit`, 76 by default. The claim ends `held`, and nobody takes the item
/// until its machine gives it back.
fn held_exit(p: &Plugin) -> i32 {
    p.config()
        .get("held_exit")
        .and_then(Json::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(76)
}

/// The status a run's command exits with to say its agent will answer later: `[work] waiting_exit`,
/// 75 (`EX_TEMPFAIL`) by default, as `ratchet gate` and agents' commands use it. The claim ends
/// `waiting`: another machine doesn't take the item, and this one asks again after `[work] wait_retry`
/// seconds, with the last line the command printed on its standard output as `RATCHET_RESUME`.
fn waiting_exit(p: &Plugin) -> i32 {
    p.config()
        .get("waiting_exit")
        .and_then(Json::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(75)
}

/// Where a waiting item's handle is kept, in this clone's own plugin state.
fn resume_key(item: &str) -> String {
    format!("resume:{item}")
}

/// Seconds after which a running claim is claimed again: half the lease, or `[work] renew` for tests.
fn renew_after(p: &Plugin) -> Duration {
    let half = u64::try_from(lease(p) / 2).unwrap_or(1800);
    Duration::from_secs(
        p.config()
            .get("renew")
            .and_then(Json::as_u64)
            .unwrap_or(half)
            .clamp(1, half.max(1)),
    )
}

/// Signs a claim for the same item that has seen the one before, so it defers to that one until its
/// lease runs out and holds after. Gives the new claim's id.
fn renew(
    p: &mut Plugin,
    u: &Unit,
    before: &str,
    opts: &BTreeMap<String, String>,
) -> Result<String> {
    let body = json!({
        "item": u.key, "action": u.action, "target": u.target,
        "machine": machine(p, opts), "lease": lease(p),
    });
    let made = p.sign(vec![
        json!({ "kind": "work.claim", "body": body, "refs": [before] }),
    ])?;
    Ok(made
        .get(0)
        .and_then(|r| r.get("id"))
        .and_then(Json::as_str)
        .unwrap_or(before)
        .to_string())
}

/// Before an agent's run that makes proposals, where they can land with nobody's ruling and at most one
/// standing obligation stands in for a person: what this run would land on (docs/building-on.md, "Don't
/// automate a loop you don't trust"). It warns and refuses nothing; the charter decided the rule.
fn unattended_warning(p: &mut Plugin, u: &Unit) -> Result<Option<String>> {
    if !matches!(
        u.action.as_str(),
        "implement" | "respond" | "recheck" | "mechanical"
    ) {
        return Ok(None);
    }
    let commons = p.field("commons").unwrap_or("main").to_string();
    let ledger = p.ask("ledger", json!({}))?;
    let Some(landing) = ledger.get("landing").and_then(|l| l.get(&commons)) else {
        return Ok(None);
    };
    if landing.get("unruled").and_then(Json::as_bool) != Some(true) {
        return Ok(None);
    }
    let standing: Vec<&str> = landing
        .get("standing")
        .and_then(Json::as_array)
        .map(|a| a.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    let what = match standing.as_slice() {
        [] => "no standing obligation".to_string(),
        [one] => format!("one standing obligation, `{one}`"),
        _ => return Ok(None),
    };
    Ok(Some(format!(
        "work: rule/{commons} lands a change with nobody's ruling, and it has {what}: this {} run lands \
         whatever that lets through. An obligation that runs a lint rule or another check catches more \
         before it lands.",
        u.action
    )))
}

fn run(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let Some((u, mut id)) = claim(p, opts)? else {
        return Ok(json!({ "ran": false }));
    };
    let argv = match command_for(p, &u) {
        Ok(a) => a,
        Err(e) => {
            p.sign(vec![
                json!({ "kind": "work.done", "body": { "claim": id, "outcome": "released" } }),
            ])?;
            return Err(e);
        }
    };
    let (program, args) = argv.split_first().ok_or_else(|| Error::new("no command"))?;
    if let Some(warning) = unattended_warning(p, &u)? {
        p.say(warning)?;
    }
    let started = Instant::now();
    let mut env = run_env(&p.env, p.config());
    if let Some(h) = p
        .ask("kv-get", json!({ "key": resume_key(&u.key) }))?
        .as_str()
        .filter(|h| !h.is_empty())
    {
        env.insert("RATCHET_RESUME".into(), h.to_string());
    }
    // In the repository, as a plugin started as a process runs, whatever this process's own directory.
    let mut cmd = std::process::Command::new(program);
    if let Some(root) = p.field("repo") {
        cmd.current_dir(root);
    }
    let child = cmd
        .args(args)
        .env_clear()
        .envs(&env)
        .env(
            "RATCHET_WORK_ITEM",
            json!({ "item": u.key, "action": u.action, "target": u.target, "claim": id, "detail": u.item }).to_string(),
        )
        .env("RATCHET_WORK_CLAIM", &id)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            p.sign(vec![json!({ "kind": "work.done", "body": { "claim": id, "outcome": "failed", "exit": -1 } })])?;
            return Err(Error::new(format!("couldn't start {program}: {e}")));
        }
    };
    // What the command prints is said, line by line, as this plugin's own: in a log, a terminal, or
    // the conversation of a test that runs the plugin in its own process.
    let (tx, lines) = std::sync::mpsc::channel::<(bool, String)>();
    let readers: Vec<_> = [
        child
            .stdout
            .take()
            .map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|e| Box::new(e) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(i, r)| r.map(|r| (i == 0, r)))
    .map(|(out, r)| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(r)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if tx.send((out, line)).is_err() {
                    break;
                }
            }
        })
    })
    .collect();
    drop(tx);
    let mut said = Instant::now();
    let mut claimed = Instant::now();
    let every = renew_after(p);
    let mut last_out = String::new();
    let status = loop {
        while let Ok((out, line)) = lines.try_recv() {
            if out && !line.trim().is_empty() {
                last_out = line.trim().to_string();
            }
            p.say(line)?;
            said = Instant::now();
        }
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {}
            Err(_) => break None,
        }
        // The core stops a plugin that says nothing for a while; a long session keeps saying it runs.
        if said.elapsed() > Duration::from_secs(60) {
            p.say(format!(
                "work: {} still running ({} min)",
                describe_unit(&u),
                started.elapsed().as_secs() / 60
            ))?;
            said = Instant::now();
        }
        // A run longer than its lease would lose its item to another machine: it claims it again.
        if claimed.elapsed() >= every {
            id = renew(p, &u, &id, opts)?;
            claimed = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    for r in readers {
        let _ = r.join();
    }
    while let Ok((out, line)) = lines.try_recv() {
        if out && !line.trim().is_empty() {
            last_out = line.trim().to_string();
        }
        p.say(line)?;
    }
    let exit = status.and_then(|s| s.code()).unwrap_or(-1);
    let outcome = if exit == 0 {
        "done"
    } else if exit == held_exit(p) {
        "held"
    } else if exit == waiting_exit(p) {
        "waiting"
    } else {
        "failed"
    };
    let handle = if outcome == "waiting" {
        json!(last_out.chars().take(400).collect::<String>())
    } else {
        Json::Null
    };
    p.ask(
        "kv-set",
        json!({ "key": resume_key(&u.key), "value": handle }),
    )?;
    let minutes = i64::try_from(started.elapsed().as_secs() / 60).unwrap_or(0);
    p.sign(vec![json!({ "kind": "work.done", "body": {
        "claim": id, "outcome": outcome, "exit": exit.clamp(-1, 255), "minutes": minutes } })])?;
    p.say(format!(
        "work: {} {outcome} (exit {exit})",
        describe_unit(&u)
    ))?;
    Ok(json!({ "ran": true, "outcome": outcome, "exit": exit, "claim": id }))
}

/// The query `held`: what work holds for a person, by this plugin's own rules, for `ratchet holds`.
/// `held`: claims whose latest outcome is `held`, on any machine; `failed`: items that failed `[work]
/// max_failures` times since a person last said `now` of them, which no machine takes again.
fn held(p: &mut Plugin) -> Result<Json> {
    let c = claims(p, &[])?;
    let mut held = Vec::new();
    let mut tries: BTreeMap<String, (Unit, usize, i64, String)> = BTreeMap::new();
    for cl in &c.claims {
        let id = s(cl, "/id");
        let key = s(cl, "/body/item").to_string();
        let at = c.ended_at.get(id).copied().unwrap_or(0);
        match c.ended.get(id).map(String::as_str) {
            Some("held") => held.push(json!({
                "claim": id, "short": s(cl, "/short"), "item": key, "action": s(cl, "/body/action"),
                "target": s(cl, "/body/target"), "machine": s(cl, "/body/machine"),
                "seat": s(cl, "/seat"), "grant": s(cl, "/grant"), "since": at,
            })),
            Some("failed") => {
                let e = tries.entry(key.clone()).or_insert_with(|| {
                    (
                        Unit {
                            key: key.clone(),
                            action: s(cl, "/body/action").to_string(),
                            target: s(cl, "/body/target").to_string(),
                            item: Json::Null,
                        },
                        0,
                        0,
                        String::new(),
                    )
                });
                e.1 = e.1.saturating_add(1);
                if at >= e.2 {
                    e.2 = at;
                    e.3 = s(cl, "/body/machine").to_string();
                }
            }
            _ => {}
        }
    }
    let max = max_failures(p);
    let many: Vec<&Unit> = tries
        .values()
        .filter(|(_, n, _, _)| *n >= max)
        .map(|(u, _, _, _)| u)
        .collect();
    let verdicts = admitted(p, &many)?.unwrap_or_else(|_| json!({}));
    let now = now_ms();
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let retry = retry_of(p, &me);
    let mut failed = Vec::new();
    for u in many {
        let since = verdicts
            .get(&u.key)
            .and_then(|v| v.get("now"))
            .and_then(Json::as_i64)
            .unwrap_or(0);
        let outcomes = c.outcomes(&u.key);
        if outcomes.contains(&"done")
            || !c.live(&u.key, now).is_empty()
            || !c.closed_since(&u.key, now, max, &retry, since)
        {
            continue;
        }
        let Some((_, n, at, machine)) = tries.get(&u.key) else {
            continue;
        };
        failed.push(json!({
            "item": u.key, "action": u.action, "target": u.target, "failures": n,
            "since": at, "machine": machine,
        }));
    }
    Ok(json!({ "held": held, "failed": failed, "max_failures": max }))
}

fn list(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let queued = units(p, false)?;
    let c = claims(p, &queued)?;
    let now = now_ms();
    let mut rows = Vec::new();
    for cl in &c.claims {
        let id = s(cl, "/id");
        let state = match c.ended.get(id) {
            Some(o) => o.clone(),
            None if c
                .winner(s(cl, "/body/item"), now)
                .is_some_and(|w| s(w, "/id") == id) =>
            {
                "holds".into()
            }
            None if c
                .live(s(cl, "/body/item"), now)
                .iter()
                .any(|x| s(x, "/id") == id) =>
            {
                "deferred".into()
            }
            None => "lapsed".into(),
        };
        rows.push(json!({
            "claim": id, "item": s(cl, "/body/item"), "machine": s(cl, "/body/machine"),
            "by": s(cl, "/seat"), "state": state, "time": cl.get("time"),
        }));
    }
    if opts.contains_key("json") {
        p.say(Json::Array(rows.clone()).to_string())?;
    } else if rows.is_empty() {
        p.say("work: no claims")?;
    } else {
        for r in &rows {
            p.say(format!(
                "{}  {:<9} {:<40} {} as {}",
                s(r, "/claim").get(2..12).unwrap_or(""),
                s(r, "/state"),
                s(r, "/item"),
                s(r, "/machine"),
                s(r, "/by")
            ))?;
        }
    }
    Ok(json!({ "claims": rows }))
}

fn release(p: &mut Plugin, given: Option<&String>) -> Result<Json> {
    let given = given
        .ok_or_else(|| Error::new("work release <claim>"))?
        .to_ascii_lowercase();
    let queued = units(p, false)?;
    let c = claims(p, &queued)?;
    let mine = p.ask("may", json!({ "action": "propose" }))?;
    let hit: Vec<&Json> = c
        .claims
        .iter()
        .filter(|x| {
            s(x, "/id").get(2..).is_some_and(|h| h.starts_with(&given)) || s(x, "/id") == given
        })
        .collect();
    let [one] = hit.as_slice() else {
        return Err(Error::new(format!("`{given}` names {} claims", hit.len())));
    };
    if c.ended
        .get(s(one, "/id"))
        .is_some_and(|o| o != "held" && o != "waiting")
    {
        return Err(Error::new("that claim has ended already"));
    }
    if s(one, "/grant") != s(&mine, "/grant") {
        return Err(Error::new("only the claim's own signer gives it back"));
    }
    let id = s(one, "/id").to_string();
    p.sign(vec![
        json!({ "kind": "work.done", "body": { "claim": id, "outcome": "released" } }),
    ])?;
    p.say(format!("work: gave back {}", s(one, "/body/item")))?;
    Ok(json!({ "released": id }))
}
