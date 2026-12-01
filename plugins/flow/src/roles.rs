//! Roles: who drafts an intent's checks and plan (`drafter`), and who reviews the plan
//! (`plan-reviewer`). A role names agents, none, one or several, and no agent is built in or preferred:
//! with none, a person does the step.
//!
//! [`runners`] is the one seam between a role and what answers for it. A role's agents are named where
//! every role's are, `[session.role.<role>] agents` (`ratchet-session`'s query `roles`), and each is an
//! agent plugin (`docs/plugins.md` §8a), local or hosted, asked its `ask` method through the core. Kept
//! as an alias: `[flow.roles] <role>` names the agents instead, and a name with `[flow.agents.<name>]
//! command` is a command on this machine rather than a plugin. What a runner gives back is an
//! [`Answer`]: a document now, or a handle to come back with.

use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

/// The roles this plugin asks agents to fill.
pub const ROLES: [&str; 2] = ["drafter", "plan-reviewer"];

/// What a role's agent is asked: its role, the issue, the prompt, and the document it works on.
#[derive(Clone, Debug)]
pub struct Task {
    /// `drafter` or `plan-reviewer`.
    pub role: String,
    /// The issue's key.
    pub issue: String,
    /// What it is asked to do, from config or the default.
    pub prompt: String,
    /// The document: the issue rendered, for a drafter; the draft, for a reviewer.
    pub input: String,
}

/// An agent's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The document it wrote.
    Ready(String),
    /// Not yet: a handle to resume with, as a hosted agent that answers later gives.
    Waiting(String),
}

/// Something that answers for a role.
pub trait Runner: Send + Sync {
    /// The agent's name, as config names it.
    fn name(&self) -> &str;
    /// Asks it.
    fn ask(&self, task: &Task) -> Result<Answer>;
    /// Comes back for an answer it said it would give.
    fn resume(&self, task: &Task, handle: &str) -> Result<Answer>;
    /// The agent plugin it is, if it is one: asked through the core, on the plugin's own thread.
    fn plugin(&self) -> Option<&str> {
        None
    }
}

/// The agents `ratchet-session` names for a role, `[session.role.<role>] agents`; none when it isn't
/// installed.
pub fn session_agents(p: &mut Plugin, role: &str) -> Result<Vec<String>> {
    let a = p.ask(
        "query",
        json!({ "plugin": "session", "method": "roles", "params": { "role": role } }),
    )?;
    Ok(a.get("agents")
        .and_then(Json::as_array)
        .map(|v| {
            v.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default())
}

/// The runners for a role, in order. **The seam**: nothing else in the plugin knows how an agent runs.
/// Names come from `[session.role.<role>] agents`, or from `[flow.roles] <role>` where that is set; a
/// name with `[flow.agents.<name>] command` is that command, and any other an agent plugin. A role
/// naming no agents gives none, and a person does the step.
pub fn runners(p: &mut Plugin, config: &Json, role: &str) -> Result<Vec<Box<dyn Runner>>> {
    if config.pointer(&format!("/roles/{role}")).is_none() {
        let names = session_agents(p, role)?;
        return runners_named(config, role, names);
    }
    runners_of(config, role)
}

/// The runners `[flow.roles]` names.
fn runners_of(config: &Json, role: &str) -> Result<Vec<Box<dyn Runner>>> {
    if !ROLES.contains(&role) {
        return Err(Error::new(format!("no role `{role}`")));
    }
    let names: Vec<String> = match config.pointer(&format!("/roles/{role}")) {
        None | Some(Json::Null) => Vec::new(),
        Some(Json::String(one)) if one.is_empty() => Vec::new(),
        Some(Json::String(one)) => vec![one.clone()],
        Some(Json::Array(a)) => a
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_string)
            .collect(),
        Some(_) => {
            return Err(Error::new(format!(
                "[flow.roles] {role} is a list of agent names"
            )));
        }
    };
    runners_named(config, role, names)
}

/// A runner for each name: `[flow.agents.<name>] command` where it has one, else the agent plugin of
/// that name.
fn runners_named(config: &Json, role: &str, names: Vec<String>) -> Result<Vec<Box<dyn Runner>>> {
    if !ROLES.contains(&role) {
        return Err(Error::new(format!("no role `{role}`")));
    }
    let mut out: Vec<Box<dyn Runner>> = Vec::new();
    for name in names {
        if let Some(table) = config.pointer(&format!("/agents/{name}")) {
            let argv: Vec<String> = table
                .get("command")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            if argv.is_empty() {
                return Err(Error::new(format!(
                    "{role} names `{name}`, and [flow.agents.{name}] has no command"
                )));
            }
            out.push(Box::new(Local { name, argv }));
        } else {
            out.push(Box::new(PluginAgent { name }));
        }
    }
    Ok(out)
}

/// An agent plugin, asked its `ask` method through the core: `{ role, issue, prompt, input, resume }`,
/// answered `{ text }`, or `{ waiting: handle }` to be asked again with it.
struct PluginAgent {
    name: String,
}

impl Runner for PluginAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn ask(&self, _: &Task) -> Result<Answer> {
        Err(Error::new(format!(
            "agent plugin `{}` is asked through the core",
            self.name
        )))
    }

    fn resume(&self, task: &Task, _: &str) -> Result<Answer> {
        self.ask(task)
    }

    fn plugin(&self) -> Option<&str> {
        Some(&self.name)
    }
}

