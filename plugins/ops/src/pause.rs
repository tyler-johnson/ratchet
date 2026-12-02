//! Pausing: a machine, or the fleet.
//!
//! - **This machine** (`ratchet pause [reason] [--stop]`): `<git common dir>/ratchet/pause.json`, the
//!   clone's own and never synced. Its daemon starts no work run, and `ratchet work` claims nothing.
//! - **The fleet** (`--fleet`): an `ops.pause` event, signed by a seat that holds `[ops] pause_by` (a
//!   capability action, `refine` by default: the members who say what agents work on, and not CI, whose
//!   seat orders the commons) or is named in `[ops] pause_seats`, and never by a share. Every machine
//!   reads it from its own copy of the ledger and honors it the same way, within moments over its
//!   daemon's peers or at the next sync. An `ops.resume` from such a seat names the pauses it lifts. Who
//!   counts is each reader's own `ratchet.toml`, as for every plugin.
//!
//! **Why the ledger, not a file on the default branch.** A file committed to the default branch would be
//! reviewed like code and visible in the tree, but a kill switch that lands through the process it stops
//! waits for an approval, or for someone who can push past it; every machine would have to fetch that
//! branch to see it, which a fleet of peers with no git remote never does; and it says only that someone
//! could push, not who decided. A signed event reaches every peer in seconds with no landing, names the
//! seat that decided, is checked against that seat's capability by every reader, and stays on the record.
//! What it costs: the kernel admits any key's unknown kinds (gap 15), so who may pause is the client's
//! check, the same on every machine only while their `ratchet.toml` agrees.
//!
//! **Running sessions** go on through a pause unless it says `stop`: then `ratchet-session` stops each
//! at its next look and waits on the gate `ops:pause`, which opens once no pause says stop, and starts it
//! again with its agent's resume.

use crate::{by_people, me, now_ms, s, state_dir, strs, when};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};

fn file(p: &Plugin) -> Result<std::path::PathBuf> {
    Ok(state_dir(p)?.join("pause.json"))
}

/// This machine's own pause, if there is one.
pub fn local(p: &Plugin) -> Result<Option<Json>> {
    let f = file(p)?;
    Ok(std::fs::read_to_string(&f)
        .ok()
        .and_then(|t| serde_json::from_str::<Json>(&t).ok()))
}

/// The capability a seat needs to pause the fleet, and the seats named beside it.
fn authority(p: &Plugin) -> (String, Vec<String>) {
    let by = p
        .config()
        .get("pause_by")
        .and_then(Json::as_str)
        .unwrap_or("refine")
        .to_string();
    (by, strs(p.config().get("pause_seats")))
}

/// Whether an event's signer may pause or resume the fleet: a seat's own grant holding the capability,
/// or a seat named in config.
fn may_pause(p: &mut Plugin, e: &Json) -> Result<bool> {
    let (by, seats) = authority(p);
    if seats.iter().any(|x| x == s(e, "/seat")) {
        return Ok(true);
    }
    if by.is_empty() {
        return Ok(false);
    }
    let info = p.ask("event-info", json!({ "id": s(e, "/id"), "action": by }))?;
    Ok(info.get("holds").and_then(Json::as_bool) == Some(true))
}

/// The fleet's pauses in force: from a seat that may, and lifted by no resume from one that may.
pub fn fleet(p: &mut Plugin) -> Result<Vec<Json>> {
    let pauses = by_people(p, "ops.pause")?;
    if pauses.is_empty() {
        return Ok(Vec::new());
    }
    let mut lifted: Vec<String> = Vec::new();
    for r in by_people(p, "ops.resume")? {
        if may_pause(p, &r)? {
            lifted.extend(strs(r.pointer("/body/pauses")));
        }
    }
    let mut out = Vec::new();
    for e in pauses {
        if lifted.iter().any(|l| l == s(&e, "/id")) || !may_pause(p, &e)? {
            continue;
        }
        out.push(json!({
            "id": s(&e, "/id"), "short": s(&e, "/short"), "seat": s(&e, "/seat"),
            "reason": s(&e, "/body/reason"),
            "stop": e.pointer("/body/stop").and_then(Json::as_bool).unwrap_or(false),
            "since": e.get("time"),
        }));
    }
    Ok(out)
}

/// The query `paused`, and what `status` shows: `{ paused, stop, why, local, fleet }`.
pub fn state(p: &mut Plugin) -> Result<Json> {
    let local = local(p)?;
    let fleet = fleet(p)?;
    let stop = local
        .as_ref()
        .is_some_and(|l| l.get("stop").and_then(Json::as_bool) == Some(true))
        || fleet
            .iter()
            .any(|f| f.get("stop").and_then(Json::as_bool) == Some(true));
    let mut why: Vec<String> = Vec::new();
    for f in &fleet {
        why.push(format!(
            "paused fleet-wide by {} {}: {}",
            s(f, "/seat"),
            when(f.get("since").and_then(Json::as_i64).unwrap_or(0)),
            or_none(s(f, "/reason"))
        ));
    }
    if let Some(l) = &local {
        why.push(format!(
            "paused here by {} {}: {}",
            s(l, "/by"),
            when(l.get("since").and_then(Json::as_i64).unwrap_or(0)),
            or_none(s(l, "/reason"))
        ));
    }
    Ok(json!({
        "paused": local.is_some() || !fleet.is_empty(),
        "stop": stop,
        "why": why.join("; "),
        "local": local,
        "fleet": fleet,
    }))
}

