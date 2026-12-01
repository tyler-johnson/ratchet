//! `ratchet-gate`: named per-machine resources, each with a number of slots, that a process takes one of
//! before it runs something heavy (a browser, a stack), so a machine running many sessions at once
//! doesn't run more of them than it can hold. A gate is a resource a process holds a slot of while it
//! runs; a lease ([`lease`]) is a resource brought up once, shared, and brought down when idle.
//!
//! Signs nothing and defines no kinds. Its state is the machine's, not the ledger's: a small file per
//! slot under one directory the machine's clones and worktrees share ([`slots`]).
//!
//! **For a runner** (a session runner, the live checks), the interface is small:
//!
//! - In Rust: [`Config::load`] from the `[gate]` section (another plugin asks for it with the query
//!   `config`: `p.ask("query", {"plugin": "gate", "method": "config"})`), then [`slots::try_take`] or
//!   [`slots::take`], which give [`slots::Taken::Held`] (a guard that releases on drop, with the
//!   variables to hand the command) or [`slots::Taken::Deferred`] with why; [`lease::up`] and
//!   [`lease::using`] for leases, and [`lease::reap`] between runs.
//! - From a shell: `ratchet gate run <names> -- <cmd>`, `ratchet gate acquire <names>` (prints a token)
//!   and `ratchet gate release <token>`, `ratchet gate check <names>`; each exits [`DEFER`] (75) when a
//!   resource won't open in the time given, which a runner reads as "try later", not as a failure.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and times in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod config;
pub mod lease;
pub mod proc;
pub mod slots;

pub use config::Config;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// The status a take exits with when a resource wouldn't open in time: `EX_TEMPFAIL` of `sysexits.h`.
/// A runner reads it as deferral.
pub const DEFER: u8 = 75;

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "gate".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![
            CommandDef {
                name: "gate".into(),
                about: "gate run <names> -- <cmd>|acquire|release|check|status|reap: per-machine resource slots".into(),
            },
            CommandDef {
                name: "lease".into(),
                about: "lease up|down|run|touch|status <name>: a heavier resource brought up, shared, and brought down when idle".into(),
            },
        ],
        hooks: Vec::new(),
        config: Some("gate".into()),
        kinds: Vec::new(),
        emits: Vec::new(),
        queries: vec!["config".into(), "status".into()],
    })
}

fn root(p: &Plugin) -> PathBuf {
    PathBuf::from(p.field("repo").unwrap_or("."))
}

