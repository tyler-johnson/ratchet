//! A pipeline's step: one session-runner role, run as `ratchet session run --role <role>` with the
//! step's values, so each step gets everything a session does (room on the machine, its worktree,
//! files it can't edit, restarts, questions, holds and teardown). Steps of one stage run at once, each
//! a process of its own, and the pipeline waits for every one before it goes on: nothing is signed, and
//! nobody is asked anything, until every role of the stage has answered.
//!
//! A step's values: `task` (what the pipeline asks, after the role's own prompt), `input` (a file the
//! pipeline wrote: what the step works from) and `output` (where the step writes its answer, also
//! `RATCHET_OUTPUT`; a hosted agent's text lands there), and `result_file`, where the runner keeps the
//! session's result, its pushed head included.

use crate::config::Settings;
use crate::{repo, s};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::Value as Json;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A step to run.
#[derive(Clone, Debug)]
pub struct Step {
    /// The session role.
    pub role: String,
    /// What it is asked, after its role's prompt.
    pub task: String,
    /// The document it works from, written to its input file.
    pub input: String,
}

/// How a step ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Its session was ready.
    Ready,
    /// Held for a person, with why.
    Held(String),
    /// Failed, with why.
    Failed(String),
}

/// What a step gave.
#[derive(Clone, Debug)]
pub struct Done {
    /// Its role.
    pub role: String,
    /// How it ended.
    pub ended: Ended,
    /// What it wrote to its output file, or "".
    pub output: String,
    /// The session's result as the runner kept it, or null.
    pub result: Json,
}

impl Done {
    /// The head its session pushed or fetched, if any.
    pub fn head(&self) -> String {
        match s(&self.result, "/head") {
            "" => s(&self.result, "/fetched/head").to_string(),
            h => h.to_string(),
        }
    }
}

fn label(role: &str) -> String {
    role.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect()
}

struct Running {
    role: String,
    child: Child,
    output: PathBuf,
    result: PathBuf,
    log: PathBuf,
}

