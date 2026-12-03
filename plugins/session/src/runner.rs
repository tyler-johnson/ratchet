//! `ratchet session run`: drives one work item's role through each of its agents in turn, from room
//! on this machine to teardown, and exits 0 when every pass was ready, `[session] held_exit` (76) when
//! one is held for a person, or 1 when one failed. `ratchet work run` records those as `done`, `held`
//! and `failed`.
//!
//! A pass, for each agent the role names (a second agent is a second opinion, run after the first):
//!
//! 1. **Room.** Waits until this machine has a session (or a hosted place) and a worktree free.
//! 2. **The agent.** Its `check`: one not ready is held; one whose limits are spent waits on the gate
//!    `agent:<name>`.
//! 3. **The worktree, and what the session can't edit.** The role's settings and charter files are
//!    rendered into the session's own directory, read-only, outside the worktree.
//! 4. **Launch.** A local agent's `launch` gives an argv, run as `ratchet mux run --label <session>
//!    --cwd <worktree> -- <argv>`; a hosted agent's gives a handle and a URL.
//! 5. **Watch.** Reports (`ratchet session report`), the agent's `status` where it gives one, and
//!    otherwise how long the session's screen has been still:
//!    - no `started` within `grace` seconds: the prompt is typed again, `resend` times, then the
//!      session is stopped and counts as stopped;
//!    - stopped without `ready`: started again with the agent's `resume` and the `continue` prompt,
//!      up to `max_restarts`, then held;
//!    - `[session.stuck] after` seconds with no progress (0 turns it off): the `nudge` prompt,
//!      `nudges` times, then `then` (`hold` or `restart`);
//!    - `blocked`: the question goes out through the ask channel; the answer is typed in (or the
//!      agent started again with it), with the `answer` prompt;
//!    - `deferred <gate>`: the session is stopped, and started again with the `gate` prompt when the
//!      gate opens.
//! 6. **Teardown.** The session closed, and, unless that would lose work (changes in the worktree, or
//!    commits its push ref doesn't hold), the cleanup commands run and the worktree goes. Otherwise
//!    the pass is held: recorded, kept, and released by `ratchet session release`.

use crate::agent::{Agent, Status, usage_line};
use crate::ask::Channel;
use crate::config::{Config, Role, Tree};
use crate::record::{Record, reserve};
use crate::values::{Values, of_item, render, word};
use crate::{machine, now_ms, repo, s, state_dir, worktree, write_atomic, write_read_only};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How a pass ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Ready, and torn down.
    Ready,
    /// Held for a person, with why.
    Held(String),
    /// Failed, with why.
    Failed(String),
}

fn held_exit(cfg: &Config) -> u64 {
    cfg.num("held_exit", 76).min(255)
}

/// The values a run is given: the work item's, then `name=value` arguments.
fn work_item(p: &Plugin, opts: &BTreeMap<String, String>) -> Json {
    let mut item = p
        .var("RATCHET_WORK_ITEM")
        .and_then(|t| serde_json::from_str::<Json>(t).ok())
        .unwrap_or_else(|| json!({}));
    for k in ["item", "action", "target", "claim"] {
        if let Some(v) = opts.get(k) {
            crate::put(&mut item, k, json!(v));
        }
    }
    if s(&item, "/claim").is_empty()
        && let Some(c) = p.var("RATCHET_WORK_CLAIM")
    {
        crate::put(&mut item, "claim", json!(c));
    }
    item
}

/// `session run [--role R] [--item KEY] [--action A] [name=value...]`.
pub fn run(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &[]);
    let cfg = Config::load(p)?;
    let work = work_item(p, &opts);
    let mut values = of_item(&work);
    for set in &pos {
        if let Some((k, v)) = set.split_once('=') {
            values.insert(k.to_string(), v.to_string());
        }
    }
    let action = s(&work, "/action").to_string();
    let role_name = opts
        .get("role")
        .cloned()
        .or_else(|| cfg.role_of_action(&action))
        .ok_or_else(|| {
            Error::new(format!(
                "no role for `{action}`: pass --role, or map it in [session.actions]"
            ))
        })?;
    let role = cfg.role(&role_name);
    let agents = role.agents();
    if agents.is_empty() {
        let why = format!("no agent does the {role_name} role here: a person does it");
        let id = new_id(
            &role_name,
            values.get("item").map_or("", String::as_str),
            "person",
        );
        let mut rec = new_record(p, &cfg, &id, &role_name, "", false, &work, &values)?;
        std::fs::create_dir_all(&rec.dir)?;
        hold(p, &mut rec, &why)?;
        return Ok(json!({ "exit_status": held_exit(&cfg), "outcome": "held", "why": why }));
    }
    let total = agents.len();
    for (n, name) in agents.iter().enumerate() {
        let outcome = pass(p, &cfg, &role, name, &work, values.clone(), n + 1, total)?;
        match outcome {
            Outcome::Ready => {}
            Outcome::Held(why) => {
                return Ok(
                    json!({ "exit_status": held_exit(&cfg), "outcome": "held", "why": why }),
                );
            }
            Outcome::Failed(why) => {
                return Ok(json!({ "exit_status": 1, "outcome": "failed", "why": why }));
            }
        }
    }
    Ok(json!({ "exit_status": 0, "outcome": "ready", "passes": total }))
}

/// A session's id: its role, its item, and four hex digits of its own.
fn new_id(role: &str, item: &str, agent: &str) -> String {
    let salt = client::hmac::content_digest(
        format!("{}-{}-{agent}-{item}", now_ms(), std::process::id()).as_bytes(),
    );
    let tail: String = salt.chars().skip(7).take(4).collect();
    format!("{}-{}-{tail}", word(role, 20), word(item, 60))
}

#[allow(clippy::too_many_arguments, reason = "a record's fields")]
fn new_record(
    p: &Plugin,
    cfg: &Config,
    id: &str,
    role: &str,
    agent: &str,
    hosted: bool,
    work: &Json,
    values: &Values,
) -> Result<Record> {
    Ok(Record {
        dir: state_dir(p)?.join(id),
        data: json!({
            "id": id, "role": role, "agent": agent, "kind": if hosted { "hosted" } else { "local" },
            "item": work, "machine": machine(p, cfg), "state": "starting", "started": now_ms(),
            "values": values, "restarts": 0, "worktree": null,
        }),
    })
}

/// Holds a session: records why, and says how it is released.
fn hold(p: &mut Plugin, rec: &mut Record, why: &str) -> Result<()> {
    rec.set("hold", json!({ "why": why, "since": now_ms() }));
    rec.to("held")?;
    p.say(format!(
        "session {}: held: {why}; `ratchet session release {}` lets it go",
        rec.id(),
        rec.id()
    ))?;
    Ok(())
}