fn or_none(r: &str) -> &str {
    if r.is_empty() { "no reason given" } else { r }
}

/// One line for people.
pub fn line_of(state: &Json) -> String {
    if state.get("paused").and_then(Json::as_bool) != Some(true) {
        return "not paused".into();
    }
    format!(
        "{}{}",
        s(state, "/why"),
        if state.get("stop").and_then(Json::as_bool) == Some(true) {
            "; running sessions stopped until resumed"
        } else {
            "; running sessions go on"
        }
    )
}

/// `pause [reason...] [--stop] [--fleet]`. Pausing again changes the reason; nothing doubles.
pub fn pause(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["stop", "fleet"]);
    let reason: String = pos.join(" ").chars().take(200).collect();
    let stop = opts.contains_key("stop");
    let who = me(p, "propose")?;
    if opts.contains_key("fleet") {
        if who.get("share").and_then(Json::as_bool) == Some(true) {
            return Err(Error::new(
                "a share can't pause the fleet: a person pauses it with their own seat's key",
            ));
        }
        let (by, seats) = authority(p);
        let named = seats.iter().any(|x| x == s(&who, "/seat"));
        let holds = !by.is_empty() && me(p, &by)?.get("may").and_then(Json::as_bool) == Some(true);
        if !named && !holds {
            return Err(Error::new(format!(
                "`{}` may not pause the fleet: it takes `{by}` on the commons, or a seat in [ops] pause_seats",
                s(&who, "/seat")
            )));
        }
        let current = fleet(p)?;
        if let Some(same) = current.iter().find(|f| {
            s(f, "/seat") == s(&who, "/seat")
                && s(f, "/reason") == reason
                && f.get("stop").and_then(Json::as_bool) == Some(stop)
        }) {
            p.say(format!(
                "ops: the fleet is already paused so ({})",
                s(same, "/short")
            ))?;
            return Ok(json!({ "paused": "fleet", "pause": s(same, "/id") }));
        }
        let made = p.sign(vec![
            json!({ "kind": "ops.pause", "body": { "reason": reason, "stop": stop } }),
        ])?;
        let id = s(&made, "/0/id").to_string();
        p.say(format!(
            "ops: paused the fleet{}: no machine claims new work{}",
            if reason.is_empty() {
                String::new()
            } else {
                format!(" ({reason})")
            },
            if stop {
                ", and running sessions stop"
            } else {
                "; running sessions go on"
            }
        ))?;
        return Ok(json!({ "paused": "fleet", "pause": id }));
    }
    let f = file(p)?;
    let was = local(p)?;
    let body = json!({
        "reason": reason, "stop": stop, "by": s(&who, "/seat"), "machine": crate::machine(p),
        "since": was.as_ref().and_then(|w| w.get("since").cloned()).unwrap_or(json!(now_ms())),
    });
    let tmp = f.with_extension("tmp");
    std::fs::write(&tmp, body.to_string())?;
    std::fs::rename(&tmp, &f)?;
    p.say(format!(
        "ops: {} this machine{}: it claims no new work{}",
        if was.is_some() {
            "still pausing"
        } else {
            "paused"
        },
        if reason.is_empty() {
            String::new()
        } else {
            format!(" ({reason})")
        },
        if stop {
            ", and its running sessions stop"
        } else {
            "; running sessions go on"
        }
    ))?;
    Ok(json!({ "paused": "local", "pause": body }))
}

/// `resume [--fleet [<pause>]]`: lifts this machine's pause, or the fleet's (every one in force, or the
/// one named). Resuming what isn't paused does nothing.
pub fn resume(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["fleet"]);
    if opts.contains_key("fleet") {
        let who = me(p, "propose")?;
        if who.get("share").and_then(Json::as_bool) == Some(true) {
            return Err(Error::new("a share can't resume the fleet"));
        }
        let (by, seats) = authority(p);
        let named = seats.iter().any(|x| x == s(&who, "/seat"));
        let holds = !by.is_empty() && me(p, &by)?.get("may").and_then(Json::as_bool) == Some(true);
        if !named && !holds {
            return Err(Error::new(format!(
                "`{}` may not resume the fleet: it takes `{by}`, or a seat in [ops] pause_seats",
                s(&who, "/seat")
            )));
        }
        let current = fleet(p)?;
        let lift: Vec<String> = current
            .iter()
            .map(|f| s(f, "/id").to_string())
            .filter(|id| {
                pos.first().is_none_or(|g| {
                    let g = g.to_ascii_lowercase();
                    id == &g || id.get(2..).is_some_and(|h| h.starts_with(&g))
                })
            })
            .collect();
        if lift.is_empty() {
            p.say("ops: the fleet isn't paused")?;
            return Ok(json!({ "resumed": [] }));
        }
        p.sign(vec![
            json!({ "kind": "ops.resume", "body": { "pauses": lift }, "refs": lift }),
        ])?;
        p.say(format!("ops: lifted {} fleet pause(s)", lift.len()))?;
        return Ok(json!({ "resumed": lift }));
    }
    let f = file(p)?;
    if f.exists() {
        std::fs::remove_file(&f)?;
        p.say("ops: resumed this machine")?;
        let left = fleet(p)?;
        if !left.is_empty() {
            p.say(format!(
                "ops: the fleet is still paused ({}): `ratchet resume --fleet` lifts it",
                left.iter()
                    .map(|l| s(l, "/short").to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))?;
        }
        return Ok(json!({ "resumed": "local" }));
    }
    p.say("ops: this machine isn't paused")?;
    Ok(json!({ "resumed": Json::Null }))
}
