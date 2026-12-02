//! `ratchet-agent-claude`: Claude Code as an agent plugin (`docs/plugins.md` §8a), one implementation
//! of the interface among any number. It runs locally, in a `ratchet mux` session the runner opens: its
//! `launch` gives the interactive `claude` command with the session's settings, charter and prompt, and
//! its `resume` the same with `--continue`. It can't say what a session is doing (`status: false`), so
//! the runner watches the screen; it reads the tokens a session used from Claude Code's own transcripts.
//!
//! Everything it passes is in `[agent-claude]`, so a team changes flags without changing code.

use client::plugin::{self, Io, Plugin};
use client::protocol::{Describe, VERSION};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "agent-claude".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["agent".into()],
        commands: Vec::new(),
        hooks: Vec::new(),
        config: Some("agent-claude".into()),
        kinds: Vec::new(),
        emits: Vec::new(),
        queries: Vec::new(),
    })
}

/// What it can do, as the agent method `describe` says.
pub fn capabilities() -> Json {
    json!({ "kind": "local", "resume": true, "status": false, "usage": true,
            "prompt": false, "asks": false, "stop": false })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "agent" => {
            let params = p.request.get("params").cloned().unwrap_or(Json::Null);
            let cfg = p.config().clone();
            match p.field("method").unwrap_or("") {
                "describe" => Ok(capabilities()),
                "check" => Ok(check(p, &cfg)),
                "launch" => Ok(json!({ "argv": argv(&cfg, &params, false) })),
                "resume" => Ok(json!({ "argv": argv(&cfg, &params, true) })),
                "status" => Ok(json!({ "state": "unknown" })),
                "usage" => Ok(usage(p, &cfg, &params)),
                "ask" => ask(p, &cfg, &params),
                other => Err(Error::new(format!("agent-claude has no `{other}`"))),
            }
        }
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!(
            "ratchet-agent-claude doesn't answer `{other}`"
        ))),
    }
}

fn text<'a>(cfg: &'a Json, key: &str, default: &'a str) -> &'a str {
    cfg.get(key).and_then(Json::as_str).unwrap_or(default)
}

fn list(cfg: &Json, key: &str, default: &[&str]) -> Vec<String> {
    cfg.get(key)
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_else(|| default.iter().map(|x| (*x).to_string()).collect())
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// The command a session runs: `command` (`claude`), `args`, the settings (`settings_flag`,
/// `--settings`) and charter (`charter_flag`, `--append-system-prompt-file`) the runner rendered, then
/// on a resume `resume_args` (`--continue`), and last the prompt.
pub fn argv(cfg: &Json, params: &Json, resume: bool) -> Vec<String> {
    let mut v = vec![text(cfg, "command", "claude").to_string()];
    v.extend(list(cfg, "args", &[]));
    for (key, flag, default) in [
        ("/settings", "settings_flag", "--settings"),
        ("/charter", "charter_flag", "--append-system-prompt-file"),
    ] {
        let path = s(params, key);
        let flag = text(cfg, flag, default);
        if !path.is_empty() && !flag.is_empty() {
            v.push(flag.to_string());
            v.push(path.to_string());
        }
    }
    if resume {
        v.extend(list(cfg, "resume_args", &["--continue"]));
    }
    let prompt = s(params, "/prompt");
    if !prompt.is_empty() {
        v.push(prompt.to_string());
    }
    v
}

/// The command a document task runs: `command`, `args`, then `ask_args` (`-p`).
pub fn ask_argv(cfg: &Json) -> Vec<String> {
    let mut v = vec![text(cfg, "command", "claude").to_string()];
    v.extend(list(cfg, "args", &[]));
    v.extend(list(cfg, "ask_args", &["-p"]));
    v
}

/// A document task: the prompt and the document on its standard input, its answer from its output.
fn ask(p: &Plugin, cfg: &Json, params: &Json) -> Result<Json> {
    use std::io::Write;
    let argv = ask_argv(cfg);
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::new("[agent-claude] command is empty"))?;
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| Error::new(format!("couldn't start {program}: {e}")))?;
    let input = format!("{}\n\n{}", s(params, "/prompt"), s(params, "/input"));
    let stdin = child.stdin.take();
    let writer = std::thread::spawn(move || {
        if let Some(mut w) = stdin {
            let _ = w.write_all(input.as_bytes());
        }
    });
    let out = child.wait_with_output()?;
    let _ = writer.join();
    if !out.status.success() {
        return Err(Error::new(format!(
            "{program} failed ({})",
            out.status
                .code()
                .map_or_else(|| "a signal".to_string(), |c| format!("exit {c}"))
        )));
    }
    Ok(json!({ "text": String::from_utf8_lossy(&out.stdout) }))
}