/// Asks an agent plugin a task through the core.
fn ask_plugin(p: &mut Plugin, agent: &str, task: &Task, resume: Option<&str>) -> Result<Answer> {
    let a = p.ask(
        "agent",
        json!({ "plugin": agent, "method": "ask", "params": {
            "role": task.role, "issue": task.issue, "prompt": task.prompt, "input": task.input,
            "resume": resume,
        } }),
    )?;
    if let Some(h) = a.get("waiting").and_then(Json::as_str) {
        return Ok(Answer::Waiting(h.to_string()));
    }
    a.get("text")
        .and_then(Json::as_str)
        .map(|t| Answer::Ready(t.to_string()))
        .ok_or_else(|| Error::new(format!("agent `{agent}` gave neither text nor a handle")))
}

/// The exit status a command gives to say it will answer later, with a handle on its stdout
/// (`EX_TEMPFAIL`).
pub const WAITING: i32 = 75;

/// An agent that is a command on this machine. It reads the prompt and then the document on its
/// standard input and writes its answer on its standard output; its arguments may name `{issue}`,
/// `{role}` and `{input}` (a file holding only the document), and its environment has `RATCHET_ROLE`,
/// `RATCHET_ISSUE` and `RATCHET_INPUT`, and `RATCHET_RESUME` when it is resumed. Exit 0 is an answer,
/// 75 a handle to resume with, anything else a failure.
struct Local {
    name: String,
    argv: Vec<String>,
}

impl Local {
    fn run(&self, task: &Task, resume: Option<&str>) -> Result<Answer> {
        let dir = std::env::temp_dir();
        let nonce = client::hmac::content_digest(
            format!(
                "{} {} {} {:?}",
                task.issue,
                self.name,
                std::process::id(),
                std::time::SystemTime::now()
            )
            .as_bytes(),
        );
        let input = dir.join(format!(
            "ratchet-{}-{}.md",
            task.role,
            nonce.get(7..23).unwrap_or("input")
        ));
        std::fs::write(&input, &task.input)?;
        let path = input.to_string_lossy().into_owned();
        let fields: BTreeMap<&str, &str> = [
            ("issue", task.issue.as_str()),
            ("role", task.role.as_str()),
            ("input", path.as_str()),
        ]
        .into_iter()
        .collect();
        let argv: Vec<String> = self
            .argv
            .iter()
            .map(|a| {
                fields
                    .iter()
                    .fold(a.clone(), |acc, (k, v)| acc.replace(&format!("{{{k}}}"), v))
            })
            .collect();
        let result = self.spawn(&argv, task, &path, resume);
        let _ = std::fs::remove_file(&input);
        result
    }

    fn spawn(
        &self,
        argv: &[String],
        task: &Task,
        input: &str,
        resume: Option<&str>,
    ) -> Result<Answer> {
        let (program, args) = argv
            .split_first()
            .ok_or_else(|| Error::new("an empty command"))?;
        let mut cmd = Command::new(program);
        cmd.args(args)
            .env("RATCHET_ROLE", &task.role)
            .env("RATCHET_ISSUE", &task.issue)
            .env("RATCHET_INPUT", input)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if let Some(h) = resume {
            cmd.env("RATCHET_RESUME", h);
        }
        let mut child = cmd.spawn().map_err(|e| {
            Error::new(format!(
                "agent `{}` couldn't start {program}: {e}",
                self.name
            ))
        })?;
        let text = format!("{}\n\n{}", task.prompt, task.input);
        let stdin = child.stdin.take();
        let writer = std::thread::spawn(move || {
            if let Some(mut s) = stdin {
                let _ = s.write_all(text.as_bytes());
            }
        });
        let out = child.wait_with_output()?;
        let _ = writer.join();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        match out.status.code() {
            Some(0) => Ok(Answer::Ready(stdout)),
            Some(WAITING) => Ok(Answer::Waiting(stdout.trim().to_string())),
            code => Err(Error::new(format!(
                "agent `{}` failed ({})",
                self.name,
                code.map_or_else(|| "a signal".to_string(), |c| format!("exit {c}"))
            ))),
        }
    }
}

impl Runner for Local {
    fn name(&self) -> &str {
        &self.name
    }

    fn ask(&self, task: &Task) -> Result<Answer> {
        self.run(task, None)
    }

    fn resume(&self, task: &Task, handle: &str) -> Result<Answer> {
        self.run(task, Some(handle))
    }
}

