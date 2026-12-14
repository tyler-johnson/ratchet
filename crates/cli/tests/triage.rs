//! A triage source, with the Python example `examples/triage-source/ratchet_triage.py` running a stand-in
//! triage command whose output carries customer text where it shouldn't: none of it reaches the ledger,
//! values outside their lists become `other`, unreadable items are skipped and counted, and a member
//! frames two signals as one problem linked to an issue, which the intent for that issue then names.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, python, repo_root, write};
use std::process::Command;

const TRIAGE: &str = r#"import json, sys
items = [
  {"id": "fb-1", "created": "2026-11-29T10:00:00Z", "kind": "crash", "severity": "high",
   "about": "app", "layer": "sync", "replay": "exact", "key": "sync:offline-edits",
   "text": "Pat Doe's contract for ACME, page 3", "summary": "Pat Doe says it broke on ACME's contract"},
  {"id": "fb-2", "created": "2026-11-29T11:00:00Z", "kind": "crash", "severity": "medium",
   "about": "app", "layer": "sync", "replay": "partial", "key": "sync:offline-edits",
   "digest": "sha256:" + "ab" * 32},
  {"id": "fb-3", "created": "2026-11-29T12:00:00Z", "kind": "Pat Doe complained", "about": "ACME Corp",
   "layer": "secret layer", "replay": "sometimes", "key": "Pat Doe", "text": "call me at 555-0100"},
  {"id": "jane.doe.acme.com/ssn-123-45-6789", "created": "5551234567", "kind": "broken",
   "about": "web", "layer": "ui", "key": "jane-doe:acct-4417:tax-id", "text": "y"},
  {"id": "has spaces Pat Doe"},
]
for i in items:
    print(json.dumps(i))
print("not json at all, Pat Doe")
"#;

#[test]
fn only_typed_fields_cross_and_a_problem_links_signals_to_an_issue() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the triage test needs it");
        return;
    };
    let script = repo_root().join("examples/triage-source/ratchet_triage.py");
    let script = script.to_string_lossy().replace('\\', "/");
    let dir = tempfile::tempdir().unwrap();
    let triage = dir.path().join("triage.py");
    write(&triage, TRIAGE);
    let triage = triage.to_string_lossy().replace('\\', "/");
    let py2 = py.clone();
    let t = Team::new(move |s| {
        s.replace(
            "# A commons is something",
            "[[seat]]\nname = \"src/triage\"\nkey = \"@SRC@\"\nroot = false\ncaps = [\"emit/signal *\"]\n\n# A commons is something",
        )
        .replace(
            "[plugins]\ngit = \"\"\n",
            &format!("[plugins]\ngit = \"\"\nflow = \"\"\ntriage = ['{py2}', '{script}']\n"),
        ) + &format!(
            "\n[source.triage]\nseat = \"src/triage\"\nkey_env = \"RATCHET_SOURCE_TRIAGE_KEY\"\nkinds = [\"signal\"]\n\n\
             [triage]\ncommand = ['{py2}', '-I', '{triage}', '--since', '{{cursor}}']\nsource = \"feedback\"\n\
             kinds = [\"crash\", \"broken\", \"idea\"]\nabouts = [\"app\", \"web\"]\n\
             layers = [\"sync\", \"storage\", \"ui\"]\nsensitivity = \"personal\"\n"
        )
    });
    let a = &t.a;
    let src = t
        .dev_a
        .with("RATCHET_SOURCE_TRIAGE_KEY", &t.extra["src"].0.key_text());
    let out = src.ok(a, &["--push", "origin", "triage", "pull"]);
    assert!(out.contains("4 new signal(s)"), "{out}");
    assert!(
        out.contains("2 item(s) couldn't be read safely and were skipped"),
        "{out}"
    );
    let again = src.ok(a, &["triage", "pull"]);
    assert!(again.contains("0 new signal(s), 4 already"), "{again}");

    let list = t.dev_a.ok(a, &["signal", "list"]);
    assert!(
        list.contains("crash report on app, sync"),
        "{list}"
    );
    assert!(list.contains("other report on other, unknown"), "{list}");

    // Nothing the triage command printed beyond its typed fields is anywhere in the ledger's bytes.
    let tar = Command::new("git")
        .arg("-C")
        .arg(a)
        .args(["archive", "--format=tar", "refs/ratchet/events"])
        .output()
        .unwrap()
        .stdout;
    let bytes = String::from_utf8_lossy(&tar);
    assert!(
        bytes.contains("crash report on app"),
        "the archive holds the signals"
    );
    for secret in [
        "jane",
        "acme",
        "ssn",
        "5551234567",
        "4417",
        "fb-1",
        "Pat",
        "ACME",
        "555-0100",
        "contract",
        "secret layer",
        "sometimes",
    ] {
        assert!(!bytes.contains(secret), "`{secret}` reached the ledger");
    }

    // A member frames the two offline-edits reports as one problem, linked to an issue.
    let ids: Vec<String> = list
        .lines()
        .filter(|l| l.contains("crash report on app, sync"))
        .map(|l| l.split_whitespace().next().unwrap().to_string())
        .collect();
    assert_eq!(ids.len(), 2, "{list}");
    let out = t.dev_a.ok(
        a,
        &[
            "--push",
            "origin",
            "problem",
            "open",
            "sync:offline-edits",
            "--signals",
            &ids.join(","),
            "--verdict",
            "confirmed",
            "--layer",
            "sync",
            "--replay",
            "exact",
            "--reproduction",
            "tests/sync/offline_edits.test",
            "--summary",
            "edits made offline are lost at the next sync",
            "--issue",
            "eng-12",
        ],
    );
    assert!(
        out.contains("confirmed, 2 signal(s), linked to ENG-12"),
        "{out}"
    );
    let problems = t.dev_a.ok(a, &["problem", "list"]);
    assert!(
        problems.contains("sync:offline-edits") && problems.contains("-> ENG-12"),
        "{problems}"
    );
    let (_, agent_key) = t.extra["agent"].clone();
    let out = t.dev_a.ok(
        a,
        &[
            "intent",
            "ready",
            "ENG-12",
            "--agent",
            &agent_key,
            "--criteria",
            "edits made offline survive the next sync",
        ],
    );
    assert!(out.contains("with 2 linked signal(s)"), "{out}");
}
