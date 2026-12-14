//! Two agents on one role, a second opinion, through the binaries and offline: the reviewer role names
//! `agent-codex` (against a stand-in for the Codex CLI) and then `agent-command` (configured by
//! templates, against a stand-in script), and the session runner drives each in turn in the fake tmux.
//! Both run, each in its own worktree; both answers are kept, each with what its agent used.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

use crate::common;

use common::{Team, git, python, write};
use serde_json::Value as Json;
use std::path::Path;
use std::process::{Command, Stdio};

const FAKE_MUX: &str = include_str!("fake_mux.py");
const FAKE_CODEX: &str = include_str!("../../../plugins/agent-codex/tests/fake_codex.py");

/// The second agent: a session reports started, then ready with its answer; `--check` is ready;
/// `--usage` prints what a session used.
const SECOND: &str = r#"
import json, os, subprocess, sys
args = sys.argv[1:]
if args[:1] == ["--check"]:
    sys.exit(0)
if args[:1] == ["--usage"]:
    print(json.dumps({"input_tokens": 42, "output_tokens": 7, "cost": "0.01 USD", "session": args[1]}))
    sys.exit(0)
with open(os.path.join(STATE, "second.jsonl"), "a") as f:
    f.write(json.dumps({"prompt": args[-1], "cwd": os.getcwd(), "session": os.environ.get("RATCHET_SESSION")}) + "\n")
for report in (["started"], ["ready", "second opinion: the change holds, one nit in the docs"]):
    subprocess.run(["ratchet", "session", "report"] + report, capture_output=True)
"#;

fn bin(name: &str) -> String {
    common::binary(name).to_string_lossy().into_owned()
}

