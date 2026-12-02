//! `ratchet-ops`: what a person runs on this machine, on the fleet, and on a line of work.
//!
//! - **Pause** ([`pause`]): this machine's (a file in the clone, never synced) or the fleet's (a signed
//!   `ops.pause`, honored by every machine, from a seat allowed to). While paused nothing new is claimed;
//!   running sessions go on unless the pause says `stop`.
//! - **A line of work** ([`line`]): `take` and `give-back` (a person doing an item by hand), `review-only`,
//!   `skip`, `now` and `recheck`. Each is an event a person signs, read by every machine.
//! - **Admission** ([`admit`]): the query `ratchet-work` asks before it claims, which answers from all
//!   of the above.
//! - **Notifications** ([`notify`]): what waits on a person, sent once per key until its cause clears,
//!   through the machine's multiplexer, a command, or nowhere.
//!
//! Every event here counts only from a seat's own grant: a share, as an agent's, can't pause the fleet,
//! take work by hand, or skip it.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "times and counts in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod admit;
pub mod line;
pub mod notify;
pub mod pause;
pub mod ui;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

fn kind(name: &str, about: &str, schema: Json) -> KindDef {
    KindDef {
        name: name.into(),
        schema,
        trust: Some("member".into()),
        requires: None,
        about: about.into(),
    }
}

