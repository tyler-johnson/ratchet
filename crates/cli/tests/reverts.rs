//! `ratchet log --reverts`, end to end and offline: under the template's Evidence rule, a change that
//! landed on CI's evidence alone and a later landing that removes its file again is counted as put back,
//! apart from a change a member approved, which nothing undid.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, git, id_after};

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
fn a_landing_a_later_one_undoes_is_counted_by_whether_someone_approved_it() {
    let t = Team::new(|s| {
        assert!(s.contains(DEFAULT) && s.contains(EVIDENCE), "{s}");
        s.replace(DEFAULT, "")
            .replace(EVIDENCE, EVIDENCE.trim_start_matches("# "))
    });
    let a = &t.a;

    // Lands on CI's pass alone.
    let (docs, docs_commit) = t.propose_branch("docs", "docs/note.txt");
    ci_passes(&t, "docs");
    t.dev_a.ok(a, &["land", &docs]);

    // Lands with b's approval.
    let (charge, _) = t.propose_branch("charge", "src/payments/charge.txt");
    t.open_up("charge", &charge);
    t.dev_a.ok(a, &["land", &charge]);

    // Nothing undone yet.
    let none = t.dev_a.ok(a, &["log", "--reverts"]);
    assert!(
        none.contains("with an approval     1, 0 put back"),
        "{none}"
    );
    assert!(
        none.contains("with none            1, 0 put back"),
        "{none}"
    );

    // A later landing takes the first one's file out again, whatever its commit says.
    git(a, &["checkout", "--quiet", "-B", "tidy", "main"]);
    git(a, &["rm", "--quiet", "docs/note.txt"]);
    git(a, &["commit", "--quiet", "-m", "tidy the docs"]);
    let out = t.dev_a.ok(a, &["propose"]);
    let tidy = id_after(&out, "proposed ");
    git(a, &["push", "--quiet", "origin", "tidy"]);
    t.dev_a.ok(a, &["sync"]);
    ci_passes(&t, "tidy");
    t.dev_a.ok(a, &["land", &tidy]);
    let tidy_commit = git(a, &["rev-parse", "tidy"]);

    let text = t.dev_a.ok(a, &["log", "--reverts"]);
    assert!(
        text.contains("with an approval     1, 0 put back (0%)"),
        "{text}"
    );
    assert!(
        text.contains("with none            2, 1 put back (50%)"),
        "{text}"
    );
    assert!(
        text.contains("landed with none: 1 of 1 name(s) put back by #"),
        "{text}"
    );

    let j: serde_json::Value =
        serde_json::from_str(&t.dev_a.ok(a, &["log", "--reverts", "--json"])).unwrap();
    assert_eq!(j["approved"]["landed"], 1, "{j}");
    assert_eq!(j["approved"]["put_back"], 0, "{j}");
    assert_eq!(j["unapproved"]["landed"], 2, "{j}");
    assert_eq!(j["unapproved"]["put_back"], 1, "{j}");
    let landings = j["landings"].as_array().unwrap();
    assert_eq!(landings.len(), 1, "{j}");
    let l = &landings[0];
    assert_eq!(l["revision"], docs_commit.as_str(), "{j}");
    assert_eq!(l["approved"], false, "{j}");
    assert_eq!(l["whole"], true, "{j}");
    assert_eq!(l["put_back"][0]["revision"], tidy_commit.as_str(), "{j}");
    assert_eq!(l["put_back"][0]["names"][0], "docs/note.txt", "{j}");
}
