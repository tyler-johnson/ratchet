//! `ratchet status --machine [--json]` (or `serve status --machine`): this machine in one place. The
//! daemon (its status file), the pause (this machine's or the fleet's), gates and leases, sessions and
//! holds, the queue, this machine's recent outcomes, and the tail of the daemon's log. Each part comes
//! from where it lives: the daemon's status file, and the queries of the plugins that keep the rest
//! (`ratchet-ops`, `ratchet-gate`, `ratchet-session`, `ratchet-review`); a plugin that isn't installed,
//! or fails, leaves its part saying so. `--json` gives it all as one object, for a board.

use crate::Ctx;
use crate::args::Args;
use crate::core::{Core, Signing};
use client::{Result, hex};
use serde_json::{Value as Json, json};

/// How many recent outcomes, and lines of the log, it shows.
const RECENT: usize = 10;
const TAIL: usize = 20;

fn query(core: &mut Core, plugin: &str, method: &str) -> Json {
    if !core.installed(plugin) {
        return json!({ "missing": format!("ratchet-{plugin} isn't installed") });
    }
    core.call(
        plugin,
        "query",
        json!({ "method": method, "params": {} }),
        &Signing::User,
    )
    .unwrap_or_else(|e| json!({ "error": e.0 }))
}

/// Everything, as one object.
pub(crate) fn json(core: &mut Core) -> Result<Json> {
    let (daemon, dir) = crate::serve::daemon_json(core)?;
    let pause = query(core, "ops", "paused");
    let gates = query(core, "gate", "status");
    let sessions = query(core, "session", "sessions");
    let holds = query(core, "session", "holds");
    let queue = query(core, "review", "queue");
    let state = core.load()?;
    let me = core.me(&state).ok().map(|m| hex::digest(&m.grant));
    let claims: Vec<(String, Json)> = state
        .domain("work.claim")
        .into_iter()
        .map(|(l, b)| (hex::digest(&l.id), b))
        .collect();
    let mut outcomes: Vec<Json> = state
        .domain("work.done")
        .into_iter()
        .filter(|(l, _)| Some(hex::digest(&l.event.under)) == me)
        .map(|(l, b)| {
            let claim = b.get("claim").and_then(Json::as_str).unwrap_or("");
            let c = claims
                .iter()
                .find(|(id, _)| id == claim)
                .map(|(_, c)| c.clone())
                .unwrap_or(Json::Null);
            json!({
                "time": l.time, "outcome": b.get("outcome"), "exit": b.get("exit"),
                "minutes": b.get("minutes"), "item": c.get("item"), "machine": c.get("machine"),
            })
        })
        .collect();
    outcomes.sort_by_key(|o| o.get("time").and_then(Json::as_i64).unwrap_or(0));
    let skip = outcomes.len().saturating_sub(RECENT);
    let outcomes: Vec<Json> = outcomes.into_iter().skip(skip).collect();
    Ok(json!({
        "daemon": daemon,
        "pause": pause,
        "gates": gates,
        "sessions": sessions.get("sessions").cloned().unwrap_or(sessions),
        "holds": holds.get("holds").cloned().unwrap_or(holds),
        "queue": queue.get("items").cloned().unwrap_or(queue),
        "outcomes": outcomes,
        "log": { "path": dir.join(crate::serve::log::FILE).display().to_string(),
                 "tail": crate::serve::log::tail(&dir, TAIL) },
    }))
}

fn s<'a>(v: &'a Json, p: &str) -> &'a str {
    v.pointer(p).and_then(Json::as_str).unwrap_or("")
}

/// A part that couldn't be read, as a line; none when it could.
fn missing(v: &Json) -> Option<String> {
    v.get("missing")
        .or_else(|| v.get("error"))
        .and_then(Json::as_str)
        .map(str::to_string)
}

fn list(v: &Json) -> Vec<Json> {
    v.as_array().cloned().unwrap_or_default()
}

