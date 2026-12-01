//! `ratchet-pipeline`: the pipelines that produce Ratchet's review events, each step a session-runner
//! role (`ratchet session run --role <role>`), and everything signed through the existing commands
//! (`finding add`, `review done`, `finding decide`, `propose`).
//!
//! | Pipeline | For the work action | Steps |
//! | --- | --- | --- |
//! | review (the brief) | `review` | the reviewer roles in parallel; their findings merged, placed on the diff, deduplicated against the line's findings and nits dropped; the verifier role on each; signed; the round, with what it asks the author. A later pass (a second opinion) on the same proposal once the brief passed, verified by another role |
//! | respond | `respond`, `recheck`, `reply`, `mechanical` | the responder role on the queue's items in a configured order; its replies through the forge's reply command and its decisions through `finding decide`; a round that shrinks neither the open findings nor the delta held for a person |
//! | implement | `implement` | the planner role on the frozen intent, then the author role on the plan, its self-check (the runner's), then the proposal |
//!
//! Nothing here knows an agent, a forge or a team: roles name agents (`[session.role.<role>]`), the
//! steps' prompts are generic and replaced by files, and every threshold is `[pipeline]`'s.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod config;
pub mod findings;
pub mod implement;
pub mod prompts;
pub mod respond;
pub mod review;
pub mod step;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "pipeline".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![CommandDef {
            name: "pipeline".into(),
            about: "pipeline run [--kind review|respond|implement] [--proposal P]: the work item's pipeline, its steps session-runner roles; pipeline show: the configured pipelines"
                .into(),
        }],
        hooks: Vec::new(),
        config: Some("pipeline".into()),
        kinds: Vec::new(),
        emits: Vec::new(),
        queries: vec!["capacity".into()],
    })
}

/// The query `capacity`, for `ratchet work` with `[work] capacity = "pipeline"`: whether this machine
/// has room, and an agent, for every role the action's pipeline starts with, as `ratchet-session`
/// says of each. An action no pipeline runs is the session runner's to say.
fn capacity(p: &mut Plugin) -> Result<Json> {
    let cfg = config::Settings::load(p)?;
    let action = s(&p.request, "/params/action").to_string();
    let roles: Vec<String> = match kind_of_action(&action) {
        Some("review") => cfg.review.reviewers.clone(),
        Some("respond") => vec![cfg.respond.role.clone()],
        Some("implement") => vec![cfg.implement.role.clone()],
        _ => Vec::new(),
    };
    if roles.is_empty() {
        let a = query(p, "session", "capacity", json!({ "action": action }));
        return Ok(if a.is_null() {
            json!({ "free": true })
        } else {
            a
        });
    }
    for role in roles {
        let a = query(
            p,
            "session",
            "capacity",
            json!({ "action": action, "role": role }),
        );
        if a.get("free").and_then(Json::as_bool) == Some(false) {
            return Ok(a);
        }
    }
    Ok(json!({ "free": true }))
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            // `ratchet pipeline <sub>` comes as the command `<sub>`, the plugin being named `pipeline`.
            let mut args = p.args();
            let mut sub = p.field("command").unwrap_or("").to_string();
            if sub == "pipeline" {
                sub = if args.is_empty() {
                    "show".into()
                } else {
                    args.remove(0)
                };
            }
            let (_, opts) = plugin::flags(&args, &[]);
            match sub.as_str() {
                "run" => run(p, &opts),
                "show" => show(p),
                other => Err(Error::new(format!("no `pipeline {other}`: run or show"))),
            }
        }
        "query" if p.field("method") == Some("capacity") => capacity(p),
        "query" => Ok(Json::Null),
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!(
            "ratchet-pipeline doesn't answer `{other}`"
        ))),
    }
}

/// Which pipeline a work action runs.
pub fn kind_of_action(action: &str) -> Option<&'static str> {
    match action {
        "review" => Some("review"),
        "respond" | "recheck" | "reply" | "mechanical" => Some("respond"),
        "implement" => Some("implement"),
        _ => None,
    }
}

/// `pipeline run [--kind K] [--proposal P]`: the pipeline for the work item in `RATCHET_WORK_ITEM`.
fn run(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let cfg = config::Settings::load(p)?;
    let work = work_item(p, opts);
    let action = s(&work, "/action").to_string();
    let kind = match opts.get("kind") {
        Some(k) => k.clone(),
        None => kind_of_action(&action).map(str::to_string).ok_or_else(|| {
            Error::new(format!(
                "no pipeline for the work action `{action}`: pass --kind review|respond|implement"
            ))
        })?,
    };
    let outcome = match kind.as_str() {
        "review" => review::run(p, &cfg, &work)?,
        "respond" => respond::run(p, &cfg, &work)?,
        "implement" => implement::run(p, &cfg, &work)?,
        other => {
            return Err(Error::new(format!(
                "no pipeline `{other}`: review, respond or implement"
            )));
        }
    };
    match &outcome {
        Outcome::Held(why) => p.say(format!("pipeline: held: {why}"))?,
        Outcome::Failed(why) => p.say(format!("pipeline: failed: {why}"))?,
        Outcome::Done(_) => {}
    }
    Ok(outcome.answer(&cfg))
}

/// How a pipeline ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Done, with what it says.
    Done(String),
    /// Held for a person, with why.
    Held(String),
    /// Failed, with why.
    Failed(String),
}

