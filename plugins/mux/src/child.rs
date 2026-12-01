//! What a session runs: `ratchet-mux --child <file>`. The file, written by `mux run` and readable only
//! by its user, holds the command as separate arguments, its directory and its environment; the child
//! deletes it once read, starts the command with the session's terminal as its own, and writes down how
//! it ended for `mux run` to read: `{"code": n}`, `{"signal": n}`, or `{"error": text}` when it couldn't
//! start. No shell is involved anywhere.
//!
//! The command gets the environment `mux run` was given, which the core has already taken every key out
//! of, and of the session's own only what describes the terminal (`TERM`, `COLORTERM`, `TERM_PROGRAM`,
//! `TERM_PROGRAM_VERSION`, and the multiplexer's `TMUX*`, `REX_*`, `HERDR_*`), so a multiplexer server
//! started long ago with other variables can't hand the command anything else.
//!
//! A person who closes the session ends this process with it, so nothing is written, and `mux run`
//! tells that apart from an exit.

use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Whether a variable describes the terminal or the multiplexer a command runs in, and so comes from the
/// session rather than from `mux run`.
pub fn terminal_var(name: &str) -> bool {
    matches!(
        name,
        "TERM" | "COLORTERM" | "TERM_PROGRAM" | "TERM_PROGRAM_VERSION" | "TMUX" | "TMUX_PANE"
    ) || name.starts_with("REX_")
        || name.starts_with("HERDR_")
}

/// The command's environment: `ours` without what describes a terminal, and the session's terminal.
pub fn merged_env(
    ours: &BTreeMap<String, String>,
    session: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = ours
        .iter()
        .filter(|(k, _)| !terminal_var(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    env.extend(
        session
            .iter()
            .filter(|(k, _)| terminal_var(k))
            .map(|(k, v)| (k.clone(), v.clone())),
    );
    env
}

fn write_status(path: &Path, status: &Json) {
    let tmp = path.with_extension("status.tmp");
    if std::fs::write(&tmp, status.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Runs the command a file describes, and gives the status to exit with.
pub fn run(file: &Path) -> u8 {
    let text = std::fs::read_to_string(file);
    let _ = std::fs::remove_file(file);
    let run: Json = match text.map(|t| serde_json::from_str(&t)) {
        Ok(Ok(j)) => j,
        _ => {
            eprintln!("ratchet-mux: can't read {}", file.display());
            return 2;
        }
    };
    let label = run.get("label").and_then(Json::as_str).unwrap_or("");
    let status_path = run.get("status").and_then(Json::as_str).map(Path::new);
    let argv: Vec<String> = run
        .get("argv")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let ours: BTreeMap<String, String> = run
        .get("env")
        .and_then(Json::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                .collect()
        })
        .unwrap_or_default();
    let session: BTreeMap<String, String> = std::env::vars().collect();
    let Some((program, args)) = argv.split_first() else {
        eprintln!("ratchet-mux: {label}: no command");
        return 2;
    };
    let mut env = merged_env(&ours, &session);
    let cwd = run.get("cwd").and_then(Json::as_str);
    if let Some(cwd) = cwd {
        env.insert("PWD".into(), cwd.to_string());
    }
    let mut cmd = Command::new(program);
    cmd.args(args).env_clear().envs(env);
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    let (status, exit, how) = match cmd.status() {
        Ok(st) => match st.code() {
            Some(c) => (
                json!({ "code": c }),
                u8::try_from(c).unwrap_or(1),
                format!("exited with {c}"),
            ),
            None => {
                let sig = signal_of(&st).unwrap_or(0);
                (
                    json!({ "signal": sig }),
                    u8::try_from(sig.saturating_add(128)).unwrap_or(255),
                    format!("killed by signal {sig}"),
                )
            }
        },
        Err(e) => (
            json!({ "error": format!("couldn't start {program}: {e}") }),
            127,
            format!("couldn't start {program}: {e}"),
        ),
    };
    if let Some(p) = status_path {
        write_status(p, &status);
    }
    eprintln!("\n[ratchet-mux] {label}: {how}");
    exit
}

#[cfg(unix)]
fn signal_of(st: &std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    st.signal()
}

#[cfg(not(unix))]
fn signal_of(_: &std::process::ExitStatus) -> Option<i32> {
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn the_command_gets_our_environment_and_only_the_sessions_terminal() {
        let ours: BTreeMap<String, String> = [
            ("PATH", "/ours"),
            ("RATCHET_WORK_ITEM", "{}"),
            ("TERM", "dumb"),
            ("HERDR_ENV", "1"),
            ("TMUX", "/elsewhere"),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
        let session: BTreeMap<String, String> = [
            ("PATH", "/server"),
            ("RATCHET_KEY", "secret"),
            ("TERM", "tmux-256color"),
            ("TMUX", "/private/sock,1,0"),
            ("TMUX_PANE", "%3"),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
        let env = merged_env(&ours, &session);
        assert_eq!(env["PATH"], "/ours");
        assert_eq!(env["RATCHET_WORK_ITEM"], "{}");
        assert_eq!(env["TERM"], "tmux-256color");
        assert_eq!(env["TMUX"], "/private/sock,1,0");
        assert_eq!(env["TMUX_PANE"], "%3");
        assert!(!env.contains_key("RATCHET_KEY"), "{env:?}");
        assert!(
            !env.contains_key("HERDR_ENV"),
            "not inside Herdr any more: {env:?}"
        );
    }
}
