//! The board: a page on this machine's loopback that shows the team's work, assembled from panels.
//!
//! Ratchet's processes all live in plugins, so the board is too: every plugin in `[plugins]` that
//! declares the `ui` query answers it with panels, as data ([`panel`]), and the core adds its own
//! ([`builtin`]): lines of work and what each waits on, machines and peers, recent history, usage. The
//! core checks each panel, orders and hides them as `[serve.board]` says, and the page renders what it
//! is given with no code of any plugin's. An action on a panel names a Ratchet command and the shape of
//! each argument; the board runs it as if typed, so every rule and refusal of the core still holds.
//!
//! - `ratchet board data [--json] [--who me|<seat>]` composes the board once and prints it: what the
//!   daemon's board serves, and a way to see a plugin's panels without a browser.
//! - `ratchet board` opens the board the running daemon serves; `ratchet board url` prints its address.
//! - `ratchet serve` serves it on `127.0.0.1` when `[serve.board]` is set ([`http`]).

pub(crate) mod builtin;
pub mod http;
pub mod panel;

use crate::Ctx;
use crate::args::Args;
use crate::core::{Core, Signing};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The board's port when none is given: the daemon's, plus one.
pub const PORT: u16 = 7418;

/// `[serve.board]`: whether the daemon serves the board, where, how often it is rebuilt, and which
/// panels show in what order.
#[derive(Clone, Debug)]
pub(crate) struct Settings {
    /// Whether `[serve.board]` is there and doesn't say `enabled = false`.
    pub(crate) enabled: bool,
    /// On `127.0.0.1`; 0 for any free port.
    pub(crate) port: u16,
    /// The least time between two compositions, and how often the page asks.
    pub(crate) refresh: Duration,
    /// Whether panels' actions run; false makes the board read-only.
    pub(crate) actions: bool,
    /// Panel ids, or plugin names for all of a plugin's, in the order they show; the rest follow.
    pub(crate) order: Vec<String>,
    /// Panel ids, or plugin names, not shown.
    pub(crate) hide: Vec<String>,
    /// The plugin whose `queue` query gives the lines of work; by default the first that declares it.
    pub(crate) queue: Option<String>,
    /// Which seats are people, for the board's filter: patterns, `*` at the end matching any rest. By
    /// default every seat that may approve and isn't a source's.
    pub(crate) people: Vec<String>,
    /// What may frame the page, beyond nothing: CSP sources, as `chrome-extension:`.
    pub(crate) frame_ancestors: Vec<String>,
    /// Seconds a plugin has to answer `ui`.
    pub(crate) timeout: u64,
    /// Ledger events in the history panel.
    pub(crate) history: usize,
}

fn strings(v: Option<&toml::Value>) -> Vec<String> {
    match v {
        Some(toml::Value::String(s)) => vec![s.clone()],
        Some(toml::Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

/// A CSP source a team may let frame the board: a scheme, a host with an optional scheme and port, or
/// `'self'`; never a list, a directive or a wildcard alone.
fn source_ok(s: &str) -> bool {
    s == "'self'"
        || (!s.is_empty()
            && s != "*"
            && s.len() <= 200
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '/' | '.' | '-' | '*')))
}

impl Settings {
    pub(crate) fn read(toml: &client::constitution::Toml, env: &client::Env) -> Result<Settings> {
        let table = toml
            .raw
            .get("serve")
            .and_then(toml::Value::as_table)
            .and_then(|t| t.get("board"))
            .and_then(toml::Value::as_table);
        let get = |name: &str| table.and_then(|t| t.get(name));
        let int = |name: &str| get(name).and_then(toml::Value::as_integer);
        let port = match env.var("RATCHET_BOARD_PORT") {
            Some(p) => p
                .parse::<u16>()
                .map_err(|_| Error::new("RATCHET_BOARD_PORT is a port"))?,
            None => match int("port") {
                Some(p) => u16::try_from(p)
                    .map_err(|_| Error::new("[serve.board] port is a port, 0 to 65535"))?,
                None => PORT,
            },
        };
        let frame_ancestors = strings(get("frame_ancestors"));
        if let Some(bad) = frame_ancestors.iter().find(|s| !source_ok(s)) {
            return Err(Error::new(format!(
                "[serve.board] frame_ancestors: `{bad}` isn't one source, as \"chrome-extension:\""
            )));
        }
        if get("listen").is_some() || get("host").is_some() {
            return Err(Error::new(
                "[serve.board] serves on 127.0.0.1 only: it takes a port, never an address",
            ));
        }
        let secs = |name: &str, default: i64, least: i64| {
            u64::try_from(int(name).unwrap_or(default).max(least)).unwrap_or(1)
        };
        Ok(Settings {
            enabled: table.is_some()
                && get("enabled").and_then(toml::Value::as_bool) != Some(false),
            port,
            refresh: Duration::from_secs(secs("refresh", 15, 2)),
            actions: get("actions").and_then(toml::Value::as_bool) != Some(false),
            order: strings(get("order")),
            hide: strings(get("hide")),
            queue: get("queue")
                .and_then(toml::Value::as_str)
                .map(str::to_string),
            people: strings(get("people")),
            frame_ancestors,
            timeout: secs("timeout", 20, 1),
            history: usize::try_from(int("history").unwrap_or(40).clamp(0, 500)).unwrap_or(40),
        })
    }
}

/// `ratchet board [open|url|data]`.
pub(crate) fn run(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    match a.take().as_deref() {
        None | Some("open") => open(ctx, &a, true),
        Some("url") => open(ctx, &a, false),
        Some("data") => data(ctx, &a),
        Some(other) => Err(Error::new(format!(
            "no `board {other}`: `ratchet board` opens it, `board url` prints where it is, `board data \
             [--json] [--who me|<seat>]` prints what it shows"
        ))),
    }
}

/// Where the running daemon serves the board, from its status.
fn served(core: &Core) -> Result<String> {
    let dir = crate::serve::serve_dir(core)?;
    let status = crate::serve::read_status(&dir).filter(|_| crate::serve::running(&dir));
    let Some(s) = status else {
        return Err(Error::new(
            "no daemon serves this clone: start `ratchet serve`, with [serve.board] in ratchet.toml",
        ));
    };
    s.pointer("/board/url")
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            Error::new(
                "the daemon serves no board: add [serve.board] to ratchet.toml and restart `ratchet serve`",
            )
        })
}

