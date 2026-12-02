//! Operations a person runs on a line of work: the proposals made under one share, or else by one
//! author from one branch, as `ratchet-review` groups them.
//!
//! | Command | Signs | Machines then |
//! | --- | --- | --- |
//! | `take <item\|proposal> [--lease DUR] [--actions a,b]` | `ops.take`: the line, the actions, the lease | take none of those actions on the line until the lease ends or it is given back; each push (a new proposal of the line) renews it |
//! | `give-back <item\|proposal>` | `ops.give-back`, and a `review.signals` watermark with no items for each source that signaled the line | take it again; signals before the watermark don't count again |
//! | `review-only <proposal> [--off]` | `ops.review-only`, by the line's author | review it, and run no agent round for the author (`respond`, `recheck`, `reply`, `mechanical`) |
//! | `skip <item\|proposal> [--undo]` | `ops.skip` per item | never take that item; a new item (a new finding, a new proposal) is new work |
//! | `now <item\|proposal>` | `ops.now` | take it past its waits: the quiet window, the wait to ask a waiting agent again, and failures counted before it |
//! | `recheck <proposal>` | a `review.signals` asking `recheck` | the author's voice sweeps every open item, not just the delta |
//!
//! Each is idempotent: run twice, it signs nothing the second time, or what it signs changes nothing.
//! An item is named by its key as `ratchet work next --json` and `ratchet holds` show it (`review <p>
//! <digest>`, or with `:` for spaces), a proposal by its id or a prefix of one.

use crate::{by_people, me, now_ms, s, strs, when};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// What makes two proposals one line of work: the share they work under, else the author and the
/// branch the domain found. The same as `ratchet-review`'s.
pub fn line_key(summary: &Json) -> String {
    match summary.get("share").and_then(Json::as_str) {
        Some(share) => format!("share {share}"),
        None => format!(
            "{} {}",
            s(summary, "/author"),
            s(summary, "/context/branch")
        ),
    }
}

/// The actions that are the author's voice's.
pub const AUTHOR_SIDE: [&str; 4] = ["respond", "recheck", "reply", "mechanical"];

/// Every proposal, and where each first appeared, for ordering a line as `ratchet-review` does.
pub(crate) struct Proposals {
    /// Every proposal's summary.
    pub all: Vec<Json>,
    order: BTreeMap<String, usize>,
}

impl Proposals {
    pub(crate) fn load(p: &mut Plugin) -> Result<Proposals> {
        let all = p
            .ask("proposals", json!({ "all": true }))?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut order = BTreeMap::new();
        for (i, e) in p
            .ask("events", json!({ "kind": "ratchet.revision" }))?
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            order.entry(s(e, "/body/proposal").to_string()).or_insert(i);
        }
        Ok(Proposals { all, order })
    }

    /// A proposal's summary by its full id.
    pub(crate) fn by_id(&self, id: &str) -> Option<&Json> {
        self.all.iter().find(|x| s(x, "/id") == id)
    }

    /// The line of a proposal, by its full id.
    pub(crate) fn line_of_id(&self, id: &str) -> Option<String> {
        self.by_id(id).map(line_key)
    }

    /// A line's proposals, oldest first.
    pub(crate) fn line(&self, key: &str) -> Vec<&Json> {
        let mut v: Vec<&Json> = self.all.iter().filter(|x| line_key(x) == key).collect();
        v.sort_by_key(|x| {
            (
                self.order.get(s(x, "/id")).copied().unwrap_or(usize::MAX),
                s(x, "/id").to_string(),
            )
        });
        v
    }

    /// A line's latest proposal that hasn't landed.
    pub(crate) fn latest(&self, key: &str) -> Option<Json> {
        self.line(key)
            .into_iter()
            .rev()
            .find(|x| x.get("landed").is_none_or(Json::is_null))
            .cloned()
    }
}

/// What a command was given: a work item, or a proposal, and the line either is on.
pub(crate) struct Target {
    /// The item's key, when an item was named.
    pub item: Option<String>,
    /// The line's key; for an item with no proposal (an intake), the item's own.
    pub line: String,
    /// The line's latest open proposal, or null.
    pub latest: Json,
}

