//! Notifications: what waits on a person, sent once per key until its cause clears.
//!
//! A pass (`ratchet notify`, which `ratchet serve` runs every `[ops.notify] every` seconds) gathers the
//! notices that hold now, each with a key that names its cause, sends those not sent yet, and forgets the
//! keys whose cause cleared, so a cause that comes back is sent again. What was sent is this clone's own
//! plugin state, never synced.
//!
//! | Event | A notice when |
//! | --- | --- |
//! | `hold` | A session or a claim is held for a person (`ratchet holds`) |
//! | `question` | A session's question waits for an answer: one this seat's agents asked, or with `questions = "all"` any |
//! | `round` | A line of work someone else wrote waits on a person: an answer to a finding, an inspection |
//! | `approve` | The last mile: only an approval is missing on someone else's line |
//! | `no-reviewer` | This seat's proposal has waited `no_reviewer_after` minutes (30) for a review nobody took |
//! | `pause` | This machine or the fleet is paused |
//! | `budget` | An agent's limits are spent, and its sessions wait |
//! | `blocked` | A work item failed too often, and no machine takes it until `ratchet now` |
//! | `answer` | This seat's line waits on it to answer a question only it may (`ratchet-review`'s `person_answers`) |
//! | `ready` | This seat's line waits on its ready (`ratchet-review`'s `[review] ready`) |
//!
//! `[ops.notify] open` names events that also open a session for the person, `ratchet answer --open
//! <proposal>` (`ratchet-session`), when their notice is first sent: any of `answer`, `ready`, `round`.
//! None by default.
//!
//! Backends (`[ops.notify] backend`): `mux`, the multiplexer the machine runs (`mux`, else as `ratchet
//! mux` finds it: Herdr's `notification show`, Rex's OSC 777 written to `tty`, tmux's `display-message`);
//! `command`, an argv with `{title}`, `{text}`, `{event}` and `{key}`, which can wrap the OS's notifier;
//! and `none`, the default.

use crate::{now_ms, pause, s, strs};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use ratchet_mux::backend::Kind;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

/// Every event a notice can be.
pub const EVENTS: [&str; 10] = [
    "hold",
    "question",
    "round",
    "approve",
    "no-reviewer",
    "pause",
    "budget",
    "blocked",
    "answer",
    "ready",
];

/// The events `[ops.notify] open` may name.
pub const OPENS: [&str; 3] = ["answer", "ready", "round"];

fn cfg(p: &Plugin) -> Json {
    p.config().get("notify").cloned().unwrap_or(json!({}))
}

fn enabled(p: &Plugin) -> Vec<String> {
    let c = cfg(p);
    if c.get("events").is_some() {
        strs(c.get("events"))
    } else {
        EVENTS.iter().map(|e| (*e).to_string()).collect()
    }
}

fn notice(key: String, event: &str, text: String) -> Json {
    json!({ "key": key, "event": event, "title": format!("ratchet: {event}"), "text": text })
}

/// A notice that names the proposal it is about, for `[ops.notify] open`.
fn with_proposal(mut n: Json, proposal: &str) -> Json {
    if let Some(o) = n.as_object_mut() {
        o.insert("proposal".into(), json!(proposal));
    }
    n
}

/// `[ops.notify] open`, checked.
fn opens(p: &Plugin) -> Result<Vec<String>> {
    let v = strs(cfg(p).get("open"));
    if let Some(bad) = v.iter().find(|x| !OPENS.contains(&x.as_str())) {
        return Err(Error::new(format!(
            "[ops.notify] open is some of {OPENS:?}, not `{bad}`"
        )));
    }
    Ok(v)
}

/// Opens the person's session for a notice's proposal: `ratchet answer --open <proposal>`, through
/// `[ops.notify] ratchet` (`["ratchet"]` by default).
fn open_session(p: &mut Plugin, n: &Json) -> Result<()> {
    let mut argv = strs(cfg(p).get("ratchet"));
    if argv.is_empty() {
        argv.push("ratchet".into());
    }
    argv.extend([
        "answer".to_string(),
        "--open".to_string(),
        s(n, "/proposal").to_string(),
    ]);
    run(p, &argv)
}

