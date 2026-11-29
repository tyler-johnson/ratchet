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
    let mut child = Command::new(env!("CARGO_BIN_EXE_ratchet-git"))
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
    assert_eq!(d["name"], "git");
    assert!(
        d["roles"].as_array().unwrap().iter().any(|r| r == "domain"),
        "{d}"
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
fn issue_keys_files_and_the_hook() {
    let teams = vec!["ENG".to_string(), "Ops".to_string()];
    assert_eq!(
        ratchet_git::issue_keys(
            "user/eng-12-fix and OPS-3, not ENG-x or XENG-4 or UTF-8",
            &teams
        ),
        vec!["ENG-12", "OPS-3"]
    );
    let plain = ratchet_git::file_digest("100644", b"x");
    assert_ne!(plain, ratchet_git::file_digest("100755", b"x"));
    assert_ne!(plain, ratchet_git::file_digest("100644", b"y"));
    let hook = ratchet_git::hook_script();
    assert!(hook.contains(ratchet_git::HOOK_MARK));
    // It never blocks a push: every command it runs is followed by `|| true`, and it ends with `exit 0`.
    assert!(hook.contains("ratchet propose \"$local_sha\" >>\"$log\" 2>&1 || true"));
    assert!(hook.contains("ratchet sync >>\"$log\" 2>&1 || true"));
    assert!(hook.trim_end().ends_with("exit 0"));
    assert!(hook.contains("[ -n \"$RATCHET_IN_HOOK\" ] && exit 0"));
}
