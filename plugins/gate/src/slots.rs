//! Slots: who holds which slot of a resource, kept as one small file per slot in the machine's state
//! directory, `<dir>/<resource>/slot-<n>.json`, changed only under that resource's lock
//! (`<dir>/<resource>/lock`, an OS file lock, so a process that dies holding it lets go).
//!
//! A gate's slot is held by a process, by its id and the time the OS says it started: a slot whose
//! process is gone, or is another process given the same id since, is free again the next time anyone
//! looks. A slot may also be held until a time (`--ttl`), for a script that can't name a process. A
//! lease's slot is held by the lease itself, which outlives the processes that use it ([`crate::lease`]).

use crate::config::{Config, Memory, Resource, var_name};
use crate::proc;
use client::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A process using a lease.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    /// Its id.
    pub pid: u32,
    /// When it started, as the OS says.
    #[serde(default)]
    pub started: String,
}

/// What a lease's slot is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseState {
    /// `starting` (its `up` or `ready` runs), `up`, `stopping` (its `down` runs), or `failed` (its `down`
    /// or a cleanup failed: `lease down` tries again).
    pub state: String,
    /// When it was last used, in seconds since 1970.
    pub last_used: u64,
    /// The processes using it now.
    #[serde(default)]
    pub users: Vec<User>,
    /// The directory it was brought up from.
    #[serde(default)]
    pub dir: String,
    /// Why it failed.
    #[serde(default)]
    pub error: Option<String>,
}

/// One slot, held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    /// The resource.
    pub resource: String,
    /// The slot's number, from 0.
    pub slot: usize,
    /// The slot's value: a port, a slug.
    pub value: String,
    /// What releases it: `ratchet gate release <token>`.
    pub token: String,
    /// Who took it, in words.
    #[serde(default)]
    pub label: String,
    /// When, in seconds since 1970.
    pub since: u64,
    /// The process holding it (a gate's), or running its `up` or `down` (a lease's).
    #[serde(default)]
    pub pid: u32,
    /// When that process started, as the OS says.
    #[serde(default)]
    pub started: String,
    /// When it is free again whoever holds it, in seconds since 1970.
    #[serde(default)]
    pub until: Option<u64>,
    /// A lease's state.
    #[serde(default)]
    pub lease: Option<LeaseState>,
}

impl Hold {
    /// The variables a holder's command gets: `RATCHET_GATE_<NAME>_VALUE` and `_SLOT` (from 1), or
    /// `RATCHET_LEASE_<NAME>_...` for a lease.
    pub fn env(&self) -> Vec<(String, String)> {
        let what = if self.lease.is_some() {
            "LEASE"
        } else {
            "GATE"
        };
        let n = var_name(&self.resource);
        vec![
            (format!("RATCHET_{what}_{n}_VALUE"), self.value.clone()),
            (
                format!("RATCHET_{what}_{n}_SLOT"),
                self.slot.saturating_add(1).to_string(),
            ),
        ]
    }

    /// As JSON, for status and for `acquire --json`.
    pub fn json(&self) -> Json {
        let mut j = serde_json::to_value(self).unwrap_or(Json::Null);
        if let Some(o) = j.as_object_mut() {
            let alive = self.lease.is_some() || proc::alive(self.pid, &self.started);
            o.insert("alive".into(), json!(alive));
        }
        j
    }
}

/// Who takes a slot.
#[derive(Clone, Debug)]
pub struct Who {
    /// In words, for status: a session's label, a check's id.
    pub label: String,
    /// The process that holds it; the slot is free once that process is gone.
    pub pid: u32,
    /// Seconds after which it is free whoever holds it.
    pub ttl: Option<u64>,
}

