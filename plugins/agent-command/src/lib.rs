//! `ratchet-agent-command`: any command-line agent as an agent plugin (`docs/plugins.md` §8a),
//! configured entirely by templates. It is how a team runs an agent nobody wrote a plugin for: the
//! commands that launch, resume and ask it, its environment, an optional readiness check and an
//! optional command that reports what a session used.
//!
//! It is installed under any name (`[plugins] my-agent = ["ratchet-agent-command", "--name",
//! "my-agent"]`) and reads the section of that name, so one team runs several command agents side by
//! side, each its own agent to the runner.
//!
//! - **Local** (`kind = "local"`, the default): `launch` and `resume` give their argv and `env`, which
//!   the runner runs in the session's multiplexer session, in its worktree. No `status`: the runner
//!   watches the screen.
//! - **Hosted** (`kind = "hosted"`): `launch` and `resume` run their command, which hands the work over
//!   and prints a handle (`{ "handle": ..., "url": ... }`, or a line); `status`, `prompt` and `stop` are
//!   commands given `{handle}`, and `status` prints the state as the interface has it.

pub mod exec;
pub mod template;

use client::plugin::{self, Io, Plugin};
use client::protocol::{Describe, VERSION};
use client::{Error, Result};
use exec::Ran;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use template::Values;

/// The exit status an `ask` command gives to say it will answer later, with a handle on its output
/// (`EX_TEMPFAIL`), as `[flow.agents]` commands do.
pub const WAITING: i32 = 75;

/// The name it was installed under: `--name <name>` among its arguments, else `default`.
pub fn name_from(args: &[String], default: &str) -> String {
    args.iter()
        .position(|a| a == "--name")
        .and_then(|i| args.get(i.saturating_add(1)))
        .filter(|n| !n.is_empty())
        .cloned()
        .unwrap_or_else(|| default.to_string())
}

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

fn set(cfg: &Json, key: &str) -> bool {
    cfg.get(key)
        .and_then(Json::as_array)
        .is_some_and(|a| !a.is_empty())
}

fn hosted(cfg: &Json) -> bool {
    cfg.get("kind").and_then(Json::as_str) == Some("hosted")
}

/// What it can do, from its table: what it has a command for.
pub fn capabilities(cfg: &Json) -> Json {
    let h = hosted(cfg);
    json!({
        "kind": if h { "hosted" } else { "local" },
        "resume": set(cfg, "resume"),
        "status": h && set(cfg, "status"),
        "usage": set(cfg, "usage"),
        "prompt": h && set(cfg, "prompt"),
        "asks": cfg.get("asks").and_then(Json::as_bool).unwrap_or(false),
        "stop": h && set(cfg, "stop"),
    })
}

fn secs(cfg: &Json, key: &str, default: u64) -> Duration {
    Duration::from_secs(cfg.get(key).and_then(Json::as_u64).unwrap_or(default))
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn handle(p: &mut Plugin, name: &str) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe(name)),
        "agent" => {
            let params = p.request.get("params").cloned().unwrap_or(Json::Null);
            let cfg = p.config().clone();
            let method = p.field("method").unwrap_or("").to_string();
            match method.as_str() {
                "describe" => Ok(capabilities(&cfg)),
                "check" => Ok(check(p, &cfg)),
                "launch" | "resume" => start(p, name, &cfg, &params, &method),
                "status" => status(p, name, &cfg, &params),
                "usage" => usage(p, &cfg, &params),
                "prompt" | "stop" => hosted_call(p, name, &cfg, &params, &method),
                "ask" => ask(p, name, &cfg, &params),
                other => Err(Error::new(format!("{name} has no `{other}`"))),
            }
        }
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!("{name} doesn't answer `{other}`"))),
    }
}

/// The command a key names, rendered; an error naming the key when it is unset.
fn command(name: &str, cfg: &Json, key: &str, values: &Values) -> Result<Vec<String>> {
    let argv = template::argv(cfg.get(key).unwrap_or(&Json::Null), values);
    if argv.is_empty() {
        return Err(Error::new(format!(
            "[{name}] {key} isn't set: a list, the command and its arguments"
        )));
    }
    Ok(argv)
}

fn cwd(p: &Plugin, params: &Json) -> PathBuf {
    let c = s(params, "/cwd");
    PathBuf::from(if c.is_empty() {
        p.field("repo").unwrap_or("")
    } else {
        c
    })
}