fn load(p: &Plugin) -> Result<Config> {
    Config::load(p.config(), &p.env, &root(p))
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            // `ratchet gate <sub> ...` reaches this plugin as the command `<sub>`, being its own name;
            // `ratchet lease <sub> ...`, a command it declares, as `lease` with `<sub>` first.
            let mut args = p.args();
            let given = p.field("command").unwrap_or("").to_string();
            let (command, sub) = match given.as_str() {
                "lease" | "gate" => (
                    given.clone(),
                    if args.is_empty() {
                        "status".to_string()
                    } else {
                        args.remove(0)
                    },
                ),
                "" => ("gate".to_string(), "status".to_string()),
                _ => ("gate".to_string(), given.clone()),
            };
            let cfg = load(p)?;
            match (command.as_str(), sub.as_str()) {
                ("gate", "run") => gate_run(p, &cfg, &args),
                ("gate", "acquire") => gate_acquire(p, &cfg, &args),
                ("gate", "release") => gate_release(p, &cfg, &args),
                ("gate", "check") => gate_check(p, &cfg, &args),
                ("gate", "status") => status(p, &cfg, &args, None),
                ("gate", "reap") => {
                    let lines = lease::reap(&cfg, &mut |_| {})?;
                    for l in &lines {
                        p.say(format!("gate: {l}"))?;
                    }
                    if lines.is_empty() {
                        p.say("gate: no lease is idle past its time")?;
                    }
                    Ok(json!({ "reaped": lines }))
                }
                ("lease", "up") => lease_up(p, &cfg, &args),
                ("lease", "down") => lease_down(p, &cfg, &args),
                ("lease", "run") => lease_run(p, &cfg, &args),
                ("lease", "touch") => {
                    let (pos, opts) = plugin::flags(&args, &[]);
                    let name = pos
                        .first()
                        .ok_or_else(|| Error::new("lease touch <name>"))?;
                    let n = lease::touch(&cfg, name, opts.get("slot").map(String::as_str))?;
                    p.say(format!("gate: {name}: {n} slot(s) marked used"))?;
                    Ok(json!({ "touched": n }))
                }
                ("lease", "status") => {
                    let mut said = Vec::new();
                    let reaped = lease::reap(&cfg, &mut |l| said.push(l.to_string()))?;
                    for l in said.iter().chain(&reaped) {
                        p.say(format!("gate: {l}"))?;
                    }
                    status(p, &cfg, &args, Some("lease"))
                }
                (c, s) => Err(Error::new(format!(
                    "no `{c} {s}`: gate run|acquire|release|check|status|reap, lease up|down|run|touch|status"
                ))),
            }
        }
        "query" => match p.field("method") {
            Some("config") => Ok(json!({ "section": p.config() })),
            Some("status") => slots::status(&load(p)?),
            other => Err(Error::new(format!(
                "ratchet-gate answers no query {other:?}"
            ))),
        },
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!("ratchet-gate doesn't answer `{other}`"))),
    }
}

/// A command's arguments before `--`, and the command after it.
pub fn split_command(args: &[String]) -> (Vec<String>, Vec<String>) {
    match args.iter().position(|a| a == "--") {
        Some(i) => (
            args.get(..i).unwrap_or_default().to_vec(),
            args.get(i.saturating_add(1)..).unwrap_or_default().to_vec(),
        ),
        None => (args.to_vec(), Vec::new()),
    }
}