fn open(ctx: &mut Ctx, a: &Args, launch: bool) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, a)?;
    let url = served(&core)?;
    core.say(&url)?;
    if !launch {
        return Ok(());
    }
    let opener: Vec<String> = match core.ctx.env.var("RATCHET_BROWSER") {
        Some(b) => b.split_whitespace().map(str::to_string).collect(),
        None if cfg!(target_os = "macos") => vec!["open".into()],
        None if cfg!(windows) => vec!["cmd".into(), "/C".into(), "start".into(), String::new()],
        None => vec!["xdg-open".into()],
    };
    let Some((program, rest)) = opener.split_first() else {
        return Ok(());
    };
    let status = std::process::Command::new(program)
        .args(rest)
        .arg(&url)
        .stdin(std::process::Stdio::null())
        .status();
    if !status.is_ok_and(|s| s.success()) {
        core.say("couldn't open a browser: open the address above")?;
    }
    Ok(())
}

fn data(ctx: &mut Ctx, a: &Args) -> Result<()> {
    a.only(&["json", "who"])?;
    let mut core = Core::open(ctx, a)?;
    let board = compose(&mut core)?;
    let who = match a.opt("who") {
        Some("me") => board
            .pointer("/viewer/seat")
            .and_then(Json::as_str)
            .map(str::to_string),
        Some(w) => Some(w.to_string()),
        None => None,
    };
    let board = panel::filter(&board, who.as_deref());
    if a.has("json") {
        return core.say(board.to_string());
    }
    for p in board
        .get("panels")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let n = p.get("items").and_then(Json::as_array).map_or(0, Vec::len);
        core.say(format!(
            "{:<28} {:<9} {:>4} row(s)  {}",
            s(&p, "/id"),
            s(&p, "/type"),
            n,
            s(&p, "/title")
        ))?;
    }
    for n in board
        .get("notes")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        core.say(format!("note: {}", n.as_str().unwrap_or("")))?;
    }
    Ok(())
}

pub(crate) fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// Whether a seat matches one of the board's people patterns.
fn matches(pattern: &str, seat: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => seat.starts_with(prefix),
        None => pattern == seat,
    }
}

/// The seats that are people: `[serve.board] people`, else every seat that may approve on some commons
/// and isn't a source's: a person decides, where CI and sources only record.
fn people(
    state: &client::state::State,
    toml: &client::constitution::Toml,
    cfg: &Settings,
) -> Vec<String> {
    let sources: Vec<&str> = toml.source.values().map(|s| s.seat.as_str()).collect();
    let commons = &state.charter.commons;
    state
        .charter
        .seats
        .iter()
        .filter(|s| {
            if cfg.people.is_empty() {
                !sources.contains(&s.name.as_str())
                    && s.caps
                        .iter()
                        .any(|c| commons.iter().any(|m| c.holds("rule/approve", m)))
            } else {
                cfg.people.iter().any(|p| matches(p, &s.name))
            }
        })
        .map(|s| s.name.clone())
        .collect()
}

/// Whether a panel is hidden, or where it goes, by `[serve.board]`: by its id, else its plugin's name.
fn rank(cfg: &Settings, p: &Json) -> Option<(usize, i64)> {
    let (id, plugin) = (s(p, "/id"), s(p, "/plugin"));
    if cfg.hide.iter().any(|h| h == id || h == plugin) {
        return None;
    }
    let at = cfg
        .order
        .iter()
        .position(|o| o == id)
        .or_else(|| cfg.order.iter().position(|o| o == plugin))
        .unwrap_or(usize::MAX);
    Some((at, p.get("order").and_then(Json::as_i64).unwrap_or(50)))
}

