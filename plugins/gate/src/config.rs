//! What a machine's resources are: `[gate.<name>]` in `ratchet.toml`, with a local file of the same shape
//! over it, key by key, for what differs per machine (how many browsers this one runs, its memory limit).
//!
//! ```toml
//! [gate.browser]
//! slots = 2                       # how many at once on this machine
//! base = 9222                     # each slot's value: 9222, 9223; or values = ["a", "b"]
//! memory = { max_percent = 85 }   # open only while memory use is at most this
//! keep_free = { browser = 1 }     # and only while one is left over for a person
//! when = ["scripts/display-ready"]   # and only while this command succeeds
//!
//! [gate.stack]                    # a lease: a heavier resource, brought up once and shared
//! slots = 1
//! values = ["alpha"]              # the pool of slot names, as a stack's slug
//! up = ["scripts/stack", "up"]
//! ready = ["scripts/stack", "ready"]
//! down = ["scripts/stack", "down"]
//! cleanup = [["scripts/stack", "drop-data"]]
//! idle = 3600                     # brought down after an hour unused
//! ```

use client::{Error, Result};
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A memory condition: open only while the machine's memory use is at most `max_percent`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    /// The highest use, in percent of the machine's memory, at which the gate still opens.
    pub max_percent: u64,
    /// A command that prints the use in percent, in place of the built-in reading (Linux's
    /// `/proc/meminfo`, macOS's `kern.memorystatus_level`).
    pub command: Option<Vec<String>>,
}

/// One named resource: a gate a process takes a slot of, or, with `up`, a lease.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    /// Its name, as `browser`.
    pub name: String,
    /// Each slot's value, one per slot: a port, a slug. `<name>-<n>` unless configured.
    pub values: Vec<String>,
    /// A command that must succeed for the gate to open.
    pub when: Option<Vec<String>>,
    /// How long `when` may take, in seconds.
    pub when_timeout: u64,
    /// A memory condition.
    pub memory: Option<Memory>,
    /// Pools that must keep at least this many slots free once a slot is taken: its own, or another's.
    pub keep_free: BTreeMap<String, usize>,
    /// How long a take waits for the gate to open by default, in seconds. 0 fails fast.
    pub wait: u64,
    /// How often a waiting take looks again, in milliseconds.
    pub poll_ms: u64,
    /// A lease's command that brings a slot up.
    pub up: Option<Vec<String>>,
    /// How long `up` may take, in seconds.
    pub up_timeout: u64,
    /// A command that succeeds once a slot that came up is ready, polled.
    pub ready: Option<Vec<String>>,
    /// How long to wait for `ready`, in seconds.
    pub ready_timeout: u64,
    /// How often `ready` is tried, in milliseconds.
    pub ready_every_ms: u64,
    /// A lease's command that brings a slot down.
    pub down: Option<Vec<String>>,
    /// Commands run after `down`, each with the slot's name in its environment.
    pub cleanup: Vec<Vec<String>>,
    /// Seconds a lease may sit unused before it is brought down. 0 never.
    pub idle: u64,
    /// Whether `lease up` hands out a slot already up rather than bringing another up.
    pub share: bool,
}

impl Resource {
    /// Whether it is a lease: it has a command that brings it up.
    pub fn is_lease(&self) -> bool {
        self.up.is_some()
    }

    /// How many slots it has.
    pub fn slots(&self) -> usize {
        self.values.len()
    }

    /// The name as part of a variable's: upper case, `-` as `_`.
    pub fn var(&self) -> String {
        var_name(&self.name)
    }
}

/// A resource's name as part of a variable's name.
pub fn var_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// The machine's resources, where their state is kept, and what commands run with.
#[derive(Clone, Debug)]
pub struct Config {
    /// Where slots are recorded: one directory a machine shares across its clones and worktrees.
    pub dir: PathBuf,
    /// The directory relative commands are found from, and run in: the repository's root.
    pub root: PathBuf,
    /// The environment commands get.
    pub env: BTreeMap<String, String>,
    /// The resources, by name.
    pub resources: BTreeMap<String, Resource>,
}

