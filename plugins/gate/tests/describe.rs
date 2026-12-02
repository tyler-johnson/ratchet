//! The plugin as a process: the describe handshake over stdin and stdout, and a refusal of another
//! protocol version.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "tests"
)]

use std::io::Write;
use std::process::{Command, Stdio};

fn ask(line: &str) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ratchet-gate"))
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
    assert_eq!(d["name"], "gate");
    assert_eq!(d["config"], "gate");
    let names: Vec<&str> = d["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["gate", "lease"]);
    assert!(
        d["kinds"].as_array().unwrap().is_empty(),
        "it defines no kinds"
    );
    assert!(
        d["emits"].as_array().unwrap().is_empty(),
        "it signs nothing"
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