/// Runs steps at once, each a `session run` of its role, and waits for every one. Says every minute
/// which still run, so the core doesn't take the silence for a hang.
pub fn run_all(p: &mut Plugin, cfg: &Settings, dir: &Path, steps: &[Step]) -> Result<Vec<Done>> {
    std::fs::create_dir_all(dir)?;
    let root = repo(p)?;
    let mut running: Vec<Running> = Vec::new();
    for (n, step) in steps.iter().enumerate() {
        let base = format!("{n}-{}", label(&step.role));
        let (input, output, result, log) = (
            dir.join(format!("{base}.input")),
            dir.join(format!("{base}.output")),
            dir.join(format!("{base}.result.json")),
            dir.join(format!("{base}.log")),
        );
        std::fs::write(&input, &step.input)?;
        for old in [&output, &result] {
            let _ = std::fs::remove_file(old);
        }
        // The task names its own files and role; the runner renders the role's prompt around it.
        let task = step
            .task
            .replace("{input}", &input.to_string_lossy())
            .replace("{output}", &output.to_string_lossy())
            .replace("{role}", &step.role);
        let values = [
            format!("task={task}"),
            format!("input={}", input.to_string_lossy()),
            format!("output={}", output.to_string_lossy()),
            format!("result_file={}", result.to_string_lossy()),
        ];
        // Without `--push`: steps run at once, and each would fetch and push the events ref at the
        // same moment. What a step signs (a question) goes out with the next sync.
        let mut argv = cfg.ratchet.clone();
        argv.extend(["session", "run", "--role", &step.role].map(str::to_string));
        argv.extend(values.iter().cloned());
        let (program, rest) = argv
            .split_first()
            .ok_or_else(|| Error::new("[pipeline] ratchet is empty"))?;
        let out = std::fs::File::create(&log)?;
        let child = Command::new(program)
            .args(rest)
            .current_dir(&root)
            .env_clear()
            .envs(&p.env)
            .stdin(Stdio::null())
            .stdout(out.try_clone()?)
            .stderr(out)
            .spawn()
            .map_err(|e| Error::new(format!("couldn't start {program} for {}: {e}", step.role)))?;
        p.say(format!("pipeline: {} started", step.role))?;
        running.push(Running {
            role: step.role.clone(),
            child,
            output,
            result,
            log,
        });
    }
    let started = Instant::now();
    let mut said = Instant::now();
    let mut codes: Vec<Option<Option<i32>>> = running.iter().map(|_| None).collect();
    loop {
        for (r, code) in running.iter_mut().zip(codes.iter_mut()) {
            if code.is_none()
                && let Some(st) = r.child.try_wait()?
            {
                *code = Some(st.code());
            }
        }
        if codes.iter().all(Option::is_some) {
            break;
        }
        if said.elapsed() >= Duration::from_secs(60) {
            let left: Vec<&str> = running
                .iter()
                .zip(&codes)
                .filter(|(_, c)| c.is_none())
                .map(|(r, _)| r.role.as_str())
                .collect();
            p.say(format!(
                "pipeline: {} still at it ({} min)",
                left.join(", "),
                started.elapsed().as_secs() / 60
            ))?;
            said = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(cfg.poll_ms));
    }
    let mut out = Vec::new();
    for (r, code) in running.into_iter().zip(codes) {
        let output = std::fs::read_to_string(&r.output).unwrap_or_default();
        let result: Json = std::fs::read_to_string(&r.result)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Json::Null);
        let log = std::fs::read_to_string(&r.log).unwrap_or_default();
        let code = code.flatten();
        let why = || {
            let w = s(&result, "/why");
            if !w.is_empty() {
                return w.to_string();
            }
            log.lines()
                .rev()
                .find(|l| l.contains("held:") || l.contains("failed") || l.contains("error"))
                .or_else(|| log.lines().rev().find(|l| !l.trim().is_empty()))
                .unwrap_or("it said nothing")
                .trim()
                .to_string()
        };
        let ended = match code {
            Some(0) => Ended::Ready,
            Some(c) if u64::try_from(c).ok() == Some(cfg.held_exit) => Ended::Held(why()),
            Some(c) => Ended::Failed(format!("exit {c}: {}", why())),
            None => Ended::Failed(format!("stopped by a signal: {}", why())),
        };
        p.say(format!(
            "pipeline: {} {}",
            r.role,
            match &ended {
                Ended::Ready => "answered".to_string(),
                Ended::Held(w) => format!("held: {w}"),
                Ended::Failed(w) => format!("failed: {w}"),
            }
        ))?;
        out.push(Done {
            role: r.role,
            ended,
            output,
            result,
        });
    }
    Ok(out)
}

/// The first step that didn't end ready, as a pipeline's outcome: held over failed.
pub fn unready(done: &[Done]) -> Option<crate::Outcome> {
    let held = done.iter().find_map(|d| match &d.ended {
        Ended::Held(w) => Some(crate::Outcome::Held(format!("{} is held: {w}", d.role))),
        _ => None,
    });
    if held.is_some() {
        return held;
    }
    done.iter().find_map(|d| match &d.ended {
        Ended::Failed(w) => Some(crate::Outcome::Failed(format!("{} failed: {w}", d.role))),
        _ => None,
    })
}

/// Runs a `ratchet` command to its end with the plugin's environment, in the repository: what it
/// printed, or why it failed.
pub fn ratchet(p: &Plugin, cfg: &Settings, args: &[&str]) -> Result<String> {
    let argv = cfg.ratchet_argv(args);
    command(p, &argv)
}

/// Runs a command to its end with the plugin's environment, in the repository.
pub fn command(p: &Plugin, argv: &[String]) -> Result<String> {
    let (program, rest) = argv
        .split_first()
        .ok_or_else(|| Error::new("an empty command"))?;
    let out = Command::new(program)
        .args(rest)
        .current_dir(repo(p)?)
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("couldn't start {program}: {e}")))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if out.status.success() {
        Ok(text)
    } else {
        Err(Error::new(format!(
            "`{}` failed: {}",
            argv.iter().take(4).cloned().collect::<Vec<_>>().join(" "),
            text.trim()
        )))
    }
}