/// An item's key from how a person or a command line writes it: `review <p> <d>` or `review:<p>:<d>`.
fn item_key(given: &str) -> Option<(String, String, String)> {
    let parts: Vec<&str> = given.split([' ', ':']).filter(|x| !x.is_empty()).collect();
    let (action, rest) = parts.split_first()?;
    if !ratchet_work::ACTIONS.contains(action) || rest.is_empty() {
        return None;
    }
    let target = rest.first()?.to_string();
    Some((parts.join(" "), (*action).to_string(), target))
}

pub(crate) fn resolve(p: &mut Plugin, props: &Proposals, given: &str) -> Result<Target> {
    if let Some((key, action, target)) = item_key(given) {
        let line = match action.as_str() {
            "implement" => format!("share {target}"),
            "intake" => key.clone(),
            _ => props
                .line_of_id(&target)
                .ok_or_else(|| Error::new(format!("no proposal {target} here")))?,
        };
        let latest = props.latest(&line).unwrap_or(Json::Null);
        return Ok(Target {
            item: Some(key),
            line,
            latest,
        });
    }
    let mut st = p.ask("status", json!({ "proposal": given }))?;
    if st.is_null() {
        st = p.ask("status", json!({ "revision": given }))?;
    }
    if st.is_null() {
        return Err(Error::new(format!(
            "`{given}` names no proposal or work item here"
        )));
    }
    let line = line_key(&st);
    let latest = props.latest(&line).unwrap_or(st);
    Ok(Target {
        item: None,
        line,
        latest,
    })
}

/// What people marked on lines and items, as every machine reads it.
#[derive(Default)]
pub struct Marks {
    /// Takes in force: not given back, inside their lease.
    pub takes: Vec<Json>,
    /// Lines whose author opted into reviews alone.
    pub review_only: Vec<Json>,
    /// Items nobody takes.
    pub skips: Vec<Json>,
    /// The latest `now` per target (an item's key or a line's), as its time.
    pub nows: BTreeMap<String, i64>,
}

/// Reads every mark. A review-only counts from the line's own author only; the rest from any person.
pub(crate) fn marks_with(p: &mut Plugin, props: &Proposals) -> Result<Marks> {
    let now = now_ms();
    let mut m = Marks::default();
    let given_back: Vec<String> = by_people(p, "ops.give-back")?
        .iter()
        .map(|g| s(g, "/body/take").to_string())
        .collect();
    let gb_by: BTreeMap<String, String> = by_people(p, "ops.give-back")?
        .iter()
        .map(|g| (s(g, "/body/take").to_string(), s(g, "/seat").to_string()))
        .collect();
    for t in by_people(p, "ops.take")? {
        let id = s(&t, "/id").to_string();
        // A give-back counts from the take's own seat.
        if given_back.contains(&id) && gb_by.get(&id).map(String::as_str) == Some(s(&t, "/seat")) {
            continue;
        }
        let time = t.get("time").and_then(Json::as_i64).unwrap_or(0);
        let lease = t.pointer("/body/lease").and_then(Json::as_i64).unwrap_or(0);
        let until = time + lease * 1000;
        if now >= until {
            continue;
        }
        m.takes.push(json!({
            "id": id, "short": s(&t, "/short"), "seat": s(&t, "/seat"),
            "line": s(&t, "/body/line"), "proposal": s(&t, "/body/proposal"),
            "actions": t.pointer("/body/actions"), "machine": s(&t, "/body/machine"),
            "since": time, "until": until,
        }));
    }
    let mut ro: BTreeMap<String, Json> = BTreeMap::new();
    for e in by_people(p, "ops.review-only")? {
        let author = props
            .by_id(s(&e, "/body/proposal"))
            .map(|x| s(x, "/author").to_string())
            .unwrap_or_default();
        if author != s(&e, "/seat") {
            continue;
        }
        ro.insert(s(&e, "/body/line").to_string(), e);
    }
    for (line, e) in ro {
        if e.pointer("/body/on").and_then(Json::as_bool) == Some(true) {
            m.review_only.push(json!({
                "line": line, "proposal": s(&e, "/body/proposal"), "short": short_of(s(&e, "/body/proposal")),
                "seat": s(&e, "/seat"), "since": e.get("time"),
            }));
        }
    }
    let mut sk: BTreeMap<String, Json> = BTreeMap::new();
    for e in by_people(p, "ops.skip")? {
        sk.insert(s(&e, "/body/item").to_string(), e);
    }
    for (item, e) in sk {
        if e.pointer("/body/on").and_then(Json::as_bool) == Some(true) {
            m.skips
                .push(json!({ "item": item, "seat": s(&e, "/seat"), "since": e.get("time") }));
        }
    }
    for e in by_people(p, "ops.now")? {
        let t = e.get("time").and_then(Json::as_i64).unwrap_or(0);
        let slot = m.nows.entry(s(&e, "/body/target").to_string()).or_insert(0);
        *slot = (*slot).max(t);
    }
    Ok(m)
}

