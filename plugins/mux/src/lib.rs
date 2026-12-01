//! `ratchet-mux`: runs a command in a terminal multiplexer session a person can watch, attach to and
//! type into, and exits with the command's status, so it drops into `[work.run]`:
//!
//! ```toml
//! [work.run]
//! review = ["ratchet", "mux", "run", "--label", "review-{short}", "--", "my-agent", "review", "{proposal}"]
//! ```
//!
//! `ratchet work run` keeps its heartbeat and records the outcome by the exit status, as it would for
//! the command itself. The session is a tmux session, a Rex session or a Herdr workspace
//! ([`backend`]). Its program is this plugin's own binary started as `ratchet-mux --child <file>`
//! ([`child`]), which runs the command with the environment `mux run` was given and writes down how it
//! ended, so the status is exact on every backend and a person closing the session is told apart from an
//! exit.
//!
//! What this plugin started is in `<git dir>/ratchet/mux/`: one record per label, which `mux list`,
//! `mux attach` and `mux close` read, and a lock a running `mux run` holds. It closes only sessions it
//! has a record of, under the ids and label the backend gave them.

pub mod backend;
pub mod child;
pub mod talk;

use backend::{Backend, Kind, Probe, Session, shell_line};
use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The argument that makes `ratchet-mux` the program a session runs.
pub const CHILD_FLAG: &str = "--child";

/// The status `mux run` exits with when the session was closed before its command ended: 128 plus
/// SIGHUP's number, as a shell reports a command whose terminal went away. The message says which.
pub const CLOSED: u8 = 129;

/// How long a session has to start its command (the child reads and deletes its run file) before the
/// run fails with 127 and the session is closed: a shell that never ran Herdr's typed line, say.
/// `[mux] start_within` (seconds) changes it.
const START_WITHIN: u64 = 60;

fn start_within(p: &Plugin) -> Duration {
    Duration::from_secs(
        p.config()
            .get("start_within")
            .and_then(Json::as_u64)
            .unwrap_or(START_WITHIN)
            .clamp(1, 3600),
    )
}

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "mux".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![CommandDef {
            name: "mux".into(),
            about: "mux run|list|attach|close|send|show: run a command in a tmux, Rex or Herdr session a person can watch".into(),
        }],
        hooks: Vec::new(),
        config: Some("mux".into()),
        kinds: Vec::new(),
        emits: Vec::new(),
        queries: Vec::new(),
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            let mut args = p.args();
            let mut command = p.field("command").unwrap_or("").to_string();
            if command == "mux" {
                command = if args.is_empty() {
                    "list".into()
                } else {
                    args.remove(0)
                };
            }
            match command.as_str() {
                "run" => run(p, &args),
                "list" => {
                    let (_, opts) = plugin::flags(&args, &["json"]);
                    list(p, &opts)
                }
                "attach" => {
                    let (pos, opts) = plugin::flags(&args, &["print"]);
                    attach(p, pos.first(), &opts)
                }
                "close" => {
                    let (pos, opts) = plugin::flags(&args, &["force"]);
                    close(p, pos.first(), &opts)
                }
                "send" => send(p, &args),
                "show" => {
                    let (pos, opts) = plugin::flags(&args, &["json"]);
                    show(p, pos.first(), &opts)
                }
                other => Err(Error::new(format!(
                    "no `mux {other}`: run, list, attach, close, send or show"
                ))),
            }
        }
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!("ratchet-mux doesn't answer `{other}`"))),
    }
}

// ---- what may go to a backend

/// Whether a label is safe to hand a backend and name a file by: 1 to 100 letters, digits, `-`, `_`,
/// `.` and `:`, starting with a letter or digit, so no backend reads it as an option.
pub fn label_ok(label: &str) -> bool {
    label.len() <= 100
        && label
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

/// Whether a revision is safe to hand git: a name, a hash, or one with `~`, `^` or `@{...}`, and
/// never something git would read as an option.
pub fn rev_ok(rev: &str) -> bool {
    rev.len() <= 200
        && !rev.starts_with('-')
        && !rev.is_empty()
        && rev.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.' | '/' | '~' | '^' | '@' | '{' | '}')
        })
}

fn socket_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// A label as a file name: `:` isn't one everywhere.
fn stem(label: &str) -> String {
    label.replace(':', "~")
}

