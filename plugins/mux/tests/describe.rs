//! The plugin as a process: the describe handshake over stdin and stdout, a refusal of another protocol
//! version, and the child refusing a run file it can't read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "tests"
)]

use std::io::Write;
use std::process::{Command, Stdio};

fn ask(line: &str) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ratchet-mux"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{line}").unwrap();
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn it_describes_itself_and_refuses_another_protocol() {
    let d = ask(r#"{"protocol":1,"op":"describe"}"#);
    let d = &d["done"];
    assert_eq!(d["protocol"], 1);
    assert_eq!(d["name"], "mux");
    assert_eq!(d["config"], "mux");
    assert!(
        d["commands"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "mux"),
        "{d}"
    );
    assert!(
        d["kinds"].as_array().unwrap().is_empty(),
        "it defines no kinds"
    );
    let refused = ask(r#"{"protocol":2,"op":"describe"}"#);
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("speaks protocol 1"),
        "{refused}"
    );
}

#[test]
fn the_child_runs_only_what_its_file_says_and_says_how_it_ended() {
    let dir = std::env::temp_dir().join(format!("ratchet-mux-child-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let missing = Command::new(env!("CARGO_BIN_EXE_ratchet-mux"))
        .args(["--child", &dir.join("none.run").to_string_lossy()])
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(missing.code(), Some(2));
    let run = dir.join("x.run");
    let status = dir.join("x.status");
    let cmd = if cfg!(windows) {
        serde_json::json!(["cmd", "/C", "exit 7"])
    } else {
        serde_json::json!(["sh", "-c", "exit 7"])
    };
    std::fs::write(
        &run,
        serde_json::json!({
            "label": "x", "argv": cmd, "cwd": dir.to_string_lossy(),
            "env": std::env::vars().collect::<std::collections::BTreeMap<_, _>>(),
            "status": status.to_string_lossy(),
        })
        .to_string(),
    )
    .unwrap();
    let st = Command::new(env!("CARGO_BIN_EXE_ratchet-mux"))
        .args(["--child", &run.to_string_lossy()])
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(st.code(), Some(7));
    assert!(
        !run.exists(),
        "the run file, with its environment, is gone once read"
    );
    let said: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&status).unwrap()).unwrap();
    assert_eq!(said, serde_json::json!({ "code": 7 }));
    let _ = std::fs::remove_dir_all(&dir);
}