/// The same, loading the proposals.
pub fn marks(p: &mut Plugin) -> Result<Marks> {
    let props = Proposals::load(p)?;
    marks_with(p, &props)
}

fn short_of(id: &str) -> String {
    id.get(2..12).unwrap_or(id).to_string()
}

fn target_arg(pos: &[String], usage: &str) -> Result<String> {
    pos.first()
        .cloned()
        .ok_or_else(|| Error::new(usage.to_string()))
}

fn person(p: &mut Plugin) -> Result<Json> {
    let who = me(p, "propose")?;
    if who.get("share").and_then(Json::as_bool) == Some(true) {
        return Err(Error::new(
            "this key is a share, as an agent's: a person runs this with their own seat's key",
        ));
    }
    Ok(who)
}

/// `take <item|proposal> [--lease DUR] [--actions a,b]`.
pub fn take(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &[]);
    let given = target_arg(&pos, "take <item|proposal> [--lease DUR] [--actions a,b]")?;
    let who = person(p)?;
    let props = Proposals::load(p)?;
    let t = resolve(p, &props, &given)?;
    if t.latest.is_null() {
        return Err(Error::new(format!(
            "`{given}` has no open proposal to take"
        )));
    }
    let seat = s(&who, "/seat").to_string();
    let author = s(&t.latest, "/author") == seat;
    let actions: Vec<String> = match opts.get("actions") {
        Some(a) => a.split(',').map(|x| x.trim().to_string()).collect(),
        None if author => AUTHOR_SIDE.iter().map(|x| (*x).to_string()).collect(),
        None => vec!["review".into()],
    };
    if let Some(bad) = actions
        .iter()
        .find(|a| !ratchet_work::ACTIONS.contains(&a.as_str()))
    {
        return Err(Error::new(format!("no work action `{bad}`")));
    }
    let lease = match opts.get("lease") {
        Some(l) => crate::duration(l)
            .ok_or_else(|| Error::new(format!("--lease `{l}`: a duration, as 90m, 4h or 2d")))?,
        None => p
            .config()
            .get("take_lease")
            .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(crate::duration)))
            .unwrap_or(14_400),
    }
    .clamp(60, 2_592_000);
    let m = marks_with(p, &props)?;
    if let Some(other) = m
        .takes
        .iter()
        .find(|x| s(x, "/line") == t.line && s(x, "/seat") != seat)
    {
        return Err(Error::new(format!(
            "{} is taken by hand by {} until {}: they give it back",
            s(&t.latest, "/short"),
            s(other, "/seat"),
            when(other.get("until").and_then(Json::as_i64).unwrap_or(0))
        )));
    }
    let mine: Vec<String> = m
        .takes
        .iter()
        .filter(|x| s(x, "/line") == t.line)
        .map(|x| s(x, "/id").to_string())
        .collect();
    let body = json!({
        "line": t.line, "proposal": s(&t.latest, "/id"), "actions": actions,
        "machine": crate::machine(p), "lease": lease,
    });
    let made = p.sign(vec![
        json!({ "kind": "ops.take", "body": body, "refs": mine }),
    ])?;
    p.say(format!(
        "ops: {} {} by hand ({}) for {}; no machine takes those, each push renews it, and `ratchet give-back {}` hands it back",
        if mine.is_empty() { "took" } else { "still have" },
        s(&t.latest, "/short"),
        actions.join(","),
        crate::span(lease),
        s(&t.latest, "/short"),
    ))?;
    Ok(json!({ "take": s(&made, "/0/id"), "line": t.line }))
}