/// `launch` and `resume`: a local agent's argv and environment, or a hosted one's handle from its
/// command's output.
fn start(p: &Plugin, name: &str, cfg: &Json, params: &Json, method: &str) -> Result<Json> {
    let values = template::of_params(params);
    let argv = command(name, cfg, method, &values)?;
    let env = template::env(cfg.get("env"), &values);
    if !hosted(cfg) {
        return Ok(json!({ "argv": argv, "env": env }));
    }
    let mut extra = env;
    if let Some(o) = params.get("env").and_then(Json::as_object) {
        for (k, v) in o {
            if let Some(v) = v.as_str() {
                extra.insert(k.clone(), v.to_string());
            }
        }
    }
    let ran = exec::run(
        &argv,
        &p.env,
        &extra,
        Some(&cwd(p, params)),
        None,
        secs(cfg, "timeout", 300),
    )?;
    if !ran.ok() {
        return Err(Error::new(format!(
            "[{name}] {method} failed ({}): {}",
            ran.exit(),
            ran.last_line()
        )));
    }
    let out = ran.stdout.trim();
    let (handle, url) = match serde_json::from_str::<Json>(out) {
        Ok(j) if j.get("handle").is_some() => (
            j.get("handle").cloned().unwrap_or(Json::Null),
            j.get("url").and_then(Json::as_str).map(str::to_string),
        ),
        _ => (
            json!(out.lines().next().unwrap_or("").trim()),
            None::<String>,
        ),
    };
    if handle.is_null() || handle.as_str() == Some("") {
        return Err(Error::new(format!("[{name}] {method} printed no handle")));
    }
    let url = url.unwrap_or_else(|| {
        let mut v = values.clone();
        v.insert("handle".into(), template::handle_text(&handle));
        template::render(cfg.get("url").and_then(Json::as_str).unwrap_or(""), &v).0
    });
    Ok(json!({ "handle": handle, "url": url }))
}

/// Ready when `check` exits 0, or, with `check_json`, as its output says; with no `check`, when the
/// launch command's program can be found.
fn check(p: &Plugin, cfg: &Json) -> Json {
    let values = Values::new();
    let argv = template::argv(cfg.get("check").unwrap_or(&Json::Null), &values);
    if argv.is_empty() {
        let launch = template::argv(cfg.get("launch").unwrap_or(&Json::Null), &values);
        let program = launch.first().cloned().unwrap_or_default();
        if exec::found(&program, &p.env) {
            return json!({ "ok": true, "installed": true, "logged_in": null, "limits": null });
        }
        return json!({ "ok": false, "installed": false, "logged_in": null,
                       "why": format!("`{program}` isn't found: is it installed, and its launch command set?") });
    }
    let ran = match exec::run(
        &argv,
        &p.env,
        &BTreeMap::new(),
        p.field("repo").map(std::path::Path::new),
        None,
        secs(cfg, "check_timeout", 60),
    ) {
        Ok(r) => r,
        Err(e) => {
            return json!({ "ok": false, "installed": false, "logged_in": null, "why": e.0 });
        }
    };
    if cfg.get("check_json").and_then(Json::as_bool) == Some(true) {
        let mut answer = serde_json::from_str::<Json>(ran.stdout.trim())
            .ok()
            .filter(Json::is_object)
            .unwrap_or_else(|| json!({}));
        if let Some(o) = answer.as_object_mut() {
            o.entry("ok").or_insert(json!(ran.ok()));
            o.entry("installed").or_insert(json!(true));
            o.entry("logged_in").or_insert(Json::Null);
            if !ran.ok() {
                o.entry("why").or_insert(json!(format!(
                    "the check failed ({}): {}",
                    ran.exit(),
                    ran.last_line()
                )));
            }
        }
        return answer;
    }
    if ran.ok() {
        json!({ "ok": true, "installed": true, "logged_in": null, "limits": null })
    } else {
        json!({ "ok": false, "installed": true, "logged_in": null,
                "why": format!("the check failed ({}): {}", ran.exit(), ran.last_line()) })
    }
}

/// A hosted agent's state from its `status` command; a local one has none.
fn status(p: &Plugin, name: &str, cfg: &Json, params: &Json) -> Result<Json> {
    if !hosted(cfg) || !set(cfg, "status") {
        return Ok(json!({ "state": "unknown" }));
    }
    let values = template::of_params(params);
    let argv = command(name, cfg, "status", &values)?;
    let ran = exec::run(
        &argv,
        &p.env,
        &template::env(cfg.get("env"), &values),
        Some(&cwd(p, params)),
        None,
        secs(cfg, "timeout", 300),
    )?;
    if !ran.ok() {
        return Ok(json!({ "state": "unknown", "why": ran.last_line() }));
    }
    Ok(serde_json::from_str::<Json>(ran.stdout.trim())
        .ok()
        .filter(|j| j.get("state").is_some())
        .unwrap_or_else(|| json!({ "state": "unknown" })))
}

