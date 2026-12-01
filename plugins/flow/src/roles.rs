//! Roles: who drafts an intent's checks and plan (`drafter`), and who reviews the plan
//! (`plan-reviewer`). A role names agents, none, one or several, and no agent is built in or preferred:
//! with none, a person does the step.
//!
//! [`runners`] is the one seam between a role and what answers for it. Today an agent is a command,
//! `[flow.agents.<name>] command = [...]`; an agent plugin, or an agent hosted elsewhere (a tracker's own
//! agents, answering by a comment or a document found by polling), is another [`Runner`] behind the same
//! function. What a runner gives back is an [`Answer`]: a document now, or a handle to come back with.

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
}

/// The runners configured for a role, in order. **The seam**: an agent plugin or a hosted agent is
/// wired in here, and nothing else in the plugin knows how an agent runs. Today each name in
/// `[flow.roles] <role>` is `[flow.agents.<name>] command`. A role naming no agents gives none.
pub fn runners(config: &Json, role: &str) -> Result<Vec<Box<dyn Runner>>> {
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
    let mut out: Vec<Box<dyn Runner>> = Vec::new();
    for name in names {
        let argv: Vec<String> = config
            .pointer(&format!("/agents/{name}/command"))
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
                "[flow.roles] {role} names `{name}`, and [flow.agents.{name}] has no command"
            )));
        }
        out.push(Box::new(Local { name, argv }));
    }
    Ok(out)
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
    let started = std::time::Instant::now();
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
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
    })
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
        let d = runners(&cfg, "drafter").unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].name(), "one");
        let r = runners(&cfg, "plan-reviewer").unwrap();
        assert_eq!(
            r.iter().map(|x| x.name()).collect::<Vec<_>>(),
            ["two", "three"]
        );
        assert!(runners(&json!({}), "drafter").unwrap().is_empty());
        assert!(
            runners(&json!({ "roles": { "drafter": [] } }), "drafter")
                .unwrap()
                .is_empty()
        );
        let missing = json!({ "roles": { "drafter": ["nobody"] } });
        assert!(runners(&missing, "drafter").is_err());
        assert!(runners(&cfg, "author").is_err());
    }
}
