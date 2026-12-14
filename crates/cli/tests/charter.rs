//! `ratchet charter`: a seat admitted by editing `ratchet.toml`, proposing the difference, approving it
//! under the charter's rule and landing it as a charter block; the new member then acts as that seat, in
//! every clone. Removed the same way, the seat can act no more, and what it signed still reads by name.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, git, id_after, write};

/// A seat for `dev/c` in ratchet.toml, as the members' own are written.
fn seat(name: &str, key: &str) -> String {
    format!(
        "\n[[seat]]\nname = \"{name}\"\nkey = \"{key}\"\ncaps = [\"propose main\", \"rule/approve main\", \
         \"rule/veto main\", \"order main\", \"rule/approve charter\"]\n"
    )
}

/// Edits ratchet.toml on main in a's clone and pushes it.
fn edit_toml(t: &Team, edit: impl Fn(String) -> String) {
    git(&t.a, &["checkout", "--quiet", "main"]);
    let path = t.a.join("ratchet.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, edit(text)).unwrap();
}

/// Proposes what ratchet.toml changes, has a and b approve it, and lands it from a. Returns the proposal.
fn amend(t: &Team) -> String {
    let out = t
        .dev_a
        .ok(&t.a, &["charter", "propose", "--push", "origin"]);
    let p = id_after(&out, "proposed ");
    let early = t.dev_a.fails(&t.a, &["charter", "land", &p]);
    assert!(early.contains("isn't open"), "{early}");
    t.dev_a.ok(&t.a, &["approve", &p, "--push", "origin"]);
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(&t.b, &["approve", &p, "--push", "origin"]);
    t.dev_a.ok(&t.a, &["sync"]);
    let status = t.dev_a.ok(&t.a, &["charter", "status"]);
    assert!(status.contains(": open:"), "{status}");
    let out = t.dev_a.ok(&t.a, &["charter", "land", &p]);
    assert!(out.contains("as charter block"), "{out}");
    p
}

#[test]
fn a_seat_is_admitted_acts_and_is_removed_by_amendment() {
    let t = Team::new(|s| s);
    let dev_c = Who::new(t.root.path(), "c");
    let key_c = dev_c.new_key(t.root.path());

    // Nothing to change yet.
    let out = t.dev_a.ok(&t.a, &["charter"]);
    assert!(out.contains("says what the charter in force says"), "{out}");

    edit_toml(&t, |s| s + &seat("dev/c", &key_c));
    let out = t.dev_a.ok(&t.a, &["charter", "diff"]);
    assert!(
        out.contains("+ seat/dev/c") && out.contains("+ root/dev/c"),
        "{out}"
    );
    // Before it lands, status warns that the file and the charter differ.
    let status = t.dev_a.ok(&t.a, &["status"]);
    assert!(
        status.contains("differs from the charter in force"),
        "{status}"
    );

    let p = amend(&t);
    let again = t.dev_a.ok(&t.a, &["charter", "land", &p]);
    assert!(again.contains("landed already"), "{again}");
    let out = t.dev_a.ok(&t.a, &["charter"]);
    assert!(out.contains("says what the charter in force says"), "{out}");
    let status = t.dev_a.ok(&t.a, &["status"]);
    assert!(!status.contains("differs"), "{status}");
    git(&t.a, &["add", "ratchet.toml"]);
    git(&t.a, &["commit", "--quiet", "-m", "admit dev/c"]);
    git(&t.a, &["push", "--quiet", "origin", "main"]);

    // The new member clones, syncs, and approves a's proposal as dev/c.
    let r = t.root.path();
    git(r, &["clone", "--quiet", "remote.git", "d"]);
    let d = r.join("d");
    git(&d, &["remote", "set-url", "origin", "../remote.git"]);
    dev_c.ok(&d, &["sync"]);
    let (pf, _) = t.propose_branch("feat", "src/feat.txt");
    dev_c.ok(&d, &["sync"]);
    let out = dev_c.ok(&d, &["approve", &pf, "--push", "origin"]);
    assert!(out.contains("by dev/c"), "{out}");
    // b's clone, which never saw the file change, counts it.
    t.dev_b.ok(&t.b, &["sync"]);
    let status = t.dev_b.ok(&t.b, &["status", &pf]);
    assert!(status.contains("dev/c"), "{status}");

    // Removed: the seat can act no more, and its approval still reads by name.
    edit_toml(&t, |s| s.replace(&seat("dev/c", &key_c), ""));
    let out = t.dev_a.ok(&t.a, &["charter", "diff"]);
    assert!(
        out.contains("- seat/dev/c") && out.contains("- root/dev/c"),
        "{out}"
    );
    amend(&t);
    dev_c.ok(&d, &["sync"]);
    write(&d.join("src/late.txt"), "late\n");
    git(&d, &["checkout", "--quiet", "-b", "late"]);
    git(&d, &["add", "."]);
    git(&d, &["commit", "--quiet", "-m", "late"]);
    let err = dev_c.fails(&d, &["propose"]);
    assert!(err.contains("holds no seat"), "{err}");
    let status = t.dev_a.ok(&t.a, &["status", &pf]);
    assert!(status.contains("dev/c"), "{status}");
}

#[test]
fn a_rule_changed_by_amendment_decides_from_then_on() {
    let t = Team::new(|s| s);
    let (p, _) = t.propose_branch("feat", "src/feat.txt");
    t.open_up("feat", &p);
    let status = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(status.contains(": open"), "one approval opens it: {status}");

    // Two approvals from members other than the author: b's alone no longer does.
    let one = "rule = \"all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]\"";
    let two = "rule = \"all[met, count(approve, dev/*, 2, author), none(veto, dev/*)]\"";
    edit_toml(&t, |s| {
        assert!(s.contains(one));
        s.replace(one, two)
    });
    let out = t.dev_a.ok(&t.a, &["charter", "diff"]);
    assert!(
        out.contains("~ rule/main") && out.contains("1 entry"),
        "{out}"
    );
    amend(&t);
    let status = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(!status.contains(": open"), "{status}");
    let err = t.dev_a.fails(&t.a, &["land", &p]);
    assert!(!err.is_empty());
}
