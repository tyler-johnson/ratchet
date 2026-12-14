//! A team's day, end to end, in temp directories: a bare local remote, two members' clones and CI's.
//! Init, propose, evidence that fails and evidence that passes, approvals that count and one that
//! doesn't, status as it changes, a landing that fast-forwards the branch here and on the remote, sync
//! in both orders to the same state, and a proof that `kernel::proof::Checker` accepts.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, copy_dir, git, id_after, write};
use kernel::proof::{Checker, Outcome, Said, Side};

#[test]
fn a_team_proposes_checks_approves_lands_and_proves() {
    let t = Team::new(|s| s);
    let (a, b, c) = (&t.a, &t.b, &t.c);

    // The import: the branch as it stood, a block naming no proposal.
    let log = t.dev_b.ok(b, &["log"]);
    assert!(log.contains("#1") && log.contains("uncertified"), "{log}");
    assert_eq!(Team::store_tree(a), Team::store_tree(b));

    // A first proposal, without the file its test looks for.
    git(a, &["checkout", "--quiet", "-b", "feature"]);
    write(&a.join("src/feature.txt"), "a feature\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "add a feature"]);
    let out = t.dev_a.ok(a, &["propose"]);
    let p1 = id_after(&out, "proposed ");
    let status = t.dev_a.ok(a, &["status", &p1]);
    assert!(status.contains(": closed"), "{status}");
    assert!(status.contains("obligation tests: unmet"), "{status}");
    assert!(status.contains("1 more `approve`"), "{status}");
    // Proposing the same commit again is a no-op.
    assert!(t.dev_a.ok(a, &["propose"]).contains("already proposes"));

    git(a, &["push", "--quiet", "origin", "feature"]);
    t.dev_a.ok(a, &["sync"]);

    // CI runs the obligation's command in a worktree of the proposal's commit: it fails.
    git(c, &["fetch", "--quiet", "origin", "feature:feature"]);
    t.ci.ok(c, &["sync"]);
    let check = ["git", "ls-files", "--error-unmatch", "FIXED"];
    let mut args = vec![
        "evidence",
        "run",
        "--obligation",
        "tests",
        "--proposal",
        "feature",
    ];
    args.extend(["--key-env", "RATCHET_CI_KEY", "--push", "origin", "--"]);
    args.extend(check);
    let out = t.ci.ok(c, &args);
    assert!(out.starts_with("fail evidence"), "{out}");
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p1]);
    assert!(status.contains("obligation tests: refuted"), "{status}");
    assert!(status.contains("fail ci by ci [full, current]"), "{status}");

    // A member can't give CI's evidence.
    let refused = t.dev_a.fails(
        a,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "pass",
        ],
    );
    assert!(
        refused.contains("may give none of the evidence kinds"),
        "{refused}"
    );

    // The fix: a second proposal, whose test passes.
    write(&a.join("FIXED"), "yes\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "fix it"]);
    let out = t.dev_a.ok(a, &["propose"]);
    let p2 = id_after(&out, "proposed ");
    assert_ne!(p1, p2);
    git(a, &["push", "--quiet", "origin", "feature"]);
    t.dev_a.ok(a, &["sync"]);
    git(c, &["fetch", "--quiet", "origin", "+feature:feature"]);
    let out = t.ci.ok(c, &args);
    assert!(out.starts_with("pass evidence"), "{out}");

    // The author's own approval doesn't count: the rule sets the author apart.
    t.dev_a.ok(a, &["sync"]);
    let out = t.dev_a.ok(a, &["approve", &p2, "-m", "mine"]);
    assert!(out.contains("this proposal is your voice"), "{out}");
    let status = t.dev_a.ok(a, &["status", &p2]);
    assert!(status.contains("obligation tests: met"), "{status}");
    assert!(status.contains(": closed"), "{status}");
    assert!(status.contains("1 more `approve`"), "{status}");
    let refused = t.dev_a.fails(a, &["land", &p2]);
    assert!(refused.contains("decision is closed"), "{refused}");
    t.dev_a.ok(a, &["sync"]);

    // The other member approves, by a signed event, from their machine.
    t.dev_b.ok(b, &["sync"]);
    let status = t.dev_b.ok(b, &["status"]);
    assert!(status.contains(&p2), "{status}");
    t.dev_b.ok(b, &["approve", &p2, "-m", "looks right"]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p2]);
    assert!(status.contains(": open"), "{status}");

    // Landing: a block, matched, and the branch fast-forwarded here and on the remote.
    let fixed = git(a, &["rev-parse", "HEAD"]);
    let out = t.dev_a.ok(a, &["land", &p2, "--checkpoint"]);
    assert!(out.contains("landed") && out.contains("final"), "{out}");
    assert_eq!(git(a, &["rev-parse", "refs/heads/main"]), fixed);
    assert_eq!(git(&t.remote, &["rev-parse", "refs/heads/main"]), fixed);
    let log = t.dev_a.ok(a, &["log"]);
    assert!(log.contains("#2") && log.contains("matched"), "{log}");
    assert!(t.dev_a.fails(a, &["land", &p2]).contains("landed already"));
    // The first proposal can't land now: its base is gone from the head.
    let status = t.dev_a.ok(a, &["status", &p1]);
    assert!(status.contains(": closed"), "{status}");

    // The other clone sees the same.
    t.dev_b.ok(b, &["sync"]);
    let status = t.dev_b.ok(b, &["status", &p2]);
    assert!(status.contains(": landed"), "{status}");
    assert_eq!(Team::store_tree(a), Team::store_tree(b));

    // A proof of the decision, checked by the kernel's checker without the ledger.
    let out = t.dev_b.ok(b, &["prove", &p2, "--out", "p2.proof"]);
    assert!(out.contains("accepted"), "{out}");
    let checked = t.dev_b.ok(b, &["check-proof", "p2.proof"]);
    assert!(
        checked.contains("accepted") && checked.contains("landed by") && checked.contains("final"),
        "{checked}"
    );
    let bytes = std::fs::read(b.join("p2.proof")).unwrap();
    let genesis_id = {
        let log = t.dev_b.ok(b, &["log"]);
        let hexed = log
            .lines()
            .next()
            .unwrap()
            .strip_prefix("ledger ")
            .unwrap()
            .to_string();
        kernel::Digest::from_bytes(
            &(0..hexed.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hexed[i..i + 2], 16).unwrap())
                .collect::<Vec<u8>>(),
        )
        .unwrap()
    };
    match Checker::new(genesis_id, None, None, None).check(&bytes) {
        Outcome::Accepted(answer) => match answer.said {
            Said::Decision { ruled, .. } => match *ruled {
                Side::Landed {
                    settled, judgment, ..
                } => {
                    assert!(settled, "pinned by the checkpoint, so final");
                    assert!(judgment.open);
                    assert!(
                        judgment.obligations.values().all(|o| o.state == Some(1)),
                        "met"
                    );
                }
                other => panic!("not landed: {other:?}"),
            },
            other => panic!("not a decision: {other:?}"),
        },
        other => panic!("not accepted: {other:?}"),
    }
    // A proof whose bytes are damaged is refused.
    let mut damaged = bytes.clone();
    let last = damaged.len() - 3;
    damaged[last] ^= 1;
    std::fs::write(b.join("bad.proof"), &damaged).unwrap();
    assert!(
        t.dev_b
            .fails(b, &["check-proof", "bad.proof"])
            .contains("not accepted")
    );
}

