//! Leases: a heavier resource, as a running stack, brought up once and used by many processes in turn.
//!
//! A lease is a resource with an `up` command. `lease up` reserves one of its slots (each slot's value is
//! its name in the pool, as a stack's slug), runs `up`, then `ready` until it succeeds, and records it as
//! up; a later `lease up` hands out the one already up (`share = true`, the default) rather than bring
//! up another. A process using it is recorded as a user while it does (`lease run`, or [`using`]), and
//! when none has used it for `idle` seconds it is brought down: `down`, then each `cleanup`, every one
//! with the slot's name in `RATCHET_LEASE_SLOT`, so a team's hook can drop that slot's databases or
//! volumes. A slot whose `up` was cut off (its process gone) is brought down the same way.
//!
//! Expiry is noticed by whoever looks: every `lease` command and `gate reap` bring expired leases down
//! first, and a runner calls [`reap`] between its runs.

use crate::config::{Config, Resource};
use crate::proc;
use crate::slots::{self, Hold, LeaseState, User};
use client::{Error, Result};
use std::path::Path;
use std::time::{Duration, Instant};

/// How `lease up` goes.
#[derive(Clone, Debug)]
pub struct UpOpts {
    /// Who asks, in words.
    pub label: String,
    /// Bring up another slot even when one is up.
    pub new: bool,
    /// How long to wait for a slot, or for one coming up, before deferring.
    pub wait: Duration,
    /// The directory it is brought up from, in `RATCHET_LEASE_DIR`.
    pub dir: String,
}

/// The outcome of `lease up`.
pub enum Upped {
    /// A slot that is up: one brought up now, or one that was (`reused`).
    Up {
        /// The slot.
        hold: Box<Hold>,
        /// Whether it was up already.
        reused: bool,
    },
    /// None could be had, and why.
    Deferred(Vec<String>),
}

fn lease_of(cfg: &Config, name: &str) -> Result<Resource> {
    let r = cfg.resource(name)?.clone();
    if !r.is_lease() {
        return Err(Error::new(format!(
            "`{name}` is a gate, not a lease: `ratchet gate run {name} -- ...`; a lease has `up`"
        )));
    }
    Ok(r)
}

fn prune(h: &mut Hold) {
    if let Some(l) = h.lease.as_mut() {
        l.users.retain(|u| proc::alive(u.pid, &u.started));
    }
}

fn run_step(
    cfg: &Config,
    r: &Resource,
    h: &Hold,
    what: &str,
    argv: &[String],
    timeout: Duration,
    still: &mut dyn FnMut(&str),
) -> Result<proc::Ended> {
    let dir = h
        .lease
        .as_ref()
        .map(|l| l.dir.clone())
        .filter(|d| !d.is_empty() && Path::new(d).is_dir())
        .map_or_else(|| cfg.root.clone(), std::path::PathBuf::from);
    let mut say = |t: &str| still(&format!("{} {}: {t}", r.name, what));
    proc::run(
        &proc::Run {
            argv: argv.to_vec(),
            cwd: dir,
            env: slots::command_env(cfg, r, Some(h)),
            timeout: Some(timeout),
            output: proc::Output::Stderr,
        },
        &mut say,
    )
}

/// Brings a slot down: `down`, then each `cleanup`. The slot is freed when all of them succeed;
/// otherwise it stays, marked `failed` with why, for `lease down` to try again.
pub fn teardown(cfg: &Config, r: &Resource, h: &Hold, still: &mut dyn FnMut(&str)) -> Result<()> {
    let timeout = Duration::from_secs(r.up_timeout);
    let mut failed: Vec<String> = Vec::new();
    let steps: Vec<(&str, Vec<String>)> = r
        .down
        .iter()
        .map(|d| ("down", d.clone()))
        .chain(r.cleanup.iter().map(|c| ("cleanup", c.clone())))
        .collect();
    for (what, argv) in &steps {
        match run_step(cfg, r, h, what, argv, timeout, still) {
            Ok(e) if e.ok() => {}
            Ok(e) => failed.push(format!("`{}` {}", argv.join(" "), e.text())),
            Err(e) => failed.push(e.0),
        }
    }
    let _lock = slots::lock(cfg, &r.name)?;
    if failed.is_empty() {
        slots::clear(cfg, &r.name, h.slot);
        return Ok(());
    }
    let mut h = h.clone();
    if let Some(l) = h.lease.as_mut() {
        l.state = "failed".into();
        l.error = Some(failed.join("; "));
    }
    slots::write(cfg, &h)?;
    Err(Error::new(format!(
        "{} {} didn't come down cleanly: {}; `ratchet lease down {} --slot {}` tries again",
        r.name,
        h.value,
        failed.join("; "),
        r.name,
        h.value
    )))
}