/// Asks each runner its task, all at once, saying every minute that they still run, so the core
/// doesn't take the plugin's silence for a hang. A handle in `resume` resumes that runner instead.
pub fn ask_all(
    p: &mut Plugin,
    jobs: &[(&dyn Runner, Task, Option<String>)],
) -> Vec<Result<Answer>> {
    // Agent plugins are asked through the core, on this thread, first; commands then run at once.
    let mut through_core: Vec<Option<Result<Answer>>> = jobs
        .iter()
        .map(|(r, task, resume)| {
            r.plugin()
                .map(|name| ask_plugin(p, name, task, resume.as_deref()))
        })
        .collect();
    let started = std::time::Instant::now();
    let local: Vec<Result<Answer>> = std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .filter(|(r, _, _)| r.plugin().is_none())
            .map(|(r, task, resume)| {
                scope.spawn(move || match resume {
                    Some(h) => r.resume(task, h),
                    None => r.ask(task),
                })
            })
            .collect();
        let mut said = std::time::Instant::now();
        while handles.iter().any(|h| !h.is_finished()) {
            if said.elapsed() > std::time::Duration::from_secs(60) {
                let names: Vec<&str> = jobs.iter().map(|(r, _, _)| r.name()).collect();
                let _ = p.say(format!(
                    "flow: {} still at it ({} min)",
                    names.join(", "),
                    started.elapsed().as_secs() / 60
                ));
                said = std::time::Instant::now();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err(Error::new("an agent's runner panicked")))
            })
            .collect()
    });
    // Back in the jobs' order.
    let mut local = local.into_iter();
    through_core
        .iter_mut()
        .map(|slot| {
            slot.take().unwrap_or_else(|| {
                local
                    .next()
                    .unwrap_or_else(|| Err(Error::new("an agent gave no answer")))
            })
        })
        .collect()
}

/// The default prompts. A team replaces them with `[flow.draft] drafter_prompt` or
/// `plan_reviewer_prompt` (text), or `..._prompt_file` (a path from the repository's root).
pub fn prompt(p: &Plugin, role: &str) -> Result<String> {
    let key = role.replace('-', "_");
    let cfg = p.config().get("draft").cloned().unwrap_or(json!({}));
    if let Some(text) = cfg
        .get(format!("{key}_prompt"))
        .and_then(Json::as_str)
        .filter(|t| !t.is_empty())
    {
        return Ok(text.to_string());
    }
    if let Some(path) = cfg.get(format!("{key}_prompt_file")).and_then(Json::as_str) {
        let full = std::path::Path::new(p.field("repo").unwrap_or(".")).join(path);
        return std::fs::read_to_string(&full)
            .map_err(|e| Error::new(format!("can't read {}: {e}", full.display())));
    }
    Ok(match role {
        "drafter" => DRAFTER.to_string(),
        _ => REVIEWER.to_string(),
    })
}

const DRAFTER: &str = "Draft the acceptance checks and the plan for the issue below. Write Markdown in two \
parts and nothing else. First the acceptance checks: one list item per check, each starting with its id in bold \
and a tag in parentheses naming how it is shown, as `- **C1** (unit test) ...` or `- **C2** (inspection) ...`. \
Each check is one observable pass or fail. A check a command shows ends with run: `<command>`. Then a heading \
`# Plan`, and the plan.";

const REVIEWER: &str = "Review the plan and the acceptance checks below. Answer with the whole document, revised, \
in the same format, or with the single word APPROVED. You may add checks, with new ids, and tighten a check by \
adding words to the end of its text. Never drop a check, and never change or remove a word of one: a revision \
that does is refused, and the checks stay as they were.";

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn a_role_names_none_one_or_several_agents() {
        let cfg = json!({
            "roles": { "drafter": "one", "plan-reviewer": ["two", "three"] },
            "agents": {
                "one": { "command": ["a"] },
                "two": { "command": ["b"] },
                "three": { "command": ["c", "{issue}"] }
            }
        });
        let d = runners_of(&cfg, "drafter").unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].name(), "one");
        assert!(d[0].plugin().is_none(), "a command, by [flow.agents]");
        let r = runners_of(&cfg, "plan-reviewer").unwrap();
        assert_eq!(
            r.iter().map(|x| x.name()).collect::<Vec<_>>(),
            ["two", "three"]
        );
        assert!(runners_of(&json!({}), "drafter").unwrap().is_empty());
        assert!(
            runners_of(&json!({ "roles": { "drafter": [] } }), "drafter")
                .unwrap()
                .is_empty()
        );
        // A name with no command is an agent plugin, asked through the core.
        let plugin = runners_named(&json!({}), "drafter", vec!["agent-x".into()]).unwrap();
        assert_eq!(plugin[0].plugin(), Some("agent-x"));
        let empty = json!({ "roles": { "drafter": ["nobody"] }, "agents": { "nobody": {} } });
        assert!(runners_of(&empty, "drafter").is_err());
        assert!(runners_of(&cfg, "author").is_err());
    }
}