fn describe() -> Json {
    let c = |name: &str, about: &str| CommandDef {
        name: name.into(),
        about: about.into(),
    };
    let id = json!({ "type": "string", "maxLength": 66 });
    let line = json!({ "type": "string", "minLength": 1, "maxLength": 300 });
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "ops".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![
            c(
                "ops",
                "ops status [--json]: the pause, work taken by hand, and the lines' marks",
            ),
            c(
                "pause",
                "pause [reason] [--stop] [--fleet]: claim nothing new here (or anywhere)",
            ),
            c("resume", "resume [--fleet [<pause>]]: lift a pause"),
            c(
                "take",
                "take <item|proposal> [--lease DUR] [--actions a,b]: do a line's work by hand",
            ),
            c(
                "give-back",
                "give-back <item|proposal>: hand it back, with a watermark",
            ),
            c(
                "review-only",
                "review-only <proposal> [--off]: reviews, and no agent rounds",
            ),
            c("skip", "skip <item|proposal> [--undo]: nobody takes it"),
            c(
                "now",
                "now <item|proposal>: past the quiet window and waits, failures forgotten",
            ),
            c(
                "recheck",
                "recheck <proposal>: a sweep of every open item, as a recheck round",
            ),
            c(
                "notify",
                "notify [--once] [--dry-run] | notify test: what waits on a person, sent once",
            ),
        ],
        hooks: vec!["status-changed".into()],
        config: Some("ops".into()),
        kinds: vec![
            kind(
                "ops.pause",
                "a fleet-wide pause: no machine claims new work",
                json!({
                    "type": "object", "required": ["reason", "stop"], "additionalProperties": false,
                    "properties": {
                        "reason": { "type": "string", "maxLength": 200 },
                        "stop": { "type": "boolean", "description": "running sessions stop too, until resumed" }
                    }
                }),
            ),
            kind(
                "ops.resume",
                "pauses lifted",
                json!({
                    "type": "object", "required": ["pauses"], "additionalProperties": false,
                    "properties": { "pauses": { "type": "array", "maxItems": 64, "items": id } }
                }),
            ),
            kind(
                "ops.take",
                "a person does a line of work's items by hand, for a lease",
                json!({
                    "type": "object", "required": ["line", "proposal", "actions", "machine", "lease"],
                    "additionalProperties": false,
                    "properties": {
                        "line": line, "proposal": id,
                        "actions": { "type": "array", "maxItems": 8, "items": { "enum": ratchet_work::ACTIONS } },
                        "machine": { "type": "string", "minLength": 1, "maxLength": 64 },
                        "lease": { "type": "integer", "minimum": 60, "maximum": 2_592_000, "description": "seconds, from the event's own time" }
                    }
                }),
            ),
            kind(
                "ops.give-back",
                "a take ended: the line's work is the machines' again",
                json!({
                    "type": "object", "required": ["take", "line"], "additionalProperties": false,
                    "properties": { "take": id, "line": line }
                }),
            ),
            kind(
                "ops.review-only",
                "a line of work wants reviews and no agent rounds",
                json!({
                    "type": "object", "required": ["line", "proposal", "on"], "additionalProperties": false,
                    "properties": { "line": line, "proposal": id, "on": { "type": "boolean" } }
                }),
            ),
            kind(
                "ops.skip",
                "nobody takes this work item",
                json!({
                    "type": "object", "required": ["item", "proposal", "on"], "additionalProperties": false,
                    "properties": {
                        "item": { "type": "string", "minLength": 1, "maxLength": 200 },
                        "proposal": id, "on": { "type": "boolean" }
                    }
                }),
            ),
            kind(
                "ops.now",
                "an item, or a line's items, go past their waits now: a quiet window, a retry wait, a count of failures",
                json!({
                    "type": "object", "required": ["target", "proposal", "minute"], "additionalProperties": false,
                    "properties": {
                        "target": { "type": "string", "minLength": 1, "maxLength": 300, "description": "an item's key, or a line's" },
                        "proposal": id,
                        "minute": { "type": "integer", "minimum": 0, "maximum": 10_000_000_000_i64 }
                    }
                }),
            ),
        ],
        emits: vec![
            "ops.pause".into(),
            "ops.resume".into(),
            "ops.take".into(),
            "ops.give-back".into(),
            "ops.review-only".into(),
            "ops.skip".into(),
            "ops.now".into(),
            "review.signals".into(),
        ],
        queries: vec![
            "paused".into(),
            "admit".into(),
            "ops".into(),
            "now".into(),
            "notices".into(),
            "ui".into(),
        ],
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            let mut args = p.args();
            let mut command = p.field("command").unwrap_or("").to_string();
            if command == "ops" {
                command = if args.is_empty() {
                    "status".into()
                } else {
                    args.remove(0)
                };
            }
            match command.as_str() {
                "status" => status(p, &args),
                "pause" => pause::pause(p, &args),
                "resume" => pause::resume(p, &args),
                "take" => line::take(p, &args),
                "give-back" => line::give_back(p, &args),
                "review-only" => line::review_only(p, &args),
                "skip" => line::skip(p, &args),
                "now" => line::now(p, &args),
                "recheck" => line::recheck(p, &args),
                "notify" => notify::command(p, &args),
                other => Err(Error::new(format!(
                    "no `ops {other}`: status, pause, resume, take, give-back, review-only, skip, now, recheck or notify"
                ))),
            }
        }
        "query" => {
            let params = p.request.get("params").cloned().unwrap_or(json!({}));
            match p.field("method") {
                Some("paused") => pause::state(p),
                Some("admit") => admit::query(p, &params),
                Some("ops") => view(p),
                Some("now") => line::now_query(p, &params),
                Some("notices") => notify::notices(p).map(|n| json!({ "notices": n })),
                Some("ui") => ui::panels(p),
                _ => Ok(Json::Null),
            }
        }
        "hook" => match p.field("hook") {
            Some("status-changed") => line::renew_on_push(p),
            _ => Ok(json!({})),
        },
        other => Err(Error::new(format!("ratchet-ops doesn't answer `{other}`"))),
    }
}

/// Everything this plugin keeps on the ledger and the machine, for a board or `status --machine`.
fn view(p: &mut Plugin) -> Result<Json> {
    let pause = pause::state(p)?;
    let lines = line::marks(p)?;
    Ok(
        json!({ "pause": pause, "takes": lines.takes, "review_only": lines.review_only, "skips": lines.skips }),
    )
}

