//! The template's Evidence rule, end to end and offline: with it uncommented, CI's evidence alone lands a
//! change outside `src/payments/`, and one that touches `src/payments/` stays closed until a member other
//! than the author approves it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, git};

const DEFAULT: &str = "rule = \"all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]\"\n";
const EVIDENCE: &str = "# rule = \"all[met, none(veto, dev/*), changes(src/payments/*, count(approve, dev/*, 1, author))]\"\n";

/// CI's passing `tests` evidence on a branch, published; a syncs.
fn ci_passes(t: &Team, branch: &str) {
    let c = &t.c;
    git(
        c,
        &["fetch", "--quiet", "origin", &format!("+{branch}:{branch}")],
    );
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
            branch,
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
}

#[test]
fn the_evidence_rule_needs_an_approval_only_where_it_says() {
    let t = Team::new(|s| {
        assert!(s.contains(DEFAULT) && s.contains(EVIDENCE), "{s}");
        s.replace(DEFAULT, "")
            .replace(EVIDENCE, EVIDENCE.trim_start_matches("# "))
    });

    // Outside src/payments/: the tests' pass is enough, with nobody's approval.
    let (p1, _) = t.propose_branch("docs", "docs/note.txt");
    ci_passes(&t, "docs");
    let status = t.dev_a.ok(&t.a, &["status", &p1]);
    assert!(status.contains(": open"), "{status}");
    let out = t.dev_a.ok(&t.a, &["land", &p1]);
    assert!(out.contains("landed"), "{out}");

    // Inside it: the same pass leaves the decision closed until another member approves.
    let (p2, _) = t.propose_branch("charge", "src/payments/charge.txt");
    ci_passes(&t, "charge");
    let status = t.dev_a.ok(&t.a, &["status", &p2]);
    assert!(status.contains(": closed"), "{status}");
    assert!(status.contains("1 more `approve`"), "{status}");
    let refused = t.dev_a.fails(&t.a, &["land", &p2]);
    assert!(refused.contains("decision is closed"), "{refused}");
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(&t.b, &["approve", &p2, "--push", "origin"]);
    t.dev_a.ok(&t.a, &["sync"]);
    let out = t.dev_a.ok(&t.a, &["land", &p2]);
    assert!(out.contains("landed"), "{out}");
}
