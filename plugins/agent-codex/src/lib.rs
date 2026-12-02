//! `ratchet-agent-codex`: the Codex CLI as an agent plugin (`docs/plugins.md` §8a), one implementation
//! of the interface among any number. It runs locally, in a `ratchet mux` session the runner opens:
//! `launch` gives the interactive `codex` command with the sandbox and approval policy from its table,
//! and `resume` gives `codex resume <id>` for the session Codex recorded in that worktree. It can't say
//! what a session is doing (`status: false`), so the runner watches the screen. It reads tokens and
//! rate limits from what Codex records on this machine, and keeps a team's budget under them: past a
//! threshold of a window, or a daily count of runs, its check says the limits are spent and the
//! runner's gate `agent:<name>` defers work until they reset.
//!
//! Everything it passes is in its table, so a team changes flags without changing code, and it may be
//! installed under more than one name (`--name`), each with its own table: two Codex profiles on one
//! role.

pub mod limits;
pub mod rollout;

use client::plugin::{self, Io, Plugin};
use client::protocol::{Describe, VERSION};
use client::{Error, Result};
use ratchet_agent_command::exec;
use ratchet_agent_command::template::{self, Values};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Serves one request as the plugin named `name`.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>, name: &str) {
    plugin::serve(io, env, |p| handle(p, name));
}

fn describe(name: &str) -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: name.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["agent".into()],
        commands: Vec::new(),
        hooks: Vec::new(),
        config: Some(name.into()),
        kinds: Vec::new(),
        emits: Vec::new(),
        queries: Vec::new(),
    })
}

/// What it can do, as the agent method `describe` says.
pub fn capabilities(cfg: &Json) -> Json {
    let resume = cfg
        .get("resume_args")
        .and_then(Json::as_array)
        .is_none_or(|a| !a.is_empty());
    json!({ "kind": "local", "resume": resume, "status": false, "usage": true,
            "prompt": false, "asks": false, "stop": false })
}

fn handle(p: &mut Plugin, name: &str) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe(name)),
        "agent" => {
            let params = p.request.get("params").cloned().unwrap_or(Json::Null);
            let cfg = p.config().clone();
            match p.field("method").unwrap_or("") {
                "describe" => Ok(capabilities(&cfg)),
                "check" => check(p, &cfg),
                "launch" => {
                    limits::count_run(p)?;
                    Ok(start(p, &cfg, &params, false))
                }
                "resume" => Ok(start(p, &cfg, &params, true)),
                "status" => Ok(json!({ "state": "unknown" })),
                "usage" => Ok(usage(p, &cfg, &params)),
                "ask" => {
                    limits::count_run(p)?;
                    ask(p, &cfg, &params)
                }
                other => Err(Error::new(format!("{name} has no `{other}`"))),
            }
        }
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!("{name} doesn't answer `{other}`"))),
    }
}

fn text<'a>(cfg: &'a Json, key: &str, default: &'a str) -> &'a str {
    cfg.get(key).and_then(Json::as_str).unwrap_or(default)
}