impl Who {
    /// This process, under a label.
    pub fn me(label: &str) -> Who {
        Who {
            label: label.to_string(),
            pid: std::process::id(),
            ttl: None,
        }
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn nonce() -> String {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", n, std::process::id())
}

/// A resource's lock, held until dropped.
pub struct Lock {
    _file: File,
}

fn res_dir(cfg: &Config, name: &str) -> PathBuf {
    cfg.dir.join(name)
}

/// Takes a resource's lock, waiting for whoever has it.
pub fn lock(cfg: &Config, name: &str) -> Result<Lock> {
    let dir = res_dir(cfg, name);
    std::fs::create_dir_all(&dir)
        .map_err(|e| Error::new(format!("can't make {}: {e}", dir.display())))?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))
        .map_err(|e| Error::new(format!("can't open {}'s lock: {e}", name)))?;
    file.lock()
        .map_err(|e| Error::new(format!("can't lock {name}: {e}")))?;
    Ok(Lock { _file: file })
}

fn slot_path(cfg: &Config, name: &str, slot: usize) -> PathBuf {
    res_dir(cfg, name).join(format!("slot-{slot}.json"))
}

/// Each slot's holder, or none. A record that can't be read, or that is another resource's or slot's, is
/// none.
pub fn read(cfg: &Config, r: &Resource) -> Vec<Option<Hold>> {
    (0..r.slots())
        .map(|i| {
            std::fs::read_to_string(slot_path(cfg, &r.name, i))
                .ok()
                .and_then(|t| serde_json::from_str::<Hold>(&t).ok())
                .filter(|h| h.resource == r.name && h.slot == i)
        })
        .collect()
}

/// Writes a slot's holder.
pub fn write(cfg: &Config, h: &Hold) -> Result<()> {
    let path = slot_path(cfg, &h.resource, h.slot);
    let tmp = path.with_extension("tmp");
    let text = serde_json::to_string_pretty(h).map_err(|e| Error::new(e.to_string()))?;
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, &path))
        .map_err(|e| Error::new(format!("can't write {}: {e}", path.display())))
}

/// Frees a slot.
pub fn clear(cfg: &Config, name: &str, slot: usize) {
    let _ = std::fs::remove_file(slot_path(cfg, name, slot));
}

/// Whether a gate's holder has let go: its process is gone, or its time is up. A lease's never has.
pub fn gone(h: &Hold, at: u64) -> bool {
    h.lease.is_none() && (h.until.is_some_and(|u| u <= at) || !proc::alive(h.pid, &h.started))
}

/// Frees, under the lock, every slot of a gate whose holder has let go, and says which.
pub fn reclaim(cfg: &Config, r: &Resource, slots: &mut [Option<Hold>]) -> Vec<String> {
    let at = now();
    let mut out = Vec::new();
    for s in slots.iter_mut() {
        if let Some(h) = s
            && gone(h, at)
        {
            out.push(format!(
                "{} slot {} ({}) reclaimed from {}, {}",
                h.resource,
                h.slot.saturating_add(1),
                h.value,
                if h.label.is_empty() { "?" } else { &h.label },
                if h.until.is_some_and(|u| u <= at) {
                    "its time was up".to_string()
                } else {
                    format!("process {} is gone", h.pid)
                }
            ));
            clear(cfg, &r.name, h.slot);
            *s = None;
        }
    }
    out
}

/// How many slots of a resource are free now, counting those whose holders let go.
pub fn free(cfg: &Config, r: &Resource) -> usize {
    let at = now();
    read(cfg, r)
        .iter()
        .filter(|s| s.as_ref().is_none_or(|h| gone(h, at)))
        .count()
}

/// The machine's memory use, in percent: the configured command's first number, else Linux's
/// `/proc/meminfo` (what isn't available), else macOS's `kern.memorystatus_level` (100 less what's free).
pub fn memory_used(m: &Memory, cfg: &Config) -> Result<u64> {
    if let Some(cmd) = &m.command {
        let e = proc::run(
            &proc::Run {
                argv: cmd.clone(),
                cwd: cfg.root.clone(),
                env: cfg.env.clone(),
                timeout: Some(Duration::from_secs(10)),
                output: proc::Output::Capture,
            },
            &mut |_| {},
        )?;
        return first_number(&e.stdout)
            .filter(|_| e.ok())
            .ok_or_else(|| Error::new(format!("`{}` printed no percentage", cmd.join(" "))));
    }
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo")
        && let Some(p) = from_meminfo(&text)
    {
        return Ok(p);
    }
    if cfg!(target_os = "macos")
        && let Ok(o) = std::process::Command::new("sysctl")
            .args(["-n", "kern.memorystatus_level"])
            .output()
        && let Some(free) = first_number(&String::from_utf8_lossy(&o.stdout))
    {
        return Ok(100u64.saturating_sub(free));
    }
    Err(Error::new(
        "can't read this machine's memory use: give the gate `memory.command`, which prints it in percent",
    ))
}