/// `ops status [--json]`.
fn status(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (_, opts) = plugin::flags(args, &["json"]);
    let v = view(p)?;
    if opts.contains_key("json") {
        p.say(v.to_string())?;
        return Ok(v);
    }
    p.say(pause::line_of(v.get("pause").unwrap_or(&Json::Null)))?;
    for t in v
        .get("takes")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        p.say(format!(
            "taken by hand: {} by {} on {} ({}), until {}",
            s(&t, "/short"),
            s(&t, "/seat"),
            s(&t, "/machine"),
            strs(t.get("actions")).join(","),
            when(t.get("until").and_then(Json::as_i64).unwrap_or(0))
        ))?;
    }
    for r in v
        .get("review_only")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        p.say(format!(
            "review only: {} (by {})",
            s(&r, "/short"),
            s(&r, "/seat")
        ))?;
    }
    for k in v
        .get("skips")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        p.say(format!(
            "skipped: {} (by {})",
            s(&k, "/item"),
            s(&k, "/seat")
        ))?;
    }
    Ok(v)
}

// ---- small things every module uses

/// A string at a JSON pointer, or "".
pub(crate) fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// A list of strings.
pub(crate) fn strs(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Milliseconds since the epoch.
pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// A time for people: how long ago, or from now.
pub(crate) fn when(ms: i64) -> String {
    let d = (now_ms() - ms) / 1000;
    let (n, ago) = if d >= 0 { (d, true) } else { (-d, false) };
    let t = span(n);
    if ago {
        format!("{t} ago")
    } else {
        format!("in {t}")
    }
}

/// A span of seconds for people: `45s`, `20m`, `4h`, `2d`.
pub(crate) fn span(n: i64) -> String {
    match n {
        ..60 => format!("{n}s"),
        60..3600 => format!("{}m", n / 60),
        3600..86400 => format!("{}h", n / 3600),
        _ => format!("{}d", n / 86400),
    }
}

/// A duration as people write it: `90`, `90s`, `30m`, `4h`, `2d`. In seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim();
    let (n, unit) = match t.char_indices().find(|(_, c)| !c.is_ascii_digit()) {
        Some((i, _)) => (t.get(..i)?, t.get(i..)?),
        None => (t, "s"),
    };
    let n: i64 = n.parse().ok()?;
    let mul = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        _ => return None,
    };
    n.checked_mul(mul)
}

/// Trusted events of a kind that a person signed: a seat's own grant, never a share under one.
pub(crate) fn by_people(p: &mut Plugin, kind: &str) -> Result<Vec<Json>> {
    let all = p
        .ask("events", json!({ "kind": kind, "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut share: BTreeMap<String, bool> = BTreeMap::new();
    let mut out = Vec::new();
    for e in all {
        let grant = s(&e, "/grant").to_string();
        let is_share = match share.get(&grant) {
            Some(v) => *v,
            None => {
                let info = p.ask("event-info", json!({ "id": s(&e, "/id") }))?;
                let v = info.get("share").and_then(Json::as_bool) != Some(false);
                share.insert(grant, v);
                v
            }
        };
        if !is_share {
            out.push(e);
        }
    }
    Ok(out)
}

/// Who signs here: seat, grant, whether a share.
pub(crate) fn me(p: &mut Plugin, action: &str) -> Result<Json> {
    p.ask("may", json!({ "action": action }))
}

/// `<git common dir>/ratchet`, the clone's own, shared by its worktrees.
pub(crate) fn state_dir(p: &Plugin) -> Result<PathBuf> {
    let root = PathBuf::from(
        p.field("repo")
            .ok_or_else(|| Error::new("the core sent no repository"))?,
    );
    let out = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["rev-parse", "--git-common-dir"])
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("can't run git: {e}")))?;
    if !out.status.success() {
        return Err(Error::new(format!(
            "{} isn't a git repository",
            root.display()
        )));
    }
    let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let dir = if dir.is_absolute() {
        dir
    } else {
        root.join(dir)
    };
    let dir = dir.join("ratchet");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// This machine's name: `RATCHET_MACHINE`, `[ops] machine`, the host's; letters, digits, `-_.`.
pub(crate) fn machine(p: &Plugin) -> String {
    let raw = p
        .var("RATCHET_MACHINE")
        .map(str::to_string)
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn durations_read_as_people_write_them() {
        assert_eq!(duration("90"), Some(90));
        assert_eq!(duration("30m"), Some(1800));
        assert_eq!(duration("4h"), Some(14400));
        assert_eq!(duration("2d"), Some(172_800));
        assert_eq!(duration("x"), None);
        assert_eq!(duration("3w"), None);
    }
}
