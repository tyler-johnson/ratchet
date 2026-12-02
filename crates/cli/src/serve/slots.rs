//! Work slots: how many of each action this machine runs at once. A free slot starts
//! `ratchet work run --actions <action>` as a process of its own, when the ledger changed or every so
//! often, and that process claims an item, runs the team's command for it, heartbeats and records the
//! outcome, as it does by hand (`plugins/work`). The daemon only keeps count, and keeps each run's output
//! in a log. A run that is going when the daemon stops goes on: it holds its claim, and ends it.

use client::Result;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The fewest seconds between two starts of one action.
const GAP: Duration = Duration::from_secs(2);
/// Logs kept.
const LOGS: usize = 100;

struct Run {
    action: String,
    child: Child,
    since: u64,
    log: PathBuf,
}

/// The slots, and what runs in them.
pub(crate) struct Slots {
    /// Slots by action.
    pub(crate) limits: BTreeMap<String, usize>,
    every: Duration,
    program: PathBuf,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    cwd: PathBuf,
    logs: PathBuf,
    running: Vec<Run>,
    started: BTreeMap<String, Instant>,
    last: BTreeMap<String, Json>,
}

impl Slots {
    pub(crate) fn new(
        limits: BTreeMap<String, usize>,
        every: Duration,
        program: PathBuf,
        args: Vec<String>,
        env: BTreeMap<String, String>,
        cwd: PathBuf,
        logs: PathBuf,
    ) -> Slots {
        Slots {
            limits,
            every,
            program,
            args,
            env,
            cwd,
            logs,
            running: Vec::new(),
            started: BTreeMap::new(),
            last: BTreeMap::new(),
        }
    }

    /// Notes runs that ended, and starts one run of each action with a free slot that is due: at once
    /// when the ledger changed, else once `every` has passed; none while `start` is false (a pause).
    /// Says what it did.
    pub(crate) fn tick(
        &mut self,
        changed: bool,
        now_ms: u64,
        say: &mut dyn FnMut(String),
        start: bool,
    ) {
        let mut still = Vec::new();
        for mut r in std::mem::take(&mut self.running) {
            match r.child.try_wait() {
                Ok(None) => still.push(r),
                Ok(Some(status)) => {
                    let code = status.code();
                    say(format!(
                        "work: {} run ended ({}), log {}",
                        r.action,
                        code.map_or_else(|| "signal".to_string(), |c| format!("exit {c}")),
                        r.log.display()
                    ));
                    self.last.insert(
                        r.action.clone(),
                        json!({ "code": code, "ended": now_ms, "log": r.log.display().to_string() }),
                    );
                }
                Err(e) => {
                    say(format!("work: can't wait on a {} run: {e}", r.action));
                    still.push(r);
                }
            }
        }
        self.running = still;
        if !start {
            return;
        }
        let now = Instant::now();
        let limits = self.limits.clone();
        for (action, limit) in limits {
            let busy = self.running.iter().filter(|r| r.action == action).count();
            if busy >= limit {
                continue;
            }
            let due = match self.started.get(&action) {
                None => true,
                Some(t) => {
                    let since = now.saturating_duration_since(*t);
                    since >= GAP && (changed || since >= self.every)
                }
            };
            if !due {
                continue;
            }
            self.started.insert(action.clone(), now);
            match self.start(&action, now_ms) {
                Ok(r) => self.running.push(r),
                Err(e) => {
                    say(format!("work: can't start a {action} run: {e}"));
                    self.last
                        .insert(action.clone(), json!({ "error": e.0, "ended": now_ms }));
                }
            }
        }
    }

    fn start(&self, action: &str, now_ms: u64) -> Result<Run> {
        std::fs::create_dir_all(&self.logs)?;
        self.prune();
        let log = self.logs.join(format!("{now_ms}-{action}.log"));
        let out = File::create(&log)?;
        let err = out.try_clone()?;
        let child = Command::new(&self.program)
            .args(&self.args)
            .args(["work", "run", "--actions", action])
            .env_clear()
            .envs(&self.env)
            .current_dir(&self.cwd)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .spawn()?;
        Ok(Run {
            action: action.to_string(),
            child,
            since: now_ms,
            log,
        })
    }

    /// Keeps the newest logs.
    fn prune(&self) {
        let Ok(dir) = std::fs::read_dir(&self.logs) else {
            return;
        };
        let mut names: Vec<PathBuf> = dir.filter_map(|e| e.ok().map(|e| e.path())).collect();
        if names.len() < LOGS {
            return;
        }
        names.sort();
        let extra = names.len() + 1 - LOGS;
        for p in names.into_iter().take(extra) {
            let _ = std::fs::remove_file(p);
        }
    }

    /// What runs, for the status.
    pub(crate) fn json(&self) -> Json {
        let mut out = serde_json::Map::new();
        for (action, limit) in &self.limits {
            let running: Vec<Json> = self
                .running
                .iter()
                .filter(|r| &r.action == action)
                .map(|r| json!({ "pid": r.child.id(), "since": r.since, "log": r.log.display().to_string() }))
                .collect();
            out.insert(
                action.clone(),
                json!({ "slots": limit, "running": running, "last": self.last.get(action) }),
            );
        }
        Json::Object(out)
    }
}