/// Whether a name is one a resource may have: letters, digits, `-` and `_`, 1 to 40.
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The local file: `RATCHET_GATE_FILE`, else `gate.toml` in the config directory. It is the machine's,
/// never committed.
pub fn local_file(env: &BTreeMap<String, String>) -> Option<PathBuf> {
    let var = |k: &str| env.get(k).filter(|v| !v.is_empty()).cloned();
    if let Some(f) = var("RATCHET_GATE_FILE") {
        return Some(PathBuf::from(f));
    }
    let e = client::Env {
        vars: env.clone(),
        cwd: PathBuf::new(),
    };
    client::keys::config_dir(&e)
        .ok()
        .map(|d| d.join("gate.toml"))
}

/// Where slots are recorded: `RATCHET_GATE_DIR`, else `[gate] dir`, else the user's state directory
/// (`XDG_STATE_HOME`, `~/.local/state`, or `%LOCALAPPDATA%`), under `ratchet/gate`.
pub fn state_dir(section: &Json, env: &BTreeMap<String, String>) -> Result<PathBuf> {
    let var = |k: &str| env.get(k).filter(|v| !v.is_empty()).cloned();
    if let Some(d) = var("RATCHET_GATE_DIR") {
        return Ok(PathBuf::from(d));
    }
    if let Some(d) = section.get("dir").and_then(Json::as_str) {
        return Ok(PathBuf::from(d));
    }
    if cfg!(windows)
        && let Some(d) = var("LOCALAPPDATA")
    {
        return Ok(Path::new(&d).join("ratchet").join("gate"));
    }
    if let Some(d) = var("XDG_STATE_HOME") {
        return Ok(Path::new(&d).join("ratchet").join("gate"));
    }
    if let Some(h) = var("HOME") {
        return Ok(Path::new(&h)
            .join(".local")
            .join("state")
            .join("ratchet")
            .join("gate"));
    }
    Err(Error::new(
        "no directory for gates: set RATCHET_GATE_DIR, or HOME",
    ))
}

/// A command from config: a list of arguments, or a string split at spaces. No shell reads it.
pub fn argv(v: &Json) -> Option<Vec<String>> {
    match v {
        Json::Array(a) => {
            let out: Vec<String> = a
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect();
            (!out.is_empty() && out.len() == a.len()).then_some(out)
        }
        Json::String(s) => {
            let out: Vec<String> = s.split_whitespace().map(str::to_string).collect();
            (!out.is_empty()).then_some(out)
        }
        _ => None,
    }
}