fn first_number(text: &str) -> Option<u64> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|w| !w.is_empty())
        .and_then(|w| w.parse().ok())
}

/// Memory use in percent from `/proc/meminfo`: 100 less `MemAvailable` of `MemTotal`.
pub fn from_meminfo(text: &str) -> Option<u64> {
    let field = |name: &str| {
        text.lines()
            .find(|l| l.starts_with(name))
            .and_then(first_number)
    };
    let total = field("MemTotal:").filter(|t| *t > 0)?;
    let avail = field("MemAvailable:")?;
    Some(100u64.saturating_sub(avail.saturating_mul(100) / total))
}

/// Why a resource wouldn't open now for one more holder, beyond a free slot of its own: each pool it
/// keeps free, its memory condition, and its command, in that order. Empty when it would. `own_free` is
/// how many of its own slots are free before this take.
pub fn conditions(cfg: &Config, r: &Resource, own_free: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (pool, n) in &r.keep_free {
        let left = if *pool == r.name {
            own_free.saturating_sub(1)
        } else {
            cfg.resources.get(pool).map_or(0, |p| free(cfg, p))
        };
        if left < *n {
            out.push(format!(
                "{} keeps {n} of `{pool}` free, and {left} would be",
                r.name
            ));
        }
    }
    if !out.is_empty() {
        return out;
    }
    if let Some(m) = &r.memory {
        match memory_used(m, cfg) {
            Ok(p) if p > m.max_percent => out.push(format!(
                "memory use is {p}%, above {}'s {}%",
                r.name, m.max_percent
            )),
            Ok(_) => {}
            Err(e) => out.push(format!("{}: {e}", r.name)),
        }
        if !out.is_empty() {
            return out;
        }
    }
    if let Some(cmd) = &r.when {
        let mut env = cfg.env.clone();
        env.insert("RATCHET_GATE_NAME".into(), r.name.clone());
        match proc::succeeds(cmd, &cfg.root, &env, Duration::from_secs(r.when_timeout)) {
            Ok(e) if e.ok() => {}
            Ok(e) => out.push(format!("{}: `{}` {}", r.name, cmd.join(" "), e.text())),
            Err(e) => out.push(format!("{}: {e}", r.name)),
        }
    }
    out
}

/// Slots taken, released when dropped unless kept.
pub struct Guard {
    cfg: Config,
    holds: Vec<Hold>,
    kept: bool,
}

impl Guard {
    /// What is held.
    pub fn holds(&self) -> &[Hold] {
        &self.holds
    }

    /// The variables a holder's command gets: each resource's `_VALUE` and `_SLOT`, and with one resource,
    /// `RATCHET_GATE_VALUE` and `RATCHET_GATE_SLOT` too.
    pub fn env(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self.holds.iter().flat_map(Hold::env).collect();
        if let [one] = self.holds.as_slice() {
            out.push(("RATCHET_GATE_VALUE".into(), one.value.clone()));
            out.push((
                "RATCHET_GATE_SLOT".into(),
                one.slot.saturating_add(1).to_string(),
            ));
        }
        out
    }

    /// Lets the slots stay held after this is dropped, until their holder is gone or they are released by
    /// token.
    pub fn keep(mut self) -> Vec<Hold> {
        self.kept = true;
        std::mem::take(&mut self.holds)
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if self.kept {
            return;
        }
        for h in &self.holds {
            let _ = release(&self.cfg, &h.token);
        }
    }
}

/// The outcome of a take.
pub enum Taken {
    /// Every slot asked for, held.
    Held(Guard),
    /// Some resource wouldn't open, and why. Nothing is held.
    Deferred(Vec<String>),
}

