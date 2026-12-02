//! The plugin through its binary, configured by templates, against stand-in agents that are shell
//! scripts: a local agent's launch and resume, its check three ways, a usage parser, a document task
//! answered now and one answered later, and a hosted agent's hand-over, status, prompt and stop. No
//! real agent runs.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

use serde_json::{Value as Json, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn call(cfg: &Json, method: &str, params: Json, repo: &Path) -> Json {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ratchet-agent-command"))
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let req = json!({ "protocol": 1, "op": "agent", "method": method, "params": params,
                      "config": cfg, "repo": repo.to_string_lossy() });
    writeln!(child.stdin.take().unwrap(), "{req}").unwrap();
    let out = child.wait_with_output().unwrap();
    let m: Json = serde_json::from_slice(&out.stdout).unwrap();
    if let Some(e) = m.get("error") {
        return json!({ "error": e });
    }
    m["done"].clone()
}

fn script(dir: &Path, name: &str, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p.to_string_lossy().into_owned()
}

fn strs(v: &Json) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_local_agent_is_launched_resumed_checked_and_asked_from_its_templates() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let agent = script(d, "agent", "exit 0\n");
    let cfg = json!({
        "launch": [agent, "--yes", ["--settings", "{settings}"], ["--memory", "{memory}"], "{prompt}"],
        "resume": [agent, "--continue", "{prompt}"],
        "env": { "AGENT_SESSION": "{session}", "AGENT_ITEM": "{item}" },
    });
    let params = json!({ "session": "reviewer-1", "prompt": "Review it.", "settings": "/run/s.json",
                         "memory": null, "values": { "item": "review-ENG-9" } });
    let launch = call(&cfg, "launch", params.clone(), d);
    assert_eq!(
        strs(&launch["argv"]),
        [
            agent.as_str(),
            "--yes",
            "--settings",
            "/run/s.json",
            "Review it."
        ]
    );
    assert_eq!(
        launch["env"],
        json!({ "AGENT_SESSION": "reviewer-1", "AGENT_ITEM": "review-ENG-9" })
    );
    let resume = call(&cfg, "resume", json!({ "prompt": "Carry on." }), d);
    assert_eq!(
        strs(&resume["argv"]),
        [agent.as_str(), "--continue", "Carry on."]
    );
    let caps = call(&cfg, "describe", json!({}), d);
    assert_eq!(
        caps,
        json!({ "kind": "local", "resume": true, "status": false, "usage": false, "prompt": false,
                "asks": false, "stop": false })
    );
    assert_eq!(call(&cfg, "status", json!({}), d)["state"], "unknown");

    // Its check: with none, whether the launch command's program is there.
    assert_eq!(call(&cfg, "check", json!({}), d)["ok"], true);
    let gone = json!({ "launch": [d.join("gone").to_string_lossy(), "{prompt}"] });
    let out = call(&gone, "check", json!({}), d);
    assert_eq!(
        (out["ok"].clone(), out["installed"].clone()),
        (json!(false), json!(false))
    );
    // A check command's exit; or its output, with limits that defer work.
    let failing = script(d, "check-fails", "echo 'not signed in' >&2\nexit 2\n");
    let out = call(
        &json!({ "launch": [agent], "check": [failing] }),
        "check",
        json!({}),
        d,
    );
    assert_eq!(out["ok"], false);
    assert!(
        out["why"].as_str().unwrap().contains("not signed in"),
        "{out}"
    );
    let spent = script(
        d,
        "check-json",
        "echo '{\"ok\": true, \"logged_in\": true, \"limits\": {\"exhausted\": true, \"resets\": \"in an hour\"}}'\n",
    );
    let out = call(
        &json!({ "launch": [agent], "check": [spent], "check_json": true }),
        "check",
        json!({}),
        d,
    );
    assert_eq!(out["limits"]["exhausted"], true);
    assert_eq!(out["installed"], true);

    // A usage parser, given the worktree.
    let usage = script(
        d,
        "usage",
        "echo \"{\\\"input_tokens\\\": 7, \\\"output_tokens\\\": 2, \\\"cost\\\": \\\"$1\\\"}\"\n",
    );
    let with_usage = json!({ "launch": [agent], "usage": [usage, "{worktree}"] });
    assert_eq!(call(&with_usage, "describe", json!({}), d)["usage"], true);
    let u = call(&with_usage, "usage", json!({ "worktree": "/wt/1" }), d);
    assert_eq!(
        u,
        json!({ "input_tokens": 7, "output_tokens": 2, "cost": "/wt/1" })
    );

    // A document task: the prompt and the document on stdin, the document alone in {input}.
    let seen = d.join("seen.txt");
    let asker = script(
        d,
        "ask",
        &format!(
            "cat > {seen}\ncat \"$2\" >> {seen}\necho \"$RATCHET_ROLE answered\"\n",
            seen = seen.to_string_lossy()
        ),
    );
    let out = call(
        &json!({ "launch": [agent], "ask": [asker, "--doc", "{input}"] }),
        "ask",
        json!({ "role": "plan-reviewer", "issue": "ENG-9", "prompt": "Review.", "input": "the plan" }),
        d,
    );
    assert_eq!(out["text"], "plan-reviewer answered\n");
    assert_eq!(
        std::fs::read_to_string(&seen).unwrap(),
        "Review.\n\nthe planthe plan"
    );
    // One that answers later: 75 and a handle, then asked again with it.
    let later = script(
        d,
        "later",
        "cat > /dev/null\nif [ -n \"$RATCHET_RESUME\" ]; then echo \"done with $RATCHET_RESUME\"; else echo h-1; exit 75; fi\n",
    );
    let lcfg = json!({ "launch": [agent], "ask": [later] });
    let out = call(
        &lcfg,
        "ask",
        json!({ "role": "drafter", "prompt": "p", "input": "i" }),
        d,
    );
    assert_eq!(out["waiting"], "h-1");
    let out = call(
        &lcfg,
        "ask",
        json!({ "role": "drafter", "prompt": "p", "input": "i", "resume": "h-1" }),
        d,
    );
    assert_eq!(out["text"], "done with h-1\n");
}

