//! Fewer rounds: what the runner does so a fix doesn't come back for another one.
//!
//! **Memory.** A session that starts a round of work that has been round before (a responder's, by
//! default; `[session.role.<role>] memory = true` for others) gets `memory.md` in its run directory,
//! `{memory}` among its values and `memory` among its agent's launch parameters: the earlier proposals of
//! the line, every finding with its severity, whether it blocks and its obligation's state now, the
//! rounds reviewers recorded, the obligations and what is missing, and what earlier sessions on the same
//! work did: how each ended and why, what they asked and were told, which self-checks failed. It comes
//! from `ratchet-review`'s query `findings` and the proposal's status and this machine's kept results, so a new session doesn't
//! try again what failed.
//!
//! **Self-check.** Before a `ready` from a role that pushes (author and responder by default;
//! `[session.self_check] roles`, or `self_check = false` on a role) is taken, the runner runs the
//! checks the delta touches in the session's worktree at the HEAD it pushed: the frozen checks of the
//! intent the proposal works under (`ratchet-flow`'s query `checks`, what `intent check` runs) and the
//! reproduction of each open blocking finding (`ratchet-review`'s `repros`, what `finding repro` runs).
//! It signs nothing: they are the author checking its own work, and only CI's evidence counts. As those
//! commands do, it refuses to run where the signing key is in the environment. On a failure `ready`
//! is refused, and the session is told which failed, with the end of their output (the `self_check`
//! prompt), up to `[session.self_check] max` times (2), then held. A HEAD that passed once isn't run
//! again. On by default; `[session.self_check] enabled = false` turns it off.

use crate::config::{Config, Role};
use crate::values::Values;
use crate::{s, state_dir, write_read_only};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Whether a role's sessions get the memory of earlier rounds.
pub fn memory_on(role: &Role) -> bool {
    role.raw
        .get("memory")
        .and_then(Json::as_bool)
        .unwrap_or(role.name == "responder")
}

fn query(p: &mut Plugin, plugin: &str, method: &str, params: Json) -> Json {
    p.ask(
        "query",
        json!({ "plugin": plugin, "method": method, "params": params }),
    )
    .unwrap_or(Json::Null)
}

/// Earlier sessions on the same work, from the results this machine kept.
fn attempts(p: &Plugin, values: &Values) -> Vec<Json> {
    let Ok(dir) = state_dir(p).map(|d| d.join("results")) else {
        return Vec::new();
    };
    let keys: Vec<&str> = ["proposal", "target", "issue"]
        .iter()
        .filter_map(|k| values.get(*k).map(String::as_str))
        .filter(|v| !v.is_empty())
        .collect();
    let mut out: Vec<Json> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .filter_map(|t| serde_json::from_str::<Json>(&t).ok())
                .filter(|r| {
                    ["proposal", "target", "issue"]
                        .iter()
                        .any(|k| keys.contains(&s(r, &format!("/values/{k}"))))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|r| r.get("ended").and_then(Json::as_u64).unwrap_or(0));
    out
}

/// Renders `memory.md` into a session's directory. Gives its path.
pub fn render(p: &mut Plugin, values: &Values, dir: &Path) -> Result<String> {
    let proposal = values.get("proposal").cloned().unwrap_or_default();
    let mut md = vec![format!(
        "# Earlier rounds of {}\n",
        values.get("item").map_or("this work", String::as_str)
    )];
    let h = if proposal.is_empty() {
        Json::Null
    } else {
        query(p, "review", "findings", json!({ "proposal": proposal }))
    };
    let latest = match s(&h, "/latest") {
        "" => proposal.clone(),
        l => l.to_string(),
    };
    let summary = if latest.is_empty() {
        Json::Null
    } else {
        p.ask("status", json!({ "proposal": latest }))
            .unwrap_or(Json::Null)
    };
    if !s(&summary, "/short").is_empty() {
        md.push(format!(
            "The latest proposal of this work is `{}`, {}.\n",
            s(&summary, "/short"),
            s(&summary, "/state")
        ));
    }
    md.push("## Findings\n".into());
    let findings = h
        .get("findings")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    if findings.is_empty() {
        md.push("None recorded.\n".into());
    }
    for f in &findings {
        let at = match (s(f, "/path"), s(f, "/lines")) {
            ("", _) => String::new(),
            (path, "") => format!(" at `{path}`"),
            (path, lines) => format!(" at `{path}:{lines}`"),
        };
        md.push(format!(
            "- **{}** ({}, {}{}){at}, found on `{}` by {}: {}{}",
            s(f, "/name"),
            s(f, "/severity"),
            s(f, "/verdict"),
            if f.get("blocking").and_then(Json::as_bool) == Some(true) {
                ", blocking"
            } else {
                ""
            },
            s(f, "/found_on").chars().take(10).collect::<String>(),
            s(f, "/by"),
            s(f, "/summary"),
            match s(f, "/state") {
                "" => String::new(),
                st => format!(" (its obligation is {st} now)"),
            }
        ));
    }
    let rounds = h
        .get("rounds")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    if !rounds.is_empty() {
        md.push("\n## Review rounds\n".into());
        for r in &rounds {
            md.push(format!(
                "- by {}: {} scope, {} finding(s), {} blocking",
                s(r, "/by"),
                s(r, "/scope"),
                r.get("findings").and_then(Json::as_u64).unwrap_or(0),
                r.get("blocking").and_then(Json::as_u64).unwrap_or(0)
            ));
        }
    }
    let obligations = summary
        .get("obligations")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    if !obligations.is_empty() {
        md.push("\n## Obligations and evidence on the latest proposal\n".into());
        for o in &obligations {
            md.push(format!("- `{}`: {}", s(o, "/name"), s(o, "/state")));
        }
        for m in crate::strs(summary.get("missing")) {
            md.push(format!("- missing: {m}"));
        }
    }
    md.push("\n## Earlier attempts\n".into());
    let earlier = attempts(p, values);
    if earlier.is_empty() {
        md.push("None on this machine.\n".into());
    }
    for a in &earlier {
        let mut line = format!(
            "- session `{}` ({}, {}): {}",
            s(a, "/id"),
            s(a, "/role"),
            s(a, "/agent"),
            s(a, "/outcome")
        );
        for (k, label) in [("why", "why"), ("summary", "it said")] {
            let v = s(a, &format!("/{k}"));
            if !v.is_empty() {
                line.push_str(&format!("; {label}: {v}"));
            }
        }
        md.push(line);
        for r in a
            .get("reports")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let text = s(&r, "/text");
            match s(&r, "/what") {
                "blocked" => md.push(format!("  - asked: {text}")),
                "answered" if !text.is_empty() => md.push(format!("  - took the answer: {text}")),
                "deferred" => md.push(format!("  - waited on {}", s(&r, "/gate"))),
                _ => {}
            }
        }
        if let Some(ans) = a.get("answer").and_then(Json::as_str) {
            md.push(format!("  - was told: {ans}"));
        }
        for f in crate::strs(a.get("self_check")) {
            md.push(format!("  - self-check failed: {f}"));
        }
    }
    let path = dir.join("memory.md");
    write_read_only(&path, &(md.join("\n") + "\n"))?;
    Ok(path.to_string_lossy().into_owned())
}