/// The board, once: the core's panels and every `[plugins]` plugin's that answers `ui`, checked, in
/// order, with notes on what was refused. Read-only: nothing a plugin asks for while answering is
/// signed, started or written to the ledger.
pub(crate) fn compose(core: &mut Core) -> Result<Json> {
    let cfg = Settings::read(&core.toml, &core.ctx.env)?;
    core.read_only = true;
    let state = core.load()?;
    let viewer = core.me(&state).ok().map(|m| m.seat.clone());
    let people = people(&state, &core.toml, &cfg);
    let mut notes: Vec<String> = Vec::new();
    let mut raw: Vec<(String, Json)> = builtin::panels(core, &state, &cfg, &people, &mut notes)
        .into_iter()
        .map(|p| ("ratchet".to_string(), p))
        .collect();
    let names: Vec<String> = core.toml.plugins.keys().cloned().collect();
    for name in names {
        let d = match core.describe(&name) {
            Ok(d) => d,
            Err(e) => {
                notes.push(format!("{name}: {e}"));
                continue;
            }
        };
        if !d.queries.iter().any(|q| q == "ui") {
            continue;
        }
        let asked = core.call(
            &name,
            "query",
            json!({ "method": "ui", "params": { "viewer": viewer, "people": people } }),
            &Signing::User,
        );
        match asked {
            Ok(answer) => {
                for p in answer
                    .get("panels")
                    .and_then(Json::as_array)
                    .cloned()
                    .unwrap_or_default()
                {
                    raw.push((name.clone(), p));
                }
            }
            Err(e) => notes.push(format!("{name}: its `ui` failed: {e}")),
        }
    }
    let mut panels: Vec<((usize, i64, usize), Json)> = Vec::new();
    for (i, (plugin, p)) in raw.into_iter().enumerate() {
        match panel::panel(&plugin, &p) {
            Ok(p) => {
                let dropped = p.get("dropped").and_then(Json::as_u64).unwrap_or(0);
                if dropped > 0 {
                    notes.push(format!(
                        "{}: {dropped} row(s) that didn't fit the schema left out",
                        s(&p, "/id")
                    ));
                }
                if let Some((at, order)) = rank(&cfg, &p) {
                    panels.push(((at, order, i), p));
                }
            }
            Err(e) => notes.push(format!("{plugin}: a panel refused: {e}")),
        }
    }
    panels.sort_by_key(|(k, _)| *k);
    Ok(json!({
        "generated": crate::serve::now_ms(),
        "refresh": cfg.refresh.as_secs(),
        "actions": cfg.actions,
        "viewer": { "seat": viewer },
        "people": people,
        "panels": panels.into_iter().map(|(_, p)| p).collect::<Vec<_>>(),
        "notes": notes,
    }))
}

/// Runs `ratchet` as a process of its own, as the daemon's work slots do: the same program, the same
/// key options and directory, the daemon's environment.
pub struct Process {
    /// The program: this one, or `RATCHET_SELF`.
    pub program: PathBuf,
    /// What goes before the command: `-C <root>`, the key options.
    pub args: Vec<String>,
    /// The environment it runs with.
    pub env: std::collections::BTreeMap<String, String>,
    /// Where it runs.
    pub cwd: PathBuf,
    /// Seconds a plugin has to answer while the board is composed (`RATCHET_PLUGIN_TIMEOUT` for
    /// `board data`, unless the environment sets it); an action keeps the usual time.
    pub compose_timeout: Option<u64>,
}

impl http::Runner for Process {
    fn run(&self, args: &[String]) -> std::result::Result<String, String> {
        let mut env = self.env.clone();
        if let (Some(t), Some("board")) = (self.compose_timeout, args.first().map(String::as_str)) {
            env.entry("RATCHET_PLUGIN_TIMEOUT".into())
                .or_insert_with(|| t.to_string());
        }
        let out = std::process::Command::new(&self.program)
            .args(&self.args)
            .args(args)
            .env_clear()
            .envs(&env)
            .current_dir(&self.cwd)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("can't run {}: {e}", self.program.display()))?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() {
            Ok(text)
        } else {
            Err(format!(
                "{text}{}",
                String::from_utf8_lossy(&out.stderr).trim_end()
            ))
        }
    }
}

/// The daemon's board, when `[serve.board]` asks for one: served on `127.0.0.1`, composed and acted on
/// by `ratchet` processes of the daemon's own identity.
pub(crate) fn serve(
    core: &Core,
    dir: &Path,
    program: &Path,
    args: &[String],
    env: &std::collections::BTreeMap<String, String>,
) -> Result<Option<http::Server>> {
    let cfg = Settings::read(&core.toml, &core.ctx.env)?;
    if !cfg.enabled {
        return Ok(None);
    }
    let runner = Process {
        program: program.to_path_buf(),
        args: args.to_vec(),
        env: env.clone(),
        cwd: core.root.clone(),
        compose_timeout: Some(cfg.timeout),
    };
    let server = http::Server::start(
        http::Options {
            port: cfg.port,
            refresh: cfg.refresh,
            actions: cfg.actions,
            frame_ancestors: cfg.frame_ancestors,
            token_file: dir.join("board.token"),
            log_file: dir.join("board.log"),
        },
        Arc::new(runner),
    )?;
    Ok(Some(server))
}
