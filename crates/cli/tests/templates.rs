//! `ratchet plugins new`: each language's template, written and run. The Python and TypeScript ones
//! answer the describe handshake as processes, and the Python one runs a command through the core, signs
//! a draft and dedupes it. The Rust one is checked for its shape: building it needs the ratchet crates
//! from a git URL the template leaves to the team.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, python};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn handshake(program: &str, args: &[&str], dir: &Path) -> serde_json::Value {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        r#"{{"protocol":1,"op":"describe"}}"#
    )
    .unwrap();
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn node() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn the_templates_answer_describe() {
    let root = tempfile::tempdir().unwrap();
    let who = Who::new(root.path(), "w");
    for lang in ["python", "typescript", "rust"] {
        let out = who.ok(
            root.path(),
            &["plugins", "new", &format!("demo-{lang}"), "--lang", lang],
        );
        assert!(out.contains("Then add it to ratchet.toml"), "{out}");
    }
    let py_dir = root.path().join("ratchet-demo-python");
    assert!(py_dir.join("ratchet_plugin.py").is_file() && py_dir.join("README.md").is_file());
    if let Some(py) = python() {
        let d = handshake(&py, &["ratchet_demo_python.py"], &py_dir);
        assert_eq!(d["done"]["protocol"], 1, "{d}");
        assert_eq!(d["done"]["name"], "demo-python");
        assert_eq!(d["done"]["roles"][0], "source");
        assert_eq!(d["done"]["kinds"][0]["name"], "x-team.demo-python");
    } else {
        eprintln!("no Python 3 here: the Python template's handshake isn't run");
    }
    let ts_dir = root.path().join("ratchet-demo-typescript");
    let ts = std::fs::read_to_string(ts_dir.join("ratchet-demo-typescript.ts")).unwrap();
    assert!(ts.contains("import { describe, draft, serve, Plugin } from \"./ratchet_plugin.ts\""));
    if node() {
        let d = handshake(
            "node",
            &[
                "--experimental-strip-types",
                "--no-warnings",
                "ratchet-demo-typescript.ts",
            ],
            &ts_dir,
        );
        assert_eq!(d["done"]["protocol"], 1, "{d}");
        assert_eq!(d["done"]["name"], "demo-typescript");
    } else {
        eprintln!("no Node here: the TypeScript template is checked for its shape only");
    }
    let rs_dir = root.path().join("ratchet-demo-rust");
    let cargo = std::fs::read_to_string(rs_dir.join("Cargo.toml")).unwrap();
    let main = std::fs::read_to_string(rs_dir.join("src/main.rs")).unwrap();
    assert!(cargo.contains("name = \"ratchet-demo-rust\"") && cargo.contains("client = { git ="));
    assert!(
        main.contains("plugin::serve(&mut Stdio, &env, handle)")
            && main.contains("\"x-team.demo-rust\"")
    );
    // A plugin's name is its namespace.
    assert!(
        who.fails(root.path(), &["plugins", "new", "Bad_Name"])
            .contains("lowercase")
    );
    assert!(
        who.fails(
            root.path(),
            &["plugins", "new", "demo-python", "--lang", "python"]
        )
        .contains("isn't empty")
    );
}

#[test]
fn a_new_python_plugin_runs_through_the_core() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here");
        return;
    };
    let t = Team::new(|s| s);
    let out = t.dev_a.ok(
        &t.a,
        &[
            "plugins", "new", "notes", "--lang", "python", "--role", "service",
        ],
    );
    assert!(out.contains("wrote"), "{out}");
    let script =
        t.a.join("ratchet-notes")
            .join("ratchet_notes.py")
            .to_string_lossy()
            .replace('\\', "/");
    let toml = t.a.join("ratchet.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    std::fs::write(
        &toml,
        text.replace(
            "[plugins]\ngit = \"\"\n",
            &format!("[plugins]\ngit = \"\"\nnotes = ['{py}', '{script}']\n"),
        ),
    )
    .unwrap();
    let out = t.dev_a.ok(&t.a, &["notes", "hello"]);
    assert!(out.contains("hello from notes, on ledger"), "{out}");
    let out = t.dev_a.ok(&t.a, &["notes", "pull"]);
    assert!(
        out.contains("signing x-team.notes for `notes` as dev/a"),
        "{out}"
    );
    let listed = t.dev_a.ok(&t.a, &["plugins"]);
    assert!(
        listed.contains("notes") && listed.contains("protocol 1"),
        "{listed}"
    );
}