// ---- configuration

fn var<'a>(p: &'a Plugin, name: &str) -> Option<&'a str> {
    p.var(name)
}

fn conf<'a>(p: &'a Plugin, name: &str) -> Option<&'a str> {
    p.config()
        .get(name)
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
}

/// Which multiplexer the environment is inside: Herdr, then Rex, then tmux.
pub fn detect(env: &BTreeMap<String, String>) -> Option<Kind> {
    let set = |k: &str| env.get(k).is_some_and(|v| !v.is_empty());
    if env.get("HERDR_ENV").is_some_and(|v| v == "1") {
        Some(Kind::Herdr)
    } else if set("REX_BLOCK") || set("REX_SESSION") || set("REX_SERVER") {
        Some(Kind::Rex)
    } else if set("TMUX") {
        Some(Kind::Tmux)
    } else {
        None
    }
}

fn installed(bin: &str, env: &BTreeMap<String, String>) -> bool {
    if bin.contains('/') || bin.contains('\\') {
        return Path::new(bin).is_file();
    }
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let sep = if cfg!(windows) { ';' } else { ':' };
    env.get("PATH")
        .or_else(|| env.get("Path"))
        .is_some_and(|path| {
            path.split(sep)
                .filter(|d| !d.is_empty())
                .any(|d| Path::new(d).join(format!("{bin}{exe}")).is_file())
        })
}

fn backend_of(p: &Plugin, kind: Kind) -> Result<Backend> {
    let bin = var(p, kind.bin_var())
        .or_else(|| conf(p, kind.name()))
        .unwrap_or(kind.name())
        .to_string();
    let socket = match kind {
        Kind::Tmux => var(p, "RATCHET_MUX_TMUX_SOCKET")
            .or_else(|| conf(p, "tmux_socket"))
            .map(str::to_string),
        _ => None,
    };
    if let Some(sock) = &socket
        && !socket_ok(sock)
    {
        return Err(Error::new(format!(
            "tmux socket `{sock}` must be letters, digits, `-`, `_` and `.`"
        )));
    }
    Ok(Backend {
        kind,
        bin,
        socket,
        env: p.env.clone(),
    })
}

/// The backend: `--backend`, `RATCHET_MUX_BACKEND`, `[mux] backend`, the multiplexer the environment is
/// inside, else tmux if it's installed.
fn backend(p: &Plugin, given: Option<&str>) -> Result<Backend> {
    let named = given
        .or_else(|| var(p, "RATCHET_MUX_BACKEND"))
        .or_else(|| conf(p, "backend"));
    let kind = match named {
        Some(n) => Kind::parse(n)
            .ok_or_else(|| Error::new(format!("no backend `{n}`: tmux, rex or herdr")))?,
        None => match detect(&p.env) {
            Some(k) => k,
            None => {
                let tmux = backend_of(p, Kind::Tmux)?;
                if !installed(&tmux.bin, &p.env) {
                    return Err(Error::new(
                        "no multiplexer: this isn't inside Herdr, Rex or tmux, and tmux isn't installed; \
                         set [mux] backend (tmux, rex or herdr) or pass --backend",
                    ));
                }
                Kind::Tmux
            }
        },
    };
    backend_of(p, kind)
}

fn keep_failed(p: &Plugin) -> bool {
    p.config()
        .get("keep_failed")
        .and_then(Json::as_bool)
        .unwrap_or(false)
}

// ---- where things are kept

fn repo(p: &Plugin) -> Result<PathBuf> {
    p.field("repo")
        .map(PathBuf::from)
        .ok_or_else(|| Error::new("the core sent no repository"))
}