fn home_path(p: &Plugin, given: &str) -> PathBuf {
    match given.strip_prefix("~/") {
        Some(rest) => PathBuf::from(p.var("HOME").unwrap_or("")).join(rest),
        None => PathBuf::from(given),
    }
}

/// Installed when `command --version` runs; logged in when `check_command` exits 0, else when an API
/// key is set or the credentials file (`credentials`, `~/.claude.json`) names an account, else unknown.
fn check(p: &Plugin, cfg: &Json) -> Json {
    let bin = text(cfg, "command", "claude");
    let installed = Command::new(bin)
        .arg("--version")
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|st| st.success());
    if !installed {
        return json!({ "ok": false, "installed": false, "logged_in": null,
                       "why": format!("`{bin} --version` didn't run: is it installed, or [agent-claude] command set?") });
    }
    let custom = list(cfg, "check_command", &[]);
    let logged_in: Option<bool> = if let Some((program, args)) = custom.split_first() {
        Some(
            Command::new(program)
                .args(args)
                .env_clear()
                .envs(&p.env)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|st| st.success()),
        )
    } else if p.var("ANTHROPIC_API_KEY").is_some() {
        Some(true)
    } else {
        let creds = home_path(p, text(cfg, "credentials", "~/.claude.json"));
        std::fs::read_to_string(creds)
            .ok()
            .and_then(|t| serde_json::from_str::<Json>(&t).ok())
            .map(|j| j.get("oauthAccount").is_some_and(|a| !a.is_null()))
            .filter(|ok| *ok)
    };
    match logged_in {
        Some(false) => json!({ "ok": false, "installed": true, "logged_in": false,
                               "why": "not logged in: run it once by hand and log in" }),
        other => json!({ "ok": true, "installed": true, "logged_in": other, "limits": null }),
    }
}

/// Where Claude Code keeps a directory's transcripts: `projects` (`~/.claude/projects`), then the
/// directory with every character but letters and digits made `-`.
pub fn transcripts(projects: &Path, cwd: &str) -> PathBuf {
    let name: String = cwd
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    projects.join(name)
}

/// Tokens a session used, summed from its transcripts' `message.usage`.
fn usage(p: &Plugin, cfg: &Json, params: &Json) -> Json {
    let cwd = match s(params, "/worktree") {
        "" => s(params, "/cwd"),
        w => w,
    };
    if cwd.is_empty() {
        return Json::Null;
    }
    let dir = transcripts(
        &home_path(p, text(cfg, "projects", "~/.claude/projects")),
        cwd,
    );
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Json::Null;
    };
    let (mut input, mut output) = (0u64, 0u64);
    for e in rd.flatten() {
        if e.path().extension().is_none_or(|x| x != "jsonl") {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(e.path()) else {
            continue;
        };
        for line in t.lines() {
            let Ok(j) = serde_json::from_str::<Json>(line) else {
                continue;
            };
            let Some(u) = j.pointer("/message/usage") else {
                continue;
            };
            let n = |k: &str| u.get(k).and_then(Json::as_u64).unwrap_or(0);
            input = input
                .saturating_add(n("input_tokens"))
                .saturating_add(n("cache_read_input_tokens"))
                .saturating_add(n("cache_creation_input_tokens"));
            output = output.saturating_add(n("output_tokens"));
        }
    }
    json!({ "input_tokens": input, "output_tokens": output })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn its_commands_come_from_its_table() {
        let params =
            json!({ "settings": "/run/s.json", "charter": "/run/c.md", "prompt": "do it" });
        assert_eq!(
            argv(&json!({}), &params, false),
            strs(&[
                "claude",
                "--settings",
                "/run/s.json",
                "--append-system-prompt-file",
                "/run/c.md",
                "do it"
            ])
        );
        assert_eq!(
            argv(&json!({}), &json!({ "prompt": "go on" }), true),
            strs(&["claude", "--continue", "go on"])
        );
        let cfg = json!({ "command": "/opt/c", "args": ["--model", "x"], "charter_flag": "",
                          "resume_args": ["--resume", "last"] });
        assert_eq!(
            argv(&cfg, &params, true),
            strs(&[
                "/opt/c",
                "--model",
                "x",
                "--settings",
                "/run/s.json",
                "--resume",
                "last",
                "do it"
            ])
        );
        assert_eq!(ask_argv(&json!({})), strs(&["claude", "-p"]));
        assert_eq!(
            transcripts(Path::new("/h/p"), "/a/b.c"),
            PathBuf::from("/h/p/-a-b-c")
        );
    }
}
