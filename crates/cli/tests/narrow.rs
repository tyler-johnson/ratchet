//! Narrowed evidence, end to end: CI's pass names what its run read, so when main moves under a
//! proposal and its author proposes the rebased tree, the pass carries to it wherever those names are
//! unchanged, and stops carrying the moment one of them changes. A seat without `narrow/ci` can't narrow.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::Team;

#[test]
fn a_narrowed_pass_carries_across_a_rebase_and_not_past_a_change_to_what_it_read() {
    let t = Team::new(|s| {
        s.replace(
            "caps = [\"evidence/ci main\", \"evidence/repro main\", \"oblige main\", \"order main\"]",
            "caps = [\"evidence/ci main\", \"narrow/ci main\", \"evidence/repro main\", \"oblige main\", \"order main\"]",
        )
    });
    let (a, b, c) = (&t.a, &t.b, &t.c);

    // A feature under src/, passed by CI reading only src/.
    let (p, _) = t.propose_branch("feature", "src/a.txt");
    common::git(c, &["fetch", "--quiet", "origin", "+feature:feature"]);
    t.ci.ok(c, &["sync"]);
    let err = t.dev_a.fails(
        a,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "pass",
            "--proposal",
            &p,
            "--reads",
            "src/*",
        ],
    );
    assert!(
        err.contains("may give none") || err.contains("may not narrow"),
        "{err}"
    );
    let out = t.ci.ok(
        c,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "pass",
            "--proposal",
            "feature",
            "--reads",
            "src/*",
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
    assert!(out.contains("pass evidence"), "{out}");
    t.dev_a.ok(a, &["sync"]);
    assert!(
        t.dev_a
            .ok(a, &["status", &p])
            .contains("obligation tests: met")
    );

    // Main moves: a change to the README lands first.
    let (d, _) = t.propose_branch("docs", "README.md");
    t.open_up("docs", &d);
    let out = t.dev_a.ok(a, &["land", &d]);
    assert!(out.contains("landed"), "{out}");

    // The feature, rebased onto it, is a new proposal. CI's pass carries: src/ is as it read it.
    common::git(a, &["checkout", "--quiet", "feature"]);
    common::git(a, &["rebase", "--quiet", "main"]);
    let out = t.dev_a.ok(a, &["propose"]);
    let p2 = common::id_after(&out, "proposed ");
    assert_ne!(p, p2);
    let status = t.dev_a.ok(a, &["status", &p2]);
    assert!(status.contains("obligation tests: met"), "{status}");
    common::git(a, &["push", "--quiet", "--force", "origin", "feature"]);
    t.dev_a.ok(a, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &["approve", &p2, "--push", "origin"]);
    t.dev_a.ok(a, &["sync"]);
    assert!(t.dev_a.ok(a, &["status", &p2]).contains(": open"));

    // A change under src/ is one the pass didn't see: it doesn't carry there.
    common::write(&a.join("src/a.txt"), "changed\n");
    common::git(
        a,
        &["commit", "--quiet", "-am", "change what the tests read"],
    );
    let out = t.dev_a.ok(a, &["propose"]);
    let p3 = common::id_after(&out, "proposed ");
    let status = t.dev_a.ok(a, &["status", &p3]);
    assert!(status.contains("obligation tests: unmet"), "{status}");

    // The rebased one lands on CI's carried pass and b's approval.
    common::git(a, &["reset", "--quiet", "--hard", "HEAD~1"]);
    let out = t.dev_a.ok(a, &["land", &p2]);
    assert!(out.contains("landed"), "{out}");
}