fn git(p: &Plugin, repo: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("can't run git: {e}")))?;
    if !out.status.success() {
        return Err(Error::new(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `<git dir>/ratchet/mux`, the clone's own and never synced; one for every worktree of the clone.
fn state_dir(p: &Plugin) -> Result<PathBuf> {
    let root = repo(p)?;
    let dir = PathBuf::from(git(p, &root, &["rev-parse", "--git-common-dir"])?);
    let dir = if dir.is_absolute() {
        dir
    } else {
        root.join(dir)
    };
    let dir = dir.join("ratchet").join("mux");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

struct Files {
    record: PathBuf,
    lock: PathBuf,
    run: PathBuf,
    status: PathBuf,
}

fn files(dir: &Path, label: &str) -> Files {
    let st = stem(label);
    Files {
        record: dir.join(format!("{st}.json")),
        lock: dir.join(format!("{st}.lock")),
        run: dir.join(format!("{st}.run")),
        status: dir.join(format!("{st}.status")),
    }
}

fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Writes a file only its user can read: the run file holds the command's environment.
fn write_private(path: &Path, text: &str) -> Result<()> {
    let _ = std::fs::remove_file(path);
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(path)?;
    std::io::Write::write_all(&mut f, text.as_bytes())?;
    Ok(())
}

fn read_record(path: &Path) -> Option<Json> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

fn session_of(rec: &Json) -> Session {
    let g = |k: &str| {
        rec.pointer(&format!("/session/{k}"))
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string()
    };
    Session {
        name: g("name"),
        id: g("id"),
        pane: g("pane"),
    }
}

/// The backend a record's session lives in, with the binary this run would use for it.
fn backend_of_record(p: &Plugin, rec: &Json) -> Result<Backend> {
    let name = rec.get("backend").and_then(Json::as_str).unwrap_or("");
    let kind =
        Kind::parse(name).ok_or_else(|| Error::new(format!("a record names backend `{name}`")))?;
    let mut b = backend_of(p, kind)?;
    if kind == Kind::Tmux {
        b.socket = rec
            .get("socket")
            .and_then(Json::as_str)
            .filter(|s| socket_ok(s))
            .map(str::to_string);
    }
    Ok(b)
}

/// Whether a `mux run` holds the label's lock.
fn running(lock: &Path) -> bool {
    match File::open(lock) {
        Ok(f) => matches!(f.try_lock(), Err(TryLockError::WouldBlock)),
        Err(_) => false,
    }
}

fn worktree_of(rec: &Json) -> Option<PathBuf> {
    rec.pointer("/worktree/path")
        .and_then(Json::as_str)
        .map(PathBuf::from)
}

/// Removes what a record leaves behind once its session is gone: its worktree, unless it has changes
/// and `force` isn't given, then the record. Says why when it keeps the worktree.
fn clean_up(p: &mut Plugin, f: &Files, rec: &Json, force: bool) -> Result<bool> {
    if let Some(wt) = worktree_of(rec)
        && wt.exists()
    {
        let root = repo(p)?;
        let path = wt.to_string_lossy().into_owned();
        let mut args = vec!["worktree", "remove"];
        if force {
            args.push("--force");
        }
        args.push(&path);
        if let Err(e) = git(p, &root, &args) {
            p.say(format!(
                "mux: kept the worktree {path}: {e}; `ratchet mux close {} --force` removes it",
                s(rec, "/label")
            ))?;
            return Ok(false);
        }
    }
    for path in [&f.record, &f.run, &f.status] {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_file(f.record.with_extension("screen"));
    Ok(true)
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn set(rec: &mut Json, key: &str, value: Json) {
    if let Some(o) = rec.as_object_mut() {
        o.insert(key.to_string(), value);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

// ---- mux run

struct RunArgs {
    label: String,
    cwd: Option<String>,
    backend: Option<String>,
    worktree: Option<String>,
    keep: bool,
    command: Vec<String>,
}

fn parse_run(args: &[String]) -> Result<RunArgs> {
    let mut out = RunArgs {
        label: String::new(),
        cwd: None,
        backend: None,
        worktree: None,
        keep: false,
        command: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--" {
            out.command = it.cloned().collect();
            break;
        }
        let Some(flag) = a.strip_prefix("--") else {
            out.command = std::iter::once(a.clone()).chain(it.cloned()).collect();
            break;
        };
        let (name, inline) = match flag.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (flag, None),
        };
        if name == "keep" {
            out.keep = true;
            continue;
        }
        let value = match inline {
            Some(v) => v,
            None => it
                .next()
                .cloned()
                .ok_or_else(|| Error::new(format!("--{name} takes a value")))?,
        };
        match name {
            "label" => out.label = value,
            "cwd" => out.cwd = Some(value),
            "backend" => out.backend = Some(value),
            "worktree" => out.worktree = Some(value),
            other => return Err(Error::new(format!("mux run doesn't take --{other}"))),
        }
    }
    if out.label.is_empty() {
        return Err(Error::new(
            "mux run --label <label> [--cwd <dir>] [--backend tmux|rex|herdr] [--worktree <rev>] [--keep] -- <command...>",
        ));
    }
    if !label_ok(&out.label) {
        return Err(Error::new(format!(
            "label `{}` must be 1 to 100 letters, digits, `-`, `_`, `.` and `:`, starting with a letter or digit",
            out.label
        )));
    }
    if out.command.is_empty() {
        return Err(Error::new("mux run needs a command after `--`"));
    }
    Ok(out)
}

/// How a session's command ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// It exited with a code.
    Code(i32),
    /// A signal ended it.
    Signal(i32),
    /// The session closed before it ended: a person closed it, or the multiplexer went away.
    Closed,
    /// It couldn't be started.
    NoStart(String),
}

impl End {
    /// The status `mux run` exits with: the code, 128 plus the signal, [`CLOSED`], or 127.
    pub fn status(&self) -> u8 {
        match self {
            End::Code(c) => u8::try_from(*c).unwrap_or(1),
            End::Signal(sig) => u8::try_from(sig.saturating_add(128)).unwrap_or(255),
            End::Closed => CLOSED,
            End::NoStart(_) => 127,
        }
    }

    fn word(&self) -> &'static str {
        match self {
            End::Code(_) => "exited",
            End::Signal(_) => "killed",
            End::Closed => "closed",
            End::NoStart(_) => "not-started",
        }
    }

    fn text(&self, noun: &str) -> String {
        match self {
            End::Code(c) => format!("exited with {c}"),
            End::Signal(sig) => format!("killed by signal {sig} (exit {})", self.status()),
            End::Closed => format!(
                "the {noun} was closed before its command ended (exit {})",
                self.status()
            ),
            End::NoStart(e) => format!("{e} (exit {})", self.status()),
        }
    }

    fn from_status(j: &Json) -> Option<End> {
        if let Some(c) = j.get("code").and_then(Json::as_i64) {
            return Some(End::Code(i32::try_from(c).unwrap_or(1)));
        }
        if let Some(sig) = j.get("signal").and_then(Json::as_i64) {
            return Some(End::Signal(i32::try_from(sig).unwrap_or(0)));
        }
        j.get("error")
            .and_then(Json::as_str)
            .map(|e| End::NoStart(e.to_string()))
    }
}

fn read_status(path: &Path) -> Option<End> {
    let text = std::fs::read_to_string(path).ok()?;
    End::from_status(&serde_json::from_str(&text).ok()?)
}

/// Waits a moment for the child's own account of how it ended.
fn settle(path: &Path, within: Duration) -> Option<End> {
    let start = Instant::now();
    loop {
        if let Some(e) = read_status(path) {
            return Some(e);
        }
        if start.elapsed() >= within {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Waits for the session's command to end, saying every minute that it still runs, as the core stops a
/// plugin that says nothing for a while. The child's own account decides; the backend's says whether
/// the session is still there, and how the child ended if it left none.
fn wait(p: &mut Plugin, b: &Backend, sess: &Session, f: &Files, label: &str) -> Result<End> {
    let status = f.status.as_path();
    let within = start_within(p);
    let started = Instant::now();
    let mut said = Instant::now();
    let mut looked = Instant::now();
    let mut waiter: Option<std::process::Child> = None;
    let mut errors = 0u32;
    let mut gone = false;
    loop {
        if let Some(end) = read_status(status) {
            if let Some(mut w) = waiter.take() {
                let _ = w.kill();
                let _ = w.wait();
            }
            return Ok(end);
        }
        // The child deletes its run file as it starts; one still there means it never did.
        if started.elapsed() >= within && f.run.exists() {
            if let Some(mut w) = waiter.take() {
                let _ = w.kill();
                let _ = w.wait();
            }
            return Ok(End::NoStart(format!(
                "the {} didn't start its command within {} s",
                b.kind.noun(),
                within.as_secs()
            )));
        }
        // At most once a second; with Rex, only once `rex wait` has returned.
        let due = looked.elapsed() >= Duration::from_secs(1)
            && waiter
                .as_mut()
                .is_none_or(|w| !matches!(w.try_wait(), Ok(None)));
        if due {
            if let Some(mut w) = waiter.take() {
                let _ = w.wait();
            }
            looked = Instant::now();
            match b.probe(sess) {
                Ok(Probe::Running) => {
                    errors = 0;
                    gone = false;
                    // Rex says when the child exits; the others are looked at every second.
                    waiter = b.spawn_wait(sess).unwrap_or(None);
                }
                Ok(Probe::Gone) if gone => {
                    return Ok(settle(status, Duration::from_millis(500)).unwrap_or(End::Closed));
                }
                Ok(Probe::Gone) => gone = true,
                Ok(Probe::Ended { code, signal }) => {
                    if let Some(end) = settle(status, Duration::from_secs(2)) {
                        return Ok(end);
                    }
                    return Ok(match (code, signal) {
                        (_, Some(sig)) if sig > 0 => End::Signal(sig),
                        (Some(c), _) => End::Code(c),
                        _ => End::Code(1),
                    });
                }
                Err(e) => {
                    errors = errors.saturating_add(1);
                    if errors >= 60 {
                        return Err(Error::new(format!(
                            "lost touch with {} for {label}: {e}",
                            b.kind.name()
                        )));
                    }
                }
            }
        }
        if said.elapsed() >= Duration::from_secs(60) {
            p.say(format!(
                "mux: {label} still running ({} min)",
                started.elapsed().as_secs() / 60
            ))?;
            said = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn resolve_dir(base: &Path, given: Option<&str>) -> Result<PathBuf> {
    let dir = match given {
        Some(d) if Path::new(d).is_absolute() => PathBuf::from(d),
        Some(d) => base.join(d),
        None => base.to_path_buf(),
    };
    if !dir.is_dir() {
        return Err(Error::new(format!("no directory {}", dir.display())));
    }
    Ok(dir)
}

fn worktree_root(p: &Plugin, dir: &Path, root: &Path) -> PathBuf {
    match conf(p, "worktrees") {
        Some(w) if Path::new(w).is_absolute() => PathBuf::from(w),
        Some(w) => root.join(w),
        None => dir.join("worktrees"),
    }
}

/// Opens a session running the command, waits for it, and exits with its status.
fn run(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let a = parse_run(args)?;
    let label = a.label.clone();
    let b = backend(p, a.backend.as_deref())?;
    let noun = b.kind.noun();
    let dir = state_dir(p)?;
    let f = files(&dir, &label);
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&f.lock)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(Error::new(format!(
                "a `mux run` for {label} is going already"
            )));
        }
        Err(TryLockError::Error(e)) => return Err(e.into()),
    }
    let result = run_locked(p, &a, &b, &dir, &f);
    let _ = std::fs::remove_file(&f.lock);
    drop(lock);
    let (end, kept) = result?;
    p.say(format!("mux: {label}: {}", end.text(noun)))?;
    Ok(json!({
        "label": label, "backend": b.kind.name(), "outcome": end.word(),
        "kept": kept, "exit_status": end.status(),
    }))
}

fn run_locked(
    p: &mut Plugin,
    a: &RunArgs,
    b: &Backend,
    dir: &Path,
    f: &Files,
) -> Result<(End, bool)> {
    let label = &a.label;
    let noun = b.kind.noun();
    // A session kept from an earlier run holds its label until it's closed; a record whose session is
    // gone is cleaned up first.
    if let Some(rec) = read_record(&f.record) {
        let rb = backend_of_record(p, &rec)?;
        if rb.ours(&session_of(&rec))? {
            return Err(Error::new(format!(
                "{label} is open, kept from an earlier run: `ratchet mux attach {label}` to look, \
                 `ratchet mux close {label}` to close it"
            )));
        }
        if !clean_up(p, f, &rec, false)? {
            return Err(Error::new(format!(
                "{label}'s earlier worktree is still there"
            )));
        }
    }
    if b.find(label)?.is_some() {
        return Err(Error::new(format!(
            "a {} {noun} called {label} is open, and ratchet-mux didn't start it: pick another label",
            b.kind.name()
        )));
    }
    let root = repo(p)?;
    let mut worktree = None;
    let cwd = match &a.worktree {
        Some(rev) => {
            if !rev_ok(rev) {
                return Err(Error::new(format!(
                    "revision `{rev}` isn't one ratchet-mux hands git"
                )));
            }
            let commit = git(
                p,
                &root,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("{rev}^{{commit}}"),
                ],
            )
            .map_err(|_| Error::new(format!("no commit `{rev}` here")))?;
            let path = worktree_root(p, dir, &root).join(stem(label));
            if path.exists() {
                return Err(Error::new(format!("{} is there already", path.display())));
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let ps = path.to_string_lossy().into_owned();
            git(p, &root, &["worktree", "add", "--detach", &ps, &commit])?;
            worktree = Some(json!({ "path": ps, "rev": rev, "commit": commit }));
            match resolve_dir(&path, a.cwd.as_deref()) {
                Ok(d) => d,
                Err(e) => {
                    let _ = git(p, &root, &["worktree", "remove", "--force", &ps]);
                    return Err(e);
                }
            }
        }
        None => resolve_dir(&root, a.cwd.as_deref())?,
    };
    let mut rec = json!({
        "label": label, "backend": b.kind.name(), "socket": b.socket, "cwd": cwd.to_string_lossy(),
        "worktree": worktree, "command": a.command, "started": now_ms(), "state": "starting",
        "session": null,
    });
    write_atomic(&f.record, &rec.to_string())?;
    let _ = std::fs::remove_file(&f.status);
    let opened = (|| {
        write_private(
            &f.run,
            &json!({
                "label": label, "argv": a.command, "cwd": cwd.to_string_lossy(),
                "env": p.env, "status": f.status.to_string_lossy(),
            })
            .to_string(),
        )?;
        let exe = std::env::current_exe()?;
        let child = vec![
            exe.to_string_lossy().into_owned(),
            CHILD_FLAG.to_string(),
            f.run.to_string_lossy().into_owned(),
        ];
        b.open(label, &cwd, &child)
    })();
    let sess = match opened {
        Ok(sess) => sess,
        Err(e) => {
            clean_up(p, f, &rec, true)?;
            return Err(e);
        }
    };
    set(
        &mut rec,
        "session",
        json!({ "name": sess.name, "id": sess.id, "pane": sess.pane }),
    );
    set(&mut rec, "state", json!("running"));
    write_atomic(&f.record, &rec.to_string())?;
    let attach = b.attach_argv(&sess);
    p.say(format!(
        "mux: {label} runs in {} {noun} {} ({}): {}",
        b.kind.name(),
        sess.name,
        sess.id,
        shell_line(&attach)
    ))?;
    let end = wait(p, b, &sess, f, label);
    // The run file holds the environment; it never outlives the run.
    let _ = std::fs::remove_file(&f.run);
    let end = end?;
    let keep = a.keep || (end != End::Code(0) && keep_failed(p));
    if keep && end != End::Closed && b.ours(&sess).unwrap_or(false) {
        set(&mut rec, "state", json!("kept"));
        set(&mut rec, "exit_status", json!(end.status()));
        set(&mut rec, "outcome", json!(end.text(noun)));
        write_atomic(&f.record, &rec.to_string())?;
        let _ = std::fs::remove_file(&f.status);
        p.say(format!(
            "mux: kept {label} for a look: {}; `ratchet mux close {label}` closes it",
            shell_line(&attach)
        ))?;
        return Ok((end, true));
    }
    if end != End::Closed && !b.close(&sess)? {
        p.say(format!(
            "mux: {label}'s {noun} isn't the one ratchet-mux opened any more; left it alone"
        ))?;
    }
    if !clean_up(p, f, &rec, false)? {
        set(&mut rec, "state", json!("closed"));
        set(&mut rec, "exit_status", json!(end.status()));
        write_atomic(&f.record, &rec.to_string())?;
    }
    Ok((end, false))
}

// ---- mux list, attach, close

fn records(dir: &Path) -> Vec<Json> {
    let mut out: Vec<(String, Json)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .filter_map(|p| read_record(&p))
                .filter(|r| label_ok(s(r, "/label")))
                .map(|r| (s(&r, "/label").to_string(), r))
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.into_iter().map(|(_, r)| r).collect()
}

fn list(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let dir = state_dir(p)?;
    let mut rows = Vec::new();
    for rec in records(&dir) {
        let label = s(&rec, "/label").to_string();
        let f = files(&dir, &label);
        let b = backend_of_record(p, &rec)?;
        let sess = session_of(&rec);
        let open = b.ours(&sess).unwrap_or(false);
        let state = if running(&f.lock) {
            "running"
        } else if open {
            "kept"
        } else {
            "gone"
        };
        rows.push(json!({
            "label": label, "backend": b.kind.name(), "state": state, "id": sess.id,
            "exit_status": rec.get("exit_status"), "cwd": s(&rec, "/cwd"),
            "worktree": rec.pointer("/worktree/path"),
            "attach": open.then(|| b.attach_argv(&sess)),
        }));
    }
    if opts.contains_key("json") {
        p.say(Json::Array(rows.clone()).to_string())?;
    } else if rows.is_empty() {
        p.say("mux: no sessions")?;
    } else {
        for r in &rows {
            let exit = r
                .get("exit_status")
                .and_then(Json::as_u64)
                .map(|n| format!(" exit {n}"))
                .unwrap_or_default();
            p.say(format!(
                "{:<32} {:<6} {:<8}{exit}  {}",
                s(r, "/label"),
                s(r, "/backend"),
                s(r, "/state"),
                s(r, "/cwd")
            ))?;
        }
    }
    Ok(json!({ "sessions": rows }))
}

fn own_record(p: &Plugin, given: Option<&String>) -> Result<(PathBuf, String, Json)> {
    let label = given
        .ok_or_else(|| Error::new("name the label"))?
        .to_string();
    if !label_ok(&label) {
        return Err(Error::new(format!("`{label}` isn't a label")));
    }
    let dir = state_dir(p)?;
    let rec = read_record(&files(&dir, &label).record).ok_or_else(|| {
        Error::new(format!(
            "ratchet-mux started no session called {label} here; it touches only its own"
        ))
    })?;
    Ok((dir, label, rec))
}

fn attach(p: &mut Plugin, given: Option<&String>, opts: &BTreeMap<String, String>) -> Result<Json> {
    let (_, label, rec) = own_record(p, given)?;
    let b = backend_of_record(p, &rec)?;
    let sess = session_of(&rec);
    if !b.ours(&sess)? {
        return Err(Error::new(format!("{label} isn't open any more")));
    }
    let argv = b.attach_argv(&sess);
    // tmux attaches the terminal it runs in, which a plugin hasn't got; Rex and Herdr bring the
    // session forward in the app.
    let ran = b.kind != Kind::Tmux && !opts.contains_key("print");
    if ran {
        b.focus(&sess)?;
        p.say(format!(
            "mux: brought {label} forward: {}",
            shell_line(&argv)
        ))?;
    } else {
        p.say(shell_line(&argv))?;
    }
    Ok(json!({ "label": label, "attach": argv, "ran": ran }))
}

fn close(p: &mut Plugin, given: Option<&String>, opts: &BTreeMap<String, String>) -> Result<Json> {
    let (dir, label, rec) = own_record(p, given)?;
    let f = files(&dir, &label);
    let b = backend_of_record(p, &rec)?;
    let closed = b.close(&session_of(&rec))?;
    let what = if closed {
        format!("closed {label}")
    } else {
        format!("{label} was closed already")
    };
    if running(&f.lock) {
        p.say(format!("mux: {what}; its `mux run` reports how it ended"))?;
        return Ok(json!({ "label": label, "closed": closed }));
    }
    let cleaned = clean_up(p, &f, &rec, opts.contains_key("force"))?;
    p.say(format!("mux: {what}"))?;
    Ok(json!({ "label": label, "closed": closed, "removed": cleaned }))
}

// ---- mux send, show

/// `mux send <label> [--] <text...>`: types a line into a session this plugin started, and presses Enter.
fn send(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let mut args = args.to_vec();
    if args.is_empty() {
        return Err(Error::new("mux send <label> -- <text...>"));
    }
    let label = args.remove(0);
    if args.first().map(String::as_str) == Some("--") {
        args.remove(0);
    }
    let text = args.join(" ");
    let (_, label, rec) = own_record(p, Some(&label))?;
    let b = backend_of_record(p, &rec)?;
    let sess = session_of(&rec);
    if !b.ours(&sess)? {
        return Err(Error::new(format!("{label} isn't open any more")));
    }
    b.send(&sess, &text)?;
    p.say(format!("mux: sent {label} a line"))?;
    Ok(json!({ "label": label, "sent": true }))
}

/// `mux show <label> [--json]`: whether a session this plugin started is running, kept or gone, how
/// many seconds its screen has stayed the same, and the multiplexer's word for its agent where it has
/// one.
fn show(p: &mut Plugin, given: Option<&String>, opts: &BTreeMap<String, String>) -> Result<Json> {
    let (dir, label, rec) = own_record(p, given)?;
    let f = files(&dir, &label);
    let b = backend_of_record(p, &rec)?;
    let sess = session_of(&rec);
    let open = b.ours(&sess).unwrap_or(false);
    let state = if !open {
        "gone"
    } else if running(&f.lock) {
        "running"
    } else {
        "kept"
    };
    let (idle, agent) = if open {
        let screen = b.screen(&sess).unwrap_or_default();
        (
            Some(talk::idle_seconds(
                &f.record.with_extension("screen"),
                &screen,
                now_ms(),
            )),
            b.agent_status(&sess),
        )
    } else {
        (None, None)
    };
    let row = json!({ "label": label, "backend": b.kind.name(), "state": state, "idle": idle,
                      "agent_status": agent });
    if opts.contains_key("json") {
        p.say(row.to_string())?;
    } else {
        p.say(format!(
            "{label}: {state}{}{}",
            idle.map(|i| format!(", screen still for {i} s"))
                .unwrap_or_default(),
            agent
                .as_deref()
                .map(|a| format!(", agent {a}"))
                .unwrap_or_default()
        ))?;
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|a| (*a).to_string()).collect()
    }

    #[test]
    fn labels_and_revisions_are_only_safe_words() {
        for ok in ["review-1a2b3c4d5e", "implement-ENG-9", "a", "x.y:z_1"] {
            assert!(label_ok(ok), "{ok}");
        }
        for bad in [
            "",
            "-rf",
            ".hidden",
            "a b",
            "a;b",
            "a/b",
            "$(x)",
            &"x".repeat(101),
        ] {
            assert!(!label_ok(bad), "{bad}");
        }
        assert!(rev_ok("main") && rev_ok("HEAD~2") && rev_ok("1a2b3c"));
        assert!(!rev_ok("--output=x") && !rev_ok("a b") && !rev_ok(""));
    }

    #[test]
    fn run_takes_its_options_then_the_command_as_given() {
        let a = parse_run(&strs(&[
            "--label",
            "review-1",
            "--keep",
            "--backend=rex",
            "--",
            "my-agent",
            "--print",
            "a; b",
        ]))
        .unwrap();
        assert_eq!(a.label, "review-1");
        assert!(a.keep);
        assert_eq!(a.backend.as_deref(), Some("rex"));
        assert_eq!(a.command, strs(&["my-agent", "--print", "a; b"]));
        assert!(parse_run(&strs(&["--label", "x y", "--", "true"])).is_err());
        assert!(parse_run(&strs(&["--label", "x"])).is_err());
        assert!(parse_run(&strs(&["--label", "x", "--shell", "sh", "--", "true"])).is_err());
    }

    #[test]
    fn the_environment_picks_the_backend() {
        let env = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect()
        };
        assert_eq!(
            detect(&env(&[("HERDR_ENV", "1"), ("TMUX", "x")])),
            Some(Kind::Herdr)
        );
        assert_eq!(
            detect(&env(&[("REX_SERVER", "unix:///x"), ("TMUX", "x")])),
            Some(Kind::Rex)
        );
        assert_eq!(detect(&env(&[("REX_SESSION", "s")])), Some(Kind::Rex));
        assert_eq!(detect(&env(&[("REX_BLOCK", "block:x")])), Some(Kind::Rex));
        assert_eq!(detect(&env(&[("TMUX", "/t,1,0")])), Some(Kind::Tmux));
        assert_eq!(detect(&env(&[("HERDR_ENV", "0")])), None);
    }

    #[test]
    fn statuses_say_how_it_ended() {
        assert_eq!(End::Code(3).status(), 3);
        assert_eq!(End::Signal(9).status(), 137);
        assert_eq!(End::Closed.status(), CLOSED);
        assert!(End::Closed.text("session").contains("closed before"));
        assert_eq!(
            End::from_status(&json!({ "signal": 15 })),
            Some(End::Signal(15))
        );
    }
}