/// Another plugin's answer; nothing, where it isn't installed or fails, so one source of notices failing
/// keeps none of the others back.
fn query(p: &mut Plugin, plugin: &str, method: &str) -> Result<Json> {
    Ok(p.ask(
        "query",
        json!({ "plugin": plugin, "method": method, "params": {} }),
    )
    .unwrap_or(Json::Null))
}

/// When a proposal first appeared: its first `ratchet.revision`'s time.
fn appeared(revisions: &[Json], proposal: &str) -> i64 {
    revisions
        .iter()
        .find(|e| s(e, "/body/proposal") == proposal)
        .and_then(|e| e.get("time").and_then(Json::as_i64))
        .unwrap_or(0)
}

/// Whether a live claim of an item whose key starts so is on the ledger: a reviewer at work.
fn claimed(claims: &[Json], ended: &[String], prefix: &str, now: i64) -> bool {
    claims.iter().any(|c| {
        let t = c.get("time").and_then(Json::as_i64).unwrap_or(0);
        let l = c.pointer("/body/lease").and_then(Json::as_i64).unwrap_or(0);
        s(c, "/body/item").starts_with(prefix)
            && !ended.iter().any(|e| e == s(c, "/id"))
            && now < t + l * 1000
    })
}

/// The notices that hold now, of the events this machine notifies.
pub fn notices(p: &mut Plugin) -> Result<Vec<Json>> {
    let on = enabled(p);
    let c = cfg(p);
    let want = |e: &str| on.iter().any(|x| x == e);
    let me = p.ask("may", json!({ "action": "propose" }))?;
    let seat = s(&me, "/seat").to_string();
    let mut out = Vec::new();
    if want("pause") {
        let st = pause::state(p)?;
        if st.get("paused").and_then(Json::as_bool) == Some(true) {
            let mut key = String::from("pause");
            if let Some(l) = st.get("local").filter(|l| !l.is_null()) {
                key.push_str(&format!(":here:{}", l.get("since").unwrap_or(&Json::Null)));
            }
            for f in st
                .get("fleet")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default()
            {
                key.push_str(&format!(":{}", s(&f, "/short")));
            }
            out.push(notice(key, "pause", s(&st, "/why").to_string()));
        }
    }
    // Holds, questions, budgets and blocked items, as `ratchet holds` lists them.
    let holds = query(p, "session", "holds")?;
    let all_questions = s(&c, "/questions") == "all";
    for h in holds
        .get("holds")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let event = match s(&h, "/cause") {
            "held" | "claim" => "hold",
            "question" => "question",
            "budget" => "budget",
            "failed" => "blocked",
            _ => continue,
        };
        if !want(event) {
            continue;
        }
        if event == "question" && !all_questions && s(&h, "/seat") != seat {
            continue;
        }
        let text = format!(
            "{}{}: {}; {}",
            s(&h, "/item"),
            match s(&h, "/machine") {
                "" => String::new(),
                m => format!(" on {m}"),
            },
            s(&h, "/why"),
            s(&h, "/releases")
        );
        out.push(notice(format!("{event}:{}", s(&h, "/id")), event, text));
    }
    // What the queue says waits on a person.
    if want("round") || want("approve") || want("no-reviewer") || want("answer") || want("ready") {
        let q = query(p, "review", "queue")?;
        let revisions = p
            .ask("events", json!({ "kind": "ratchet.revision" }))?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let claims = p
            .ask("events", json!({ "kind": "work.claim", "trusted": true }))?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let ended: Vec<String> = p
            .ask("events", json!({ "kind": "work.done", "trusted": true }))?
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|d| s(d, "/body/claim").to_string())
            .collect();
        let after = c
            .get("no_reviewer_after")
            .and_then(Json::as_i64)
            .unwrap_or(30);
        let now = now_ms();
        for i in q
            .get("items")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let proposal = s(&i, "/proposal").to_string();
            if proposal.is_empty() {
                continue;
            }
            let waits = strs(i.get("waits"));
            let short = s(&i, "/short");
            let author = s(&i, "/author");
            let decide = strs(i.get("decide"));
            let approvals = strs(i.get("approvals"));
            if author == seat && want("answer") && waits.iter().any(|w| w == "answer") {
                let names = strs(i.get("answer"));
                out.push(with_proposal(
                    notice(
                        format!("answer:{proposal}:{}", names.join(",")),
                        "answer",
                        format!("{short}: only you answer {}", names.join(", ")),
                    ),
                    &proposal,
                ));
            }
            if author == seat && want("ready") && waits.iter().any(|w| w == "ready") {
                let open = strs(i.get("ready_open"));
                out.push(with_proposal(
                    notice(
                        format!("ready:{proposal}"),
                        "ready",
                        if open.is_empty() {
                            format!("{short} waits on your ready")
                        } else {
                            format!("{short} waits on your ready; open: {}", open.join(", "))
                        },
                    ),
                    &proposal,
                ));
            }
            if author != seat {
                if want("round") && !decide.is_empty() {
                    out.push(with_proposal(
                        notice(
                            format!("round:{proposal}:{}", decide.join(",")),
                            "round",
                            format!("{short} by {author} needs a person: {}", decide.join(", ")),
                        ),
                        &proposal,
                    ));
                } else if want("approve")
                    && decide.is_empty()
                    && !approvals.is_empty()
                    && waits.iter().all(|w| w == "decide" || w == "land")
                {
                    out.push(notice(
                        format!("approve:{proposal}"),
                        "approve",
                        format!("{short} by {author} is ready but for an approval"),
                    ));
                }
            } else if want("no-reviewer")
                && waits.iter().any(|w| w == "review")
                && now - appeared(&revisions, &proposal) > after * 60_000
                && !claimed(&claims, &ended, &format!("review {proposal}"), now)
            {
                out.push(notice(
                    format!("no-reviewer:{proposal}"),
                    "no-reviewer",
                    format!("{short} has waited over {after} minutes, and no reviewer took it"),
                ));
            }
        }
    }
    Ok(out)
}