fn resolve_path(p: &Plugin, given: &str) -> Result<PathBuf> {
    let path = if let Some(rest) = given.strip_prefix("~/") {
        PathBuf::from(p.var("HOME").unwrap_or("")).join(rest)
    } else if Path::new(given).is_absolute() {
        PathBuf::from(given)
    } else {
        repo(p)?.join(given)
    };
    if !path.is_file() {
        return Err(Error::new(format!("no file {}", path.display())));
    }
    Ok(path)
}

/// The role's prompt: `prompt_file`, else `prompt`, else one that says how to report.
fn prompt_text(p: &Plugin, role: &Role, values: &Values) -> Result<String> {
    let template = if let Some(f) = role.path("prompt_file") {
        std::fs::read_to_string(resolve_path(p, &f)?)?
    } else if let Some(t) = role.path("prompt") {
        t
    } else if role.attended() {
        let context = if values.contains_key("context_md") {
            " What it waits on is in {context_md} ({context} as JSON): go through it with them. Write              the answers you settle together to {output}, as it says; nothing is signed until they run              `ratchet answer --apply`, by their own key."
        } else {
            ""
        };
        format!(
            "A person works in this session with you, as the {{role}} on {{item}}, in {{worktree}}.{context}"
        )
    } else {
        let push = if role.pushes() {
            " and pushed with `{push}`"
        } else {
            ""
        };
        let memory = if values.contains_key("memory") {
            " Earlier rounds of this work, their findings and what was tried before are in {memory}: \
             read it first, and don't repeat what failed."
        } else {
            ""
        };
        format!(
            "You are working unattended as the {{role}} on {{item}}, in {{worktree}}.{memory} Report \
             `ratchet session report started` first. When the work is done{push}, report `ratchet \
             session report ready`. If a person must decide something, report `ratchet session report \
             blocked \"<your question>\"` and wait for the answer. If you must wait for a resource, \
             report `ratchet session report deferred <gate>` and stop."
        )
    };
    // A step of a pipeline (`ratchet-pipeline`) gives its task as a value: it follows the role's
    // prompt, unless the prompt places it itself.
    let template = match values.get("task") {
        Some(t) if !t.is_empty() && !template.contains("{task}") => {
            format!("{template}\n\n{{task}}")
        }
        _ => template,
    };
    Ok(render(&template, values).trim().to_string())
}

/// Renders a role's file into the session's directory, read-only. Gives its path.
fn render_file(
    p: &Plugin,
    role: &Role,
    key: &str,
    dir: &Path,
    values: &Values,
) -> Result<Option<String>> {
    let Some(given) = role.path(key) else {
        return Ok(None);
    };
    let src = resolve_path(p, &given)?;
    let text = render(&std::fs::read_to_string(&src)?, values);
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map_or(String::new(), |e| format!(".{e}"));
    let out = dir.join(format!("{key}{ext}"));
    write_read_only(&out, &text)?;
    Ok(Some(out.to_string_lossy().into_owned()))
}

#[allow(clippy::too_many_arguments, reason = "one pass's inputs")]
fn pass(
    p: &mut Plugin,
    cfg: &Config,
    role: &Role,
    name: &str,
    work: &Json,
    mut values: Values,
    n: usize,
    total: usize,
) -> Result<Outcome> {
    let agent = Agent::open(p, name)?;
    let item = values.get("item").cloned().unwrap_or_default();
    let id = new_id(&role.name, &item, name);
    let mut rec = new_record(p, cfg, &id, &role.name, name, agent.hosted(), work, &values)?;
    rec.set("pass", json!([n, total]));
    let needs_tree = !agent.hosted() && role.tree()? != Tree::None;
    let lock = wait_for_room(p, cfg, &mut rec, needs_tree)?;
    p.say(format!(
        "session {id}: {} on {} by {name}{}",
        role.name,
        item,
        if total > 1 {
            format!(" (pass {n} of {total})")
        } else {
            String::new()
        }
    ))?;
    // The machine's resources the role's sessions hold while they run (`ratchet-gate`).
    match crate::resources::take(p, cfg, &crate::resources::of(cfg, role), &id) {
        Ok(Some(held)) => {
            rec.set("resources", json!(held.tokens));
            rec.set("resource_env", json!(held.env));
            rec.save()?;
        }
        Ok(None) => {}
        Err(e) => {
            hold(p, &mut rec, &e.0)?;
            return Ok(Outcome::Held(e.0));
        }
    }
    let machine = machine(p, cfg);
    for (k, v) in [
        ("role", role.name.clone()),
        ("agent", name.to_string()),
        ("session", id.clone()),
        ("machine", machine),
        ("run_dir", rec.dir.to_string_lossy().into_owned()),
    ] {
        values.insert(k.into(), v);
    }
    let wt = if agent.hosted() {
        values.insert("repo".into(), repo(p)?.to_string_lossy().into_owned());
        None
    } else {
        match worktree::make(p, cfg, role, &id, &mut values) {
            Ok(w) => w,
            Err(e) => {
                hold(p, &mut rec, &format!("couldn't make the worktree: {e}"))?;
                return Ok(Outcome::Held(e.0));
            }
        }
    };
    rec.set("worktree", wt.clone().unwrap_or(Json::Null));
    rec.save()?;
    if crate::rounds::memory_on(role) {
        match crate::rounds::render(p, &values, &rec.dir) {
            Ok(path) => {
                values.insert("memory".into(), path);
            }
            Err(e) => p.say(format!("session {id}: no memory of earlier rounds: {e}"))?,
        }
    }
    let files = (|| -> Result<(Option<String>, Option<String>, String)> {
        let settings = render_file(p, role, "settings", &rec.dir, &values)?;
        let charter = render_file(p, role, "charter", &rec.dir, &values)?;
        if let Some(sp) = &settings {
            values.insert("settings".into(), sp.clone());
        }
        if let Some(cp) = &charter {
            values.insert("charter".into(), cp.clone());
        }
        let prompt = prompt_text(p, role, &values)?;
        Ok((settings, charter, prompt))
    })();
    let (settings, charter, prompt) = match files {
        Ok(f) => f,
        Err(e) => {
            hold(
                p,
                &mut rec,
                &format!("couldn't render the session's files: {e}"),
            )?;
            return Ok(Outcome::Held(e.0));
        }
    };
    let prompt_file = rec.dir.join("prompt.txt");
    write_read_only(&prompt_file, &prompt)?;
    values.insert("prompt".into(), prompt.clone());
    rec.set("values", json!(values));
    rec.set(
        "files",
        json!({ "settings": settings, "charter": charter, "prompt": prompt_file.to_string_lossy() }),
    );
    rec.save()?;
    let mut d = Drive::new(cfg, role, &agent, rec, lock);
    // An agent that isn't ready is held; one whose limits are spent waits on its gate.
    let check = agent.check(p)?;
    let first = if check.get("ok").and_then(Json::as_bool) == Some(true)
        && check.pointer("/limits/exhausted").and_then(Json::as_bool) != Some(true)
    {
        Phase::Start
    } else if check.pointer("/limits/exhausted").and_then(Json::as_bool) == Some(true) {
        d.gate = Some(format!("agent:{name}"));
        d.fresh = true;
        d.rec.set("gate", json!(d.gate));
        d.rec.to("deferred")?;
        p.say(format!(
            "session {id}: {name} has spent its limits{}; waits on the gate agent:{name}",
            check
                .pointer("/limits/resets")
                .and_then(Json::as_str)
                .map(|r| format!(" (they reset {r})"))
                .unwrap_or_default()
        ))?;
        Phase::Deferred
    } else {
        Phase::Held(format!(
            "agent {name} isn't ready: {}",
            check
                .get("why")
                .and_then(Json::as_str)
                .unwrap_or("its check failed")
        ))
    };
    d.go(p, first)
}