impl Outcome {
    /// The command's answer, with the exit status `ratchet work run` reads.
    pub fn answer(&self, cfg: &config::Settings) -> Json {
        match self {
            Outcome::Done(said) => json!({ "exit_status": 0, "outcome": "done", "said": said }),
            Outcome::Held(why) => {
                json!({ "exit_status": cfg.held_exit, "outcome": "held", "why": why })
            }
            Outcome::Failed(why) => json!({ "exit_status": 1, "outcome": "failed", "why": why }),
        }
    }
}

/// `pipeline show`: what each pipeline runs, as configured.
fn show(p: &mut Plugin) -> Result<Json> {
    let cfg = config::Settings::load(p)?;
    let r = &cfg.review;
    p.say(format!(
        "review: reviewers {} in parallel, then {}; blocks at {} confirmed, asks the author at {}, off the delta at {}",
        list_or(&r.reviewers, "none"),
        if r.verifier.is_empty() {
            "no verifier".to_string()
        } else {
            format!("the verifier {}", r.verifier)
        },
        r.block,
        r.ask,
        r.late
    ))?;
    for (name, pass) in &cfg.passes {
        p.say(format!(
            "review pass `{name}` once the brief passes: {} verified by {}",
            list_or(&pass.reviewers, "none"),
            pass.verifier
        ))?;
    }
    p.say(format!(
        "respond: the {} role, in the order {}",
        cfg.respond.role,
        cfg.respond.order.join(", ")
    ))?;
    p.say(format!(
        "implement: {}the {} role, then the proposal",
        if cfg.implement.planner.is_empty() {
            String::new()
        } else {
            format!("the {} role's plan, then ", cfg.implement.planner)
        },
        cfg.implement.role
    ))?;
    Ok(json!({}))
}

fn list_or(v: &[String], none: &str) -> String {
    if v.is_empty() {
        none.to_string()
    } else {
        v.join(", ")
    }
}

/// The work item: `RATCHET_WORK_ITEM`, with `--proposal` over its detail.
fn work_item(p: &Plugin, opts: &BTreeMap<String, String>) -> Json {
    let mut item = p
        .var("RATCHET_WORK_ITEM")
        .and_then(|t| serde_json::from_str::<Json>(t).ok())
        .unwrap_or_else(|| json!({}));
    if let Some(k) = opts.get("kind")
        && s(&item, "/action").is_empty()
    {
        put(&mut item, "action", json!(k));
    }
    if let Some(given) = opts.get("proposal") {
        if item.get("detail").is_none_or(|d| !d.is_object()) {
            put(&mut item, "detail", json!({}));
        }
        if let Some(d) = item.get_mut("detail") {
            put(d, "proposal", json!(given));
        }
    }
    item
}

// ---- small things every module uses

/// A string at a JSON pointer, or "".
pub fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// A list of strings.
pub fn strs(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Sets a field of a JSON object; anything else is left as it is.
pub fn put(v: &mut Json, key: &str, value: Json) {
    if let Some(o) = v.as_object_mut() {
        o.insert(key.to_string(), value);
    }
}

/// Milliseconds since the epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The repository's root, as the core sent it.
pub fn repo(p: &Plugin) -> Result<PathBuf> {
    p.field("repo")
        .map(PathBuf::from)
        .ok_or_else(|| Error::new("the core sent no repository"))
}

/// Runs git in `dir` with the plugin's environment, and gives its output, trimmed.
pub fn git(p: &Plugin, dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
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

/// `<git common dir>/ratchet/pipeline`, the clone's own.
pub fn state_dir(p: &Plugin) -> Result<PathBuf> {
    let root = repo(p)?;
    let dir = PathBuf::from(git(p, &root, &["rev-parse", "--git-common-dir"])?);
    let dir = if dir.is_absolute() {
        dir
    } else {
        root.join(dir)
    };
    let dir = dir.join("ratchet").join("pipeline");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// A proposal's summary by id or revision, or null.
pub fn status(p: &mut Plugin, given: &str) -> Json {
    if given.is_empty() {
        return Json::Null;
    }
    let st = p
        .ask("status", json!({ "proposal": given }))
        .unwrap_or(Json::Null);
    if !st.is_null() {
        return st;
    }
    p.ask("status", json!({ "revision": given }))
        .unwrap_or(Json::Null)
}

/// Another plugin's query through the core, or null.
pub fn query(p: &mut Plugin, plugin: &str, method: &str, params: Json) -> Json {
    p.ask(
        "query",
        json!({ "plugin": plugin, "method": method, "params": params }),
    )
    .unwrap_or(Json::Null)
}

/// The first JSON value in an agent's answer: the whole text, or the first object or array in it, as
/// inside a fenced block.
pub fn json_in(text: &str) -> Option<Json> {
    let t = text.trim();
    if let Ok(v) = serde_json::from_str::<Json>(t) {
        return Some(v);
    }
    for (i, c) in t.char_indices() {
        if c != '{' && c != '[' {
            continue;
        }
        let rest = t.get(i..)?;
        let mut de = serde_json::Deserializer::from_str(rest).into_iter::<Json>();
        if let Some(Ok(v)) = de.next() {
            return Some(v);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn an_answer_is_read_from_the_first_json_in_it() {
        assert_eq!(json_in("[1, 2]"), Some(json!([1, 2])));
        assert_eq!(
            json_in("Here it is:\n```json\n{ \"findings\": [] }\n```\nDone."),
            Some(json!({ "findings": [] }))
        );
        assert_eq!(json_in("nothing here"), None);
        assert_eq!(kind_of_action("reply"), Some("respond"));
        assert_eq!(kind_of_action("evidence"), None);
    }
}
