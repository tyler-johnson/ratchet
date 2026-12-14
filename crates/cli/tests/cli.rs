//! What else a team meets: a branch moved on the remote (a merge button, or a push past the process),
//! a flaky fail cleared by a set-aside that stays marked, keys kept out of the repository, and a
//! constitution the kernel refuses.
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

#[test]
fn ci_reports_where_the_branch_moved_with_or_without_a_decision() {
    let t = Team::new(|s| s);
    let (p, sha) = t.propose_branch("feat", "feat.txt");
    t.open_up("feat", &p);
    // A merge on the host: the branch moves first, and CI observes it.
    git(&t.a, &["push", "--quiet", "origin", "feat:main"]);
    let c = &t.c;
    git(c, &["fetch", "--quiet", "origin"]);
    let observe = [
        "observe",
        "origin/main",
        "--key-env",
        "RATCHET_CI_KEY",
        "--push",
        "origin",
    ];
    let out = t.ci.ok(c, &observe);
    assert!(out.contains(&format!("naming {p}")), "{out}");
    assert!(t.ci.ok(c, &observe).contains("nothing new"));
    let log = t.ci.ok(c, &["log"]);
    assert!(
        log.contains("#2") && log.contains("matched") && log.contains(&sha[..10]),
        "{log}"
    );
    t.dev_a.ok(&t.a, &["sync"]);
    assert!(t.dev_a.ok(&t.a, &["status", &p]).contains(": landed"));

    // A push past the process: the record says nothing decided it.
    git(&t.a, &["checkout", "--quiet", "main"]);
    git(&t.a, &["merge", "--quiet", "--ff-only", "origin/main"]);
    write(&t.a.join("hotfix.txt"), "late\n");
    git(&t.a, &["add", "."]);
    git(&t.a, &["commit", "--quiet", "-m", "hotfix"]);
    git(&t.a, &["push", "--quiet", "origin", "main"]);
    git(c, &["fetch", "--quiet", "origin"]);
    let out = t.ci.ok(c, &observe);
    assert!(out.contains("naming no proposal (uncertified)"), "{out}");
    let log = t.ci.ok(c, &["log"]);
    assert!(log.contains("#3") && log.contains("uncertified"), "{log}");
}

#[test]
fn a_flaky_fail_set_aside_stays_marked() {
    let t = Team::new(|s| s);
    let (p, _) = t.propose_branch("flaky", "flaky.txt");
    let c = &t.c;
    git(c, &["fetch", "--quiet", "origin", "+flaky:flaky"]);
    let record = |result: &str| {
        let args = [
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            result,
            "--proposal",
            "flaky",
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ];
        id_after(&t.ci.ok(c, &args), "evidence ")
    };
    let fail = record("fail");
    record("pass");
    t.dev_b.ok(&t.b, &["sync"]);
    let status = t.dev_b.ok(&t.b, &["status", &p]);
    assert!(status.contains("obligation tests: disputed"), "{status}");
    t.dev_b.ok(
        &t.b,
        &["set-aside", &fail, "-m", "a flaky run", "--push", "origin"],
    );
    t.dev_b.ok(&t.b, &["approve", &p, "--push", "origin"]);
    let status = t.dev_b.ok(&t.b, &["status", &p]);
    assert!(status.contains("obligation tests: met (marked"), "{status}");
    assert!(status.contains(": open"), "{status}");
    assert!(
        status.contains("marked     the decision differs"),
        "{status}"
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let out = t.dev_a.ok(&t.a, &["land", &p]);
    assert!(out.contains("landed"), "{out}");
}

#[test]
fn keys_stay_out_of_repositories() {
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "--quiet", "-b", "main", "repo"]);
    let repo = root.path().join("repo");
    let mut inside = Who::new(root.path(), "x");
    inside.env.insert(
        "RATCHET_CONFIG_DIR".into(),
        repo.join("cfg").to_string_lossy().into_owned(),
    );
    let err = inside.fails(&repo, &["key", "new"]);
    assert!(err.contains("keys never go in a repository"), "{err}");
    let outside = Who::new(root.path(), "y");
    let public = outside.new_key(&repo);
    assert!(
        public.starts_with("ed25519:") && public.len() == 8 + 64,
        "{public}"
    );
    assert_eq!(outside.ok(&repo, &["key", "show"]).trim(), public);
    assert!(outside.fails(&repo, &["key", "new"]).contains("exists"));
}

#[test]
fn a_refused_constitution_is_explained_and_nothing_is_written() {
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "--quiet", "-b", "main", "repo"]);
    let repo = root.path().join("repo");
    write(&repo.join("x.txt"), "x\n");
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "x"]);
    let who = Who::new(root.path(), "z");
    let key = who.new_key(root.path());
    let text = format!(
        "[ledger]\nnonce = \"00112233445566778899aabbccddeeff\"\n\
         [[seat]]\nname = \"solo\"\nkey = \"{key}\"\ncaps = [\"propose main\", \"order main\"]\n\
         [commons.main]\ndomain = \"git\"\nrule = \"by(solo, approve)\"\n\
         [charter]\nrule = \"by(solo, approve)\"\n[plugins]\ngit = \"\"\n"
    );
    write(&repo.join("ratchet.toml"), &text);
    let err = who.fails(&repo, &["init"]);
    assert!(
        err.contains("couldn't be adopted") && err.contains("order charter"),
        "{err}"
    );
    assert!(git(&repo, &["for-each-ref", "refs/ratchet"]).is_empty());
    // With the charter's powers, one seat is a ledger, and the branch is imported.
    let text = text.replace(
        "caps = [\"propose main\", \"order main\"]",
        "caps = [\"propose *\", \"order *\", \"rule/approve *\"]",
    );
    write(&repo.join("ratchet.toml"), &text);
    let out = who.ok(&repo, &["init"]);
    assert!(out.contains("imported"), "{out}");
    assert!(who.ok(&repo, &["init"]).contains("already a ledger"));
}

#[test]
fn a_large_tree_imports_in_several_blocks_and_a_large_change_is_refused() {
    let t = Team::new(|s| s);
    let a = &t.a;
    // 1,200 files: more than one 64 KiB body holds.
    git(a, &["checkout", "--quiet", "-b", "big"]);
    for i in 0..1200 {
        write(
            &a.join(format!("data/some/longer/path/file-{i:04}.txt")),
            &format!("{i}\n"),
        );
    }
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "many files"]);
    let err = t.dev_a.fails(a, &["propose"]);
    assert!(err.contains("at most 64 KiB"), "{err}");
    // Pushed past the process and observed: several blocks, the last naming the commit.
    git(a, &["push", "--quiet", "origin", "big:main"]);
    git(a, &["fetch", "--quiet", "origin"]);
    let out = t.dev_a.ok(a, &["observe", "origin/main"]);
    assert!(out.starts_with("blocks "), "{out}");
    let log = t.dev_a.ok(a, &["log"]);
    let sha = git(a, &["rev-parse", "origin/main"]);
    let top = log.lines().nth(1).unwrap();
    assert!(
        top.contains(&sha[..10]) && top.contains("uncertified"),
        "{log}"
    );
    assert!(log.contains("#3"), "{log}");
}
