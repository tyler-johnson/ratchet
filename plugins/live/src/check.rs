//! Live checks: the frozen criteria whose command starts `live:<tool>`, run on a machine that has the
//! tool's resources, each under the tool's gates and lease, and signed as one evidence event per
//! criterion through the core's evidence path.
//!
//! What decides whether a criterion runs is the kernel's state of its obligation on the proposal, as
//! `status` gives it: `unmet` runs; `met` doesn't, since evidence that is current there (made there, or
//! narrowed evidence carrying from an earlier revision whose reads are unchanged) already counts; nor
//! does `refuted` or `disputed`, since a fail that is current stays current whatever passes later
//! (judging §3), and `waived`. So a revision that touched only docs or tests carries a narrowed pass with
//! no run, and a change under what a check read runs it again.

use crate::store::Store;
use client::plugin::Plugin;
use client::{Error, Result};
use ratchet_gate::{Config as Gates, lease, proc, slots};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a tool is, from `[live.tools.<tool>]`.
#[derive(Clone, Debug, Default)]
pub struct Tool {
    /// Its name.
    pub name: String,
    /// Arguments put before the criterion's own, as a test runner.
    pub command: Vec<String>,
    /// Gates a run holds a slot of.
    pub gates: Vec<String>,
    /// A lease a run uses, brought up when it isn't.
    pub lease: Option<String>,
    /// What a run reads, as name patterns, when neither `--reads` nor the command says.
    pub reads: Vec<String>,
    /// How many times a fail is run again before it is called one.
    pub retries: u32,
    /// What a fail and then a pass signs: `pass`, `fail` or `unable`.
    pub flaky: String,
    /// Whether a fail is run on the commons' head too, to tell a regression from what was broken there.
    pub compare_base: bool,
    /// What a fail that fails on the head too signs: `fail` or `unable`.
    pub pre_existing: String,
    /// Seconds a run may take.
    pub timeout: u64,
    /// Whether files a run leaves in `RATCHET_LIVE_ARTIFACTS` go to the store.
    pub artifacts: bool,
    /// Why it needs a person, when it does: it is then never run here, and its criteria are for the user.
    pub person: Option<String>,
}

fn strs(v: Option<&Json>) -> Vec<String> {
    match v {
        Some(Json::Array(a)) => a
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_string)
            .collect(),
        Some(Json::String(s)) => s.split_whitespace().map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

impl Tool {
    /// The tool `[live.tools.<name>]` configures, if it does.
    pub fn of(config: &Json, name: &str) -> Result<Option<Tool>> {
        let Some(t) = config.pointer(&format!("/tools/{name}")) else {
            return Ok(None);
        };
        let s = |k: &str| t.get(k).and_then(Json::as_str).map(str::to_string);
        let flaky = s("flaky").unwrap_or_else(|| "pass".into());
        let pre = s("pre_existing").unwrap_or_else(|| "fail".into());
        if !["pass", "fail", "unable"].contains(&flaky.as_str()) {
            return Err(Error::new(format!(
                "[live.tools.{name}] flaky is pass, fail or unable"
            )));
        }
        if !["fail", "unable"].contains(&pre.as_str()) {
            return Err(Error::new(format!(
                "[live.tools.{name}] pre_existing is fail or unable"
            )));
        }
        Ok(Some(Tool {
            name: name.to_string(),
            command: strs(t.get("command")),
            gates: strs(t.get("gates")),
            lease: s("lease"),
            reads: strs(t.get("reads")),
            retries: t
                .get("retries")
                .and_then(Json::as_u64)
                .map_or(0, |n| u32::try_from(n.min(10)).unwrap_or(0)),
            flaky,
            compare_base: t
                .get("compare_base")
                .and_then(Json::as_bool)
                .unwrap_or(false),
            pre_existing: pre,
            timeout: t.get("timeout").and_then(Json::as_u64).unwrap_or(1800),
            artifacts: t.get("artifacts").and_then(Json::as_bool).unwrap_or(true),
            person: s("person"),
        }))
    }
}

/// One attempt.
#[derive(Clone, Debug)]
struct Attempt {
    side: &'static str,
    result: &'static str,
    ended: String,
    ms: u64,
}

impl Attempt {
    fn json(&self) -> Json {
        json!({ "on": self.side, "result": self.result, "ended": self.ended, "ms": self.ms })
    }
}

/// What a run is given.
struct RunCtx<'a> {
    p_env: &'a BTreeMap<String, String>,
    gates: &'a [(String, String)],
    lease: &'a [(String, String)],
    criterion: &'a str,
    tool: &'a Tool,
    proposal: &'a str,
    scratch: &'a Path,
}