/// Takes a slot of each resource named, now or not at all: in name order, each under its lock, freeing
/// slots whose holders let go first. If one won't open, the ones taken are let go again.
pub fn try_take(cfg: &Config, names: &[String], who: &Who) -> Result<Taken> {
    let mut sorted: Vec<String> = names.to_vec();
    sorted.sort();
    sorted.dedup();
    if sorted.is_empty() {
        return Err(Error::new("name a resource to take a slot of"));
    }
    let mut guard = Guard {
        cfg: cfg.clone(),
        holds: Vec::new(),
        kept: false,
    };
    for name in &sorted {
        let r = cfg.resource(name)?;
        if r.is_lease() {
            return Err(Error::new(format!(
                "`{name}` is a lease: `ratchet lease up {name}` or `lease run {name} -- ...`"
            )));
        }
        let _lock = lock(cfg, name)?;
        let mut slots = read(cfg, r);
        let _ = reclaim(cfg, r, &mut slots);
        let own_free = slots.iter().filter(|s| s.is_none()).count();
        let Some(i) = slots.iter().position(Option::is_none) else {
            let by: Vec<String> = slots
                .iter()
                .flatten()
                .map(|h| {
                    if h.label.is_empty() {
                        format!("pid {}", h.pid)
                    } else {
                        h.label.clone()
                    }
                })
                .collect();
            return Ok(Taken::Deferred(vec![format!(
                "all {} of `{name}` are held: {}",
                r.slots(),
                by.join(", ")
            )]));
        };
        let why = conditions(cfg, r, own_free);
        if !why.is_empty() {
            return Ok(Taken::Deferred(why));
        }
        let at = now();
        let h = Hold {
            resource: name.clone(),
            slot: i,
            value: r.values.get(i).cloned().unwrap_or_default(),
            token: format!("{name}.{}.{}", i.saturating_add(1), nonce()),
            label: who.label.clone(),
            since: at,
            pid: who.pid,
            started: proc::started(who.pid),
            until: who.ttl.map(|t| at.saturating_add(t)),
            lease: None,
        };
        write(cfg, &h)?;
        guard.holds.push(h);
    }
    Ok(Taken::Held(guard))
}

/// Takes a slot of each resource named, waiting up to `wait` for them to open, looking again at the
/// shortest of their `poll_ms`. `still` hears every minute that it still waits, and why.
pub fn take(
    cfg: &Config,
    names: &[String],
    who: &Who,
    wait: Duration,
    still: &mut dyn FnMut(&str),
) -> Result<Taken> {
    let poll = names
        .iter()
        .filter_map(|n| cfg.resources.get(n))
        .map(|r| r.poll_ms)
        .min()
        .unwrap_or(1000);
    let started = Instant::now();
    let mut said = Instant::now();
    loop {
        match try_take(cfg, names, who)? {
            Taken::Held(g) => return Ok(Taken::Held(g)),
            Taken::Deferred(why) => {
                if started.elapsed() >= wait {
                    return Ok(Taken::Deferred(why));
                }
                if said.elapsed() >= Duration::from_secs(60) {
                    said = Instant::now();
                    still(&format!("still waiting: {}", why.join("; ")));
                }
                std::thread::sleep(
                    Duration::from_millis(poll)
                        .min(wait.saturating_sub(started.elapsed()))
                        .max(Duration::from_millis(5)),
                );
            }
        }
    }
}

/// Releases a slot by its token; whether one was held under it.
pub fn release(cfg: &Config, token: &str) -> Result<bool> {
    let name = token.split('.').next().unwrap_or("");
    let r = cfg.resource(name)?;
    let _lock = lock(cfg, name)?;
    for h in read(cfg, r).into_iter().flatten() {
        if h.token == token {
            clear(cfg, name, h.slot);
            return Ok(true);
        }
    }
    Ok(false)
}