/// `over`'s keys over `base`'s, a level deep for tables of resources.
fn merge(base: &Json, over: &Json) -> Json {
    let mut out: Map<String, Json> = base.as_object().cloned().unwrap_or_default();
    if let Some(o) = over.as_object() {
        for (k, v) in o {
            match (out.get(k).and_then(Json::as_object), v.as_object()) {
                (Some(b), Some(n)) => {
                    let mut m = b.clone();
                    for (kk, vv) in n {
                        m.insert(kk.clone(), vv.clone());
                    }
                    out.insert(k.clone(), Json::Object(m));
                }
                _ => {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    Json::Object(out)
}

fn secs(t: &Map<String, Json>, k: &str, default: u64) -> u64 {
    t.get(k).and_then(Json::as_u64).unwrap_or(default)
}

fn resource(name: &str, t: &Map<String, Json>) -> Result<Resource> {
    if !name_ok(name) {
        return Err(Error::new(format!(
            "`[gate.{name}]`: a resource's name is letters, digits, `-` and `_`"
        )));
    }
    let bad = |what: &str| Error::new(format!("`[gate.{name}]`: {what}"));
    let values: Vec<String> = match (t.get("values"), t.get("base"), t.get("slots")) {
        (Some(Json::Array(a)), _, slots) => {
            let v: Vec<String> = a
                .iter()
                .map(|x| match x {
                    Json::String(s) => Some(s.clone()),
                    Json::Number(n) => Some(n.to_string()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad("`values` are strings or numbers"))?;
            if let Some(n) = slots.and_then(Json::as_u64)
                && usize::try_from(n).ok() != Some(v.len())
            {
                return Err(bad("`slots` and the number of `values` differ"));
            }
            v
        }
        (Some(_), _, _) => return Err(bad("`values` is a list")),
        (None, base, slots) => {
            let n = slots
                .map_or(Some(1), Json::as_u64)
                .ok_or_else(|| bad("`slots` is a number"))?;
            let n = usize::try_from(n).map_err(|_| bad("too many slots"))?;
            match base.map(Json::as_u64) {
                Some(Some(b)) => (0..n)
                    .map(|i| b.saturating_add(u64::try_from(i).unwrap_or(0)).to_string())
                    .collect(),
                Some(None) => return Err(bad("`base` is a number")),
                None => (1..=n).map(|i| format!("{name}-{i}")).collect(),
            }
        }
    };
    if values.is_empty() || values.len() > 256 {
        return Err(bad("1 to 256 slots"));
    }
    for (i, v) in values.iter().enumerate() {
        if v.is_empty() || v.len() > 100 || values.iter().take(i).any(|w| w == v) {
            return Err(bad("each slot's value is 1 to 100 characters, none twice"));
        }
    }
    let cmd = |k: &str| -> Result<Option<Vec<String>>> {
        match t.get(k) {
            None => Ok(None),
            Some(v) => argv(v)
                .map(Some)
                .ok_or_else(|| bad(&format!("`{k}` is a command: a list of arguments"))),
        }
    };
    let memory = match t.get("memory") {
        None => None,
        Some(Json::Object(m)) => Some(Memory {
            max_percent: m
                .get("max_percent")
                .and_then(Json::as_u64)
                .filter(|p| *p <= 100)
                .ok_or_else(|| bad("`memory.max_percent` is 0 to 100"))?,
            command: match m.get("command") {
                None => None,
                Some(c) => Some(argv(c).ok_or_else(|| bad("`memory.command` is a command"))?),
            },
        }),
        Some(Json::Number(n)) => Some(Memory {
            max_percent: n
                .as_u64()
                .filter(|p| *p <= 100)
                .ok_or_else(|| bad("`memory` is 0 to 100"))?,
            command: None,
        }),
        Some(_) => return Err(bad("`memory` is { max_percent = N }")),
    };
    let mut keep_free = BTreeMap::new();
    match t.get("keep_free") {
        None => {}
        Some(Json::Object(m)) => {
            for (pool, n) in m {
                let n = n
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or_else(|| bad("`keep_free` counts are numbers"))?;
                keep_free.insert(pool.clone(), n);
            }
        }
        Some(Json::Number(n)) => {
            let n = n
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| bad("`keep_free` is a number"))?;
            keep_free.insert(name.to_string(), n);
        }
        Some(_) => return Err(bad("`keep_free` is { pool = N }")),
    }
    let cleanup = match t.get("cleanup") {
        None => Vec::new(),
        Some(Json::Array(a)) if a.iter().all(Json::is_array) => a
            .iter()
            .map(argv)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| bad("`cleanup` is a list of commands"))?,
        Some(v) => vec![argv(v).ok_or_else(|| bad("`cleanup` is a list of commands"))?],
    };
    let r = Resource {
        name: name.to_string(),
        values,
        when: cmd("when")?,
        when_timeout: secs(t, "when_timeout", 30),
        memory,
        keep_free,
        wait: secs(t, "wait", 0),
        poll_ms: secs(t, "poll_ms", 1000).max(10),
        up: cmd("up")?,
        up_timeout: secs(t, "up_timeout", 1800),
        ready: cmd("ready")?,
        ready_timeout: secs(t, "ready_timeout", 600),
        ready_every_ms: secs(t, "ready_every_ms", 2000).max(10),
        down: cmd("down")?,
        cleanup,
        idle: secs(t, "idle", 3600),
        share: t.get("share").and_then(Json::as_bool).unwrap_or(true),
    };
    if !r.is_lease() && (r.ready.is_some() || r.down.is_some() || !r.cleanup.is_empty()) {
        return Err(bad(
            "`ready`, `down` and `cleanup` are a lease's: give it `up`",
        ));
    }
    Ok(r)
}

impl Config {
    /// The resources `section` (the `[gate]` table, as JSON) names, with the local file over it, kept in
    /// the state directory, their commands run from `root` with `env`.
    pub fn load(section: &Json, env: &BTreeMap<String, String>, root: &Path) -> Result<Config> {
        let local = match local_file(env) {
            Some(f) if f.is_file() => {
                let text = std::fs::read_to_string(&f)
                    .map_err(|e| Error::new(format!("can't read {}: {e}", f.display())))?;
                let value: toml::Value = toml::from_str(&text)
                    .map_err(|e| Error::new(format!("{}: {e}", f.display())))?;
                let j = serde_json::to_value(value).map_err(|e| Error::new(e.to_string()))?;
                // The file may hold `[gate.<name>]` as ratchet.toml does, or `[<name>]`.
                j.get("gate").cloned().unwrap_or(j)
            }
            _ => Json::Null,
        };
        let merged = merge(section, &local);
        let dir = state_dir(&merged, env)?;
        let mut resources = BTreeMap::new();
        if let Some(o) = merged.as_object() {
            for (k, v) in o {
                if let Some(t) = v.as_object() {
                    resources.insert(k.clone(), resource(k, t)?);
                }
            }
        }
        for r in resources.values() {
            for pool in r.keep_free.keys() {
                if !resources.contains_key(pool) {
                    return Err(Error::new(format!(
                        "`[gate.{}]` keeps `{pool}` free, and there is no `[gate.{pool}]`",
                        r.name
                    )));
                }
            }
        }
        Ok(Config {
            dir,
            root: root.to_path_buf(),
            env: env.clone(),
            resources,
        })
    }

    /// A resource by name, or an error naming the ones there are.
    pub fn resource(&self, name: &str) -> Result<&Resource> {
        self.resources.get(name).ok_or_else(|| {
            let known: Vec<&str> = self.resources.keys().map(String::as_str).collect();
            Error::new(if known.is_empty() {
                format!("no `[gate.{name}]`: no resources are configured")
            } else {
                format!("no `[gate.{name}]`: there are {}", known.join(", "))
            })
        })
    }

    /// How long a take of these resources waits by default: the longest of theirs.
    pub fn default_wait(&self, names: &[String]) -> Duration {
        Duration::from_secs(
            names
                .iter()
                .filter_map(|n| self.resources.get(n))
                .map(|r| r.wait)
                .max()
                .unwrap_or(0),
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;
    use serde_json::json;

    fn env(dir: &Path) -> BTreeMap<String, String> {
        let mut e = BTreeMap::new();
        e.insert(
            "RATCHET_GATE_DIR".into(),
            dir.join("state").display().to_string(),
        );
        e.insert(
            "RATCHET_GATE_FILE".into(),
            dir.join("gate.toml").display().to_string(),
        );
        e
    }

    #[test]
    fn resources_read_with_the_local_file_over_them() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("gate.toml"),
            "[gate.browser]\nslots = 4\nbase = 9300\n\n[gate.extra]\n",
        )
        .unwrap();
        let section = json!({
            "browser": { "slots": 2, "base": 9222, "memory": { "max_percent": 85 }, "keep_free": 1 },
            "stack": { "values": ["alpha", "beta"], "up": ["up"], "down": "down now", "cleanup": [["drop", "db"]] },
        });
        let c = Config::load(&section, &env(dir.path()), dir.path()).unwrap();
        let b = c.resource("browser").unwrap();
        assert_eq!(b.values, vec!["9300", "9301", "9302", "9303"]);
        assert_eq!(b.memory.as_ref().unwrap().max_percent, 85);
        assert_eq!(b.keep_free["browser"], 1);
        assert!(!b.is_lease());
        let s = c.resource("stack").unwrap();
        assert!(s.is_lease() && s.share);
        assert_eq!(s.down.as_deref().unwrap(), ["down", "now"]);
        assert_eq!(s.cleanup, vec![vec!["drop".to_string(), "db".to_string()]]);
        assert_eq!(c.resource("extra").unwrap().values, vec!["extra-1"]);
        assert!(
            c.resource("nope")
                .unwrap_err()
                .0
                .contains("there are browser")
        );
        assert_eq!(c.dir, dir.path().join("state"));
    }

    #[test]
    fn bad_resources_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let e = env(dir.path());
        for bad in [
            json!({ "a b": {} }),
            json!({ "x": { "slots": 2, "values": ["1"] } }),
            json!({ "x": { "values": ["1", "1"] } }),
            json!({ "x": { "memory": { "max_percent": 120 } } }),
            json!({ "x": { "keep_free": { "nothing": 1 } } }),
            json!({ "x": { "down": ["d"] } }),
            json!({ "x": { "slots": 0 } }),
        ] {
            assert!(Config::load(&bad, &e, dir.path()).is_err(), "{bad}");
        }
    }
}