fn executable(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    write(path, text);
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn one_role_runs_two_agents_in_turn_and_keeps_both_answers() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the agents test needs it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().to_path_buf();
    let p = |x: &Path| x.to_string_lossy().into_owned();
    let (mux, codex_state, second_state) = (d.join("mux"), d.join("codex"), d.join("second"));
    for x in [&mux, &codex_state, &second_state] {
        std::fs::create_dir_all(x).unwrap();
    }
    let tmux = d.join("tmux");
    executable(
        &tmux,
        &format!(
            "#!/usr/bin/env {py}\nKIND = \"tmux\"\nSTATE = {:?}\nLOG = {:?}\n{FAKE_MUX}",
            p(&mux),
            p(&d.join("mux-calls.jsonl"))
        ),
    );
    let codex = d.join("codex-bin");
    executable(
        &codex,
        &format!(
            "#!/usr/bin/env {py}\nSTATE = {:?}\n{FAKE_CODEX}",
            p(&codex_state)
        ),
    );
    let second = d.join("second.py");
    write(
        &second,
        &format!("STATE = {:?}\n{SECOND}", p(&second_state)),
    );
    let (ratchet, session, mux_bin) = (bin("ratchet"), bin("ratchet-session"), bin("ratchet-mux"));
    let (codex_plugin, command_plugin) = (bin("ratchet-agent-codex"), bin("ratchet-agent-command"));
    let (tmux_s, codex_s, second_s, home) =
        (p(&tmux), p(&codex), p(&second), p(&d.join("codex-home")));
    let py_s = py.clone();
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            &format!(
                "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\nsession = '{session}'\n\
                 mux = '{mux_bin}'\nagent-codex = '{codex_plugin}'\nagent-command = '{command_plugin}'\n"
            ),
        ) + &format!(
            "\n[session]\nratchet = ['{ratchet}']\npoll_ms = 100\ngrace = 20\nanswer_poll = 0\ngate_poll = 0\n\
             status_poll = 0\nmax_restarts = 1\n\n[session.stuck]\nafter = 0\n\n\
             [session.role.reviewer]\nagents = [\"agent-codex\", \"agent-command\"]\n\n\
             [agent-codex]\ncommand = '{codex_s}'\nhome = '{home}'\n\n\
             [agent-command]\nlaunch = ['{py_s}', '{second_s}', '{{prompt}}']\n\
             check = ['{py_s}', '{second_s}', '--check']\n\
             usage = ['{py_s}', '{second_s}', '--usage', '{{session}}']\n\n\
             [mux]\nbackend = \"tmux\"\ntmux = '{tmux_s}'\n"
        )
    });
    write(&codex_state.join("answer"), "codex: no blocking findings");
    let remote = t.remote.to_string_lossy().into_owned();
    git(&t.a, &["remote", "set-url", "origin", &remote]);
    git(&t.a, &["fetch", "--quiet", "origin"]);
    let (agent, _) = t.extra["agent"].clone();
    let mut agent = agent.with("RATCHET_MACHINE", "agent-box");
    let bins = common::binary("ratchet")
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let path = format!(
        "{bins}:{}",
        agent.env.get("PATH").cloned().unwrap_or_default()
    );
    agent.env.insert("PATH".into(), path);

    // Both are ready on this machine, in the order the role names them.
    let doctor = agent.ok(&t.a, &["session", "doctor"]);
    let reviewer: Vec<&str> = doctor
        .lines()
        .filter(|l| l.starts_with("reviewer "))
        .collect();
    assert_eq!(reviewer.len(), 2, "{doctor}");
    assert!(
        reviewer[0].contains("agent-codex") && reviewer[0].ends_with("ready"),
        "{doctor}"
    );
    assert!(
        reviewer[1].contains("agent-command") && reviewer[1].ends_with("ready"),
        "{doctor}"
    );

    let out = Command::new(bin("ratchet"))
        .args([
            "session",
            "run",
            "--role",
            "reviewer",
            "--action",
            "review",
            "item=second-opinion",
        ])
        .current_dir(&t.a)
        .env_clear()
        .envs(&agent.env)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("by agent-codex (pass 1 of 2)"), "{text}");
    assert!(text.contains("by agent-command (pass 2 of 2)"), "{text}");

    // Both answers are kept, each with its agent and what it used.
    let results_dir = t.a.join(".git/ratchet/session/results");
    let mut results: Vec<Json> = std::fs::read_dir(results_dir)
        .unwrap()
        .flatten()
        .map(|e| serde_json::from_str(&std::fs::read_to_string(e.path()).unwrap()).unwrap())
        .collect();
    results.sort_by_key(|r| r["ended"].as_u64());
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(results[0]["agent"], "agent-codex");
    assert_eq!(results[0]["outcome"], "ready");
    assert_eq!(results[0]["summary"], "codex: no blocking findings");
    assert_eq!(results[0]["usage"]["input_tokens"], 1500);
    assert_eq!(results[1]["agent"], "agent-command");
    assert_eq!(results[1]["outcome"], "ready");
    assert_eq!(
        results[1]["summary"],
        "second opinion: the change holds, one nit in the docs"
    );
    assert_eq!(results[1]["usage"]["input_tokens"], 42);
    assert_eq!(results[1]["usage"]["session"], results[1]["id"]);
    assert_ne!(results[0]["id"], results[1]["id"]);

    // Codex ran unattended, sandboxed, in its own worktree; the second agent in another.
    let calls: Vec<Json> = std::fs::read_to_string(codex_state.join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let session_call = calls
        .iter()
        .find(|c| {
            c["argv"]
                .as_array()
                .is_some_and(|a| a.first().is_some_and(|x| x == "-s"))
        })
        .unwrap();
    let argv = session_call["argv"].as_array().unwrap();
    assert_eq!(argv[..4], ["-s", "workspace-write", "-a", "never"]);
    let second_ran: Json = serde_json::from_str(
        std::fs::read_to_string(second_state.join("second.jsonl"))
            .unwrap()
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    assert_ne!(session_call["cwd"], second_ran["cwd"]);
    assert_eq!(second_ran["session"], results[1]["id"]);
    // Both worktrees are gone, and nothing is held.
    assert_eq!(git(&t.a, &["worktree", "list"]).lines().count(), 1);
}