/// `status --machine [--json]`.
pub(crate) fn status(ctx: &mut Ctx, a: &Args) -> Result<()> {
    a.only(&["json", "machine"])?;
    let mut core = Core::open(ctx, a)?;
    let all = json(&mut core)?;
    if a.has("json") {
        return core.say(all.to_string());
    }
    let mut out: Vec<String> = Vec::new();
    let d = all.get("daemon").cloned().unwrap_or(Json::Null);
    out.push(if d.get("running").and_then(Json::as_bool) == Some(true) {
        format!(
            "daemon: running as {}, pid {}{}",
            s(&d, "/seat"),
            d.get("pid").and_then(Json::as_u64).unwrap_or(0),
            d.get("work")
                .and_then(Json::as_object)
                .map(|w| {
                    let parts: Vec<String> = w
                        .iter()
                        .map(|(k, v)| {
                            format!(
                                "{k} {}/{}",
                                v.get("running")
                                    .and_then(Json::as_array)
                                    .map_or(0, Vec::len),
                                v.get("slots").and_then(Json::as_u64).unwrap_or(0)
                            )
                        })
                        .collect();
                    if parts.is_empty() {
                        String::new()
                    } else {
                        format!("; work {}", parts.join(", "))
                    }
                })
                .unwrap_or_default()
        )
    } else {
        "daemon: not running (`ratchet serve` starts it)".to_string()
    });
    let pause = all.get("pause").cloned().unwrap_or(Json::Null);
    out.push(match missing(&pause) {
        Some(m) => format!("pause: unknown ({m})"),
        None if pause.get("paused").and_then(Json::as_bool) == Some(true) => format!(
            "paused: {}{}",
            s(&pause, "/why"),
            if pause.get("stop").and_then(Json::as_bool) == Some(true) {
                "; running sessions stopped"
            } else {
                "; running sessions go on"
            }
        ),
        None => "not paused".into(),
    });
    let gates = all.get("gates").cloned().unwrap_or(Json::Null);
    match missing(&gates) {
        Some(m) => out.push(format!("gates: {m}")),
        None => {
            for g in list(gates.get("resources").unwrap_or(&Json::Null)) {
                out.push(format!(
                    "{} {}: {} of {} free, {} held",
                    s(&g, "/kind"),
                    s(&g, "/name"),
                    g.get("free").and_then(Json::as_u64).unwrap_or(0),
                    g.get("slots").and_then(Json::as_u64).unwrap_or(0),
                    g.get("held").and_then(Json::as_array).map_or(0, Vec::len),
                ));
            }
        }
    }
    let sessions = all.get("sessions").cloned().unwrap_or(Json::Null);
    match missing(&sessions) {
        Some(m) => out.push(format!("sessions: {m}")),
        None => {
            let rows = list(&sessions);
            out.push(format!("sessions: {}", rows.len()));
            for r in rows {
                out.push(format!(
                    "  {} {} {}",
                    s(&r, "/session"),
                    s(&r, "/state"),
                    s(&r, "/item")
                ));
            }
        }
    }
    let holds = all.get("holds").cloned().unwrap_or(Json::Null);
    match missing(&holds) {
        Some(m) => out.push(format!("holds: {m}")),
        None => {
            let rows = list(&holds);
            out.push(format!("holds: {}", rows.len()));
            for h in rows {
                out.push(format!(
                    "  {} {} {}: {}; released by {}",
                    s(&h, "/id"),
                    s(&h, "/cause"),
                    s(&h, "/item"),
                    s(&h, "/why"),
                    s(&h, "/releases")
                ));
            }
        }
    }
    let queue = all.get("queue").cloned().unwrap_or(Json::Null);
    match missing(&queue) {
        Some(m) => out.push(format!("queue: {m}")),
        None => {
            let mut by: std::collections::BTreeMap<String, usize> = Default::default();
            let rows = list(&queue);
            for i in &rows {
                for w in list(i.get("waits").unwrap_or(&Json::Null)) {
                    *by.entry(w.as_str().unwrap_or("").to_string()).or_insert(0) += 1;
                }
            }
            out.push(format!(
                "queue: {} line(s){}",
                rows.len(),
                if by.is_empty() {
                    String::new()
                } else {
                    format!(
                        "; waiting on {}",
                        by.iter()
                            .map(|(k, n)| format!("{k} {n}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            ));
        }
    }
    let outcomes = list(all.get("outcomes").unwrap_or(&Json::Null));
    out.push(format!("recent outcomes: {}", outcomes.len()));
    for o in outcomes {
        out.push(format!(
            "  {} {} {}{}",
            crate::serve::log::stamp(o.get("time").and_then(Json::as_u64).unwrap_or(0)),
            s(&o, "/outcome"),
            s(&o, "/item"),
            o.get("exit")
                .and_then(Json::as_i64)
                .map(|e| format!(" (exit {e})"))
                .unwrap_or_default()
        ));
    }
    out.push(format!("log: {}", s(&all, "/log/path")));
    for l in list(all.pointer("/log/tail").unwrap_or(&Json::Null)) {
        out.push(format!("  {}", l.as_str().unwrap_or("")));
    }
    core.say(out.join("\n"))
}