/// The sources that signaled a line, each with its reference: where a give-back writes its watermark.
fn sources_of(p: &mut Plugin, props: &Proposals, line: &str) -> Result<Vec<(String, String)>> {
    let ids: Vec<String> = props
        .line(line)
        .iter()
        .map(|x| s(x, "/id").to_string())
        .collect();
    let mut out: Vec<(String, String)> = Vec::new();
    for e in p
        .ask(
            "events",
            json!({ "kind": "review.signals", "trusted": true }),
        )?
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        if !ids.iter().any(|i| i == s(&e, "/body/proposal")) {
            continue;
        }
        let pair = (
            s(&e, "/body/source").to_string(),
            s(&e, "/body/ref").to_string(),
        );
        if !out.contains(&pair) {
            out.push(pair);
        }
    }
    Ok(out)
}

/// A watermark with no items: what came before it is answered.
fn watermark(proposal: &str, source: &str, reference: &str, action: &str) -> Json {
    json!({ "kind": "review.signals", "body": {
        "proposal": proposal, "source": source, "ref": reference, "action": action,
        "items": [], "read_to": now_ms(), "causes": [],
    } })
}

/// `give-back <item|proposal>`: ends this seat's takes of the line, and records a watermark for each
/// source that signaled it, so what came before isn't work again.
pub fn give_back(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, _) = plugin::flags(args, &[]);
    let given = target_arg(&pos, "give-back <item|proposal>")?;
    let who = person(p)?;
    let props = Proposals::load(p)?;
    let t = resolve(p, &props, &given)?;
    let m = marks_with(p, &props)?;
    let mine: Vec<String> = m
        .takes
        .iter()
        .filter(|x| s(x, "/line") == t.line && s(x, "/seat") == s(&who, "/seat"))
        .map(|x| s(x, "/id").to_string())
        .collect();
    if mine.is_empty() {
        p.say(format!(
            "ops: nothing of {} is taken by {}",
            s(&t.latest, "/short"),
            s(&who, "/seat")
        ))?;
        return Ok(json!({ "given_back": [] }));
    }
    let mut drafts: Vec<Json> = mine
        .iter()
        .map(|id| json!({ "kind": "ops.give-back", "body": { "take": id, "line": t.line }, "refs": [id] }))
        .collect();
    if !t.latest.is_null() {
        let latest = s(&t.latest, "/id").to_string();
        let mut sources = sources_of(p, &props, &t.line)?;
        if sources.is_empty() {
            sources.push(("ops".into(), s(&t.latest, "/short").to_string()));
        }
        for (source, reference) in sources {
            drafts.push(watermark(&latest, &source, &reference, "respond"));
        }
    }
    p.sign(drafts)?;
    p.say(format!(
        "ops: gave {} back; signals before now don't count again",
        s(&t.latest, "/short")
    ))?;
    Ok(json!({ "given_back": mine }))
}

/// `review-only <proposal> [--off]`: by the line's author.
pub fn review_only(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["off"]);
    let given = target_arg(&pos, "review-only <proposal> [--off]")?;
    let who = person(p)?;
    let props = Proposals::load(p)?;
    let t = resolve(p, &props, &given)?;
    if t.latest.is_null() {
        return Err(Error::new(format!("`{given}` has no open proposal")));
    }
    if s(&t.latest, "/author") != s(&who, "/seat") {
        return Err(Error::new(format!(
            "only {}'s voice, its author, opts its line in or out",
            s(&t.latest, "/short")
        )));
    }
    let on = !opts.contains_key("off");
    let m = marks_with(p, &props)?;
    let is_on = m.review_only.iter().any(|r| s(r, "/line") == t.line);
    if is_on == on {
        p.say(format!(
            "ops: {} is {} review only",
            s(&t.latest, "/short"),
            if on { "already" } else { "not" }
        ))?;
        return Ok(json!({ "review_only": on, "changed": false }));
    }
    p.sign(vec![json!({ "kind": "ops.review-only", "body": {
        "line": t.line, "proposal": s(&t.latest, "/id"), "on": on } })])?;
    p.say(if on {
        format!(
            "ops: {} is review only: reviewers take it, and no agent round runs for its author",
            s(&t.latest, "/short")
        )
    } else {
        format!("ops: {} takes agent rounds again", s(&t.latest, "/short"))
    })?;
    Ok(json!({ "review_only": on, "changed": true }))
}