/// Brings down every lease nobody has used for its `idle` seconds, and every one whose `up` or `down`
/// was cut off. Says what it brought down; a failure to is said and kept.
pub fn reap(cfg: &Config, still: &mut dyn FnMut(&str)) -> Result<Vec<String>> {
    let at = slots::now();
    let mut out = Vec::new();
    for r in cfg.resources.values().filter(|r| r.is_lease()) {
        let mut doomed: Vec<(Hold, String)> = Vec::new();
        {
            let _lock = slots::lock(cfg, &r.name)?;
            for mut h in slots::read(cfg, r).into_iter().flatten() {
                prune(&mut h);
                let Some(l) = h.lease.clone() else { continue };
                let why = match l.state.as_str() {
                    "up" if r.idle > 0
                        && l.users.is_empty()
                        && at.saturating_sub(l.last_used) >= r.idle =>
                    {
                        Some(format!("unused for {}s", at.saturating_sub(l.last_used)))
                    }
                    "starting" | "stopping" if !proc::alive(h.pid, &h.started) => Some(format!(
                        "its {} was cut off",
                        if l.state == "starting" {
                            "`up`"
                        } else {
                            "`down`"
                        }
                    )),
                    _ => None,
                };
                match why {
                    Some(why) => {
                        h.pid = std::process::id();
                        h.started = proc::started(h.pid);
                        if let Some(l) = h.lease.as_mut() {
                            l.state = "stopping".into();
                        }
                        slots::write(cfg, &h)?;
                        doomed.push((h, why));
                    }
                    None => slots::write(cfg, &h)?,
                }
            }
        }
        for (h, why) in doomed {
            match teardown(cfg, r, &h, still) {
                Ok(()) => out.push(format!("{} {} brought down: {why}", r.name, h.value)),
                Err(e) => out.push(e.0),
            }
        }
    }
    Ok(out)
}