/// Resource names from positionals: `browser,stack` or `browser stack`.
pub fn names(pos: &[String]) -> Vec<String> {
    pos.iter()
        .flat_map(|p| p.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn wait_of(cfg: &Config, names: &[String], opts: &BTreeMap<String, String>) -> Result<Duration> {
    if opts.contains_key("no-wait") {
        return Ok(Duration::ZERO);
    }
    match opts.get("wait") {
        Some(w) => w
            .parse::<u64>()
            .map(Duration::from_secs)
            .map_err(|_| Error::new("--wait <seconds>")),
        None => Ok(cfg.default_wait(names)),
    }
}

/// What hears a long run's progress: the user, at once, so the core never thinks the plugin silent.
fn say<'a, 'b>(p: &'a mut Plugin<'b>) -> impl FnMut(&str) + 'a {
    move |l: &str| {
        let _ = p.say(format!("gate: {l}"));
    }
}

fn deferred(p: &mut Plugin, why: &[String]) -> Result<Json> {
    for w in why {
        p.say(format!("gate: deferred: {w}"))?;
    }
    Ok(json!({ "deferred": why, "exit_status": DEFER }))
}

/// Runs a command to its end, its output on standard error, saying every minute it still runs; the
/// status to exit with.
fn run_child(
    p: &mut Plugin,
    cmd: &[String],
    cwd: PathBuf,
    extra: Vec<(String, String)>,
) -> Result<u8> {
    let mut env = p.env.clone();
    env.extend(extra);
    let ended = proc::run(
        &proc::Run {
            argv: cmd.to_vec(),
            cwd,
            env,
            timeout: None,
            output: proc::Output::Stderr,
        },
        &mut say(p),
    );
    Ok(ended?.status())
}

fn cwd_of(p: &Plugin, opts: &BTreeMap<String, String>) -> PathBuf {
    opts.get("cwd")
        .map(PathBuf::from)
        .or_else(|| p.var("PWD").map(PathBuf::from))
        .unwrap_or_else(|| root(p))
}

fn gate_run(p: &mut Plugin, cfg: &Config, args: &[String]) -> Result<Json> {
    let (before, cmd) = split_command(args);
    let (pos, opts) = plugin::flags(&before, &["no-wait"]);
    let names = names(&pos);
    if names.is_empty() || cmd.is_empty() {
        return Err(Error::new(
            "gate run <names> [--wait S] [--label L] -- <command...>",
        ));
    }
    let wait = wait_of(cfg, &names, &opts)?;
    let label = opts
        .get("label")
        .cloned()
        .unwrap_or_else(|| cmd.first().cloned().unwrap_or_default());
    let taken = slots::take(cfg, &names, &slots::Who::me(&label), wait, &mut say(p))?;
    let guard = match taken {
        slots::Taken::Held(g) => g,
        slots::Taken::Deferred(why) => return deferred(p, &why),
    };
    for h in guard.holds() {
        p.say(format!(
            "gate: holding {} slot {} ({})",
            h.resource,
            h.slot.saturating_add(1),
            h.value
        ))?;
    }
    let status = run_child(p, &cmd, cwd_of(p, &opts), guard.env())?;
    drop(guard);
    Ok(json!({ "exit_status": status }))
}

fn gate_acquire(p: &mut Plugin, cfg: &Config, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["no-wait", "json"]);
    let names = names(&pos);
    let wait = wait_of(cfg, &names, &opts)?;
    let pid = match opts.get("pid") {
        Some(v) => v.parse().map_err(|_| Error::new("--pid <process id>"))?,
        None => proc::caller(),
    };
    let ttl = match opts.get("ttl") {
        Some(v) => Some(v.parse().map_err(|_| Error::new("--ttl <seconds>"))?),
        None => None,
    };
    let who = slots::Who {
        label: opts
            .get("label")
            .cloned()
            .unwrap_or_else(|| format!("pid {pid}")),
        pid,
        ttl,
    };
    let taken = slots::take(cfg, &names, &who, wait, &mut say(p))?;
    let holds = match taken {
        slots::Taken::Held(g) => g.keep(),
        slots::Taken::Deferred(why) => return deferred(p, &why),
    };
    let j: Vec<Json> = holds.iter().map(slots::Hold::json).collect();
    if opts.contains_key("json") {
        p.say(Json::Array(j.clone()).to_string())?;
    } else {
        for h in &holds {
            p.say(format!("{} {}", h.token, h.value))?;
        }
    }
    Ok(json!({ "held": j }))
}

fn gate_release(p: &mut Plugin, cfg: &Config, args: &[String]) -> Result<Json> {
    if args.is_empty() {
        return Err(Error::new("gate release <token>..."));
    }
    let mut n = 0;
    for t in args {
        if slots::release(cfg, t)? {
            n += 1;
            p.say(format!("gate: released {t}"))?;
        } else {
            p.say(format!("gate: {t} holds nothing (released, or reclaimed)"))?;
        }
    }
    Ok(json!({ "released": n }))
}

fn gate_check(p: &mut Plugin, cfg: &Config, args: &[String]) -> Result<Json> {
    let (pos, _) = plugin::flags(args, &[]);
    let names = names(&pos);
    let mut why = Vec::new();
    for n in &names {
        let r = cfg.resource(n)?;
        let free = {
            let _lock = slots::lock(cfg, n)?;
            let mut held = slots::read(cfg, r);
            let _ = slots::reclaim(cfg, r, &mut held);
            held.iter().filter(|s| s.is_none()).count()
        };
        if free == 0 {
            why.push(format!("all {} of `{n}` are held", r.slots()));
        } else {
            why.extend(slots::conditions(cfg, r, free));
        }
    }
    if why.is_empty() {
        p.say(format!("gate: {} would open now", names.join(", ")))?;
        return Ok(json!({ "open": true }));
    }
    for w in &why {
        p.say(format!("gate: closed: {w}"))?;
    }
    Ok(json!({ "open": false, "why": why, "exit_status": DEFER }))
}