/// Text a notifier shows: one line, no control characters, at most 300 characters.
fn clean(t: &str) -> String {
    t.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(300)
        .collect()
}

/// The multiplexer a notice goes to: `[ops.notify] mux`, else the one this process runs inside.
fn mux_kind(p: &Plugin) -> Result<Kind> {
    let c = cfg(p);
    if let Some(name) = c.get("mux").and_then(Json::as_str) {
        return Kind::parse(name)
            .ok_or_else(|| Error::new(format!("[ops.notify] mux `{name}`: tmux, rex or herdr")));
    }
    ratchet_mux::detect(&p.env).ok_or_else(|| {
        Error::new(
            "no multiplexer to notify through: set [ops.notify] mux, or run inside tmux, Rex or Herdr",
        )
    })
}

fn bin(p: &Plugin, kind: Kind) -> String {
    p.var(kind.bin_var())
        .map(str::to_string)
        .or_else(|| {
            cfg(p)
                .get(kind.name())
                .and_then(Json::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| kind.name().to_string())
}

fn run(p: &Plugin, argv: &[String]) -> Result<()> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::new("an empty notifier command"))?;
    let mut cmd = Command::new(program);
    if let Some(root) = p.field("repo") {
        cmd.current_dir(root);
    }
    let out = cmd
        .args(args)
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("can't run {program}: {e}")))?;
    if !out.status.success() {
        return Err(Error::new(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

/// Sends one notice through the configured backend. Gives whether anything was sent.
pub fn send(p: &Plugin, n: &Json) -> Result<bool> {
    let c = cfg(p);
    let title = clean(s(n, "/title"));
    let text = clean(s(n, "/text"));
    match c.get("backend").and_then(Json::as_str).unwrap_or("none") {
        "none" => Ok(false),
        "command" => {
            let argv = strs(c.get("command"));
            if argv.is_empty() {
                return Err(Error::new(
                    "[ops.notify] backend = \"command\" takes `command`, an argv",
                ));
            }
            let fill: BTreeMap<&str, String> = [
                ("title", title),
                ("text", text),
                ("event", s(n, "/event").to_string()),
                ("key", s(n, "/key").to_string()),
            ]
            .into_iter()
            .collect();
            let argv: Vec<String> = argv
                .iter()
                .map(|a| {
                    let mut a = a.clone();
                    for (k, v) in &fill {
                        a = a.replace(&format!("{{{k}}}"), v);
                    }
                    a
                })
                .collect();
            run(p, &argv)?;
            Ok(true)
        }
        "mux" => {
            let kind = mux_kind(p)?;
            let b = bin(p, kind);
            match kind {
                Kind::Tmux => {
                    let mut argv = vec![b];
                    if let Some(sock) = p
                        .var("RATCHET_MUX_TMUX_SOCKET")
                        .map(str::to_string)
                        .or_else(|| {
                            c.get("tmux_socket")
                                .and_then(Json::as_str)
                                .map(str::to_string)
                        })
                    {
                        argv.extend(["-L".to_string(), sock]);
                    }
                    argv.extend(["display-message".to_string(), format!("{title}: {text}")]);
                    run(p, &argv)?;
                }
                Kind::Herdr => {
                    run(
                        p,
                        &[
                            b,
                            "notification".into(),
                            "show".into(),
                            title,
                            "--body".into(),
                            text,
                        ],
                    )?;
                }
                Kind::Rex => {
                    // OSC 777: `ESC ] 777 ; notify ; <title> ; <body> BEL`, which Rex shows; `;` would end a field.
                    let tty = p
                        .var("RATCHET_NOTIFY_TTY")
                        .map(str::to_string)
                        .or_else(|| c.get("tty").and_then(Json::as_str).map(str::to_string))
                        .unwrap_or_else(|| "/dev/tty".into());
                    let seq = format!(
                        "\u{1b}]777;notify;{};{}\u{7}",
                        title.replace(';', ","),
                        text.replace(';', ",")
                    );
                    let mut f = std::fs::OpenOptions::new()
                        .append(true)
                        .open(&tty)
                        .map_err(|e| Error::new(format!("can't open {tty}: {e}")))?;
                    f.write_all(seq.as_bytes())?;
                }
            }
            Ok(true)
        }
        other => Err(Error::new(format!(
            "[ops.notify] backend `{other}`: mux, command or none"
        ))),
    }
}

/// `notify [--once] [--dry-run] [--json]` (one pass), or `notify test`.
pub fn command(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["once", "dry-run", "json"]);
    if pos.first().map(String::as_str) == Some("test") {
        let n = notice(
            "test".into(),
            "test",
            "notifications reach this machine".into(),
        );
        let sent = send(p, &n)?;
        p.say(if sent {
            "notify: sent a test notification"
        } else {
            "notify: the backend is `none`: nothing is sent ([ops.notify] backend)"
        })?;
        return Ok(json!({ "sent": sent }));
    }
    let now = notices(p)?;
    let open = opens(p)?;
    let dry = opts.contains_key("dry-run");
    let had = p.ask("kv-get", json!({ "key": "notify:sent" }))?;
    let had = had.as_object().cloned().unwrap_or_default();
    let mut keep = serde_json::Map::new();
    let mut sent = Vec::new();
    let mut failed = Vec::new();
    for n in &now {
        let key = s(n, "/key").to_string();
        if let Some(t) = had.get(&key) {
            keep.insert(key, t.clone());
            continue;
        }
        if dry {
            p.say(format!(
                "notify: would send {}: {}",
                s(n, "/title"),
                s(n, "/text")
            ))?;
            sent.push(n.clone());
            continue;
        }
        match send(p, n) {
            Ok(_) => {
                p.say(format!("notify: {}: {}", s(n, "/title"), s(n, "/text")))?;
                keep.insert(key, json!(now_ms()));
                sent.push(n.clone());
                if open.iter().any(|e| e == s(n, "/event")) && !s(n, "/proposal").is_empty() {
                    match open_session(p, n) {
                        Ok(()) => p.say(format!(
                            "notify: opened a session for {}",
                            s(n, "/proposal").get(..12).unwrap_or("")
                        ))?,
                        Err(e) => p.say(format!("notify: couldn't open a session: {e}"))?,
                    }
                }
            }
            // Not recorded, so the next pass tries again.
            Err(e) => {
                p.say(format!("notify: couldn't send {key}: {e}"))?;
                failed.push(key);
            }
        }
    }
    if !dry {
        p.ask(
            "kv-set",
            json!({ "key": "notify:sent", "value": Json::Object(keep) }),
        )?;
    }
    if opts.contains_key("json") {
        p.say(json!({ "notices": now, "sent": sent, "failed": failed }).to_string())?;
    } else if sent.is_empty() && failed.is_empty() {
        p.say(format!(
            "notify: nothing new ({} notice(s) already sent)",
            now.len()
        ))?;
    }
    Ok(json!({ "notices": now.len(), "sent": sent.len(), "failed": failed }))
}