/// The items a target names: the item, or each item of the queue on the line.
fn items_of(p: &mut Plugin, props: &Proposals, t: &Target) -> Result<Vec<(String, String)>> {
    if let Some(i) = &t.item {
        return Ok(vec![(i.clone(), s(&t.latest, "/id").to_string())]);
    }
    let ids: Vec<String> = props
        .line(&t.line)
        .iter()
        .map(|x| s(x, "/id").to_string())
        .collect();
    let mut out = Vec::new();
    for u in ratchet_work::queued(p)? {
        if ids.iter().any(|i| i == s(&u, "/target")) {
            out.push((s(&u, "/key").to_string(), s(&u, "/target").to_string()));
        }
    }
    Ok(out)
}

/// `skip <item|proposal> [--undo]`.
pub fn skip(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["undo"]);
    let given = target_arg(&pos, "skip <item|proposal> [--undo]")?;
    person(p)?;
    let props = Proposals::load(p)?;
    let t = resolve(p, &props, &given)?;
    let on = !opts.contains_key("undo");
    let m = marks_with(p, &props)?;
    let mut drafts = Vec::new();
    let mut named = Vec::new();
    for (item, proposal) in items_of(p, &props, &t)? {
        let is = m.skips.iter().any(|k| s(k, "/item") == item);
        named.push(item.clone());
        if is != on {
            drafts.push(json!({ "kind": "ops.skip", "body": { "item": item, "proposal": proposal, "on": on } }));
        }
    }
    if named.is_empty() {
        p.say(format!(
            "ops: nothing of {} waits in the queue",
            s(&t.latest, "/short")
        ))?;
        return Ok(json!({ "items": [] }));
    }
    let n = drafts.len();
    if n > 0 {
        p.sign(drafts)?;
    }
    for i in &named {
        p.say(format!(
            "ops: {} {i}",
            if on { "skipped" } else { "no longer skipped:" }
        ))?;
    }
    Ok(json!({ "items": named, "changed": n }))
}

fn now_drafts(t: &Target) -> Json {
    let target = t.item.clone().unwrap_or_else(|| t.line.clone());
    json!({ "kind": "ops.now", "body": {
        "target": target, "proposal": s(&t.latest, "/id"), "minute": now_ms() / 60_000,
    }, "dedupe": ["target", "minute"] })
}

/// `now <item|proposal>`.
pub fn now(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, _) = plugin::flags(args, &[]);
    let given = target_arg(&pos, "now <item|proposal>")?;
    person(p)?;
    let props = Proposals::load(p)?;
    let t = resolve(p, &props, &given)?;
    let made = p.sign(vec![now_drafts(&t)])?;
    p.say(format!(
        "ops: {} goes past its waits now: its quiet window, a retry wait, and failures before now",
        t.item.as_deref().unwrap_or(s(&t.latest, "/short"))
    ))?;
    Ok(json!({ "now": s(&made, "/0/id") }))
}

/// The query `now`, `{ item }`: the same, for another plugin acting for a person, as `ratchet hold
/// release` of an item that failed too often. It signs.
pub fn now_query(p: &mut Plugin, params: &Json) -> Result<Json> {
    let given = s(params, "/item").to_string();
    if given.is_empty() {
        return Err(Error::new("now: which item?"));
    }
    person(p)?;
    let props = Proposals::load(p)?;
    let t = resolve(p, &props, &given)?;
    let made = p.sign(vec![now_drafts(&t)])?;
    Ok(json!({ "now": s(&made, "/0/id") }))
}

