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

mod common;

use common::{Team, Who, python, write};

const RECORD: &str = "import sys\nopen(sys.argv[1], 'a').write(' '.join(sys.argv[2:]) + '\\n')\n";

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