fn wait_for_room(p: &mut Plugin, cfg: &Config, rec: &mut Record, needs_tree: bool) -> Result<File> {
    let mut said: Option<Instant> = None;
    loop {
        match reserve(p, cfg, rec, needs_tree)? {
            Ok(lock) => return Ok(lock),
            Err(why) => {
                if said.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
                    p.say(format!("session: waits for room: {why}"))?;
                    said = Some(Instant::now());
                }
                std::thread::sleep(Duration::from_millis(cfg.num("poll_ms", 1000).max(50)));
            }
        }
    }
}

/// Where a driven session is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    /// To launch.
    Start,
    /// Working.
    Running,
    /// Waiting on an answer.
    Blocked,
    /// Stopped until a gate opens.
    Deferred,
    /// Reported ready.
    Ready,
    /// To be held.
    Held(String),
    /// Failed.
    Failed(String),
}

/// A session being driven.
struct Drive<'a> {
    cfg: &'a Config,
    role: &'a Role,
    agent: &'a Agent,
    rec: Record,
    _lock: File,
    child: Option<Child>,
    offset: usize,
    started: bool,
    attempt: Instant,
    resends: u64,
    restarts: u64,
    nudges: u64,
    question: Option<(Channel, Json)>,
    gate: Option<String>,
    /// Whether the next start is a launch rather than a resume: nothing was started yet.
    fresh: bool,
    asked: Instant,
    gated: Instant,
    looked: Instant,
    stuck_since: Option<Instant>,
    said: Instant,
    began: Instant,
    /// When a pause was last looked for.
    paused_look: Instant,
}

fn secs(cfg: &Config, key: &str, default: u64) -> Duration {
    Duration::from_secs(cfg.num(key, default))
}