fn attempt(
    ctx: &RunCtx,
    argv: &[String],
    dir: &Path,
    revision: &str,
    side: &'static str,
    n: u32,
    still: &mut dyn FnMut(&str),
) -> Result<(Attempt, Vec<String>)> {
    let scratch = ctx.scratch;
    let artifacts = scratch.join(format!("artifacts-{side}-{n}"));
    let reads = scratch.join(format!("reads-{side}-{n}"));
    std::fs::create_dir_all(&artifacts)?;
    let mut env = ctx.p_env.clone();
    env.extend(ctx.gates.iter().cloned());
    env.extend(ctx.lease.iter().cloned());
    for (k, v) in [
        ("RATCHET_LIVE_CHECK", ctx.criterion.to_string()),
        ("RATCHET_LIVE_TOOL", ctx.tool.name.clone()),
        ("RATCHET_LIVE_PROPOSAL", ctx.proposal.to_string()),
        ("RATCHET_LIVE_REVISION", revision.to_string()),
        ("RATCHET_LIVE_DIR", dir.display().to_string()),
        ("RATCHET_LIVE_SIDE", side.to_string()),
        ("RATCHET_LIVE_ATTEMPT", n.to_string()),
        ("RATCHET_LIVE_ARTIFACTS", artifacts.display().to_string()),
        ("RATCHET_LIVE_READS", reads.display().to_string()),
    ] {
        env.insert(k.into(), v);
    }
    let ended = proc::run(
        &proc::Run {
            argv: argv.to_vec(),
            cwd: dir.to_path_buf(),
            env,
            timeout: Some(Duration::from_secs(ctx.tool.timeout)),
            output: proc::Output::Stderr,
        },
        still,
    );
    let said: Vec<String> = std::fs::read_to_string(&reads)
        .map(|t| {
            t.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let a = match ended {
        Ok(e) if e.ok() => Attempt {
            side,
            result: "pass",
            ended: e.text(),
            ms: e.ms,
        },
        // Too slow says nothing about the change: the machine, or the stack, was.
        Ok(e) if e.timed_out => Attempt {
            side,
            result: "unable",
            ended: e.text(),
            ms: e.ms,
        },
        Ok(e) => Attempt {
            side,
            result: "fail",
            ended: e.text(),
            ms: e.ms,
        },
        Err(e) => Attempt {
            side,
            result: "unable",
            ended: e.0,
            ms: 0,
        },
    };
    Ok((a, said))
}

/// One criterion as the flow plugin's `criteria` query gives it, and what happens to it.
#[derive(Clone, Debug)]
pub struct Item {
    /// The proposal.
    pub proposal: String,
    /// Its short id.
    pub short: String,
    /// The criterion's id, as `C1`.
    pub id: String,
    /// The obligation's id.
    pub obligation: String,
    /// The obligation's state on the proposal, or `unbound`.
    pub state: String,
    /// What happens: `run`, `carries`, `current`, `user`, `unbound`, `untooled`, `not live`.
    pub plan: String,
    /// Why, in words.
    pub why: String,
    /// The criterion's row.
    pub row: Json,
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// What would happen to each criterion of a proposal's intent: the live ones, and the ones for a person.
pub fn plan(p: &mut Plugin, summary: &Json) -> Result<Vec<Item>> {
    let id = s(summary, "/id").to_string();
    let got = p.ask(
        "query",
        json!({ "plugin": "flow", "method": "criteria", "params": { "proposal": id } }),
    )?;
    let states: BTreeMap<String, String> = summary
        .get("obligations")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .map(|o| (s(o, "/id").to_string(), s(o, "/state").to_string()))
        .collect();
    let config = p.config().clone();
    let mut out = Vec::new();
    for row in got
        .get("criteria")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let ob = s(row, "/obligation").to_string();
        let state = states.get(&ob).cloned().unwrap_or_else(|| "unbound".into());
        let method = s(row, "/method");
        let tool = row.get("tool").and_then(Json::as_str);
        let (plan, why) = match tool {
            None if method == "inspection" || method == "demonstration" => (
                "user",
                format!(
                    "for the user: shown by {method}, a person records it with `ratchet evidence record --obligation {}`",
                    s(row, "/id")
                ),
            ),
            None => ("not live", String::new()),
            Some(t) => match Tool::of(&config, t)? {
                None => ("untooled", format!("no [live.tools.{t}] here: not run")),
                Some(tool) if tool.person.is_some() => (
                    "user",
                    format!("for the user: {}", tool.person.clone().unwrap_or_default()),
                ),
                Some(_) if state == "unbound" => (
                    "unbound",
                    format!(
                        "doesn't bind {}: its change misses the check's names, or it is an adopted line's revision no member's sync has bound yet",
                        s(summary, "/short")
                    ),
                ),
                Some(_) if state == "met" => (
                    "carries",
                    "met: evidence current here counts, not run".into(),
                ),
                Some(_) if state == "unmet" => ("run", String::new()),
                Some(_) if state == "doesn't bind" => {
                    ("current", "doesn't bind this proposal: not run".into())
                }
                Some(_) => (
                    "current",
                    format!("{state}: a current fail stays current whatever passes later, not run"),
                ),
            },
        };
        if plan == "not live" {
            continue;
        }
        out.push(Item {
            proposal: id.clone(),
            short: s(summary, "/short").to_string(),
            id: s(row, "/id").to_string(),
            obligation: ob,
            state,
            plan: plan.to_string(),
            why,
            row: row.clone(),
        });
    }
    Ok(out)
}

/// What a run of a proposal's live checks did.
#[derive(Default)]
pub struct Outcome {
    /// Evidence drafts, one per criterion run.
    pub drafts: Vec<Json>,
    /// Criteria deferred, with why.
    pub deferred: Vec<String>,
}

/// The options of `live check`.
pub struct Opts {
    /// `--reads`, over a tool's and the command's own.
    pub reads: Vec<String>,
    /// `--only C1,C2`.
    pub only: Vec<String>,
    /// How long to wait for gates and leases.
    pub wait: Option<Duration>,
}

fn kind_for(p: &mut Plugin, commons: &str, row: &Json) -> Result<Option<String>> {
    for k in row
        .get("kinds")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
    {
        let may = p.ask(
            "may",
            json!({ "action": format!("evidence/{k}"), "commons": commons }),
        )?;
        if may.get("may").and_then(Json::as_bool) == Some(true) {
            return Ok(Some(k.to_string()));
        }
    }
    Ok(None)
}

/// Runs a proposal's live checks that are due, and drafts their evidence.
pub fn run(
    p: &mut Plugin,
    summary: &Json,
    items: &[Item],
    opts: &Opts,
    gates: &Gates,
    store: Option<&Store>,
) -> Result<Outcome> {
    let mut out = Outcome::default();
    let due: Vec<&Item> = items
        .iter()
        .filter(|i| i.plan == "run" && (opts.only.is_empty() || opts.only.contains(&i.id)))
        .collect();
    if due.is_empty() {
        return Ok(out);
    }
    let revision = summary
        .get("revision")
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            Error::new(format!(
                "{}: no revision here; fetch it",
                s(summary, "/short")
            ))
        })?;
    let commons = s(summary, "/commons").to_string();
    let config = p.config().clone();
    let scratch = tempdir()?;
    let checkout = p.ask(
        "domain",
        json!({ "method": "checkout", "params": { "revision": revision } }),
    )?;
    let dir = PathBuf::from(s(&checkout, "/dir"));
    let mut base: Option<(String, PathBuf)> = None;
    let p_env = p.env.clone();
    let result = (|| -> Result<()> {
        for item in due {
            let tool_name = s(&item.row, "/tool").to_string();
            let Some(tool) = Tool::of(&config, &tool_name)? else {
                continue;
            };
            let Some(kind) = kind_for(p, &commons, &item.row)? else {
                p.say(format!(
                    "live: {} {}: this key may give none of the kinds it takes ({}): not run",
                    item.short,
                    item.id,
                    item.row
                        .get("kinds")
                        .map(Json::to_string)
                        .unwrap_or_default()
                ))?;
                continue;
            };
            let rest: Vec<String> = item
                .row
                .get("run")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let argv: Vec<String> = tool.command.iter().cloned().chain(rest).collect();
            if argv.is_empty() {
                p.say(format!(
                    "live: {} {}: live:{tool_name} names no command, and the tool none",
                    item.short, item.id
                ))?;
                continue;
            }
            // Gates first, then the lease, each deferring the criterion when it won't open in time.
            let wait = opts.wait.unwrap_or_else(|| {
                Duration::from_secs(config.get("wait").and_then(Json::as_u64).unwrap_or(0))
            });
            let label = format!("live {} {}", item.short, item.id);
            let guard = if tool.gates.is_empty() {
                None
            } else {
                match slots::take(
                    gates,
                    &tool.gates,
                    &slots::Who::me(&label),
                    wait,
                    &mut |l| {
                        let _ = p.say(format!("live: {l}"));
                    },
                )? {
                    slots::Taken::Held(g) => Some(g),
                    slots::Taken::Deferred(why) => {
                        out.deferred.push(format!(
                            "{} {}: {}",
                            item.short,
                            item.id,
                            why.join("; ")
                        ));
                        continue;
                    }
                }
            };
            let mut using = None;
            let mut lease_env: Vec<(String, String)> = Vec::new();
            if let Some(l) = &tool.lease {
                let o = lease::UpOpts {
                    label: label.clone(),
                    new: false,
                    wait,
                    dir: dir.display().to_string(),
                };
                match lease::up(gates, l, &o, &mut |t| {
                    let _ = p.say(format!("live: {t}"));
                })? {
                    lease::Upped::Up { hold, .. } => {
                        let r = gates.resource(l)?;
                        lease_env = slots::command_env(gates, r, Some(&hold))
                            .into_iter()
                            .filter(|(k, _)| k.starts_with("RATCHET_LEASE"))
                            .collect();
                        using = Some(lease::using(gates, &hold)?);
                    }
                    lease::Upped::Deferred(why) => {
                        out.deferred.push(format!(
                            "{} {}: {}",
                            item.short,
                            item.id,
                            why.join("; ")
                        ));
                        continue;
                    }
                }
            }
            let gate_env = guard.as_ref().map(slots::Guard::env).unwrap_or_default();
            let ctx = RunCtx {
                p_env: &p_env,
                gates: &gate_env,
                lease: &lease_env,
                criterion: &item.id,
                tool: &tool,
                proposal: &item.proposal,
                scratch: &scratch,
            };
            let mut attempts: Vec<Attempt> = Vec::new();
            let mut said_reads = Vec::new();
            let mut last_n = 0;
            for n in 1..=tool.retries.saturating_add(1) {
                let (a, r) = attempt(&ctx, &argv, &dir, &revision, "proposal", n, &mut |l| {
                    let _ = p.say(format!("live: {l}"));
                })?;
                let done = a.result == "pass";
                attempts.push(a);
                said_reads = r;
                last_n = n;
                if done {
                    break;
                }
            }
            let any_pass = attempts.iter().any(|a| a.result == "pass");
            let all_unable = attempts.iter().all(|a| a.result == "unable");
            let mut result = if any_pass {
                if attempts.len() == 1 {
                    "pass".to_string()
                } else {
                    tool.flaky.clone()
                }
            } else if all_unable {
                "unable".to_string()
            } else {
                "fail".to_string()
            };
            let mut classification: Option<&str> = None;
            let mut base_json = Json::Null;
            if result == "fail" && tool.compare_base {
                if base.is_none() {
                    let head = p.ask("domain", json!({ "method": "head" }))?;
                    if let Some(h) = head.get("revision").and_then(Json::as_str) {
                        let c = p.ask(
                            "domain",
                            json!({ "method": "checkout", "params": { "revision": h } }),
                        )?;
                        base = Some((h.to_string(), PathBuf::from(s(&c, "/dir"))));
                    }
                }
                if let Some((h, bdir)) = &base {
                    let (a, _) = attempt(&ctx, &argv, bdir, h, "base", 1, &mut |l| {
                        let _ = p.say(format!("live: {l}"));
                    })?;
                    classification = match a.result {
                        "pass" => Some("regression"),
                        "fail" => Some("pre-existing"),
                        _ => None,
                    };
                    base_json = json!({ "revision": h, "result": a.result, "ended": a.ended });
                    attempts.push(a);
                    if classification == Some("pre-existing") {
                        result = tool.pre_existing.clone();
                    }
                }
            }
            drop(using);
            drop(guard);
            // What it read: --reads, else what the command wrote, else the tool's.
            let mut reads = if !opts.reads.is_empty() {
                opts.reads.clone()
            } else if !said_reads.is_empty() {
                said_reads
            } else {
                tool.reads.clone()
            };
            if !reads.is_empty() {
                let may = p.ask(
                    "may",
                    json!({ "action": format!("narrow/{kind}"), "commons": commons }),
                )?;
                if may.get("may").and_then(Json::as_bool) != Some(true) {
                    p.say(format!(
                        "live: {} {}: this key may not narrow `{kind}` evidence, so it names the whole tree and carries nowhere",
                        item.short, item.id
                    ))?;
                    reads.clear();
                }
            }
            let mut artifacts = Vec::new();
            if tool.artifacts
                && let Some(store) = store
            {
                let from = scratch.join(format!("artifacts-proposal-{last_n}"));
                let mut files: Vec<PathBuf> = std::fs::read_dir(&from)
                    .map(|d| {
                        d.flatten()
                            .map(|e| e.path())
                            .filter(|p| p.is_file())
                            .collect()
                    })
                    .unwrap_or_default();
                files.sort();
                for f in files.iter().take(16) {
                    match store.put(f) {
                        Ok(a) => {
                            p.say(format!(
                                "live: {} {}: {} at {}",
                                item.short, item.id, a.name, a.link
                            ))?;
                            artifacts.push(a.json());
                        }
                        Err(e) => p.say(format!(
                            "live: {} {}: {} not stored: {e}",
                            item.short,
                            item.id,
                            f.display()
                        ))?,
                    }
                }
            }
            let tries = attempts.iter().filter(|a| a.side == "proposal").count();
            let mut note = format!(
                "live:{tool_name} {} on {}: {result}",
                argv.join(" "),
                item.short
            );
            if any_pass && tries > 1 {
                note.push_str(&format!(
                    " (passed on attempt {tries} of {}: flaky)",
                    tool.retries.saturating_add(1)
                ));
            } else if !any_pass && tries > 1 {
                note.push_str(&format!(" ({tries} attempts)"));
            }
            if let Some(c) = classification {
                note.push_str(&format!("; {c} on the commons' head"));
            }
            let reason = match (result.as_str(), classification) {
                ("unable", Some("pre-existing")) => Some(
                    "fails on the commons' head too: pre-existing, not this change's".to_string(),
                ),
                ("unable", _) if any_pass => {
                    Some("flaky: failed, then passed on a retry".to_string())
                }
                ("unable", _) => Some(attempts.last().map(|a| a.ended.clone()).unwrap_or_default()),
                _ => None,
            };
            p.say(format!("live: {} {}: {note}", item.short, item.id))?;
            let mut d = json!({
                "kind": "evidence", "obligation": item.obligation, "proposal": item.proposal,
                "result": result, "revision": revision, "note": note,
                "extra": { "live": {
                    "check": item.id, "tool": tool_name, "command": argv,
                    "attempts": attempts.iter().map(Attempt::json).collect::<Vec<_>>(),
                    "base": base_json, "classification": classification,
                    "artifacts": artifacts,
                } },
            });
            if let Some(o) = d.as_object_mut() {
                if let Some(r) = reason {
                    o.insert("reason".into(), json!(r));
                }
                if !reads.is_empty() {
                    o.insert("reads".into(), json!(reads));
                }
            }
            out.drafts.push(d);
        }
        Ok(())
    })();
    let _ = p.ask(
        "domain",
        json!({ "method": "release", "params": { "dir": dir.display().to_string() } }),
    );
    if let Some((_, b)) = &base {
        let _ = p.ask(
            "domain",
            json!({ "method": "release", "params": { "dir": b.display().to_string() } }),
        );
    }
    let _ = std::fs::remove_dir_all(&scratch);
    result.map(|()| out)
}

fn tempdir() -> Result<PathBuf> {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let d = std::env::temp_dir().join(format!("ratchet-live-{:x}-{}", n, std::process::id()));
    std::fs::create_dir_all(&d)?;
    Ok(d)
}
