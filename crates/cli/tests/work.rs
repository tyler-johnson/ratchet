//! The work runner, end to end and offline: the agent takes the intent that granted its key and nothing
//! else, a reviewer takes the review and never its own voice's work, each run is the team's command with
//! the item's fields, claims and outcomes are on the ledger, a finished item isn't taken twice, and two
//! machines that claimed one item without seeing each other agree on which one holds it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, python, write};

const RECORD: &str =
    "import sys\nopen(sys.argv[1], 'a', newline='').write(' '.join(sys.argv[2:]) + '\\n')\n";

#[test]
fn machines_take_what_they_may_and_agree_on_who_holds_it() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the work test needs it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("record.py");
    write(&script, RECORD);
    let log = dir.path().join("ran.txt");
    let (script, log_s) = (
        script.to_string_lossy().replace('\\', "/"),
        log.to_string_lossy().replace('\\', "/"),
    );
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\n",
        ) + &format!(
            "\n[work.run]\nimplement = ['{py}', '{script}', '{log_s}', 'implement', '{{issue}}']\n\
             review = ['{py}', '{script}', '{log_s}', 'review', '{{short}}', '{{size}}']\n"
        )
    });
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (agent, agent_key) = t.extra["agent"].clone();
    let agent = agent.with("RATCHET_MACHINE", "agent-box");
    let reviewer = Who::new(t.root.path(), "reviewer").with("RATCHET_MACHINE", "box-b");
    let reviewer_key = reviewer.new_key(t.root.path());
    let second = Who::new(t.root.path(), "second").with("RATCHET_MACHINE", "box-c");
    let second_key = second.new_key(t.root.path());

    t.dev_a.ok(
        a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &agent_key,
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
        ],
    );
    t.dev_b.ok(b, &["sync"]);
    for key in [&reviewer_key, &second_key] {
        t.dev_b
            .ok(b, &["--push", "origin", "review", "grant", "--agent", key]);
    }

    // Only the agent the intent granted takes its implementation.
    let out = reviewer.ok(b, &["work", "next", "--actions", "implement"]);
    assert!(out.contains("nothing this machine may take"), "{out}");
    let out = agent.ok(
        a,
        &["--push", "origin", "work", "run", "--actions", "implement"],
    );
    assert!(
        out.contains("claimed implement intent ENG-9") && out.contains("done (exit 0)"),
        "{out}"
    );
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "implement ENG-9\n");
    let out = agent.ok(a, &["work", "next", "--actions", "implement"]);
    assert!(
        out.contains("nothing"),
        "a finished item isn't taken again: {out}"
    );

    // The agent proposes; a reviewer takes the review, the author's side never does.
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    common::write(&a.join("src/login.txt"), "fixed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "fix the login crash"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    let p1 = common::id_after(&out, "proposed ");
    let out = agent.ok(a, &["work", "next", "--actions", "review"]);
    assert!(out.contains("nothing"), "{out}");
    t.dev_b.ok(b, &["sync"]);
    let out = reviewer.ok(
        b,
        &["--push", "origin", "work", "run", "--actions", "review"],
    );
    assert!(
        out.contains(&format!("claimed review {p1} (full")) && out.contains("on box-b"),
        "{out}"
    );
    let ran = std::fs::read_to_string(&log).unwrap();
    assert!(ran.ends_with(&format!("review {p1} full\n")), "{ran}");
    let list = reviewer.ok(b, &["work", "list"]);
    assert!(list.contains("done") && list.contains("box-b"), "{list}");

    // The review didn't record a round, so the item would come back; the run's outcome stops it.
    let out = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(out.contains("nothing"), "{out}");

    // A revision is a new review. Two machines claim it without seeing each other's claim.
    common::write(&a.join("src/fix.txt"), "more\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "more"]);
    agent.ok(a, &["--push", "origin", "propose"]);
    t.dev_b.ok(b, &["sync"]);
    t.ci.ok(c, &["sync"]);
    let one = reviewer.ok(b, &["work", "claim", "--actions", "review"]);
    let two = second.ok(c, &["work", "claim", "--actions", "review"]);
    assert!(
        one.contains("claimed") && two.contains("claimed"),
        "{one}\n{two}"
    );
    t.dev_b.ok(b, &["sync"]);
    t.ci.ok(c, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    let seen_b = reviewer.ok(b, &["work", "list"]);
    let seen_c = second.ok(c, &["work", "list"]);
    let holder = |list: &str| {
        let holds: Vec<&str> = list.lines().filter(|l| l.contains(" holds ")).collect();
        assert_eq!(holds.len(), 1, "{list}");
        assert_eq!(
            list.lines().filter(|l| l.contains(" deferred ")).count(),
            1,
            "{list}"
        );
        holds[0].split_whitespace().next().unwrap().to_string()
    };
    assert_eq!(holder(&seen_b), holder(&seen_c));
}

/// A run's command gets the core's environment, with every key taken out, and `[work] env`: never the
/// environment of the process the work plugin runs in. Here that is the test runner's own, which
/// holds what cargo sets and, on a person's machine, their multiplexer's variables.
#[test]
fn a_runs_environment_is_the_plugins_and_its_configuration_only() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the work test needs it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("dump.py");
    write(
        &script,
        "import json, os, sys\njson.dump({'env': dict(os.environ), 'cwd': os.getcwd()}, open(sys.argv[1], 'w'))\n",
    );
    let out = dir.path().join("env.json");
    let (script, out_s) = (
        script.to_string_lossy().replace('\\', "/"),
        out.to_string_lossy().replace('\\', "/"),
    );
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\n",
        )
        .replace(
            "[work]\n",
            "[work]\ncapacity = \"\"\nenv = { WORK_EXTRA = \"from-config\" }\n",
        ) + &format!("\n[work.run]\nimplement = ['{py}', '{script}', '{out_s}']\n")
    });
    let (agent, agent_key) = t.extra["agent"].clone();
    let agent = agent.with("RATCHET_MACHINE", "agent-box");
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &agent_key,
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
        ],
    );
    let ran = agent.ok(
        &t.a,
        &["--push", "origin", "work", "run", "--actions", "implement"],
    );
    assert!(ran.contains("done (exit 0)"), "{ran}");
    let seen: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let env = seen["env"].as_object().unwrap();
    assert_eq!(env["WORK_EXTRA"], "from-config");
    assert!(env.contains_key("RATCHET_WORK_CLAIM"), "{env:?}");
    // Nothing of the test runner's own environment that the identity lacks: cargo's variables are
    // always there, and a person's multiplexer's are when the tests run inside one. (An interpreter's
    // launcher may add variables of its own, so the check is of these, not of every name.)
    assert!(
        std::env::var("CARGO_MANIFEST_DIR").is_ok() || std::env::var("CARGO_PKG_NAME").is_ok(),
        "cargo runs these tests and sets its variables"
    );
    for leak in [
        "CARGO_MANIFEST_DIR",
        "CARGO_PKG_NAME",
        "REX_BLOCK",
        "REX_SESSION",
        "HERDR_ENV",
        "TMUX",
    ] {
        if std::env::var(leak).is_ok() && !agent.env.contains_key(leak) {
            assert!(
                !env.contains_key(leak),
                "the test runner's {leak} reached the run"
            );
        }
    }
    let cwd = std::path::PathBuf::from(seen["cwd"].as_str().unwrap());
    assert_eq!(
        cwd.canonicalize().unwrap(),
        t.a.canonicalize().unwrap(),
        "the run starts in the repository, as it would from a plugin process"
    );
}