fn status(p: &mut Plugin, cfg: &Config, args: &[String], only: Option<&str>) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["json"]);
    let mut st = slots::status(cfg)?;
    if let Some(a) = st.get_mut("resources").and_then(Json::as_array_mut) {
        a.retain(|r| {
            only.is_none_or(|k| r.get("kind").and_then(Json::as_str) == Some(k))
                && pos
                    .first()
                    .is_none_or(|n| r.get("name").and_then(Json::as_str) == Some(n.as_str()))
        });
    }
    if opts.contains_key("json") {
        p.say(st.to_string())?;
    } else {
        for l in slots::status_lines(&st) {
            p.say(l)?;
        }
    }
    Ok(st)
}

fn up_opts(
    p: &Plugin,
    cfg: &Config,
    name: &str,
    opts: &BTreeMap<String, String>,
) -> Result<lease::UpOpts> {
    Ok(lease::UpOpts {
        label: opts
            .get("label")
            .cloned()
            .unwrap_or_else(|| "lease up".into()),
        new: opts.contains_key("new"),
        wait: wait_of(cfg, &[name.to_string()], opts)?,
        dir: cwd_of(p, opts).display().to_string(),
    })
}

fn lease_up(p: &mut Plugin, cfg: &Config, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["new", "no-wait", "json"]);
    let name = pos.first().ok_or_else(|| Error::new("lease up <name>"))?;
    let o = up_opts(p, cfg, name, &opts)?;
    let up = lease::up(cfg, name, &o, &mut say(p));
    match up? {
        lease::Upped::Up { hold, reused } => {
            if opts.contains_key("json") {
                p.say(hold.json().to_string())?;
            } else {
                p.say(format!(
                    "gate: {name} {} is up{}",
                    hold.value,
                    if reused { " (already was)" } else { "" }
                ))?;
            }
            Ok(json!({ "lease": hold.json(), "reused": reused }))
        }
        lease::Upped::Deferred(why) => deferred(p, &why),
    }
}

fn lease_down(p: &mut Plugin, cfg: &Config, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["force", "forget"]);
    let name = pos
        .first()
        .ok_or_else(|| Error::new("lease down <name> [--slot S]"))?;
    let done = lease::down(
        cfg,
        name,
        opts.get("slot").map(String::as_str),
        opts.contains_key("force"),
        opts.contains_key("forget"),
        &mut say(p),
    );
    let done = done?;
    for l in &done {
        p.say(format!("gate: {l}"))?;
    }
    Ok(json!({ "down": done }))
}

fn lease_run(p: &mut Plugin, cfg: &Config, args: &[String]) -> Result<Json> {
    let (before, cmd) = split_command(args);
    let (pos, opts) = plugin::flags(&before, &["new", "no-wait"]);
    let name = pos
        .first()
        .ok_or_else(|| Error::new("lease run <name> -- <command...>"))?;
    if cmd.is_empty() {
        return Err(Error::new("lease run <name> -- <command...>"));
    }
    let o = up_opts(p, cfg, name, &opts)?;
    let up = lease::up(cfg, name, &o, &mut say(p));
    let hold = match up? {
        lease::Upped::Up { hold, .. } => hold,
        lease::Upped::Deferred(why) => return deferred(p, &why),
    };
    let r = cfg.resource(name)?;
    let using = lease::using(cfg, &hold)?;
    let env: Vec<(String, String)> = slots::command_env(cfg, r, Some(&hold))
        .into_iter()
        .filter(|(k, _)| k.starts_with("RATCHET_LEASE"))
        .collect();
    let status = run_child(p, &cmd, cwd_of(p, &opts), env)?;
    drop(using);
    Ok(json!({ "exit_status": status }))
}
