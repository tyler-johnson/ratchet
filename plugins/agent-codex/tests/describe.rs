//! The plugin as a process: the describe handshake over stdin and stdout, under its own name and the
//! one `--name` gives, and a refusal of another protocol version. Its being here also makes `cargo test`
//! build the binary the CLI's tests run.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "tests"
)]

use std::io::Write;
use std::process::{Command, Stdio};

fn ask(args: &[&str], line: &str) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ratchet-agent-codex"))
        .args(args)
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
    let d = ask(&[], r#"{"protocol":1,"op":"describe"}"#);
    let d = &d["done"];
    assert_eq!(d["protocol"], 1);
    assert_eq!(d["name"], "agent-codex");
    assert_eq!(d["config"], "agent-codex");
    assert!(
        d["roles"].as_array().unwrap().iter().any(|r| r == "agent"),
        "{d}"
    );
    let named = ask(
        &["--name", "codex-review"],
        r#"{"protocol":1,"op":"describe"}"#,
    );
    assert_eq!(named["done"]["name"], "codex-review");
    assert_eq!(named["done"]["config"], "codex-review");
    let refused = ask(&[], r#"{"protocol":2,"op":"describe"}"#);
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("speaks protocol 1"),
        "{refused}"
    );
}