fn list(cfg: &Json, key: &str, default: &[&str]) -> Json {
    cfg.get(key)
        .filter(|v| v.is_array())
        .cloned()
        .unwrap_or_else(|| json!(default))
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// Codex's home: `home`, else `CODEX_HOME`, else `~/.codex`.
pub fn home(p: &Plugin, cfg: &Json) -> PathBuf {
    let given = text(cfg, "home", "");
    let given = if given.is_empty() {
        p.var("CODEX_HOME").unwrap_or("~/.codex")
    } else {
        given
    };
    match given.strip_prefix("~/") {
        Some(rest) => PathBuf::from(p.var("HOME").unwrap_or("")).join(rest),
        None => PathBuf::from(given),
    }
}

fn lookback(cfg: &Json) -> u64 {
    cfg.get("lookback_days").and_then(Json::as_u64).unwrap_or(7)
}

/// The directory a session runs in: its worktree, else its `cwd`.
fn session_dir(params: &Json) -> &str {
    match s(params, "/worktree") {
        "" => s(params, "/cwd"),
        w => w,
    }
}

/// The flags every start has: the sandbox (`sandbox`, `workspace-write`), the approval policy
/// (`approval`, `never`: nobody is there to approve), each of `config` as `-c`, each of `add_dirs` as
/// `--add-dir`.
fn policy(cfg: &Json, values: &Values) -> Vec<String> {
    let mut v = Vec::new();
    for (key, flag, default) in [
        ("sandbox", "-s", "workspace-write"),
        ("approval", "-a", "never"),
    ] {
        let value = text(cfg, key, default);
        if !value.is_empty() {
            v.push(flag.to_string());
            v.push(value.to_string());
        }
    }
    for (key, flag) in [("config", "-c"), ("add_dirs", "--add-dir")] {
        for item in template::argv(&list(cfg, key, &[]), values) {
            v.push(flag.to_string());
            v.push(item);
        }
    }
    v
}

/// The prompt a session starts with: the charter named first when no `charter_args` pass it.
fn prompt_with_charter(cfg: &Json, values: &Values, prompt: &str) -> String {
    let charter = values.get("charter").cloned().unwrap_or_default();
    let passed = cfg
        .get("charter_args")
        .and_then(Json::as_array)
        .is_some_and(|a| !a.is_empty());
    if charter.is_empty() || passed {
        return prompt.to_string();
    }
    let line = template::render(
        text(
            cfg,
            "charter_prompt",
            "Before anything else, read {charter} and follow it: it is this session's charter.",
        ),
        values,
    )
    .0;
    if line.is_empty() {
        prompt.to_string()
    } else {
        format!("{line}\n\n{prompt}")
    }
}

/// The id of the newest session Codex recorded in a directory, if any.
pub fn codex_session(home: &Path, days: u64, dir: &str) -> Option<String> {
    let files = rollout::files(&home.join("sessions"), days);
    rollout::of_dir(&files, dir)
        .into_iter()
        .map(|(_, id)| id)
        .find(|id| !id.is_empty())
}

/// `launch`: `command args <policy> settings_args charter_args launch_args <prompt>`; `resume`: `command
/// args resume_args <policy> <prompt>`, `resume_args` (`["resume", "{codex_session}"]`) naming the
/// session Codex recorded in the worktree. With none recorded, a resume is a fresh launch with the
/// session's first prompt and the new one after it.
pub fn start(p: &Plugin, cfg: &Json, params: &Json, resume: bool) -> Json {
    let mut values = template::of_params(params);
    let command = text(cfg, "command", "codex").to_string();
    values.insert("command".into(), command.clone());
    let home = home(p, cfg);
    values.insert("home".into(), home.to_string_lossy().into_owned());
    let resume_args = list(cfg, "resume_args", &["resume", "{codex_session}"]);
    let mut resume = resume && resume_args.as_array().is_some_and(|a| !a.is_empty());
    let mut prompt = s(params, "/prompt").to_string();
    if resume {
        match codex_session(&home, lookback(cfg), session_dir(params)) {
            Some(id) => {
                values.insert("codex_session".into(), id);
            }
            None if resume_args.to_string().contains("{codex_session}") => {
                resume = false;
                let first = s(params, "/values/prompt");
                if !first.is_empty() && first != prompt {
                    prompt = format!("{first}\n\n{prompt}");
                }
            }
            None => {}
        }
    }
    let mut v = vec![command];
    v.extend(template::argv(&list(cfg, "args", &[]), &values));
    if resume {
        v.extend(template::argv(&resume_args, &values));
        v.extend(policy(cfg, &values));
    } else {
        v.extend(policy(cfg, &values));
        for key in ["settings_args", "charter_args", "launch_args"] {
            v.extend(template::argv(&list(cfg, key, &[]), &values));
        }
        prompt = prompt_with_charter(cfg, &values, &prompt);
    }
    if !prompt.is_empty() {
        v.push(prompt);
    }
    let mut env = template::env(cfg.get("env"), &values);
    if !text(cfg, "home", "").is_empty() {
        env.insert(
            "CODEX_HOME".into(),
            values.get("home").cloned().unwrap_or_default(),
        );
    }
    json!({ "argv": v, "env": env })
}

/// Installed when `command --version` runs; logged in by `command login status` (`login_args`): exit 0
/// and no "not logged in" in what it prints; then the limits and the budget.
fn check(p: &mut Plugin, cfg: &Json) -> Result<Json> {
    let bin = text(cfg, "command", "codex").to_string();
    let quick = Duration::from_secs(
        cfg.get("check_timeout")
            .and_then(Json::as_u64)
            .unwrap_or(30),
    );
    let none = BTreeMap::new();
    let version = exec::run(
        &[bin.clone(), "--version".into()],
        &p.env,
        &none,
        None,
        None,
        quick,
    );
    if !version.as_ref().is_ok_and(exec::Ran::ok) {
        return Ok(json!({ "ok": false, "installed": false, "logged_in": null,
                    "why": format!("`{bin} --version` didn't run: is Codex installed, or its command set?") }));
    }
    let mut login = vec![bin.clone()];
    login.extend(template::argv(
        &list(cfg, "login_args", &["login", "status"]),
        &Values::new(),
    ));
    let logged_in = match exec::run(&login, &p.env, &none, None, None, quick) {
        Ok(r) => {
            let said = format!("{}{}", r.stdout, r.stderr).to_lowercase();
            Some(r.ok() && !said.contains("not logged in"))
        }
        Err(_) => None,
    };
    if logged_in == Some(false) {
        return Ok(json!({ "ok": false, "installed": true, "logged_in": false,
                          "why": format!("not logged in: run `{bin} login` once by hand") }));
    }
    let (source, got) = read_limits(p, cfg, &bin);
    let runs = limits::runs_today(p)?;
    let (got, error) = match got {
        Ok(l) => (l, None),
        Err(e) => (limits::Limits::default(), Some(e)),
    };
    let mut verdict = limits::verdict(cfg, &source, &got, runs, limits::now());
    if let (Some(o), Some(e)) = (verdict.as_object_mut(), error) {
        o.insert("unread".into(), json!(e));
    }
    Ok(json!({ "ok": true, "installed": true, "logged_in": logged_in, "limits": verdict }))
}

/// The limits, from the source `limits` names, and the source's name. A source that fails, or has
/// nothing, says why, and counts as no limit: an unknown limit doesn't keep work off the machine.
fn read_limits(
    p: &Plugin,
    cfg: &Json,
    bin: &str,
) -> (String, std::result::Result<limits::Limits, String>) {
    let timeout = Duration::from_secs(
        cfg.get("limits_timeout")
            .and_then(Json::as_u64)
            .unwrap_or(20),
    );
    match cfg.get("limits") {
        Some(Json::Array(_)) => {
            let argv = template::argv(&list(cfg, "limits", &[]), &Values::new());
            let got = match exec::run(&argv, &p.env, &BTreeMap::new(), None, None, timeout) {
                Ok(r) if r.ok() => serde_json::from_str::<Json>(r.stdout.trim())
                    .map(|j| limits::normalize(&j))
                    .map_err(|e| format!("the limits command printed no JSON: {e}")),
                Ok(r) => Err(format!(
                    "the limits command failed ({}): {}",
                    r.exit(),
                    r.last_line()
                )),
                Err(e) => Err(e.0),
            };
            ("command".into(), got)
        }
        Some(Json::String(k)) if k == "off" => ("off".into(), Ok(limits::Limits::default())),
        Some(Json::String(k)) if k == "app-server" => {
            let mut argv = vec![bin.to_string()];
            argv.extend(template::argv(
                &list(cfg, "app_server_args", &["app-server"]),
                &Values::new(),
            ));
            let got = limits::app_server(&argv, &p.env, timeout)
                .map(|j| limits::normalize(&j))
                .map_err(|e| e.0);
            ("app-server".into(), got)
        }
        _ => {
            let files = rollout::files(&home(p, cfg).join("sessions"), lookback(cfg));
            let got = rollout::latest_limits(&files, 20)
                .map(|j| limits::normalize(&j))
                .ok_or_else(|| "no Codex session here recorded its limits yet".to_string());
            ("sessions".into(), got)
        }
    }
}

/// Tokens a session used, from the rollouts Codex recorded in its worktree.
fn usage(p: &Plugin, cfg: &Json, params: &Json) -> Json {
    let dir = session_dir(params);
    if dir.is_empty() {
        return Json::Null;
    }
    let files = rollout::files(&home(p, cfg).join("sessions"), lookback(cfg));
    let of: Vec<PathBuf> = rollout::of_dir(&files, dir)
        .into_iter()
        .map(|(f, _)| f)
        .collect();
    rollout::usage(&of).unwrap_or(Json::Null)
}

fn temp_path(what: &str) -> PathBuf {
    let nonce = client::hmac::content_digest(
        format!(
            "{what} {} {:?}",
            std::process::id(),
            std::time::SystemTime::now()
        )
        .as_bytes(),
    );
    std::env::temp_dir().join(format!(
        "ratchet-codex-{}-{what}",
        nonce.get(7..23).unwrap_or("task")
    ))
}

/// The output schema an `ask` gives Codex by default: one string, the answer.
pub const ANSWER_SCHEMA: &str = r#"{"type":"object","properties":{"text":{"type":"string","description":"The whole answer, as the task asks for it"}},"required":["text"],"additionalProperties":false}"#;

/// The command a document task runs: `command args ask_args -C <repo> [--output-schema <schema>] -o
/// <answer file> -`, the prompt and the document on its standard input.
pub fn ask_argv(cfg: &Json, repo: &str, schema: Option<&Path>, out: &Path) -> Vec<String> {
    let values = Values::new();
    let mut v = vec![text(cfg, "command", "codex").to_string()];
    v.extend(template::argv(&list(cfg, "args", &[]), &values));
    v.extend(template::argv(
        &list(
            cfg,
            "ask_args",
            &[
                "exec",
                "--sandbox",
                "read-only",
                "--skip-git-repo-check",
                "--ephemeral",
            ],
        ),
        &values,
    ));
    if !repo.is_empty() {
        v.push("-C".into());
        v.push(repo.to_string());
    }
    if let Some(sc) = schema {
        v.push("--output-schema".into());
        v.push(sc.to_string_lossy().into_owned());
    }
    v.push("-o".into());
    v.push(out.to_string_lossy().into_owned());
    v.push("-".into());
    v
}

/// A document task for a role that answers with text: a one-shot `codex exec`, read-only, whose last
/// message is the answer. With `ask_schema` (true by default) Codex is held to [`ANSWER_SCHEMA`] and
/// the answer is its `text`; a path there is a team's own schema, and the answer is the message as it
/// is; `false` gives none.
fn ask(p: &Plugin, cfg: &Json, params: &Json) -> Result<Json> {
    let repo = p.field("repo").unwrap_or("").to_string();
    let out = temp_path("answer.txt");
    let mut made_schema = None;
    let schema: Option<PathBuf> = match cfg.get("ask_schema") {
        Some(Json::Bool(false)) => None,
        Some(Json::String(path)) if !path.is_empty() => {
            let pth = Path::new(path);
            Some(if pth.is_absolute() {
                pth.to_path_buf()
            } else {
                Path::new(&repo).join(pth)
            })
        }
        _ => {
            let path = temp_path("schema.json");
            std::fs::write(&path, ANSWER_SCHEMA)?;
            made_schema = Some(path.clone());
            Some(path)
        }
    };
    let argv = ask_argv(cfg, &repo, schema.as_deref(), &out);
    let input = format!("{}\n\n{}", s(params, "/prompt"), s(params, "/input"));
    let mut extra = template::env(cfg.get("env"), &Values::new());
    if !text(cfg, "home", "").is_empty() {
        extra.insert(
            "CODEX_HOME".into(),
            home(p, cfg).to_string_lossy().into_owned(),
        );
    }
    let ran = exec::run(
        &argv,
        &p.env,
        &extra,
        (!repo.is_empty()).then(|| Path::new(&repo)),
        Some(input),
        Duration::from_secs(
            cfg.get("ask_timeout")
                .and_then(Json::as_u64)
                .unwrap_or(3600),
        ),
    );
    let answer = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    if let Some(sc) = made_schema {
        let _ = std::fs::remove_file(sc);
    }
    let ran = ran?;
    if !ran.ok() {
        return Err(Error::new(format!(
            "codex failed ({}): {}",
            ran.exit(),
            ran.last_line()
        )));
    }
    let answer = if answer.trim().is_empty() {
        ran.stdout
    } else {
        answer
    };
    let text = if made_schema_default(cfg) {
        serde_json::from_str::<Json>(answer.trim())
            .ok()
            .and_then(|j| j.get("text").and_then(Json::as_str).map(str::to_string))
            .unwrap_or(answer)
    } else {
        answer
    };
    Ok(json!({ "text": text }))
}

fn made_schema_default(cfg: &Json) -> bool {
    !matches!(
        cfg.get("ask_schema"),
        Some(Json::Bool(false) | Json::String(_))
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn the_ask_command_is_read_only_and_schema_bound() {
        let argv = ask_argv(
            &json!({}),
            "/repo",
            Some(Path::new("/t/s.json")),
            Path::new("/t/a.txt"),
        );
        assert_eq!(
            argv,
            strs(&[
                "codex",
                "exec",
                "--sandbox",
                "read-only",
                "--skip-git-repo-check",
                "--ephemeral",
                "-C",
                "/repo",
                "--output-schema",
                "/t/s.json",
                "-o",
                "/t/a.txt",
                "-"
            ])
        );
        let schema: Json = serde_json::from_str(ANSWER_SCHEMA).unwrap();
        assert_eq!(schema["required"], json!(["text"]));
    }
}
