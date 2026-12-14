//! Review on the record, end to end and offline: a member grants a reviewer agent `oblige` and nothing
//! else; it records findings, and a blocking one closes the decision as an obligation; the author can't
//! review their own work; the round is recorded; when the agent revises, the new proposal is bound again
//! to the finding still open; the queue says what each piece of work waits on and sizes the next round
//! by its delta; CI shows the finding fixed by its reproduction; it lands.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who};

#[test]
fn findings_only_escalate_and_follow_the_work_across_revisions() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\n",
        )
        .replace(
            "# repro_programs = [\"cargo\"]",
            "repro = true\nrepro_programs = [\"git\"]",
        )
    });
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (agent, agent_key) = t.extra["agent"].clone();
    let reviewer = Who::new(t.root.path(), "reviewer");
    let reviewer_key = reviewer.new_key(t.root.path());

    // An intent, and the agent's first proposal under it.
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
    let queue = t.dev_a.ok(a, &["review", "queue"]);
    assert!(
        queue.contains("intent ENG-9: waits on its agent"),
        "{queue}"
    );
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    common::write(&a.join("src/login.txt"), "fixed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "fix the login crash"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    let p1 = common::id_after(&out, "proposed ");
    common::git(a, &["push", "--quiet", "origin", "agent-work"]);
    let queue = t.dev_a.ok(a, &["review", "queue"]);
    assert!(
        queue.contains("waits on review (full") && queue.contains("evidence (tests)"),
        "{queue}"
    );

    // The author's side can't review its own work.
    let err = agent.fails(
        a,
        &[
            "finding",
            "add",
            &p1,
            "--severity",
            "low",
            "--summary",
            "looks fine",
        ],
    );
    assert!(
        err.contains("whoever verifies didn't make the change"),
        "{err}"
    );

    // dev/b grants a reviewer `oblige` alone. It finds a confirmed high: blocking.
    t.dev_b.ok(b, &["sync"]);
    let out = t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "review",
            "grant",
            "--agent",
            &reviewer_key,
        ],
    );
    assert!(out.contains("clear nothing"), "{out}");
    let out = reviewer.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p1,
            "--severity",
            "high",
            "--verdict",
            "confirmed",
            "--summary",
            "the fix leaves the session token unchecked",
            "--path",
            "src/login.txt",
            "--lines",
            "1",
            "--reviewer",
            "security",
            "--repro",
            "git show HEAD:src/fix.txt",
        ],
    );
    let f1 = finding_name(&out);
    assert!(out.contains(", blocking"), "{out}");
    let out = reviewer.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p1,
            "--severity",
            "medium",
            "--summary",
            "a name could be clearer",
        ],
    );
    let f2 = finding_name(&out);
    assert!(!out.contains("unverified, blocking"), "{out}");
    assert_ne!(f1, f2);
    let out = reviewer.ok(
        b,
        &[
            "--push",
            "origin",
            "review",
            "done",
            &p1,
            "--scope",
            "full",
            "--reviewers",
            "code,security",
        ],
    );
    assert!(out.contains("2 finding(s), 1 blocking"), "{out}");
    // The reviewer can't clear what it raised.
    let err = reviewer.fails(
        b,
        &[
            "evidence",
            "record",
            "--obligation",
            &f1,
            "--result",
            "pass",
            "--proposal",
            &p1,
        ],
    );
    assert!(err.contains("may give none"), "{err}");

    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p1]);
    assert!(
        status.contains(&format!(
            "obligation {f1}: unmet (the fix leaves the session token unchecked)"
        )),
        "{status}"
    );
    let list = t.dev_a.ok(a, &["finding", "list", &p1]);
    assert!(
        list.contains(&f1) && list.contains("high") && list.contains("(src/login.txt:1)"),
        "{list}"
    );
    assert!(
        list.contains(&f2) && list.contains("not blocking"),
        "{list}"
    );
    let queue = t.dev_a.ok(a, &["review", "queue"]);
    assert!(queue.contains(&format!("respond ({f1})")), "{queue}");
    assert!(!queue.contains("waits on review"), "{queue}");

    // The agent revises: a new proposal, bound again to F1 by the first member's clone to see it.
    common::write(&a.join("src/fix.txt"), "token checked\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "check the token"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    let p2 = common::id_after(&out, "proposed ");
    common::git(a, &["push", "--quiet", "--force", "origin", "agent-work"]);
    let out = t.dev_b.ok(b, &["sync"]);
    assert!(out.contains("bound to 1 open blocking finding(s)"), "{out}");
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p2]);
    assert!(
        status.contains(&format!("obligation {f1}: unmet")),
        "{status}"
    );
    assert!(!status.contains(&format!("obligation {f2}")), "{status}");
    let queue = t.dev_a.ok(a, &["review", "queue", "--json"]);
    let items: serde_json::Value =
        serde_json::from_str(queue.lines().find(|l| l.starts_with('[')).unwrap()).unwrap();
    let item = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["proposal"].as_str() == Some(p2_full(&t, &p2).as_str()))
        .unwrap();
    assert_eq!(item["size"], "scoped", "{item}");
    assert_eq!(item["delta"], 1, "{item}");
    assert_eq!(item["revisions"], 2, "{item}");

    // CI shows F1 fixed by its reproduction, and passes the tests; dev/b approves; it lands.
    common::git(c, &["fetch", "--quiet", "origin", "+agent-work:agent-work"]);
    t.ci.ok(c, &["sync"]);
    let err =
        t.ci.fails(c, &["--key-env", "RATCHET_CI_KEY", "finding", "repro", &p2]);
    assert!(err.contains("in this process's environment"), "{err}");
    let out = t.ci.ok(c, &["--push", "origin", "finding", "repro", &p2]);
    assert!(out.contains(&f1) && out.contains("passes: fixed"), "{out}");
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
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &["approve", &p2, "--push", "origin"]);
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p2]);
    assert!(
        status.contains(&format!("obligation {f1}: met")) && status.contains(": open"),
        "{status}"
    );
    let queue = t.dev_a.ok(a, &["review", "queue"]);
    assert!(
        queue.contains("waits on review (scoped") && queue.contains("land"),
        "{queue}"
    );
    let out = t.dev_a.ok(a, &["land", &p2]);
    assert!(out.contains("landed"), "{out}");
}

fn finding_name(out: &str) -> String {
    let at = out.find("finding F").unwrap();
    out[at + 8..].split_whitespace().next().unwrap().to_string()
}

fn p2_full(t: &Team, short: &str) -> String {
    let out = t.dev_a.ok(&t.a, &["status", short, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["id"].as_str().unwrap().to_string()
}