#[test]
fn a_hosted_agent_is_handed_over_polled_prompted_and_stopped_by_commands() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let log: PathBuf = d.join("log.txt");
    let l = log.to_string_lossy();
    let hand = script(
        d,
        "hand-over",
        &format!(
            "echo \"launch $1\" >> {l}\necho '{{\"handle\": {{\"job\": 41}}, \"url\": \"https://agents.example/41\"}}'\n"
        ),
    );
    let status = script(
        d,
        "status",
        &format!(
            "echo \"status $1\" >> {l}\necho '{{\"state\": \"waiting\", \"question\": \"Which port?\"}}'\n"
        ),
    );
    let say = script(d, "say", &format!("echo \"say $1 $2\" >> {l}\n"));
    let cfg = json!({
        "kind": "hosted",
        "launch": [hand, "{item}"],
        "status": [status, "{handle}"],
        "prompt": [say, "{handle}", "{text}"],
        "stop": [say, "{handle}", "stop"],
    });
    let caps = call(&cfg, "describe", json!({}), d);
    assert_eq!(caps["kind"], "hosted");
    assert_eq!(caps["status"], true);
    assert_eq!(caps["prompt"], true);
    assert_eq!(caps["stop"], true);
    let launched = call(
        &cfg,
        "launch",
        json!({ "values": { "item": "implement-ENG-9" } }),
        d,
    );
    assert_eq!(launched["handle"], json!({ "job": 41 }));
    assert_eq!(launched["url"], "https://agents.example/41");
    let h = launched["handle"].clone();
    let st = call(&cfg, "status", json!({ "handle": h }), d);
    assert_eq!(st, json!({ "state": "waiting", "question": "Which port?" }));
    assert_eq!(
        call(&cfg, "prompt", json!({ "handle": h, "text": "8080" }), d)["prompt"],
        true
    );
    assert_eq!(call(&cfg, "stop", json!({ "handle": h }), d)["stop"], true);
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "launch implement-ENG-9\nstatus {\"job\":41}\nsay {\"job\":41} 8080\nsay {\"job\":41} stop\n"
    );
    // A launch that prints only a line: that line is the handle, and `url` a template of it.
    let plain = script(d, "plain", "echo job-7\n");
    let pcfg =
        json!({ "kind": "hosted", "launch": [plain], "url": "https://agents.example/{handle}" });
    let out = call(&pcfg, "launch", json!({}), d);
    assert_eq!(
        out,
        json!({ "handle": "job-7", "url": "https://agents.example/job-7" })
    );
    // A launch that fails says so.
    let broken = script(d, "broken", "echo 'no such project' >&2\nexit 1\n");
    let out = call(
        &json!({ "kind": "hosted", "launch": [broken] }),
        "launch",
        json!({}),
        d,
    );
    assert!(
        out["error"].as_str().unwrap().contains("no such project"),
        "{out}"
    );
}