/// Brings a lease up, or hands out the one that is (`share`). Waits up to `opts.wait` for a slot, or for
/// a slot another process is bringing up, then defers. An `up` that fails or a `ready` that never
/// succeeds brings the slot down again and is an error.
pub fn up(cfg: &Config, name: &str, opts: &UpOpts, still: &mut dyn FnMut(&str)) -> Result<Upped> {
    let r = lease_of(cfg, name)?;
    for line in reap(cfg, still)? {
        still(&line);
    }
    let started = Instant::now();
    let me = std::process::id();
    let hold = loop {
        let why: Vec<String> = {
            let _lock = slots::lock(cfg, name)?;
            let mut held = slots::read(cfg, &r);
            for h in held.iter_mut().flatten() {
                prune(h);
            }
            let state = |h: &Hold| {
                h.lease
                    .as_ref()
                    .map(|l| l.state.clone())
                    .unwrap_or_default()
            };
            if r.share
                && !opts.new
                && let Some(h) = held.iter().flatten().find(|h| state(h) == "up")
            {
                let mut h = h.clone();
                if let Some(l) = h.lease.as_mut() {
                    l.last_used = slots::now();
                }
                slots::write(cfg, &h)?;
                return Ok(Upped::Up {
                    hold: Box::new(h),
                    reused: true,
                });
            }
            let coming = held
                .iter()
                .flatten()
                .find(|h| state(h) == "starting" && proc::alive(h.pid, &h.started));
            let free = held.iter().filter(|s| s.is_none()).count();
            match held.iter().position(Option::is_none) {
                _ if r.share && !opts.new && coming.is_some() => vec![format!(
                    "{name} {} is coming up (pid {})",
                    coming.map(|h| h.value.clone()).unwrap_or_default(),
                    coming.map_or(0, |h| h.pid)
                )],
                None => vec![format!("all {} of `{name}` are up or held", r.slots())],
                Some(i) => {
                    let why = slots::conditions(cfg, &r, free);
                    if why.is_empty() {
                        let at = slots::now();
                        let h = Hold {
                            resource: name.to_string(),
                            slot: i,
                            value: r.values.get(i).cloned().unwrap_or_default(),
                            token: format!("{name}.{}.lease", i.saturating_add(1)),
                            label: opts.label.clone(),
                            since: at,
                            pid: me,
                            started: proc::started(me),
                            until: None,
                            lease: Some(LeaseState {
                                state: "starting".into(),
                                last_used: at,
                                users: Vec::new(),
                                dir: opts.dir.clone(),
                                error: None,
                            }),
                        };
                        slots::write(cfg, &h)?;
                        break h;
                    }
                    why
                }
            }
        };
        if started.elapsed() >= opts.wait {
            return Ok(Upped::Deferred(why));
        }
        std::thread::sleep(Duration::from_millis(r.poll_ms));
    };
    still(&format!("{name}: bringing up {}", hold.value));
    let up = r.up.clone().unwrap_or_default();
    let ended = run_step(
        cfg,
        &r,
        &hold,
        "up",
        &up,
        Duration::from_secs(r.up_timeout),
        still,
    );
    let failed = match ended {
        Ok(e) if e.ok() => None,
        Ok(e) => Some(format!("`{}` {}", up.join(" "), e.text())),
        Err(e) => Some(e.0),
    };
    let failed = failed.or_else(|| {
        let ready = r.ready.clone()?;
        let deadline = Instant::now() + Duration::from_secs(r.ready_timeout);
        let mut last;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match run_step(
                cfg,
                &r,
                &hold,
                "ready",
                &ready,
                left.min(Duration::from_secs(60))
                    .max(Duration::from_millis(100)),
                still,
            ) {
                Ok(e) if e.ok() => return None,
                Ok(e) => last = e.text(),
                Err(e) => return Some(e.0),
            }
            if Instant::now() >= deadline {
                return Some(format!(
                    "`{}` didn't succeed within {}s (last {last})",
                    ready.join(" "),
                    r.ready_timeout
                ));
            }
            std::thread::sleep(Duration::from_millis(r.ready_every_ms).min(left));
        }
    });
    if let Some(why) = failed {
        let brought = teardown(cfg, &r, &hold, still);
        return Err(Error::new(format!(
            "{name} {} didn't come up: {why}; {}",
            hold.value,
            match brought {
                Ok(()) => "brought down again".to_string(),
                Err(e) => e.0,
            }
        )));
    }
    let _lock = slots::lock(cfg, name)?;
    let mut hold = hold;
    if let Some(l) = hold.lease.as_mut() {
        l.state = "up".into();
        l.last_used = slots::now();
    }
    slots::write(cfg, &hold)?;
    Ok(Upped::Up {
        hold: Box::new(hold),
        reused: false,
    })
}

fn chosen(r: &Resource, held: &[Option<Hold>], which: Option<&str>) -> Result<Vec<Hold>> {
    let all: Vec<Hold> = held.iter().flatten().cloned().collect();
    match which {
        None => Ok(all),
        Some(w) => {
            let one: Vec<Hold> = all
                .into_iter()
                .filter(|h| h.value == w || h.slot.saturating_add(1).to_string() == w)
                .collect();
            if one.is_empty() {
                return Err(Error::new(format!("{} has no slot `{w}` up", r.name)));
            }
            Ok(one)
        }
    }
}