#[test]
fn sync_in_either_order_reaches_the_same_state() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    git(a, &["checkout", "--quiet", "-b", "one"]);
    write(&a.join("one.txt"), "1\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "one"]);
    let p = id_after(&t.dev_a.ok(a, &["propose"]), "proposed ");
    t.dev_a.ok(a, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    // Both sign without syncing: two heads of the store, each with an event the other lacks.
    t.dev_a.ok(a, &["veto", &p, "-m", "not yet"]);
    t.dev_b.ok(b, &["approve", &p, "-m", "fine"]);
    assert_ne!(Team::store_tree(a), Team::store_tree(b));

    // A copy of the whole team, to sync the other way round.
    let other = t.root.path().join("other");
    for d in ["remote.git", "a", "b"] {
        copy_dir(&t.root.path().join(d), &other.join(d));
    }
    let (a2, b2) = (other.join("a"), other.join("b"));

    // a first, then b, then a.
    t.dev_a.ok(a, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_a.ok(a, &["sync"]);
    // b first, then a, then b.
    t.dev_b.ok(&b2, &["sync"]);
    t.dev_a.ok(&a2, &["sync"]);
    t.dev_b.ok(&b2, &["sync"]);

    let tree = Team::store_tree(a);
    assert_eq!(tree, Team::store_tree(b));
    assert_eq!(tree, Team::store_tree(&a2));
    assert_eq!(tree, Team::store_tree(&b2));
    let state = t.dev_a.ok(a, &["log", "--all"]);
    assert_eq!(state, t.dev_b.ok(b, &["log", "--all"]));
    assert_eq!(state, t.dev_a.ok(&a2, &["log", "--all"]));
    assert_eq!(state, t.dev_b.ok(&b2, &["log", "--all"]));
    // The veto stands in every clone, so the decision is closed there.
    for (who, dir) in [
        (&t.dev_a, a),
        (&t.dev_b, b),
        (&t.dev_a, &a2),
        (&t.dev_b, &b2),
    ] {
        let s = who.ok(dir, &["status", &p]);
        assert!(s.contains("veto by dev/a") && s.contains(": closed"), "{s}");
    }
}

#[test]
fn ci_runs_in_parallel_without_branching_its_chain() {
    // Two CI clones sign from the same stale state; the second's push is refused, so it signs again on
    // top of the first's event instead of at the same seq.
    let t = Team::new(|s| s);
    let (a, c) = (&t.a, &t.c);
    git(a, &["checkout", "--quiet", "-b", "two"]);
    write(&a.join("two.txt"), "2\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "two"]);
    t.dev_a.ok(a, &["propose"]);
    git(a, &["push", "--quiet", "origin", "two"]);
    t.dev_a.ok(a, &["sync"]);
    let c2 = t.root.path().join("c2");
    git(t.root.path(), &["clone", "--quiet", "remote.git", "c2"]);
    for dir in [c, &c2] {
        git(dir, &["fetch", "--quiet", "origin", "two:two"]);
        t.ci.ok(dir, &["sync"]);
    }
    let record = [
        "evidence",
        "record",
        "--obligation",
        "tests",
        "--result",
        "pass",
        "--proposal",
        "two",
        "--key-env",
        "RATCHET_CI_KEY",
        "--push",
        "origin",
    ];
    t.ci.ok(c, &record);
    t.ci.ok(&c2, &record);
    t.dev_a.ok(a, &["sync"]);
    let all = t.dev_a.ok(a, &["log", "--all"]);
    let ci_events: Vec<&str> = all
        .lines()
        .filter(|l| l.contains("by ci") && l.contains("evidence"))
        .collect();
    assert_eq!(ci_events.len(), 2, "{all}");
    assert!(
        ci_events.iter().any(|l| l.contains("seq 0"))
            && ci_events.iter().any(|l| l.contains("seq 1")),
        "{all}"
    );
    let status = t.dev_a.ok(a, &["status", "two"]);
    assert!(status.contains("obligation tests: met"), "{status}");
}
