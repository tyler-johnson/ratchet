//! `ratchet signer`: a process that holds keys so that nothing else does, and signs only what each key's
//! policy allows.
//!
//! It listens on a Unix socket in a directory only the user can open (0700, the socket 0600), and checks
//! the connecting process's user with the OS's peer credentials. Any process of that user can still
//! connect, so the signer is no blank oracle: each key has a policy in the signer's own config, never the
//! repository's, naming the ledgers it signs for, the kinds and actions it may sign, and which of those
//! need a person to confirm them first, through a command the signer runs and waits on. It decodes every
//! event it is asked to sign with the kernel's `Event::read` and checks it against that policy; bytes it
//! can't decode it never signs, except a peer's handshake, checked line by line, for its own key and its
//! listed ledgers.
//!
//! The conversation is [`client::signer`]'s. Where a key is held is a [`KeyHolder`]: a key file, or the
//! signer's standard input, today; a Secure Enclave, a security key or a phone would be another, named by
//! another field of `[key.<name>]`, with the policy and the socket unchanged.
//!
//! Unix only: elsewhere `signer serve` says the system lacks a Unix socket, and the policy and config it
//! would serve go unused.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

use crate::Ctx;
use crate::args::Args;
use crate::serve::peer;
use client::keys::{self, Key, KeyHolder};
use client::signer::{PROTOCOL, REQUEST_LIMIT, call, socket_path};
use client::{Env, Error, Result, hex};
use kernel::Event;
use kernel::cbor::{self, Value};
use kernel::event::{Body, Outcome, Target};
use kernel::id::EVENT;
use serde::Deserialize;
use serde_json::{Value as Json, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The signer's config file, in the user's config directory unless `--config` names another.
pub(crate) const CONFIG: &str = "signer.toml";

/// How long a confirmed decision may be signed again without asking: publishing signs it again, on a
/// newer chain, when the remote moved.
const REUSE: Duration = Duration::from_secs(300);
/// How many times.
const REUSES: u32 = 8;
/// How long the confirm command may take, unless `confirm_timeout` says.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(120);
/// Connections being answered at once.
const CONNECTIONS: usize = 64;
/// Lines kept for `signer status`.
const RECENT: usize = 50;

// ---- the config

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigT {
    socket: Option<String>,
    confirm_command: Option<Vec<String>>,
    confirm_timeout: Option<u64>,
    #[serde(default)]
    key: BTreeMap<String, KeyT>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyT {
    /// Where the key is held: one of these. A hardware key would be another field, and another holder.
    file: Option<String>,
    stdin: Option<bool>,
    ledgers: Vec<String>,
    allow: Vec<String>,
    #[serde(default)]
    confirm: Vec<String>,
    #[serde(default)]
    peer: bool,
}

/// Where a key in the signer is held.
enum Source {
    /// A key file, which the signer reads once at start.
    File(PathBuf),
    /// The key file's text on the signer's standard input, so it is in no file and no environment.
    Stdin,
}

impl Source {
    fn of(name: &str, k: &KeyT, base: &Path) -> Result<Source> {
        match (&k.file, k.stdin.unwrap_or(false)) {
            (Some(f), false) => {
                let p = Path::new(f);
                Ok(Source::File(if p.is_absolute() {
                    p.to_path_buf()
                } else {
                    base.join(p)
                }))
            }
            (None, true) => Ok(Source::Stdin),
            _ => Err(Error::new(format!(
                "[key.{name}] says where its key is held: `file = \"<path>\"` or `stdin = true`"
            ))),
        }
    }

    fn open(&self, name: &str, stdin: &mut Option<String>) -> Result<Box<dyn KeyHolder>> {
        let text = match self {
            Source::File(p) => std::fs::read_to_string(p).map_err(|e| {
                Error::new(format!("[key.{name}]: can't read {}: {e}", p.display()))
            })?,
            Source::Stdin => stdin.take().ok_or_else(|| {
                Error::new("only one key may be read from standard input".to_string())
            })?,
        };
        // `Key::parse` refuses a key file that names a signer: the signer holds keys, it doesn't ask one.
        Ok(Box::new(Key::parse(&text, name)?))
    }

    fn describe(&self) -> String {
        match self {
            Source::File(p) => format!("from {}", p.display()),
            Source::Stdin => "from standard input".into(),
        }
    }
}

/// What a key may sign.
#[derive(Clone, Debug, Default)]
pub(crate) struct Policy {
    /// Ledger ids in hex, as `ratchet log` prints them; `*` for any.
    pub(crate) ledgers: Vec<String>,
    /// What it may sign, as patterns over an event's subject (see [`subject`]).
    pub(crate) allow: Vec<String>,
    /// What of that it signs only once a person confirms it.
    pub(crate) confirm: Vec<String>,
    /// Whether it signs peer handshakes, for its ledgers.
    pub(crate) peer: bool,
}

impl Policy {
    fn of(name: &str, k: &KeyT) -> Result<Policy> {
        if k.ledgers.is_empty() {
            return Err(Error::new(format!(
                "[key.{name}] lists no `ledgers`: name each ledger's id (`ratchet log` prints it), or \"*\""
            )));
        }
        let mut ledgers = Vec::new();
        for l in &k.ledgers {
            let l = l.trim().to_ascii_lowercase();
            if l != "*" && (hex::decode(&l).is_none() || l.is_empty()) {
                return Err(Error::new(format!(
                    "[key.{name}]: `{l}` isn't a ledger id: write it in hex, as `ratchet log` prints it"
                )));
            }
            ledgers.push(l);
        }
        if k.allow.is_empty() {
            return Err(Error::new(format!(
                "[key.{name}] allows nothing: list what it may sign in `allow`, as [\"evidence\"]"
            )));
        }
        Ok(Policy {
            ledgers,
            allow: k.allow.clone(),
            confirm: k.confirm.clone(),
            peer: k.peer,
        })
    }

    fn ledger(&self, id: &str) -> bool {
        self.ledgers.iter().any(|l| l == "*" || l == id)
    }

    fn allows(&self, subject: &str) -> bool {
        self.allow.iter().any(|p| matches(p, subject))
    }

    fn confirms(&self, subject: &str) -> bool {
        self.confirm.iter().any(|p| matches(p, subject))
    }
}

/// Whether a pattern takes a subject: `*`; the subject itself; a prefix of it up to a `/`, so `ruling`
/// takes `ruling/approve`; or a prefix ending in `*`, as `flow.*`.
pub(crate) fn matches(pattern: &str, subject: &str) -> bool {
    let pattern = pattern.trim();
    if pattern == "*" || pattern == subject {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return subject.starts_with(prefix);
    }
    subject
        .strip_prefix(pattern)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// What an event is, for a policy: `ruling/<action>` (`ruling/approve`, `ruling/veto`, `ruling/waive`,
/// `ruling/set-aside`), `proposal/<commons>` (`proposal/charter` is a charter change), `evidence/<kind>`,
/// `block/<commons>`, `charter` for a new charter, and the kind for everything else (`share`, `unshare`,
/// `obligation`, `vouch`, `verdict`, and kinds the kernel doesn't know, as `signal`).
pub(crate) fn subject(e: &Event) -> String {
    match &e.body {
        Body::Ruling { action, .. } => format!("ruling/{}", text_of(action)),
        Body::Proposal(p) => format!("proposal/{}", text_of(&p.commons)),
        Body::Evidence(ev) => format!("evidence/{}", text_of(&ev.kind)),
        Body::Block(r) => format!("block/{}", text_of(&r.commons)),
        _ => e.kind.clone(),
    }
}

/// What a person is shown before confirming: what the signer decoded, and nothing a requester said.
fn describe(e: &Event) -> String {
    let what = match &e.body {
        Body::Ruling { action, target, .. } => {
            let action = text_of(action);
            match target {
                Target::Event(p) => format!("{action} proposal {}", hex::short(p)),
                Target::Region(r) => format!("{action} on {}", text_of(&r.commons)),
                Target::Waive(p, o) => format!(
                    "waive obligation {} on proposal {}",
                    hex::short(o),
                    hex::short(p)
                ),
                Target::Aside(d) => format!("set aside {}", hex::short(d)),
            }
        }
        Body::Proposal(p) => format!(
            "a proposal to {} changing {} name(s)",
            text_of(&p.commons),
            p.change.len()
        ),
        Body::Charter(_) => "a new charter".into(),
        Body::Evidence(ev) => format!(
            "evidence: {} for obligation {}",
            match ev.outcome {
                Outcome::Pass => "pass",
                Outcome::Fail => "fail",
                Outcome::Unable => "unable",
            },
            hex::short(&ev.obligation)
        ),
        Body::Share(s) => format!(
            "a share for {} with {} capability(ies)",
            keys::public_text(&s.key),
            s.caps.len()
        ),
        Body::Unshare(u) => format!("the end of share {}", hex::short(&u.share)),
        _ => format!("a `{}` event", e.kind),
    };
    format!(
        "{what}\nunder grant {}, event {} of its chain, on ledger {}",
        hex::short(&e.under),
        e.seq,
        hex::short(&e.ledger)
    )
}

/// What a decision is, apart from its place on the chain: the ledger, the kind, the grant and the body,
/// so a ruling signed again on a newer chain is the decision a person already confirmed.
fn decision(bytes: &[u8]) -> Option<[u8; 32]> {
    let Value::Map(mut m) = cbor::decode(bytes).ok()? else {
        return None;
    };
    let mut h = Sha256::new();
    for field in [0, 1, 2, 6] {
        h.update(cbor::encode(&m.take(field)?));
    }
    Some(h.finalize().into())
}

/// A key the signer holds, with its policy.
struct Held {
    name: String,
    holder: Box<dyn KeyHolder>,
    public: String,
    policy: Policy,
    source: String,
}

/// Something a person must confirm before it is signed.
struct Ask {
    subject: String,
    text: String,
    ledger: String,
    decision: [u8; 32],
}

impl Held {
    /// Whether an event's bytes may be signed: decoded by the kernel, on a listed ledger, allowed; and
    /// what must be confirmed first.
    fn judge_event(&self, bytes: &[u8]) -> Result<Option<Ask>> {
        let e = Event::read(bytes).ok_or_else(|| {
            Error::new(
                "these bytes aren't an event the kernel reads, and the signer signs nothing it can't decode",
            )
        })?;
        let subject = subject(&e);
        let ledger = hex::digest(&e.ledger);
        if !self.policy.ledger(&ledger) {
            return Err(Error::new(format!(
                "`{}` doesn't sign for ledger {}: its policy lists {}",
                self.name,
                hex::short(&e.ledger),
                self.policy.ledgers.join(", ")
            )));
        }
        if !self.policy.allows(&subject) {
            return Err(Error::new(format!(
                "`{}` may not sign {subject}: its policy allows {}",
                self.name,
                self.policy.allow.join(", ")
            )));
        }
        if !self.policy.confirms(&subject) {
            return Ok(None);
        }
        let decision = decision(bytes).ok_or_else(|| Error::new("an event with no body"))?;
        Ok(Some(Ask {
            subject,
            text: describe(&e),
            ledger,
            decision,
        }))
    }

    /// Whether a peer's handshake may be signed: exactly the daemon's transcript, for this key, on a
    /// listed ledger.
    fn judge_handshake(&self, bytes: &[u8]) -> Result<()> {
        if !self.policy.peer {
            return Err(Error::new(format!(
                "`{}` doesn't sign peer handshakes: its policy needs `peer = true`",
                self.name
            )));
        }
        let bad = || Error::new("these bytes aren't a peer's handshake");
        let text = std::str::from_utf8(bytes).map_err(|_| bad())?;
        let lines: Vec<&str> = text
            .strip_suffix('\n')
            .ok_or_else(bad)?
            .split('\n')
            .collect();
        let [_, role, ledger, key, instance, session] = lines.as_slice() else {
            return Err(bad());
        };
        let field = |line: &str, name: &str| line.strip_prefix(name).map(str::to_string);
        let (Some(role), Some(ledger), Some(key), Some(instance), Some(session)) = (
            field(role, "role "),
            field(ledger, "ledger "),
            field(key, "key "),
            field(instance, "instance "),
            field(session, "session "),
        ) else {
            return Err(bad());
        };
        let session = hex::decode(&session)
            .filter(|s| s.len() == 32)
            .ok_or_else(bad)?;
        let lower = |s: &str, n: usize| {
            s.len() == n
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        };
        let again = peer::transcript(&role, &ledger, &key, &instance, &session);
        if again != bytes || !matches!(role.as_str(), "dialer" | "dialed") || !lower(&instance, 32)
        {
            return Err(bad());
        }
        if key != self.public {
            return Err(Error::new(format!(
                "a handshake for {key}, not `{}`'s key",
                self.name
            )));
        }
        if hex::decode(&ledger).is_none() || !self.policy.ledger(&ledger) {
            return Err(Error::new(format!(
                "`{}` doesn't prove itself to peers of ledger {ledger}: its policy lists {}",
                self.name,
                self.policy.ledgers.join(", ")
            )));
        }
        Ok(())
    }
}

/// The command a person confirms with, and what they confirmed lately.
struct Confirm {
    argv: Vec<String>,
    timeout: Duration,
    busy: Mutex<()>,
    granted: Mutex<BTreeMap<[u8; 32], (Instant, u32)>>,
}

impl Confirm {
    /// Asks the person, unless they confirmed this decision moments ago. One question at a time: a
    /// request while one waits is refused, not queued, so a flood of them is no flood of dialogs.
    fn ask(&self, key: &Held, ask: &Ask) -> Result<()> {
        if let Ok(mut g) = self.granted.lock() {
            g.retain(|_, (at, left)| at.elapsed() < REUSE && *left > 0);
            if let Some((_, left)) = g.get_mut(&ask.decision) {
                *left -= 1;
                return Ok(());
            }
        }
        let Ok(_busy) = self.busy.try_lock() else {
            return Err(Error::new(
                "another confirmation is waiting on the person; try again after it",
            ));
        };
        let question = format!("Sign as `{}` ({})?\n{}", key.name, key.public, ask.text);
        let (program, args) = self
            .argv
            .split_first()
            .ok_or_else(|| Error::new("confirm_command is empty"))?;
        let mut child = std::process::Command::new(program)
            .args(args)
            .arg(&question)
            .env("RATCHET_CONFIRM_TEXT", &question)
            .env("RATCHET_CONFIRM_KEY", &key.name)
            .env("RATCHET_CONFIRM_SUBJECT", &ask.subject)
            .env("RATCHET_CONFIRM_LEDGER", &ask.ledger)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| {
                Error::new(format!("couldn't run the confirm command `{program}`: {e}"))
            })?;
        let until = Instant::now() + self.timeout;
        let status = loop {
            if let Some(s) = child.try_wait()? {
                break Some(s);
            }
            if Instant::now() >= until {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        match status {
            Some(s) if s.success() => {
                if let Ok(mut g) = self.granted.lock() {
                    g.insert(ask.decision, (Instant::now(), REUSES));
                }
                Ok(())
            }
            Some(_) => Err(Error::new(format!(
                "{} needs a person to confirm it, and they didn't",
                ask.subject
            ))),
            None => Err(Error::new(format!(
                "{} needs a person to confirm it, and nobody answered in {} seconds",
                ask.subject,
                self.timeout.as_secs()
            ))),
        }
    }
}

/// A signer's keys and how it confirms, read from its config.
pub(crate) struct Config {
    socket: PathBuf,
    keys: Vec<(String, Source, Policy)>,
    confirm: Option<(Vec<String>, Duration)>,
}

impl Config {
    /// Reads a config's text; relative paths are from `base`, the config's directory.
    fn parse(env: &Env, text: &str, base: &Path) -> Result<Config> {
        let t: ConfigT =
            toml::from_str(text).map_err(|e| Error::new(format!("not a signer config: {e}")))?;
        let socket = socket_path(env, t.socket.as_deref())?;
        if t.key.is_empty() {
            return Err(Error::new(
                "the signer's config holds no keys: add a [key.<name>] table",
            ));
        }
        let mut keys = Vec::new();
        for (name, k) in &t.key {
            // A key's name is a key file's: letters, digits, `-`, `_` and `.`.
            keys::key_path(env, name)?;
            let policy = Policy::of(name, k)?;
            if !policy.confirm.is_empty() && t.confirm_command.is_none() {
                return Err(Error::new(format!(
                    "[key.{name}] needs confirmation, but the config has no `confirm_command`"
                )));
            }
            keys.push((name.clone(), Source::of(name, k, base)?, policy));
        }
        if keys
            .iter()
            .filter(|(_, s, _)| matches!(s, Source::Stdin))
            .count()
            > 1
        {
            return Err(Error::new("only one key may be read from standard input"));
        }
        let confirm = t.confirm_command.map(|argv| {
            let secs = t
                .confirm_timeout
                .map_or(CONFIRM_TIMEOUT, Duration::from_secs);
            (argv, secs)
        });
        if confirm.as_ref().is_some_and(|(argv, _)| argv.is_empty()) {
            return Err(Error::new("`confirm_command` is empty"));
        }
        Ok(Config {
            socket,
            keys,
            confirm,
        })
    }

    /// Reads `--config`, or `<config>/signer.toml`.
    pub(crate) fn load(env: &Env, path: Option<&str>) -> Result<Config> {
        let path = config_path(env, path)?;
        let text = std::fs::read_to_string(&path).map_err(|e| {
            Error::new(format!(
                "no signer config at {} ({e}): write one (crates/cli/README.md, \"The signer\")",
                path.display()
            ))
        })?;
        let base = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        Config::parse(env, &text, &base)
    }
}

fn config_path(env: &Env, path: Option<&str>) -> Result<PathBuf> {
    Ok(match path {
        Some(p) if Path::new(p).is_absolute() => PathBuf::from(p),
        Some(p) => env.cwd.join(p),
        None => keys::config_dir(env)?.join(CONFIG),
    })
}

// ---- the commands

pub(crate) fn run(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    match a.take().as_deref() {
        Some("serve") => serve(ctx, a),
        Some("status") => status(ctx, a),
        Some("stop") => stop(ctx, a),
        Some(other) => Err(Error::new(format!(
            "no `signer {other}`: `signer serve`, `signer status [--json]` or `signer stop`"
        ))),
        None => Err(Error::new(
            "`signer serve`, `signer status [--json]` or `signer stop`",
        )),
    }
}

/// The socket a command talks to: `--signer`, `RATCHET_SIGNER`, the config's, or the default.
fn socket_of(ctx: &Ctx, a: &Args) -> Result<PathBuf> {
    let named = a
        .opt("signer")
        .or_else(|| ctx.env.var("RATCHET_SIGNER"))
        .map(str::to_string);
    if named.is_some() {
        return socket_path(&ctx.env, named.as_deref());
    }
    let path = config_path(&ctx.env, a.opt("config"))?;
    let socket = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| toml::from_str::<ConfigT>(&t).ok())
        .and_then(|c| c.socket);
    socket_path(&ctx.env, socket.as_deref())
}

fn status(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["json", "config"])?;
    let socket = socket_of(ctx, &a)?;
    let Ok(s) = call(&socket, &json!({ "v": PROTOCOL, "op": "status" })) else {
        if a.has("json") {
            return ctx.say(json!({ "running": false, "socket": socket }).to_string());
        }
        return ctx.say(format!("signer: not running at {}", socket.display()));
    };
    if a.has("json") {
        let mut s = s;
        if let Some(o) = s.as_object_mut() {
            o.remove("ok");
            o.insert("running".into(), json!(true));
        }
        return ctx.say(s.to_string());
    }
    let text = |v: &Json, k: &str| v.get(k).and_then(Json::as_str).unwrap_or("").to_string();
    let num = |v: &Json, k: &str| v.get(k).and_then(Json::as_u64).unwrap_or(0);
    let list = |v: &Json, k: &str| {
        v.get(k)
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    };
    let mut lines = vec![format!(
        "signer: running at {}, pid {}; {} signed, {} refused",
        text(&s, "socket"),
        num(&s, "pid"),
        num(&s, "signed"),
        num(&s, "refused")
    )];
    for k in s.get("keys").and_then(Json::as_array).into_iter().flatten() {
        lines.push(format!(
            "  key {} {} ({})",
            text(k, "name"),
            text(k, "public"),
            text(k, "held")
        ));
        lines.push(format!("    ledgers {}", list(k, "ledgers")));
        lines.push(format!("    allow   {}", list(k, "allow")));
        if !list(k, "confirm").is_empty() {
            lines.push(format!("    confirm {}", list(k, "confirm")));
        }
        if k.get("peer").and_then(Json::as_bool) == Some(true) {
            lines.push("    peer handshakes for its ledgers".into());
        }
    }
    for r in s
        .get("recent")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(r) = r.as_str() {
            lines.push(format!("  {r}"));
        }
    }
    ctx.say(lines.join("\n"))
}

fn stop(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["config"])?;
    let socket = socket_of(ctx, &a)?;
    if call(&socket, &json!({ "v": PROTOCOL, "op": "stop" })).is_err() {
        return ctx.say(format!("signer: not running at {}", socket.display()));
    }
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if !socket.exists() {
            return ctx.say("signer: stopped");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(Error::new("asked the signer to stop; it hasn't yet"))
}

#[cfg(not(unix))]
fn serve(_ctx: &mut Ctx, _a: Args) -> Result<()> {
    Err(Error::new(
        "the signer listens on a Unix socket, which this system lacks",
    ))
}

#[cfg(unix)]
fn serve(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["config", "socket"])?;
    let mut config = Config::load(&ctx.env, a.opt("config"))?;
    if let Some(s) = a.opt("socket") {
        config.socket = socket_path(&ctx.env, Some(s))?;
    }
    unix::serve(ctx, config)
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::mpsc;

    /// The signer, as its connections share it.
    struct Shared {
        keys: Vec<Held>,
        confirm: Option<Confirm>,
        socket: PathBuf,
        stop: AtomicBool,
        signed: AtomicU64,
        refused: AtomicU64,
        open: AtomicUsize,
        recent: Mutex<VecDeque<String>>,
        log: Mutex<mpsc::Sender<String>>,
    }

    impl Shared {
        fn note(&self, line: String) {
            if let Ok(mut r) = self.recent.lock() {
                if r.len() >= RECENT {
                    r.pop_front();
                }
                r.push_back(line.clone());
            }
            if let Ok(l) = self.log.lock() {
                let _ = l.send(line);
            }
        }

        fn key(&self, name: Option<&str>) -> Result<&Held> {
            let names = || {
                self.keys
                    .iter()
                    .map(|k| k.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let found =
                match name {
                    Some(n) => self.keys.iter().find(|k| k.name == n),
                    None => self.keys.iter().find(|k| k.name == "default").or(
                        match self.keys.as_slice() {
                            [only] => Some(only),
                            _ => None,
                        },
                    ),
                };
            found.ok_or_else(|| match name {
                Some(n) => Error::new(format!(
                    "the signer holds no key `{n}`; it holds {}",
                    names()
                )),
                None => Error::new(format!(
                    "the signer holds several keys ({}): name one with --key",
                    names()
                )),
            })
        }

        fn answer(&self, req: &Json) -> Result<Json> {
            if req.get("v").and_then(Json::as_u64) != Some(PROTOCOL) {
                return Err(Error::new(format!(
                    "this signer speaks version {PROTOCOL} of its protocol"
                )));
            }
            let s = |k: &str| req.get(k).and_then(Json::as_str);
            match s("op").unwrap_or_default() {
                "public" => {
                    let k = self.key(s("key"))?;
                    Ok(json!({ "ok": true, "key": k.name, "public": k.public }))
                }
                "sign" => {
                    let k = self.key(Some(s("key").unwrap_or_default()))?;
                    let purpose = s("purpose").unwrap_or_default();
                    let bytes = hex::decode(s("bytes").unwrap_or_default())
                        .ok_or_else(|| Error::new("`bytes` are hex"))?;
                    let sig = self.sign(k, purpose, &bytes)?;
                    Ok(json!({ "ok": true, "sig": hex::encode(&sig) }))
                }
                "status" => Ok(self.status()),
                // Stops once the answer is written (see `handle`).
                "stop" => Ok(json!({ "ok": true })),
                other => Err(Error::new(format!("no op `{other}`"))),
            }
        }

        fn sign(&self, k: &Held, purpose: &str, bytes: &[u8]) -> Result<kernel::Signature> {
            let (what, result) = if purpose == EVENT {
                let what = Event::read(bytes)
                    .map_or_else(|| "bytes that aren't an event".to_string(), |e| subject(&e));
                let r = k.judge_event(bytes).and_then(|ask| {
                    match (&ask, &self.confirm) {
                        (None, _) => Ok(()),
                        (Some(ask), Some(c)) => c.ask(k, ask),
                        (Some(_), None) => Err(Error::new("no confirm_command")),
                    }?;
                    k.holder.sign_event(bytes)
                });
                (what, r)
            } else if purpose == peer::PURPOSE {
                let r = k
                    .judge_handshake(bytes)
                    .and_then(|()| k.holder.sign_for(purpose, bytes));
                ("a peer handshake".to_string(), r)
            } else {
                (
                    format!("bytes for {purpose}"),
                    Err(Error::new(
                        "the signer signs events and peer handshakes, nothing else",
                    )),
                )
            };
            match &result {
                Ok(_) => {
                    self.signed.fetch_add(1, Ordering::SeqCst);
                    self.note(format!("signed {what} as {}", k.name));
                }
                Err(e) => {
                    self.refused.fetch_add(1, Ordering::SeqCst);
                    self.note(format!("refused {what} for {}: {e}", k.name));
                }
            }
            result
        }

        fn status(&self) -> Json {
            let keys: Vec<Json> = self
                .keys
                .iter()
                .map(|k| {
                    json!({
                        "name": k.name, "public": k.public, "held": k.source,
                        "ledgers": k.policy.ledgers, "allow": k.policy.allow,
                        "confirm": k.policy.confirm, "peer": k.policy.peer,
                    })
                })
                .collect();
            let recent: Vec<String> = self
                .recent
                .lock()
                .map(|r| r.iter().cloned().collect())
                .unwrap_or_default();
            json!({
                "ok": true, "socket": self.socket, "pid": std::process::id(), "keys": keys,
                "signed": self.signed.load(Ordering::SeqCst),
                "refused": self.refused.load(Ordering::SeqCst),
                "recent": recent,
            })
        }
    }

    /// Which user is at the other end of a connection, as the OS says.
    fn peer_uid(rt: &tokio::runtime::Runtime, s: UnixStream) -> std::io::Result<(u32, UnixStream)> {
        let _in = rt.enter();
        s.set_nonblocking(true)?;
        let t = tokio::net::UnixStream::from_std(s)?;
        let uid = t.peer_cred()?.uid();
        let s = t.into_std()?;
        s.set_nonblocking(false)?;
        Ok((uid, s))
    }

    /// The signer's directory: made 0700 if new, and refused if anyone else may open it or it isn't
    /// this user's.
    fn prepare(dir: &Path, uid: u32) -> Result<()> {
        if !dir.exists() {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
        }
        let m = std::fs::symlink_metadata(dir)?;
        if !m.is_dir() {
            return Err(Error::new(format!("{} isn't a directory", dir.display())));
        }
        if m.uid() != uid {
            return Err(Error::new(format!(
                "{} belongs to another user; the signer's directory must be its own",
                dir.display()
            )));
        }
        if m.mode() & 0o077 != 0 {
            return Err(Error::new(format!(
                "{} may be opened by others (mode {:o}): `chmod 700` it",
                dir.display(),
                m.mode() & 0o777
            )));
        }
        Ok(())
    }

    fn bind(socket: &Path) -> Result<UnixListener> {
        if let Ok(m) = std::fs::symlink_metadata(socket) {
            if !m.file_type().is_socket() {
                return Err(Error::new(format!(
                    "{} exists and isn't a socket",
                    socket.display()
                )));
            }
            if UnixStream::connect(socket).is_ok() {
                return Err(Error::new(format!(
                    "a signer already listens at {}; `ratchet signer stop` first",
                    socket.display()
                )));
            }
            std::fs::remove_file(socket)?;
        }
        let l = UnixListener::bind(socket)
            .map_err(|e| Error::new(format!("can't listen at {}: {e}", socket.display())))?;
        std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600))?;
        Ok(l)
    }

    fn handle(shared: &Shared, stream: &UnixStream) -> Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let mut line = String::new();
        BufReader::new(stream.take(REQUEST_LIMIT)).read_line(&mut line)?;
        let req = serde_json::from_str::<Json>(line.trim())
            .map_err(|_| Error::new("a request is one line of JSON"));
        let stopping = req.as_ref().is_ok_and(|r| {
            r.get("op").and_then(Json::as_str) == Some("stop")
                && r.get("v").and_then(Json::as_u64) == Some(PROTOCOL)
        });
        let answer = req
            .and_then(|req| shared.answer(&req))
            .unwrap_or_else(|e| json!({ "ok": false, "error": e.0 }));
        let mut out = answer.to_string();
        out.push('\n');
        (&*stream).write_all(out.as_bytes())?;
        if stopping {
            shared.stop.store(true, Ordering::SeqCst);
        }
        Ok(())
    }

    pub(super) fn serve(ctx: &mut Ctx, config: Config) -> Result<()> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()?;
        let (me, _other) = UnixStream::pair()?;
        let (uid, _) = peer_uid(&rt, me)?;
        let dir = config
            .socket
            .parent()
            .ok_or_else(|| Error::new("a socket's path has a directory"))?;
        prepare(dir, uid)?;
        let mut stdin = if config
            .keys
            .iter()
            .any(|(_, s, _)| matches!(s, Source::Stdin))
        {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            Some(text)
        } else {
            None
        };
        let mut held = Vec::new();
        for (name, source, policy) in config.keys {
            let holder = source.open(&name, &mut stdin)?;
            held.push(Held {
                public: holder.public_text()?,
                source: format!("{}, {}", holder.held(), source.describe()),
                name,
                holder,
                policy,
            });
        }
        let listener = bind(&config.socket)?;
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            keys: held,
            confirm: config.confirm.map(|(argv, timeout)| Confirm {
                argv,
                timeout,
                busy: Mutex::new(()),
                granted: Mutex::new(BTreeMap::new()),
            }),
            socket: config.socket.clone(),
            stop: AtomicBool::new(false),
            signed: AtomicU64::new(0),
            refused: AtomicU64::new(0),
            open: AtomicUsize::new(0),
            recent: Mutex::new(VecDeque::new()),
            log: Mutex::new(tx),
        });
        ctx.say(format!(
            "signer: listening at {}, pid {}",
            config.socket.display(),
            std::process::id()
        ))?;
        for k in &shared.keys {
            ctx.say(format!("  key {} {} ({})", k.name, k.public, k.source))?;
        }
        let result = accept(ctx, &rt, &listener, &shared, uid, &rx);
        let _ = std::fs::remove_file(&config.socket);
        for line in rx.try_iter() {
            ctx.say(&line)?;
        }
        ctx.say("signer: stopping")?;
        result
    }

    fn accept(
        ctx: &mut Ctx,
        rt: &tokio::runtime::Runtime,
        listener: &UnixListener,
        shared: &Arc<Shared>,
        uid: u32,
        rx: &mpsc::Receiver<String>,
    ) -> Result<()> {
        // Polled, so what was signed and refused is printed as it happens.
        listener.set_nonblocking(true)?;
        loop {
            for line in rx.try_iter() {
                ctx.say(&line)?;
            }
            if shared.stop.load(Ordering::SeqCst) {
                return Ok(());
            }
            let stream = match listener.accept() {
                Ok((s, _)) => s,
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
            };
            let stream = match peer_uid(rt, stream) {
                Ok((peer, s)) if peer == uid => s,
                Ok((peer, _)) => {
                    shared.note(format!("refused a connection from user {peer}"));
                    continue;
                }
                Err(_) => continue,
            };
            if shared.open.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS {
                shared.open.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let shared = shared.clone();
            std::thread::spawn(move || {
                let _ = handle(&shared, &stream);
                shared.open.fetch_sub(1, Ordering::SeqCst);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn patterns() {
        assert!(matches("*", "ruling/approve"));
        assert!(matches("ruling", "ruling/approve"));
        assert!(matches("ruling/approve", "ruling/approve"));
        assert!(!matches("ruling/veto", "ruling/approve"));
        assert!(!matches("rul", "ruling/approve"));
        assert!(matches("flow.*", "flow.intent"));
        assert!(!matches("evidence", "evidenced"));
        assert!(matches("proposal/charter", "proposal/charter"));
        assert!(!matches("proposal/main", "proposal/charter"));
    }

    #[test]
    fn the_handshake_purpose_is_the_daemons() {
        assert_eq!(peer::PURPOSE, "application/vnd.ratchet.peer-hello.v4+text");
    }
}