/// A hosted agent's `prompt` (given `{text}`) or `stop`.
fn hosted_call(p: &Plugin, name: &str, cfg: &Json, params: &Json, method: &str) -> Result<Json> {
    if !hosted(cfg) {
        return Err(Error::new(format!(
            "{name} is local: the runner types into its session"
        )));
    }
    let values = template::of_params(params);
    let argv = command(name, cfg, method, &values)?;
    let ran = exec::run(
        &argv,
        &p.env,
        &template::env(cfg.get("env"), &values),
        Some(&cwd(p, params)),
        None,
        secs(cfg, "timeout", 300),
    )?;
    if !ran.ok() {
        return Err(Error::new(format!(
            "[{name}] {method} failed ({}): {}",
            ran.exit(),
            ran.last_line()
        )));
    }
    Ok(json!({ method: true }))
}

/// What a session used, as its `usage` command prints it: `{ input_tokens, output_tokens, cost }`.
fn usage(p: &Plugin, cfg: &Json, params: &Json) -> Result<Json> {
    let values = template::of_params(params);
    let argv = template::argv(cfg.get("usage").unwrap_or(&Json::Null), &values);
    if argv.is_empty() {
        return Ok(Json::Null);
    }
    let ran = exec::run(
        &argv,
        &p.env,
        &BTreeMap::new(),
        Some(&cwd(p, params)),
        None,
        secs(cfg, "check_timeout", 60),
    )?;
    if !ran.ok() {
        return Ok(Json::Null);
    }
    Ok(serde_json::from_str::<Json>(ran.stdout.trim())
        .ok()
        .filter(Json::is_object)
        .unwrap_or(Json::Null))
}

fn temp_file(name: &str, what: &str, text: &str) -> Result<PathBuf> {
    let nonce = client::hmac::content_digest(
        format!(
            "{name} {what} {} {:?}",
            std::process::id(),
            std::time::SystemTime::now()
        )
        .as_bytes(),
    );
    let path = std::env::temp_dir().join(format!(
        "ratchet-{name}-{what}-{}.md",
        nonce.get(7..23).unwrap_or("task")
    ));
    std::fs::write(&path, text)?;
    Ok(path)
}

/// A document task: `ask` with the prompt and the document on its standard input (unless `ask_stdin =
/// false`), `{input}` a file holding only the document, `{role}`, `{issue}`, `{prompt}` and
/// `{resume}`. Exit 0 is the answer, its output; 75 a handle to come back with; anything else fails.
fn ask(p: &Plugin, name: &str, cfg: &Json, params: &Json) -> Result<Json> {
    let input_text = s(params, "/input").to_string();
    let input = temp_file(name, "input", &input_text)?;
    let mut values = Values::new();
    for k in ["role", "issue", "prompt", "resume"] {
        values.insert(k.into(), s(params, &format!("/{k}")).to_string());
    }
    values.insert("input".into(), input.to_string_lossy().into_owned());
    let result = (|| -> Result<Ran> {
        let argv = command(name, cfg, "ask", &values)?;
        let mut extra = template::env(cfg.get("env"), &values);
        extra.insert("RATCHET_ROLE".into(), s(params, "/role").to_string());
        extra.insert("RATCHET_ISSUE".into(), s(params, "/issue").to_string());
        extra.insert("RATCHET_INPUT".into(), input.to_string_lossy().into_owned());
        if let Some(h) = params.get("resume").and_then(Json::as_str) {
            extra.insert("RATCHET_RESUME".into(), h.to_string());
        }
        let stdin = (cfg.get("ask_stdin").and_then(Json::as_bool) != Some(false))
            .then(|| format!("{}\n\n{input_text}", s(params, "/prompt")));
        exec::run(
            &argv,
            &p.env,
            &extra,
            p.field("repo").map(std::path::Path::new),
            stdin,
            secs(cfg, "ask_timeout", 3600),
        )
    })();
    let _ = std::fs::remove_file(&input);
    let ran = result?;
    match ran.code {
        Some(0) => Ok(json!({ "text": ran.stdout })),
        Some(WAITING) => Ok(json!({ "waiting": ran.stdout.trim() })),
        _ => Err(Error::new(format!(
            "{name} failed ({}): {}",
            ran.exit(),
            ran.last_line()
        ))),
    }
}
