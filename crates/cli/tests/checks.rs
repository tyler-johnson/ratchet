//! Frozen acceptance checks, end to end and offline: a member marks an intent ready with its checks,
//! which become criteria the agent can't edit, frozen into the agent's share; every proposal the agent
//! makes under that grant carries them as kernel obligations from admission, with nobody binding it; CI
//! runs the checks that name a command; the author's inspection doesn't count and another member's does;
//! and the decision opens only when every check has evidence.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

mod common;

use common::Team;

fn team() -> Team {
    Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\n",
        )
    })
}

const CHECKS: &str = "# Acceptance checks: ENG-9\n\n\
    - **C1** (unit test) The login fix is in the tree, run: `git ls-files --error-unmatch src/login.txt`\n\
    - **C2** (inspection) The login page reads well on a narrow window\n";

#[test]
fn checks_frozen_into_the_share_bind_every_proposal_under_it() {
    let t = team();
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (agent, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");

    // 1. A member freezes the checks with the intent: two criteria, named by the intent.
    let out = t.dev_a.ok(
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
            "--checks",
            checks.to_str().unwrap(),
        ],
    );
    assert!(out.contains("and 2 frozen check(s)"), "{out}");
    assert_eq!(out.matches("signing criterion").count(), 2, "{out}");
    let shown = t.dev_a.ok(a, &["intent", "show", "ENG-9"]);
    assert!(
        shown.contains("C1 (test) (unit test) The login fix"),
        "{shown}"
    );
    assert!(shown.contains("[runs: git ls-files"), "{shown}");
    assert!(shown.contains("C2 (inspection)"), "{shown}");

    // 2. The agent proposes under its grant, and the proposal carries both checks from admission: the
    // share lists them. Nobody binds anything, and there is no `intent bind`.
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    common::write(&a.join("src/login.txt"), "fixed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "fix the login crash"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    assert!(!out.contains("bound to"), "{out}");
    let p = common::id_after(&out, "proposed ");
    let status = agent.ok(a, &["status", &p]);
    assert!(
        status.contains("obligation C1: unmet") && status.contains("obligation C2: unmet"),
        "{status}"
    );
    let err = agent.fails(a, &["intent", "bind", &p]);
    assert!(err.contains("no `intent bind`"), "{err}");
    common::git(a, &["push", "--quiet", "origin", "agent-work"]);

    // 3. A member's clone that sees it signs nothing for it.
    let out = t.dev_b.ok(b, &["sync"]);
    assert!(
        !out.contains("bound to") && !out.contains("signing"),
        "{out}"
    );
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(
        status.contains("obligation C1: unmet ((unit test)"),
        "{status}"
    );
    assert!(
        status.contains("obligation C2: unmet ((inspection)"),
        "{status}"
    );

    // 4. CI passes the tests and runs C1's command; another member approves. C2 still holds it closed.
    common::git(c, &["fetch", "--quiet", "origin", "+agent-work:agent-work"]);
    t.ci.ok(c, &["sync"]);
    t.ci.ok(
        c,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "pass",
            "--proposal",
            "agent-work",
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
    // CI runs checks where its key isn't in the environment, as in an unprivileged job: here, from its
    // key file.
    let out = t.ci.ok(c, &["--push", "origin", "intent", "check", &p]);
    assert!(out.contains("C1 git ls-files"), "{out}");
    assert!(out.contains(": pass"), "{out}");
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &["approve", &p, "--push", "origin"]);
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(status.contains("obligation C1: met"), "{status}");
    assert!(status.contains("obligation C2: unmet"), "{status}");
    assert!(status.contains(": closed"), "{status}");

    // 5. The grantor's inspection doesn't count: the agent's proposal is their voice. Another member's does.
    t.dev_a.ok(
        a,
        &[
            "evidence",
            "record",
            "--obligation",
            "C2",
            "--result",
            "pass",
            "--proposal",
            &p,
            "--push",
            "origin",
        ],
    );
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(status.contains("obligation C2: unmet"), "{status}");
    t.dev_b.ok(b, &["sync"]);
    let out = t.dev_b.ok(
        b,
        &[
            "evidence",
            "record",
            "--obligation",
            "C2",
            "--result",
            "pass",
            "--proposal",
            &p,
            "--note",
            "checked at 360px",
            "--push",
            "origin",
        ],
    );
    assert!(out.contains("toward `C2`"), "{out}");
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(status.contains("obligation C2: met"), "{status}");
    assert!(status.contains(": open"), "{status}");

    // 6. A revision is a new proposal: it carries the same checks, and the evidence starts over.
    common::write(&a.join("src/login.txt"), "fixed better\n");
    common::git(a, &["commit", "--quiet", "-am", "a better fix"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    let p2 = common::id_after(&out, "proposed ");
    let out = t.dev_b.ok(b, &["sync"]);
    assert!(out.contains("2 new"), "{out}");
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p2]);
    assert!(
        status.contains("obligation C1: unmet") && status.contains("obligation C2: unmet"),
        "{status}"
    );

    // 7. The first lands.
    let out = t.dev_a.ok(a, &["land", &p]);
    assert!(out.contains("landed"), "{out}");
}

#[test]
fn no_checks_are_frozen_into_a_share_under_version_1() {
    // A ledger under version 1, as every ledger made before version 3 was: a share's checks would bind
    // nothing there, so none is signed (decisions O102).
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\n",
        )
        .replace("[ledger]\n", "[ledger]\nkernel = [1]\n")
    });
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let ready = |with_checks: bool| {
        let mut args = vec![
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            agent_key.as_str(),
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
        ];
        if with_checks {
            args.extend(["--checks", checks.to_str().unwrap()]);
        }
        t.dev_a.run(&t.a, &args)
    };
    let err = ready(true).unwrap_err();
    assert!(
        err.contains("kernel version 1 is in force") && err.contains("would bind nothing"),
        "{err}"
    );
    assert!(!err.contains("signing"), "{err}");
    // Without checks, the share lists none, and is signed.
    let out = ready(false).unwrap();
    assert!(out.contains("signing share"), "{out}");
}