/// Kills a `mux run` and everything in its process group (it was started as the group's leader): the
/// core and the `ratchet-mux` plugin under it, whose lock on the label ends with it.
fn reap(child: &mut Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

impl<'a> Drive<'a> {
    fn new(cfg: &'a Config, role: &'a Role, agent: &'a Agent, rec: Record, lock: File) -> Self {
        let long_ago = Instant::now()
            .checked_sub(Duration::from_secs(3600))
            .unwrap_or_else(Instant::now);
        let question = rec.data.get("question").filter(|q| !q.is_null()).map(|q| {
            (
                Channel::named(s(q, "/channel")),
                q.get("handle").cloned().unwrap_or(Json::Null),
            )
        });
        let gate = rec
            .data
            .get("gate")
            .and_then(Json::as_str)
            .map(str::to_string);
        let restarts = rec.data.get("restarts").and_then(Json::as_u64).unwrap_or(0);
        let offset = std::fs::metadata(rec.dir.join("reports.jsonl"))
            .map_or(0, |m| usize::try_from(m.len()).unwrap_or(0));
        Drive {
            cfg,
            role,
            agent,
            rec,
            _lock: lock,
            child: None,
            offset,
            started: false,
            attempt: Instant::now(),
            resends: 0,
            restarts,
            nudges: 0,
            question,
            gate,
            fresh: false,
            asked: long_ago,
            gated: long_ago,
            looked: Instant::now(),
            stuck_since: None,
            said: Instant::now(),
            began: Instant::now(),
            paused_look: Instant::now(),
        }
    }

    fn id(&self) -> String {
        self.rec.id()
    }

    fn values(&self) -> Values {
        self.rec
            .data
            .get("values")
            .and_then(Json::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// What every agent method about this session is given.
    fn params(&self, prompt: &str) -> Json {
        let v = self.values();
        let get = |k: &str| v.get(k).cloned().unwrap_or_default();
        let wt = self.rec.data.get("worktree").cloned().unwrap_or(Json::Null);
        let cwd = if wt.is_null() {
            get("repo")
        } else {
            s(&wt, "/path").to_string()
        };
        json!({
            "session": self.id(), "role": self.role.name, "item": get("item"),
            "work": self.rec.data.get("item"), "values": v,
            "worktree": if wt.is_null() { Json::Null } else { json!(s(&wt, "/path")) },
            "branch": s(&wt, "/branch"), "cwd": cwd, "prompt": prompt,
            "prompt_file": s(&self.rec.data, "/files/prompt"),
            "settings": self.rec.data.pointer("/files/settings"),
            "charter": self.rec.data.pointer("/files/charter"),
            "memory": v.get("memory"),
            "env": self.session_env(), "run_dir": self.rec.dir.to_string_lossy(),
            "handle": self.rec.data.get("handle"),
        })
    }

    /// The environment a session's agent gets, beyond the plugin's own: which session it is, and the
    /// role's `env`.
    fn session_env(&self) -> BTreeMap<String, String> {
        let mut env = self.role.env();
        if let Some(o) = self.rec.data.get("resource_env").and_then(Json::as_object) {
            for (k, v) in o {
                if let Some(v) = v.as_str() {
                    env.insert(k.clone(), v.to_string());
                }
            }
        }
        env.insert("RATCHET_SESSION".into(), self.id());
        env.insert(
            "RATCHET_SESSION_DIR".into(),
            self.rec.dir.to_string_lossy().into_owned(),
        );
        // A pipeline's step: where its input is, and where it writes its answer.
        let v = self.values();
        for (key, var) in [("input", "RATCHET_INPUT"), ("output", "RATCHET_OUTPUT")] {
            if let Some(path) = v.get(key).filter(|x| !x.is_empty()) {
                env.insert(var.into(), path.clone());
            }
        }
        env
    }

    fn ratchet(&self, p: &Plugin, args: &[&str]) -> Command {
        let argv = self.cfg.ratchet();
        let mut c = Command::new(argv.first().map_or("ratchet", String::as_str));
        c.args(argv.get(1..).unwrap_or_default())
            .args(args)
            .current_dir(repo(p).unwrap_or_default())
            .env_clear()
            .envs(&p.env)
            .stdin(Stdio::null());
        c
    }

    /// Runs `ratchet mux <args>` and gives what it printed, or why it failed.
    fn mux(&self, p: &Plugin, args: &[&str]) -> Result<String> {
        let mut all = vec!["mux"];
        all.extend_from_slice(args);
        let out = self
            .ratchet(p, &all)
            .output()
            .map_err(|e| Error::new(format!("can't run ratchet mux: {e}")))?;
        if !out.status.success() {
            return Err(Error::new(format!(
                "ratchet mux {}: {}{}",
                args.first().unwrap_or(&""),
                String::from_utf8_lossy(&out.stdout).trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn log(&self) -> Result<File> {
        Ok(std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.rec.dir.join("session.log"))?)
    }

    /// Starts the agent: its `launch` the first time, its `resume` after (or `launch` again, with the
    /// prompt given first, when it can't resume).
    fn start(&mut self, p: &mut Plugin, again: Option<String>) -> Result<()> {
        let base = s(&self.rec.data, "/values/prompt").to_string();
        let (method, prompt) = match &again {
            Some(text) if !self.fresh && self.agent.can("resume") => ("resume", text.clone()),
            Some(text) if !self.fresh => ("launch", format!("{base}\n\n{text}")),
            _ => ("launch", base),
        };
        self.fresh = false;
        let answer = self.agent.call(p, method, self.params(&prompt))?;
        self.started = false;
        self.resends = 0;
        self.nudges = 0;
        self.stuck_since = None;
        self.attempt = Instant::now();
        if self.agent.hosted() {
            let handle = answer.get("handle").cloned().unwrap_or(Json::Null);
            if handle.is_null() {
                return Err(Error::new(format!(
                    "hosted agent {} gave no handle",
                    self.agent.name
                )));
            }
            self.rec.set("handle", handle);
            if let Some(u) = answer.get("url").and_then(Json::as_str) {
                self.rec.set("url", json!(u));
                p.say(format!(
                    "session {}: {} works at {u}",
                    self.id(),
                    self.agent.name
                ))?;
            }
            self.rec.to("running")?;
            return Ok(());
        }
        let argv = crate::strs(answer.get("argv"));
        if argv.is_empty() {
            return Err(Error::new(format!(
                "agent {} gave no argv for `{method}`",
                self.agent.name
            )));
        }
        let extra: BTreeMap<String, String> = answer
            .get("env")
            .and_then(Json::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let id = self.id();
        let cwd = s(&self.params(""), "/cwd").to_string();
        let mut args: Vec<String> = ["mux", "run", "--label", &id, "--cwd", &cwd]
            .iter()
            .map(|a| (*a).to_string())
            .collect();
        if let Some(b) = self.cfg.str_opt("backend") {
            args.push("--backend".into());
            args.push(b);
        }
        args.push("--".into());
        args.extend(argv);
        // A label kept from an earlier start would refuse this one.
        let _ = self.mux(p, &["close", &id]);
        let log = self.log()?;
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut cmd = self.ratchet(p, &refs);
        // A process group of its own, so a stop that must kill it reaps the `ratchet-mux` plugin under
        // it too, which holds the label until it ends.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let child = cmd
            .envs(self.session_env())
            .envs(&extra)
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()
            .map_err(|e| Error::new(format!("can't run ratchet mux run: {e}")))?;
        self.child = Some(child);
        self.rec.set("open", json!(true));
        self.rec.to("running")?;
        Ok(())
    }

    /// Stops the session: closes the local one and waits for its `mux run`, or tells a hosted agent
    /// to stop where it can.
    fn stop(&mut self, p: &mut Plugin) -> Result<()> {
        if self.agent.hosted() {
            if self.agent.can("stop") && !self.rec.data.get("handle").is_none_or(Json::is_null) {
                let params = self.params("");
                let _ = self.agent.call(p, "stop", params);
            }
            return Ok(());
        }
        if let Some(mut child) = self.child.take() {
            let _ = self.mux(p, &["close", &self.id()]);
            let until = Instant::now();
            let wait = secs(self.cfg, "stop_wait", 30);
            while matches!(child.try_wait(), Ok(None)) {
                if until.elapsed() > wait {
                    // Its session is closed and its `mux run` hasn't ended (a multiplexer that hasn't
                    // said so yet): the whole group goes, the plugin holding the label with it, so
                    // the next start isn't refused as one already going.
                    reap(&mut child);
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = child.wait();
        }
        let _ = self.mux(p, &["close", &self.id()]);
        self.rec.set("open", json!(false));
        self.rec.save()
    }

    /// Types a line into the session, or prompts a hosted agent.
    fn send(&mut self, p: &mut Plugin, text: &str) -> Result<()> {
        if self.agent.hosted() {
            if !self.agent.can("prompt") {
                return Err(Error::new(format!(
                    "hosted agent {} can't be prompted",
                    self.agent.name
                )));
            }
            let mut params = self.params(text);
            crate::put(&mut params, "text", json!(text));
            self.agent.call(p, "prompt", params)?;
            return Ok(());
        }
        self.mux(p, &["send", &self.id(), "--", text]).map(|_| ())
    }

    fn reprompt(&mut self, p: &mut Plugin, name: &str, extra: &[(&str, &str)]) -> String {
        let mut v = self.values();
        for (k, x) in extra {
            v.insert((*k).to_string(), (*x).to_string());
        }
        let _ = p;
        render(&self.cfg.prompt(name), &v)
    }

    /// The agent stopped without reporting ready: start it again, or hold once it has stopped too often.
    fn stopped(&mut self, p: &mut Plugin) -> Result<Phase> {
        self.restarts += 1;
        self.rec.set("restarts", json!(self.restarts));
        let max = self.cfg.num("max_restarts", 2);
        if self.restarts > max {
            return Ok(Phase::Held(format!(
                "the agent stopped {} time(s) without reporting ready",
                self.restarts
            )));
        }
        p.say(format!(
            "session {}: stopped without reporting ready; starting it again ({} of {max})",
            self.id(),
            self.restarts
        ))?;
        let text = self.reprompt(p, "continue", &[]);
        self.start(p, Some(text))?;
        Ok(Phase::Running)
    }

    fn ask_channel(&self) -> Channel {
        let name = self
            .role
            .path("ask")
            .or_else(|| self.cfg.str_opt("ask"))
            .unwrap_or_else(|| "ledger".into());
        Channel::named(&name)
    }

    fn on_report(&mut self, p: &mut Plugin, r: &Json, phase: Phase) -> Result<Phase> {
        let text = s(r, "/text").to_string();
        Ok(match s(r, "/what") {
            "started" => {
                self.started = true;
                if phase == Phase::Running && self.rec.state() != "running" {
                    self.rec.to("running")?;
                }
                phase
            }
            "ready" => {
                self.rec.set("summary", json!(text));
                if !s(r, "/head").is_empty() {
                    self.rec.set("head", json!(s(r, "/head")));
                }
                self.self_check(p, r)?
            }
            "blocked" if phase != Phase::Blocked => {
                let ch = self.ask_channel();
                let v = self.values();
                let params = json!({
                    "session": self.id(), "item": s(&self.rec.data, "/item/item"),
                    "issue": v.get("issue"), "role": self.role.name,
                    "machine": s(&self.rec.data, "/machine"), "question": text,
                });
                let handle = ch.post(p, &params)?;
                self.rec.set(
                    "question",
                    json!({ "channel": ch.name(), "handle": handle, "text": text }),
                );
                self.rec.to("blocked")?;
                let how = if ch == Channel::Ledger {
                    format!(
                        "; answer with `ratchet answer {} <text>`",
                        s(&handle, "/id").get(..10).unwrap_or("")
                    )
                } else {
                    format!(" through {}", ch.name())
                };
                p.say(format!("session {} asks: {text}{how}", self.id()))?;
                self.question = Some((ch, handle));
                self.asked = Instant::now();
                Phase::Blocked
            }
            "answered" => {
                if let Some((ch, handle)) = self.question.take() {
                    ch.answered(p, &handle, &text)?;
                }
                self.rec.set("question", Json::Null);
                self.rec.to("running")?;
                Phase::Running
            }
            "deferred" => {
                let gate = s(r, "/gate").to_string();
                p.say(format!("session {}: waits on the gate {gate}", self.id()))?;
                self.gate = Some(gate.clone());
                self.rec.set("gate", json!(gate));
                self.rec.to("deferred")?;
                self.stop(p)?;
                self.gated = Instant::now();
                Phase::Deferred
            }
            _ => phase,
        })
    }

    /// A `ready` is taken once the checks its delta touches pass at the HEAD it pushed
    /// ([`crate::rounds`]); otherwise the session is told what failed, and held after too many tries.
    fn self_check(&mut self, p: &mut Plugin, r: &Json) -> Result<Phase> {
        let wt = self.rec.data.get("worktree").cloned().unwrap_or(Json::Null);
        if self.agent.hosted()
            || wt.is_null()
            || wt.get("push").and_then(Json::as_bool) != Some(true)
            || !crate::rounds::self_check_on(self.cfg, self.role)
        {
            return Ok(Phase::Ready);
        }
        let head = match s(r, "/head") {
            "" => worktree::head(p, &wt)?,
            h => h.to_string(),
        };
        if s(&self.rec.data, "/checked") == head {
            return Ok(Phase::Ready);
        }
        let status = p
            .ask("status", json!({ "revision": head }))
            .unwrap_or(Json::Null);
        let proposal = match s(&status, "/id") {
            "" => self.values().get("proposal").cloned().unwrap_or_default(),
            id => id.to_string(),
        };
        if proposal.is_empty() {
            p.say(format!(
                "session {}: no proposal for {}; nothing for the self-check to run",
                self.id(),
                head.get(..10).unwrap_or(&head)
            ))?;
            return Ok(Phase::Ready);
        }
        let commands = crate::rounds::commands(p, &proposal);
        let dir = PathBuf::from(s(&wt, "/path"));
        let failed = match crate::rounds::run(p, self.cfg, &dir, &commands) {
            Ok(f) => f,
            Err(e) => return Ok(Phase::Held(e.0)),
        };
        if failed.is_empty() {
            if !commands.is_empty() {
                p.say(format!(
                    "session {}: self-check passed ({} command(s))",
                    self.id(),
                    commands.len()
                ))?;
            }
            self.rec.set("checked", json!(head));
            return Ok(Phase::Ready);
        }
        let mut all = crate::strs(self.rec.data.get("self_check"));
        all.extend(failed.iter().cloned());
        self.rec.set("self_check", json!(all));
        let tries = self
            .rec
            .data
            .get("self_checks")
            .and_then(Json::as_u64)
            .unwrap_or(0)
            + 1;
        self.rec.set("self_checks", json!(tries));
        self.rec.save()?;
        let max = self.cfg.num_in("self_check", "max", 2);
        if tries > max {
            return Ok(Phase::Held(format!(
                "the self-check failed {tries} time(s): {}",
                failed.join("; ")
            )));
        }
        p.say(format!(
            "session {}: `ready` refused, {} check(s) fail; telling it ({tries} of {max})",
            self.id(),
            failed.len()
        ))?;
        let text = self.reprompt(
            p,
            "self_check",
            &[("failures", &failed.join("; ")), ("head", &head)],
        );
        if let Err(e) = self.send(p, &text) {
            return Ok(Phase::Held(format!(
                "couldn't tell the session its checks fail: {e}"
            )));
        }
        Ok(Phase::Running)
    }

    /// One look at a session: its reports, then whatever its phase waits on.
    fn tick(&mut self, p: &mut Plugin, mut phase: Phase) -> Result<Phase> {
        // A pause that says stop (`ratchet pause --stop`) stops the session where it is: it waits on
        // the gate `ops:pause`, and starts again with its agent's resume once no pause says stop. Looked
        // for before the reports, so a slow look never stands between a report and the exit after it.
        if phase == Phase::Running && self.paused_look.elapsed() >= secs(self.cfg, "pause_poll", 30)
        {
            self.paused_look = Instant::now();
            if crate::gate::pause_stops(p) {
                let r = json!({ "what": "deferred", "gate": crate::gate::PAUSE });
                return self.on_report(p, &r, phase);
            }
        }
        let (reports, off) = crate::report::since(&self.rec.dir, self.offset);
        self.offset = off;
        for r in reports {
            phase = self.on_report(p, &r, phase)?;
            if matches!(phase, Phase::Ready | Phase::Held(_) | Phase::Failed(_)) {
                return Ok(phase);
            }
        }
        match phase {
            Phase::Blocked => self.blocked(p),
            Phase::Deferred => self.deferred(p),
            Phase::Running if self.agent.hosted() => self.hosted(p),
            Phase::Running => self.local(p),
            other => Ok(other),
        }
    }

    fn blocked(&mut self, p: &mut Plugin) -> Result<Phase> {
        if self.agent.hosted() {
            // A hosted agent's own status says when it carries on, whoever answered it.
            let next = self.hosted(p)?;
            if next != Phase::Blocked {
                self.question = None;
                self.rec.set("question", Json::Null);
                return Ok(next);
            }
            if self.question.is_none() {
                return Ok(Phase::Blocked);
            }
        }
        if let Some(c) = &mut self.child
            && matches!(c.try_wait(), Ok(Some(_)))
        {
            self.child = None;
            self.rec.set("open", json!(false));
            self.rec.save()?;
        }
        if self.asked.elapsed() < secs(self.cfg, "answer_poll", 30) {
            return Ok(Phase::Blocked);
        }
        self.asked = Instant::now();
        let Some((ch, handle)) = self.question.clone() else {
            return Ok(Phase::Running);
        };
        let Some(answer) = ch.poll(p, &handle)? else {
            return Ok(Phase::Blocked);
        };
        p.say(format!(
            "session {}: got an answer; re-prompting",
            self.id()
        ))?;
        self.rec.set("answer", json!(answer));
        let asked = s(&self.rec.data, "/question/text").to_string();
        self.rec.set("answered_question", json!(asked));
        let text = self.reprompt(p, "answer", &[("answer", &answer)]);
        let alive = self.agent.hosted() || self.child.is_some();
        if alive {
            if let Err(e) = self.send(p, &text) {
                return Ok(Phase::Held(format!(
                    "couldn't give the session its answer: {e}"
                )));
            }
            self.rec.to("running")?;
        } else {
            self.start(p, Some(text))?;
        }
        Ok(Phase::Running)
    }

    fn deferred(&mut self, p: &mut Plugin) -> Result<Phase> {
        if self.gated.elapsed() < secs(self.cfg, "gate_poll", 60) {
            return Ok(Phase::Deferred);
        }
        self.gated = Instant::now();
        let Some(gate) = self.gate.clone() else {
            return Ok(Phase::Running);
        };
        if !crate::gate::open(p, self.cfg, &gate)? {
            return Ok(Phase::Deferred);
        }
        p.say(format!("session {}: the gate {gate} is open", self.id()))?;
        self.gate = None;
        self.rec.set("gate", Json::Null);
        let text = self.reprompt(p, "gate", &[("gate", &gate)]);
        self.start(p, Some(text))?;
        Ok(Phase::Running)
    }

    fn hosted(&mut self, p: &mut Plugin) -> Result<Phase> {
        if self.looked.elapsed() < secs(self.cfg, "status_poll", 15) {
            return Ok(if self.rec.state() == "blocked" {
                Phase::Blocked
            } else {
                Phase::Running
            });
        }
        self.looked = Instant::now();
        let params = self.params("");
        match self.agent.status(p, params)? {
            Status::Running => {
                self.started = true;
                if self.rec.state() != "running" {
                    self.rec.to("running")?;
                }
                Ok(Phase::Running)
            }
            Status::Waiting(q) => {
                if self.rec.state() == "blocked" {
                    return Ok(Phase::Blocked);
                }
                // Still waiting on the question it was just answered: it hasn't taken the answer yet.
                if q.is_some()
                    && q.as_deref()
                        == self
                            .rec
                            .data
                            .get("answered_question")
                            .and_then(Json::as_str)
                {
                    return Ok(Phase::Running);
                }
                match q {
                    // An agent that doesn't ask people itself: the runner carries its question.
                    Some(q) if !self.agent.can("asks") => {
                        let r = json!({ "what": "blocked", "text": q });
                        self.on_report(p, &r, Phase::Running)
                    }
                    _ => {
                        self.rec.to("blocked")?;
                        p.say(format!(
                            "session {}: {} waits on a person{}",
                            self.id(),
                            self.agent.name,
                            self.rec
                                .data
                                .get("url")
                                .and_then(Json::as_str)
                                .map(|u| format!(", at {u}"))
                                .unwrap_or_default()
                        ))?;
                        Ok(Phase::Blocked)
                    }
                }
            }
            Status::Done(result) => {
                self.rec.set("result", result);
                Ok(Phase::Ready)
            }
            Status::Failed(why) => {
                p.say(format!(
                    "session {}: {} failed: {why}",
                    self.id(),
                    self.agent.name
                ))?;
                self.stopped(p)
            }
            Status::Idle | Status::Unknown => Ok(Phase::Running),
        }
    }

    fn local(&mut self, p: &mut Plugin) -> Result<Phase> {
        let exited = match &mut self.child {
            Some(c) => matches!(c.try_wait(), Ok(Some(_)) | Err(_)),
            None => true,
        };
        if exited {
            self.child = None;
            self.rec.set("open", json!(false));
            let _ = self.mux(p, &["close", &self.id()]);
            // A report written just before it ended is read first.
            let (reports, off) = crate::report::since(&self.rec.dir, self.offset);
            self.offset = off;
            let mut phase = Phase::Running;
            for r in reports {
                phase = self.on_report(p, &r, phase)?;
            }
            if phase != Phase::Running {
                return Ok(phase);
            }
            // A person closing an attended session is done with it, not a failure to restart.
            if self.role.attended() {
                p.say(format!("session {}: closed by its person", self.id()))?;
                return Ok(Phase::Ready);
            }
            return self.stopped(p);
        }
        // An attended session has a person in it: nothing is typed again, nudged or stopped.
        if self.role.attended() {
            return Ok(Phase::Running);
        }
        let grace = secs(self.cfg, "grace", 120);
        if !self.started && self.attempt.elapsed() >= grace {
            if self.resends < self.cfg.num("resend", 1) {
                self.resends += 1;
                self.attempt = Instant::now();
                p.say(format!(
                    "session {}: no `started` within {} s; sending the prompt again",
                    self.id(),
                    grace.as_secs()
                ))?;
                let text = s(&self.rec.data, "/values/prompt").to_string();
                if let Err(e) = self.send(p, &text) {
                    // Not open yet, say: it isn't counted, and `mux run` itself gives up on a session
                    // that never starts.
                    self.resends -= 1;
                    p.say(format!("session {}: {e}", self.id()))?;
                }
                return Ok(Phase::Running);
            }
            p.say(format!(
                "session {}: never reported `started`; stopping it",
                self.id()
            ))?;
            self.stop(p)?;
            return self.stopped(p);
        }
        if self.started {
            return self.progress(p);
        }
        Ok(Phase::Running)
    }

    /// Whether a started session still makes progress: the agent's own status where it gives one,
    /// else how long the screen has been still.
    fn progress(&mut self, p: &mut Plugin) -> Result<Phase> {
        let after = self.cfg.num_in("stuck", "after", 1800);
        if after == 0
            || self.looked.elapsed() < Duration::from_secs(self.cfg.num_in("stuck", "poll", 30))
        {
            return Ok(Phase::Running);
        }
        self.looked = Instant::now();
        let params = self.params("");
        let still = match self.agent.status(p, params)? {
            Status::Running => {
                self.stuck_since = None;
                0
            }
            Status::Waiting(_) | Status::Idle => {
                let since = *self.stuck_since.get_or_insert_with(Instant::now);
                since.elapsed().as_secs()
            }
            Status::Failed(why) => {
                p.say(format!("session {}: the agent failed: {why}", self.id()))?;
                self.stop(p)?;
                return self.stopped(p);
            }
            Status::Done(_) | Status::Unknown => {
                let shown = self
                    .mux(p, &["show", &self.id(), "--json"])
                    .unwrap_or_default();
                shown
                    .lines()
                    .filter_map(|l| serde_json::from_str::<Json>(l).ok())
                    .find_map(|j| j.get("idle").and_then(Json::as_u64))
                    .unwrap_or(0)
            }
        };
        if still < after {
            return Ok(Phase::Running);
        }
        if self.nudges < self.cfg.num_in("stuck", "nudges", 1) {
            self.nudges += 1;
            self.stuck_since = None;
            p.say(format!(
                "session {}: no progress for {still} s; nudging it",
                self.id()
            ))?;
            let text = self.reprompt(p, "nudge", &[]);
            if let Err(e) = self.send(p, &text) {
                p.say(format!("session {}: {e}", self.id()))?;
            }
            return Ok(Phase::Running);
        }
        let then = self
            .cfg
            .raw
            .pointer("/stuck/then")
            .and_then(Json::as_str)
            .unwrap_or("hold")
            .to_string();
        self.stop(p)?;
        if then == "restart" {
            return self.stopped(p);
        }
        Ok(Phase::Held(format!("no progress for {still} s")))
    }

    /// Drives the session from a phase to its end, then tears it down.
    fn go(&mut self, p: &mut Plugin, first: Phase) -> Result<Outcome> {
        let mut phase = first;
        if phase == Phase::Start {
            if let Err(e) = self.start(p, None) {
                phase = Phase::Failed(format!("couldn't start the agent: {e}"));
            } else {
                phase = Phase::Running;
            }
        } else if phase == Phase::Running && self.child.is_none() && !self.agent.hosted() {
            // Driven again after its runner went away: the session is started again.
            let text = self.reprompt(p, "continue", &[]);
            self.start(p, Some(text))?;
        }
        let poll = Duration::from_millis(self.cfg.num("poll_ms", 1000).max(50));
        while matches!(phase, Phase::Running | Phase::Blocked | Phase::Deferred) {
            std::thread::sleep(poll);
            if self.said.elapsed() >= Duration::from_secs(60) {
                p.say(format!(
                    "session {}: {} ({} min)",
                    self.id(),
                    self.rec.state(),
                    self.began.elapsed().as_secs() / 60
                ))?;
                self.said = Instant::now();
            }
            phase = match self.tick(p, phase) {
                Ok(next) => next,
                Err(e) => Phase::Held(format!("the runner failed: {e}")),
            };
        }
        self.finish(p, phase)
    }

    fn finish(&mut self, p: &mut Plugin, phase: Phase) -> Result<Outcome> {
        self.stop(p)?;
        let tokens = crate::strs(self.rec.data.get("resources"));
        crate::resources::release(p, self.cfg, &tokens);
        self.rec.set("resources", Json::Null);
        let params = self.params("");
        if let Some(u) = self.agent.usage(p, params) {
            p.say(format!("session {}: {}", self.id(), usage_line(&u)))?;
            self.rec.set("usage", u);
        }
        let outcome = match phase {
            Phase::Ready => match self.take_result(p) {
                Ok(()) => Outcome::Ready,
                Err(e) => Outcome::Held(e.0),
            },
            Phase::Held(why) => Outcome::Held(why),
            Phase::Failed(why) => Outcome::Failed(why),
            _ => Outcome::Failed("the session ended in the middle".into()),
        };
        keep_result(p, &self.rec, &outcome)?;
        if let Outcome::Held(why) = &outcome {
            hold(p, &mut self.rec, why)?;
            return Ok(outcome);
        }
        match teardown(p, self.cfg, self.role, &mut self.rec, false)? {
            None => {
                p.say(format!(
                    "session {}: {} and cleaned up",
                    self.id(),
                    if outcome == Outcome::Ready {
                        "ready"
                    } else {
                        "failed"
                    }
                ))?;
                Ok(outcome)
            }
            Some(why) => {
                hold(p, &mut self.rec, &why)?;
                Ok(Outcome::Held(why))
            }
        }
    }

    /// A hosted agent's result: the branch it pushed, fetched here, or its text, kept.
    fn take_result(&mut self, p: &mut Plugin) -> Result<()> {
        if !self.agent.hosted() {
            return Ok(());
        }
        let result = self.rec.data.get("result").cloned().unwrap_or(Json::Null);
        match self.role.result().as_str() {
            "branch" => {
                let v = self.values();
                let remote = {
                    let r = s(&result, "/remote");
                    if r.is_empty() {
                        render(&self.role.text("remote", "origin"), &v)
                    } else {
                        r.to_string()
                    }
                };
                let reference = {
                    let r = s(&result, "/ref");
                    if r.is_empty() {
                        format!("refs/heads/{}", s(&result, "/branch"))
                    } else {
                        r.to_string()
                    }
                };
                if reference == "refs/heads/" {
                    return Err(Error::new(format!(
                        "hosted agent {} finished with no branch",
                        self.agent.name
                    )));
                }
                let local = render(&self.role.text("branch", "ratchet/{machine}/{item}"), &v);
                let root = repo(p)?;
                crate::git(
                    p,
                    &root,
                    &[
                        "fetch",
                        "--quiet",
                        &remote,
                        &format!("+{reference}:refs/heads/{local}"),
                    ],
                )
                .map_err(|e| {
                    Error::new(format!("couldn't fetch the hosted agent's result: {e}"))
                })?;
                let head = crate::git(p, &root, &["rev-parse", &format!("refs/heads/{local}")])?;
                self.rec.set(
                    "fetched",
                    json!({ "remote": remote, "ref": reference, "branch": local, "head": head }),
                );
                p.say(format!(
                    "session {}: fetched {remote} {reference} as {local} ({})",
                    self.id(),
                    head.get(..10).unwrap_or(&head)
                ))?;
            }
            "text" => {
                let text = s(&result, "/text").to_string();
                if text.is_empty() {
                    return Err(Error::new(format!(
                        "hosted agent {} finished with no text",
                        self.agent.name
                    )));
                }
                // A pipeline's step reads a hosted agent's answer where a local one writes it.
                if let Some(out) = self.values().get("output").filter(|o| !o.is_empty())
                    && !Path::new(out).exists()
                {
                    std::fs::write(out, &text)?;
                }
                self.rec.set("text", json!(text));
            }
            _ => {}
        }
        Ok(())
    }
}

/// Keeps what a session did, in `results/<id>.json`, past its directory's removal.
fn keep_result(p: &Plugin, rec: &Record, outcome: &Outcome) -> Result<()> {
    let dir = state_dir(p)?.join("results");
    std::fs::create_dir_all(&dir)?;
    let (word, why) = match outcome {
        Outcome::Ready => ("ready", String::new()),
        Outcome::Held(w) => ("held", w.clone()),
        Outcome::Failed(w) => ("failed", w.clone()),
    };
    let d = &rec.data;
    let (reports, _) = crate::report::since(&rec.dir, 0);
    let mut values = d.get("values").cloned().unwrap_or(Json::Null);
    if let Some(o) = values.as_object_mut() {
        o.remove("prompt");
    }
    let kept = json!({
        "id": rec.id(), "role": d.get("role"), "agent": d.get("agent"), "kind": d.get("kind"),
        "values": values, "reports": reports, "answer": d.get("answer"),
        "self_check": d.get("self_check"),
        "item": d.pointer("/item/item"), "outcome": word, "why": why, "summary": d.get("summary"),
        "usage": d.get("usage"), "result": d.get("result"), "text": d.get("text"),
        "fetched": d.get("fetched"), "url": d.get("url"), "restarts": d.get("restarts"),
        "head": d.get("head"), "ended": now_ms(),
    })
    .to_string();
    write_atomic(&dir.join(format!("{}.json", rec.id())), &kept)?;
    // A pipeline's step: the result where the pipeline that started it reads it.
    if let Some(path) = d
        .pointer("/values/result_file")
        .and_then(Json::as_str)
        .filter(|x| !x.is_empty())
    {
        write_atomic(Path::new(path), &kept)?;
    }
    Ok(())
}

/// Tears a session down: unless that would lose work (or `force`), runs the cleanup commands and
/// removes the worktree and the session's directory. Gives why it held, if it did.
pub fn teardown(
    p: &mut Plugin,
    cfg: &Config,
    role: &Role,
    rec: &mut Record,
    force: bool,
) -> Result<Option<String>> {
    let wt = rec.data.get("worktree").cloned().unwrap_or(Json::Null);
    let has_tree = !wt.is_null() && rec.worktree().is_some();
    if has_tree
        && !force
        && let Some(why) = worktree::would_lose(p, &wt)?
    {
        return Ok(Some(why));
    }
    let values: Values = rec
        .data
        .get("values")
        .and_then(Json::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                .collect()
        })
        .unwrap_or_default();
    if rec.data.get("cleaned").and_then(Json::as_bool) != Some(true) {
        let cwd = if has_tree {
            PathBuf::from(s(&wt, "/path"))
        } else {
            repo(p)?
        };
        for argv in cfg.cleanup(role) {
            let argv: Vec<String> = argv.iter().map(|a| render(a, &values)).collect();
            let Some((program, args)) = argv.split_first() else {
                continue;
            };
            let log = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(state_dir(p)?.join("cleanup.log"))?;
            let ok = Command::new(program)
                .args(args)
                .current_dir(&cwd)
                .env_clear()
                .envs(&p.env)
                .env("RATCHET_SESSION", rec.id())
                .env("RATCHET_SESSION_DIR", &rec.dir)
                .stdin(Stdio::null())
                .stdout(log.try_clone()?)
                .stderr(log)
                .status()
                .is_ok_and(|st| st.success());
            if !ok && !force {
                return Ok(Some(format!("the cleanup command `{program}` failed")));
            }
        }
        rec.set("cleaned", json!(true));
        rec.save()?;
    }
    if has_tree {
        worktree::remove(p, &wt, force)?;
    }
    std::fs::remove_dir_all(&rec.dir)?;
    Ok(None)
}

/// `session resume <id>`: drives again a session whose runner went away, from where its record says
/// it was, and records the item's outcome on its claim.
pub fn resume(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, _) = plugin::flags(args, &[]);
    let given = pos
        .first()
        .ok_or_else(|| Error::new("session resume <session>"))?;
    let cfg = Config::load(p)?;
    let rec = crate::record::find(p, given)?;
    let state = rec.state();
    if !matches!(
        state.as_str(),
        "starting" | "running" | "blocked" | "deferred"
    ) {
        return Err(Error::new(format!(
            "session {} is {state}; only one whose runner went away is resumed",
            rec.id()
        )));
    }
    let lock = crate::record::lock(&rec.dir)?;
    let role = cfg.role(s(&rec.data, "/role"));
    let agent = Agent::open(p, s(&rec.data, "/agent"))?;
    let item = s(&rec.data, "/item/item").to_string();
    let first = match state.as_str() {
        "blocked" => Phase::Blocked,
        "deferred" => Phase::Deferred,
        _ => Phase::Running,
    };
    p.say(format!("session {}: resumed, {state}", rec.id()))?;
    let mut d = Drive::new(&cfg, &role, &agent, rec, lock);
    let outcome = d.go(p, first)?;
    let (word, exit) = match &outcome {
        Outcome::Ready => ("done", 0),
        Outcome::Held(_) => ("held", held_exit(&cfg)),
        Outcome::Failed(_) => ("failed", 1),
    };
    if !item.is_empty() {
        crate::manage::end_claim(p, &item, word)?;
    }
    Ok(json!({ "exit_status": exit, "outcome": word }))
}
