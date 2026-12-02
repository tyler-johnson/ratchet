//! The plugin through its binary against a stand-in for the Codex CLI (`fake_codex.py`): the commands it
//! gives a session, a resume of the session Codex recorded in the worktree, its check (installed, logged
//! in, the limits from rollouts and from the app server, the threshold and the daily cap), the tokens
//! it reads, and a one-shot read-only ask held to an output schema. No real Codex runs.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

use serde_json::{Map, Value as Json, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FAKE: &str = include_str!("fake_codex.py");

fn python() -> Option<String> {
    ["python3", "python"]
        .into_iter()
        .find(|p| {
            Command::new(p)
                .args(["-c", "import sys; assert sys.version_info >= (3, 8)"])
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .map(str::to_string)
}

struct Rig {
    dir: tempfile::TempDir,
    codex: PathBuf,
    /// The core's `kv` for the plugin, as the core keeps it.
    kv: Map<String, Json>,
}

impl Rig {
    fn new() -> Option<Rig> {
        use std::os::unix::fs::PermissionsExt;
        let py = python()?;
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        std::fs::create_dir_all(&state).unwrap();
        let codex = dir.path().join("codex");
        std::fs::write(
            &codex,
            format!(
                "#!/usr/bin/env {py}\nSTATE = {:?}\n{FAKE}",
                state.to_string_lossy()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::create_dir_all(dir.path().join("wt")).unwrap();
        Some(Rig {
            dir,
            codex,
            kv: Map::new(),
        })
    }

    fn path(&self, p: &str) -> PathBuf {
        self.dir.path().join(p)
    }

    fn cfg(&self, more: Json) -> Json {
        let mut c = json!({ "command": self.codex.to_string_lossy(),
                            "home": self.path("home").to_string_lossy() });
        for (k, v) in more.as_object().unwrap() {
            c[k] = v.clone();
        }
        c
    }

    fn state(&self, name: &str, text: &str) {
        std::fs::write(self.path("state").join(name), text).unwrap();
    }

    fn calls(&self) -> Vec<Json> {
        std::fs::read_to_string(self.path("state/calls.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// One agent method, the core's asks (`kv-get`, `kv-set`) answered as the core would.
    fn call(&mut self, cfg: &Json, method: &str, params: Json) -> Json {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ratchet-agent-codex"))
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("HOME", self.path("nohome"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let req = json!({ "protocol": 1, "op": "agent", "method": method, "params": params,
                          "config": cfg, "repo": self.path("wt").to_string_lossy() });
        writeln!(stdin, "{req}").unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let answer = loop {
            let m: Json = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
            if let Some(ask) = m["ask"].as_str() {
                let key = m["params"]["key"].as_str().unwrap().to_string();
                let result = match ask {
                    "kv-get" => self.kv.get(&key).cloned().unwrap_or(Json::Null),
                    "kv-set" => {
                        self.kv.insert(key, m["params"]["value"].clone());
                        json!(true)
                    }
                    other => panic!("an ask the test doesn't answer: {other}"),
                };
                writeln!(stdin, "{}", json!({ "id": m["id"], "result": result })).unwrap();
                continue;
            }
            if let Some(e) = m.get("error") {
                panic!("{method}: {e}");
            }
            if m.get("done").is_some() {
                break m["done"].clone();
            }
        };
        drop(stdin);
        child.wait().unwrap();
        answer
    }

    /// Runs an argv the plugin gave, as the runner's session would, in a directory.
    fn run(&self, argv: &Json, env: &Json, cwd: &Path) {
        let a: Vec<String> = argv
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_string())
            .collect();
        let mut c = Command::new(&a[0]);
        c.args(&a[1..]).current_dir(cwd);
        for (k, v) in env.as_object().unwrap() {
            c.env(k, v.as_str().unwrap());
        }
        assert!(c.status().unwrap().success());
    }
}

#[test]
fn a_session_is_launched_unattended_and_resumed_by_the_id_codex_recorded() {
    let Some(mut r) = Rig::new() else {
        eprintln!("no Python 3 here: skipped");
        return;
    };
    let wt = r.path("wt");
    let cfg = r.cfg(
        json!({ "config": ["sandbox_workspace_write.network_access=true"],
                            "add_dirs": ["{run_dir}"], "args": [["--profile", "{profile}"]] }),
    );
    let params = json!({ "session": "author-1", "worktree": wt.to_string_lossy(), "cwd": wt.to_string_lossy(),
                         "prompt": "Fix the login crash.", "charter": "/run/charter.md", "run_dir": "/run",
                         "values": { "prompt": "Fix the login crash." } });
    let launch = r.call(&cfg, "launch", params.clone());
    let argv: Vec<&str> = launch["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert_eq!(
        argv[1..9],
        [
            "-s",
            "workspace-write",
            "-a",
            "never",
            "-c",
            "sandbox_workspace_write.network_access=true",
            "--add-dir",
            "/run"
        ],
        "{argv:?}"
    );
    assert!(
        !argv.contains(&"--profile"),
        "a group with no value is left out"
    );
    let prompt = argv.last().unwrap();
    assert!(
        prompt.starts_with("Before anything else, read /run/charter.md")
            && prompt.ends_with("Fix the login crash."),
        "{prompt}"
    );
    assert_eq!(
        launch["env"]["CODEX_HOME"],
        r.path("home").to_string_lossy().as_ref()
    );
    // A launch counts as a run today.
    assert_eq!(r.kv["runs"]["count"], 1);

    // Nothing recorded in the worktree yet: a resume is a fresh launch with the first prompt.
    let resume = r.call(
        &cfg,
        "resume",
        json!({ "worktree": wt.to_string_lossy(), "prompt": "Carry on.",
                "values": { "prompt": "Fix the login crash." } }),
    );
    let last = resume["argv"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last, "Fix the login crash.\n\nCarry on.");

    // The session ran, and Codex recorded it: the resume names that session, and its tokens are read.
    r.run(&launch["argv"], &launch["env"], &wt);
    let resume = r.call(
        &cfg,
        "resume",
        json!({ "worktree": wt.to_string_lossy(), "prompt": "Carry on." }),
    );
    let argv: Vec<&str> = resume["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert_eq!(argv[1..3], ["resume", "fake-session-1"], "{argv:?}");
    assert_eq!(argv.last(), Some(&"Carry on."));
    assert_eq!(r.kv["runs"]["count"], 1, "a resume isn't another run");
    let usage = r.call(&cfg, "usage", json!({ "worktree": wt.to_string_lossy() }));
    assert_eq!(usage["input_tokens"], 1500);
    assert_eq!(usage["cached_input_tokens"], 750);
    assert_eq!(usage["output_tokens"], 150);
    let elsewhere = r.call(&cfg, "usage", json!({ "worktree": "/nowhere" }));
    assert!(elsewhere.is_null());
    let caps = r.call(&cfg, "describe", json!({}));
    assert_eq!(caps["kind"], "local");
    assert_eq!(caps["resume"], true);
    assert_eq!(caps["status"], false);
}

#[test]
fn its_check_reads_login_limits_and_the_budget() {
    let Some(mut r) = Rig::new() else {
        return;
    };
    let missing = r.call(
        &json!({ "command": r.path("no-codex").to_string_lossy() }),
        "check",
        json!({}),
    );
    assert_eq!(missing["installed"], false);
    assert_eq!(missing["ok"], false);

    r.state("logged-out", "");
    let cfg = r.cfg(json!({}));
    let out = r.call(&cfg, "check", json!({}));
    assert_eq!(out["ok"], false);
    assert_eq!(out["logged_in"], false);
    std::fs::remove_file(r.path("state/logged-out")).unwrap();

    // No session recorded any limits yet: ready, and the check says it couldn't read them.
    let out = r.call(&cfg, "check", json!({}));
    assert_eq!(out["ok"], true);
    assert_eq!(out["logged_in"], true);
    assert_eq!(out["limits"]["exhausted"], false);
    assert!(
        out["limits"]["unread"]
            .as_str()
            .unwrap()
            .contains("no Codex session")
    );

    // A session recorded 95% of its window: past the default 90, spent until the window resets.
    r.state("used", "95");
    let launch = r.call(
        &cfg,
        "launch",
        json!({ "worktree": r.path("wt").to_string_lossy(), "prompt": "go" }),
    );
    r.run(&launch["argv"], &launch["env"], &r.path("wt"));
    let out = r.call(&cfg, "check", json!({}));
    assert_eq!(out["limits"]["exhausted"], true, "{out}");
    assert_eq!(out["limits"]["source"], "sessions");
    assert!(out["limits"]["resets"].as_str().unwrap().ends_with('Z'));
    assert!(
        out["limits"]["why"]
            .as_str()
            .unwrap()
            .contains("primary at 95%")
    );
    let looser = r.cfg(json!({ "stop_at_percent": { "primary": 99 } }));
    assert_eq!(
        r.call(&looser, "check", json!({}))["limits"]["exhausted"],
        false
    );

    // The app server, asked now, says 10%.
    r.state("used", "10");
    let app = r.cfg(json!({ "limits": "app-server" }));
    let out = r.call(&app, "check", json!({}));
    assert_eq!(out["limits"]["source"], "app-server");
    assert_eq!(out["limits"]["exhausted"], false, "{out}");
    assert_eq!(out["limits"]["windows"][0]["used_percent"], 10.0);
    let methods: Vec<String> = r
        .calls()
        .iter()
        .filter_map(|c| c["app_server"]["method"].as_str().map(str::to_string))
        .collect();
    assert_eq!(
        methods,
        ["initialize", "initialized", "account/rateLimits/read"]
    );

    // The daily cap: one run was started today, and one is allowed.
    let capped = r.cfg(json!({ "limits": "off", "max_runs_per_day": 1 }));
    let out = r.call(&capped, "check", json!({}));
    assert_eq!(out["limits"]["exhausted"], true, "{out}");
    assert_eq!(out["limits"]["runs_today"], 1);
    assert!(
        out["limits"]["resets"]
            .as_str()
            .unwrap()
            .ends_with("T00:00:00Z")
    );
}

#[test]
fn a_text_role_is_asked_one_shot_read_only_and_held_to_a_schema() {
    let Some(mut r) = Rig::new() else {
        return;
    };
    let cfg = r.cfg(json!({}));
    r.state("answer", "APPROVED");
    let out = r.call(
        &cfg,
        "ask",
        json!({ "role": "plan-reviewer", "issue": "ENG-9", "prompt": "Review the plan.",
                "input": "# Plan\n\n1. Fix it.", "resume": null }),
    );
    assert_eq!(out["text"], "APPROVED");
    let calls = r.calls();
    let exec = calls
        .iter()
        .find(|c| {
            c["argv"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == "exec"))
        })
        .unwrap();
    let argv: Vec<&str> = exec["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert_eq!(argv[..3], ["exec", "--sandbox", "read-only"], "{argv:?}");
    assert_eq!(argv.last(), Some(&"-"));
    let task = calls
        .iter()
        .find(|c| c.get("exec_stdin").is_some())
        .unwrap();
    assert!(
        task["exec_stdin"]
            .as_str()
            .unwrap()
            .starts_with("Review the plan.\n\n# Plan")
    );
    assert!(
        task["schema"]
            .as_str()
            .unwrap()
            .contains("\"required\":[\"text\"]")
    );
    assert_eq!(r.kv["runs"]["count"], 1, "an ask is a run");

    // Without a schema, the last message is the answer as it is.
    let plain = r.cfg(json!({ "ask_schema": false }));
    let out = r.call(&plain, "ask", json!({ "prompt": "p", "input": "i" }));
    assert_eq!(out["text"], "APPROVED");
}