/// Every resource, its slots and who holds them, freeing the slots of holders that let go first.
pub fn status(cfg: &Config) -> Result<Json> {
    let mut out = Vec::new();
    for r in cfg.resources.values() {
        let (slots, reclaimed) = {
            let _lock = lock(cfg, &r.name)?;
            let mut slots = read(cfg, r);
            let reclaimed = reclaim(cfg, r, &mut slots);
            (slots, reclaimed)
        };
        let held: Vec<Json> = slots.iter().flatten().map(Hold::json).collect();
        let mut row = json!({
            "name": r.name,
            "kind": if r.is_lease() { "lease" } else { "gate" },
            "slots": r.slots(),
            "free": slots.iter().filter(|s| s.is_none()).count(),
            "values": r.values,
            "held": held,
            "reclaimed": reclaimed,
        });
        if r.is_lease()
            && let Some(o) = row.as_object_mut()
        {
            o.insert("idle".into(), json!(r.idle));
        }
        out.push(row);
    }
    Ok(json!({ "dir": cfg.dir.display().to_string(), "resources": out }))
}

/// Status in lines, for people.
pub fn status_lines(status: &Json) -> Vec<String> {
    let mut out = Vec::new();
    let s = |v: &Json, k: &str| v.get(k).and_then(Json::as_str).unwrap_or("").to_string();
    let n = |v: &Json, k: &str| v.get(k).and_then(Json::as_u64).unwrap_or(0);
    let at = now();
    for r in status
        .get("resources")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        out.push(format!(
            "{} ({}): {} of {} free",
            s(r, "name"),
            s(r, "kind"),
            n(r, "free"),
            n(r, "slots")
        ));
        for line in r
            .get("reclaimed")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
        {
            out.push(format!("  {line}"));
        }
        for h in r.get("held").and_then(Json::as_array).into_iter().flatten() {
            let mut line = format!(
                "  slot {} ({}): {}, {}s",
                n(h, "slot").saturating_add(1),
                s(h, "value"),
                if s(h, "label").is_empty() {
                    "-".to_string()
                } else {
                    s(h, "label")
                },
                at.saturating_sub(n(h, "since"))
            );
            if let Some(l) = h.get("lease").filter(|l| l.is_object()) {
                let users = l.get("users").and_then(Json::as_array).map_or(0, Vec::len);
                line.push_str(&format!(
                    ", {}, {users} using it, unused {}s",
                    s(l, "state"),
                    at.saturating_sub(n(l, "last_used"))
                ));
                if let Some(e) = l.get("error").and_then(Json::as_str) {
                    line.push_str(&format!(": {e}"));
                }
            } else {
                line.push_str(&format!(", pid {}", n(h, "pid")));
                if let Some(u) = h.get("until").and_then(Json::as_u64) {
                    line.push_str(&format!(", until {}s from now", u.saturating_sub(at)));
                }
            }
            out.push(line);
        }
    }
    if out.is_empty() {
        out.push("gate: no resources are configured: [gate.<name>] in ratchet.toml or the local gate.toml".into());
    }
    out
}

/// The variables a resource's commands get: its name, and a lease slot's.
pub fn command_env(cfg: &Config, r: &Resource, h: Option<&Hold>) -> BTreeMap<String, String> {
    let mut env = cfg.env.clone();
    env.insert("RATCHET_GATE_NAME".into(), r.name.clone());
    if let Some(h) = h {
        env.insert("RATCHET_LEASE_NAME".into(), r.name.clone());
        env.insert("RATCHET_LEASE_SLOT".into(), h.value.clone());
        env.insert(
            "RATCHET_LEASE_INDEX".into(),
            h.slot.saturating_add(1).to_string(),
        );
        if let Some(l) = &h.lease {
            env.insert("RATCHET_LEASE_DIR".into(), l.dir.clone());
        }
        env.extend(h.env());
    }
    env
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn memory_reads_from_meminfo() {
        let text = "MemTotal:       16000000 kB\nMemFree:  1000 kB\nMemAvailable:    4000000 kB\n";
        assert_eq!(from_meminfo(text), Some(75));
        assert_eq!(from_meminfo("MemTotal: 0 kB\n"), None);
        assert_eq!(
            first_number("System-wide memory free percentage: 63%"),
            Some(63)
        );
    }
}