/// A command that exits 75 says its agent answers later: the claim ends `waiting`, never `failed`, and
/// the same machine takes the item again with the handle the command printed.
#[test]
fn an_item_waiting_on_its_agent_is_taken_again_with_its_handle() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the work test needs it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("later.py");
    write(
        &script,
        "import os, sys\nh = os.environ.get('RATCHET_RESUME')\nif not h:\n    print('working on it')\n    print('handle-7')\n    sys.exit(75)\nopen(sys.argv[1], 'w').write(h)\n",
    );
    let out = dir.path().join("resumed.txt");
    let (script, out_s) = (
        script.to_string_lossy().replace('\\', "/"),
        out.to_string_lossy().replace('\\', "/"),
    );
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\n",
        )
        .replace(
            "[work]\n",
            "[work]\ncapacity = \"\"\nmax_failures = 1\nwait_retry = 0\n",
        ) + &format!("\n[work.run]\nimplement = ['{py}', '{script}', '{out_s}']\n")
    });
    let (agent, agent_key) = t.extra["agent"].clone();
    let agent = agent.with("RATCHET_MACHINE", "agent-box");
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &agent_key,
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
        ],
    );
    let ran = agent.ok(
        &t.a,
        &["--push", "origin", "work", "run", "--actions", "implement"],
    );
    assert!(
        ran.contains("working on it") && ran.contains("waiting (exit 75)"),
        "{ran}"
    );
    // Under the default rule a member's approval stands between the agent and a landing.
    assert!(!ran.contains("nobody's ruling"), "{ran}");
    assert!(agent.ok(&t.a, &["work", "list"]).contains("waiting"));
    // With one failure allowed, a waiting run is no failure: it is taken again, resumed.
    let ran = agent.ok(
        &t.a,
        &["--push", "origin", "work", "run", "--actions", "implement"],
    );
    assert!(ran.contains("done (exit 0)"), "{ran}");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "handle-7");
}

#[test]
fn an_agent_run_says_when_one_check_is_all_that_stands_before_a_landing() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the work test needs it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("ok.py");
    write(&script, "print('implemented')\n");
    let script = script.to_string_lossy().replace('\\', "/");
    let t = Team::new(move |s| {
        s.replace(
            "rule = \"all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]\"\n",
            "",
        )
        .replace(
            "# rule = \"all[met, none(veto",
            "rule = \"all[met, none(veto",
        )
        .replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\n",
        )
        .replace("[work]\n", "[work]\ncapacity = \"\"\n")
            + &format!("\n[work.run]\nimplement = ['{py}', '{script}']\n")
    });
    let (agent, agent_key) = t.extra["agent"].clone();
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &agent_key,
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
        ],
    );
    let ran = agent.ok(
        &t.a,
        &["--push", "origin", "work", "run", "--actions", "implement"],
    );
    assert!(
        ran.contains("rule/main lands a change with nobody's ruling")
            && ran.contains("one standing obligation, `tests`")
            && ran.contains("this implement run"),
        "{ran}"
    );
    assert!(
        ran.contains("implemented") && ran.contains("done (exit 0)"),
        "{ran}"
    );
}
