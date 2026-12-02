//! The daemon's chores beside peers and work: whether this machine may start work, and a pass of
//! notifications every so often. Both are `ratchet-ops`'s (`plugins/ops`); without it installed, the
//! daemon is never paused and notifies nobody.
//!
//! - **The pause.** Before work slots start a run, the daemon asks `ratchet-ops`'s query `paused` (at
//!   most every five seconds, and when the ledger moved): a pause of this machine, or of the fleet from a
//!   seat allowed to, starts no run. Runs going on go on; a pause that says stop reaches their sessions
//!   through `ratchet-session`. Its last answer is in the status.
//! - **Notifications.** With `[ops.notify] backend` set to other than `none`, `ratchet notify --once`
//!   runs as a process of its own every `[ops.notify] every` seconds (60), one at a time, its output in
//!   `notify.log` beside the status.

use crate::core::{Core, Signing};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PAUSE_EVERY: Duration = Duration::from_secs(5);
/// `notify.log` is cut back past this size.
const NOTIFY_LOG_MAX: u64 = 1024 * 1024;

pub(crate) struct Chores {
    ops: bool,
    next_pause: Instant,
    paused: Json,
    notify_every: Option<Duration>,
    next_notify: Instant,
    notify: Option<Child>,
    notify_last: Json,
    program: PathBuf,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    cwd: PathBuf,
    dir: PathBuf,
}

impl Chores {
    pub(crate) fn new(
        core: &Core,
        program: PathBuf,
        args: Vec<String>,
        env: BTreeMap<String, String>,
        dir: PathBuf,
    ) -> Chores {
        let ops = core.installed("ops");
        let notify = core
            .toml
            .raw
            .get("ops")
            .and_then(|o| o.get("notify"))
            .and_then(toml::Value::as_table);
        let backend = notify
            .and_then(|t| t.get("backend"))
            .and_then(toml::Value::as_str)
            .unwrap_or("none");
        let every = notify
            .and_then(|t| t.get("every"))
            .and_then(toml::Value::as_integer)
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(60)
            .max(1);
        let now = Instant::now();
        Chores {
            ops,
            next_pause: now,
            paused: Json::Null,
            notify_every: (ops && backend != "none").then(|| Duration::from_secs(every)),
            next_notify: now,
            notify: None,
            notify_last: Json::Null,
            program,
            args,
            env,
            cwd: core.root.clone(),
            dir,
        }
    }

    /// Whether work slots may start runs now: not while this machine or the fleet is paused.
    pub(crate) fn may_start(&mut self, core: &mut Core, changed: bool) -> bool {
        if !self.ops {
            return true;
        }
        let now = Instant::now();
        if changed || now >= self.next_pause {
            self.next_pause = now + PAUSE_EVERY;
            self.paused = core
                .call(
                    "ops",
                    "query",
                    json!({ "method": "paused", "params": {} }),
                    &Signing::User,
                )
                .unwrap_or_else(|e| json!({ "paused": false, "error": e.0 }));
        }
        self.paused.get("paused").and_then(Json::as_bool) != Some(true)
    }

    /// Starts a notification pass when one is due and none runs, and notes one that ended.
    pub(crate) fn tick(&mut self, now_ms: u64, say: &mut dyn FnMut(String)) {
        let Some(every) = self.notify_every else {
            return;
        };
        if let Some(c) = &mut self.notify {
            match c.try_wait() {
                Ok(None) => return,
                Ok(Some(st)) => {
                    if !st.success() {
                        say(format!(
                            "notify: a pass failed ({st}); see {}",
                            self.dir.join("notify.log").display()
                        ));
                    }
                    self.notify_last = json!({ "ended": now_ms, "code": st.code() });
                    self.notify = None;
                }
                Err(_) => self.notify = None,
            }
        }
        if Instant::now() < self.next_notify {
            return;
        }
        self.next_notify = Instant::now() + every;
        let path = self.dir.join("notify.log");
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > NOTIFY_LOG_MAX) {
            let _ = std::fs::remove_file(&path);
        }
        let Ok(out) = OpenOptions::new().create(true).append(true).open(&path) else {
            return;
        };
        let Ok(err) = out.try_clone() else {
            return;
        };
        match Command::new(&self.program)
            .args(&self.args)
            .args(["notify", "--once"])
            .env_clear()
            .envs(&self.env)
            .current_dir(&self.cwd)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .spawn()
        {
            Ok(c) => self.notify = Some(c),
            Err(e) => say(format!("notify: can't start a pass: {e}")),
        }
    }

    /// What the status shows.
    pub(crate) fn json(&self) -> Json {
        json!({
            "paused": self.paused,
            "notify": {
                "every": self.notify_every.map(|d| d.as_secs()),
                "running": self.notify.as_ref().map(Child::id),
                "last": self.notify_last,
            },
        })
    }
}