/// `recheck <proposal>`: asks the author's voice for a sweep of the line's latest proposal.
pub fn recheck(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, _) = plugin::flags(args, &[]);
    let given = target_arg(&pos, "recheck <proposal>")?;
    person(p)?;
    let props = Proposals::load(p)?;
    let t = resolve(p, &props, &given)?;
    if t.latest.is_null() {
        return Err(Error::new(format!("`{given}` has no open proposal")));
    }
    let latest = s(&t.latest, "/id").to_string();
    let last = p
        .ask(
            "events",
            json!({ "kind": "review.signals", "trusted": true }),
        )?
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .rev()
        .find(|e| s(e, "/body/proposal") == latest);
    if let Some(e) = &last
        && s(e, "/body/action") == "recheck"
        && !strs(e.pointer("/body/items")).is_empty()
    {
        p.say(format!(
            "ops: a recheck of {} is already asked for",
            s(&t.latest, "/short")
        ))?;
        return Ok(json!({ "recheck": s(e, "/id"), "new": false }));
    }
    let now = now_ms();
    let made = p.sign(vec![json!({ "kind": "review.signals", "body": {
        "proposal": latest, "source": "ops", "ref": s(&t.latest, "/short"), "action": "recheck",
        "items": [format!("request:{now}")], "read_to": now, "causes": ["request"],
    } })])?;
    p.say(format!(
        "ops: asked for a recheck of {}: its author's voice sweeps every open item",
        s(&t.latest, "/short")
    ))?;
    Ok(json!({ "recheck": s(&made, "/0/id"), "new": true }))
}

/// The hook `status-changed`: a new proposal on a line this seat took renews the take, so a person
/// working by hand keeps it while they push.
pub fn renew_on_push(p: &mut Plugin) -> Result<Json> {
    let summary = p
        .request
        .pointer("/data/proposal")
        .cloned()
        .unwrap_or(Json::Null);
    if summary.is_null() || summary.get("landed").is_some_and(|l| !l.is_null()) {
        return Ok(json!({}));
    }
    let who = me(p, "propose")?;
    if who.get("share").and_then(Json::as_bool) == Some(true) {
        return Ok(json!({}));
    }
    let line = line_key(&summary);
    let props = Proposals::load(p)?;
    let m = marks_with(p, &props)?;
    let Some(t) = m
        .takes
        .iter()
        .filter(|x| s(x, "/line") == line && s(x, "/seat") == s(&who, "/seat"))
        .max_by_key(|x| x.get("since").and_then(Json::as_i64).unwrap_or(0))
        .cloned()
    else {
        return Ok(json!({}));
    };
    if s(&t, "/proposal") == s(&summary, "/id") {
        return Ok(json!({}));
    }
    let lease = (t.get("until").and_then(Json::as_i64).unwrap_or(0)
        - t.get("since").and_then(Json::as_i64).unwrap_or(0))
        / 1000;
    let body = json!({
        "line": line, "proposal": s(&summary, "/id"), "actions": t.get("actions"),
        "machine": crate::machine(p), "lease": lease.clamp(60, 2_592_000),
    });
    p.sign(vec![
        json!({ "kind": "ops.take", "body": body, "refs": [s(&t, "/id")] }),
    ])?;
    Ok(json!({ "renewed": s(&t, "/id") }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn items_are_read_with_spaces_or_colons() {
        let (k, a, t) = item_key("review:0012ab:3c4d").unwrap();
        assert_eq!(
            (k.as_str(), a.as_str(), t.as_str()),
            ("review 0012ab 3c4d", "review", "0012ab")
        );
        assert_eq!(item_key("respond 0012ab").unwrap().0, "respond 0012ab");
        assert!(item_key("0012ab").is_none());
        assert!(item_key("review").is_none());
        assert_eq!(
            line_key(&json!({ "author": "dev/a", "context": { "branch": "fix" } })),
            "dev/a fix"
        );
        assert_eq!(line_key(&json!({ "share": "00ab" })), "share 00ab");
    }
}