/// Brings down a lease's slots (one, by its value or number, or all): refused while a live process uses
/// one, unless `force`. `forget` frees the record without running anything.
pub fn down(
    cfg: &Config,
    name: &str,
    which: Option<&str>,
    force: bool,
    forget: bool,
    still: &mut dyn FnMut(&str),
) -> Result<Vec<String>> {
    let r = lease_of(cfg, name)?;
    let picked = {
        let _lock = slots::lock(cfg, name)?;
        let mut held = slots::read(cfg, &r);
        for h in held.iter_mut().flatten() {
            prune(h);
        }
        let picked = chosen(&r, &held, which)?;
        for h in &picked {
            let users = h.lease.as_ref().map_or(0, |l| l.users.len());
            if users > 0 && !force {
                return Err(Error::new(format!(
                    "{name} {} is in use by {users} process(es): --force to bring it down anyway",
                    h.value
                )));
            }
        }
        if forget {
            for h in &picked {
                slots::clear(cfg, name, h.slot);
            }
        } else {
            for h in &picked {
                let mut h = h.clone();
                h.pid = std::process::id();
                h.started = proc::started(h.pid);
                if let Some(l) = h.lease.as_mut() {
                    l.state = "stopping".into();
                }
                slots::write(cfg, &h)?;
            }
        }
        picked
    };
    let mut out = Vec::new();
    if forget {
        return Ok(picked
            .iter()
            .map(|h| format!("{name} {} forgotten; nothing was run", h.value))
            .collect());
    }
    let mut errors = Vec::new();
    for h in &picked {
        match teardown(cfg, &r, h, still) {
            Ok(()) => out.push(format!("{name} {} brought down", h.value)),
            Err(e) => errors.push(e.0),
        }
    }
    if !errors.is_empty() {
        return Err(Error::new(errors.join("; ")));
    }
    if out.is_empty() {
        out.push(format!("{name}: nothing is up"));
    }
    Ok(out)
}

/// Marks a lease's slot used now.
pub fn touch(cfg: &Config, name: &str, which: Option<&str>) -> Result<usize> {
    let r = lease_of(cfg, name)?;
    let _lock = slots::lock(cfg, name)?;
    let held = slots::read(cfg, &r);
    let picked = chosen(&r, &held, which)?;
    for mut h in picked.clone() {
        if let Some(l) = h.lease.as_mut() {
            l.last_used = slots::now();
        }
        slots::write(cfg, &h)?;
    }
    Ok(picked.len())
}

/// A process using a lease's slot, from [`using`] until dropped: the slot isn't idle meanwhile, and is
/// marked used when it ends.
pub struct Using {
    cfg: Config,
    resource: Resource,
    slot: usize,
    user: User,
}

/// Records this process as using a slot that is up.
pub fn using(cfg: &Config, hold: &Hold) -> Result<Using> {
    let r = lease_of(cfg, &hold.resource)?;
    let _lock = slots::lock(cfg, &r.name)?;
    let Some(Some(mut h)) = slots::read(cfg, &r).into_iter().nth(hold.slot) else {
        return Err(Error::new(format!("{} {} isn't up", r.name, hold.value)));
    };
    let pid = std::process::id();
    let user = User {
        pid,
        started: proc::started(pid),
    };
    if let Some(l) = h.lease.as_mut() {
        l.users.push(user.clone());
        l.last_used = slots::now();
    }
    slots::write(cfg, &h)?;
    Ok(Using {
        cfg: cfg.clone(),
        resource: r,
        slot: hold.slot,
        user,
    })
}

impl Drop for Using {
    fn drop(&mut self) {
        let Ok(_lock) = slots::lock(&self.cfg, &self.resource.name) else {
            return;
        };
        if let Some(Some(mut h)) = slots::read(&self.cfg, &self.resource)
            .into_iter()
            .nth(self.slot)
        {
            if let Some(l) = h.lease.as_mut() {
                if let Some(i) = l.users.iter().position(|u| *u == self.user) {
                    l.users.remove(i);
                }
                l.last_used = slots::now();
            }
            let _ = slots::write(&self.cfg, &h);
        }
    }
}
