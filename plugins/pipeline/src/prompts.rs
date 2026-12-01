//! What each step is asked, after its role's own prompt: generic, and replaced by a team's text or
//! file. `[pipeline.prompts] <role>` or `<role>_file` for one role (as `"reviewer.security_file"`),
//! else `<step>` or `<step>_file` for every role of the step (`reviewer`, `verifier`, `planner`,
//! `author`, `responder`); a file's path is from the repository's root. `{input}` and `{output}` in
//! the text are the step's files, as every other session value is (the session runner renders it).

use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::Value as Json;

/// The task text for a role at a step.
pub fn task(p: &Plugin, step: &str, role: &str) -> Result<String> {
    let cfg = p.config().get("prompts").cloned().unwrap_or(Json::Null);
    for key in [role, step] {
        if let Some(t) = cfg
            .get(key)
            .and_then(Json::as_str)
            .filter(|t| !t.is_empty())
        {
            return Ok(t.to_string());
        }
        if let Some(path) = cfg.get(format!("{key}_file")).and_then(Json::as_str) {
            let full = std::path::Path::new(p.field("repo").unwrap_or(".")).join(path);
            return std::fs::read_to_string(&full)
                .map_err(|e| Error::new(format!("can't read {}: {e}", full.display())));
        }
    }
    Ok(default(step).to_string())
}

/// The default for a step.
pub fn default(step: &str) -> &'static str {
    match step {
        "reviewer" => REVIEWER,
        "verifier" => VERIFIER,
        "planner" => PLANNER,
        "author" => AUTHOR,
        "responder" => RESPONDER,
        _ => "",
    }
}

const REVIEWER: &str = "Review the proposal described in {input} as the {role}: what your role's name says to look \
for, on the revision checked out here. When its `scope` is `delta`, look only at the files and lines in `delta`; the \
rest was reviewed before. Don't raise anything in `known_findings` again. For each problem, write one entry to \
{output} as JSON: { \"findings\": [ { \"summary\": \"at most 140 characters\", \"severity\": \"low|medium|high|critical\", \
\"category\": \"a word, as question or nit\", \"path\": \"a file\", \"lines\": \"12-18\", \"detail\": \"why it is wrong\", \
\"repro\": \"a command that fails while it holds, if a test can show it\", \"criterion\": \"the id of a frozen criterion \
nothing in the change covers, if that is the finding\" } ] }. Write { \"findings\": [] } when there is nothing. No names \
of people and no customer text.";

const VERIFIER: &str = "Check each finding in {input} against the revision checked out here, independently of \
whoever raised it. Where a test can show it, write and run a reproduction: a command that fails while the finding \
holds. Write {output} as JSON: { \"verdicts\": [ { \"id\": \"N1\", \"verdict\": \"confirmed|refuted|unverified\", \
\"repro\": \"the command you ran, if it shows it\", \"note\": \"what you saw\" } ] }, one entry per finding. Confirmed \
means you saw it hold; refuted means you saw it doesn't; anything else is unverified.";

const PLANNER: &str = "Plan the change the intent in {input} asks for, against its frozen criteria, which the change \
must meet and may not weaken. Write the plan as Markdown to {output}: the files to change, the tests that show each \
criterion, and the order. Change nothing in the repository.";

const AUTHOR: &str = "Make the change the intent in {input} asks for, following the plan in it, with tests that show \
each frozen criterion. Commit, push, and propose it with `ratchet propose`. Write a line saying what you did to \
{output}.";

const RESPONDER: &str = "Handle the items in {input}, in the order given there, as the author of this work. Fix what \
blocks and what failed, commit and push. For each finding under `asks`, decide once: fix it, defer it, or don't \
fix it, with a reason of at most 140 characters. Write {output} as JSON: { \"replies\": [ { \"to\": \"thread:<id>, \
comment:<id>, review:<id> or top\", \"body\": \"your reply\" } ], \"decisions\": [ { \"finding\": \"F...\", \"decision\": \
\"fix|defer|wontfix\", \"reason\": \"why\" } ], \"summary\": \"what you did\" }.";