/// Whether a role's `ready` waits for its self-check.
pub fn self_check_on(cfg: &Config, role: &Role) -> bool {
    if cfg
        .raw
        .pointer("/self_check/enabled")
        .and_then(Json::as_bool)
        == Some(false)
    {
        return false;
    }
    if let Some(own) = role.raw.get("self_check").and_then(Json::as_bool) {
        return own;
    }
    let roles = crate::strs(cfg.raw.pointer("/self_check/roles"));
    if roles.is_empty() {
        matches!(role.name.as_str(), "author" | "responder")
    } else {
        roles.contains(&role.name)
    }
}

/// The commands a self-check runs for a proposal: its intent's frozen checks that name one, and its
/// open blocking findings' reproductions. Each is `(what, argv)`.
pub fn commands(p: &mut Plugin, proposal: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let checks = query(p, "flow", "checks", json!({ "proposal": proposal }));
    for c in checks
        .get("checks")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let argv = crate::strs(c.get("command"));
        if !argv.is_empty() {
            out.push((format!("check {}", s(&c, "/id")), argv));
        }
    }
    let repros = query(p, "review", "repros", json!({ "proposal": proposal }));
    for r in repros
        .get("repros")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let argv = crate::strs(r.get("command"));
        if !argv.is_empty() {
            out.push((
                format!("finding {}'s reproduction", s(&r, "/finding")),
                argv,
            ));
        }
    }
    out
}

/// Runs a self-check's commands in a worktree. Gives each failure, with the end of what it printed.
pub fn run(
    p: &Plugin,
    cfg: &Config,
    dir: &Path,
    commands: &[(String, Vec<String>)],
) -> Result<Vec<String>> {
    if p.var("RATCHET_SIGNING_KEY_IN_ENV").is_some() {
        return Err(Error::new(
            "the signing key is in this process's environment, where the proposal's code could read it: \
             the self-check doesn't run beside it",
        ));
    }
    let limit = Duration::from_secs(cfg.num_in("self_check", "timeout", 1800));
    let mut failed = Vec::new();
    for (what, argv) in commands {
        let Some((program, args)) = argv.split_first() else {
            continue;
        };
        let log = tempfile_in(dir)?;
        let child = Command::new(program)
            .args(args)
            .current_dir(dir)
            .env_clear()
            .envs(&p.env)
            .stdin(Stdio::null())
            .stdout(log.0.try_clone()?)
            .stderr(log.0)
            .spawn();
        let ok = match child {
            Err(e) => Some(format!("couldn't start {program}: {e}")),
            Ok(mut c) => {
                let began = Instant::now();
                loop {
                    match c.try_wait() {
                        Ok(Some(st)) if st.success() => break None,
                        Ok(Some(st)) => break Some(format!("exit {}", st.code().unwrap_or(-1))),
                        Ok(None) if began.elapsed() > limit => {
                            let _ = c.kill();
                            let _ = c.wait();
                            break Some(format!("ran past {} s", limit.as_secs()));
                        }
                        Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                        Err(e) => break Some(e.to_string()),
                    }
                }
            }
        };
        let printed = std::fs::read_to_string(&log.1).unwrap_or_default();
        let _ = std::fs::remove_file(&log.1);
        if let Some(how) = ok {
            let tail: Vec<&str> = printed.lines().rev().take(15).collect();
            let tail: Vec<&str> = tail.into_iter().rev().collect();
            failed.push(format!(
                "{what} (`{}`): {how}{}",
                argv.join(" "),
                if tail.is_empty() {
                    String::new()
                } else {
                    format!("; it printed: {}", tail.join(" / "))
                }
            ));
        }
    }
    Ok(failed)
}

/// A file for a command's output, outside the worktree so it changes nothing there.
fn tempfile_in(worktree: &Path) -> Result<(std::fs::File, std::path::PathBuf)> {
    let name = format!(
        "ratchet-self-check-{}-{}.out",
        std::process::id(),
        crate::now_ms()
    );
    let base = worktree
        .parent()
        .map_or_else(std::env::temp_dir, Path::to_path_buf);
    let path = base.join(name);
    let f = std::fs::File::create(&path)?;
    Ok((f, path))
}
