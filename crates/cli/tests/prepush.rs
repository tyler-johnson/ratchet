//! `ratchet git install-hooks`: a pre-push hook that proposes and syncs what is pushed, run by a real
//! `git push` with the built `ratchet` and `ratchet-git` on the PATH. It installs once, leaves another
//! hook alone, and never blocks a push.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, binary, git, write};
use std::path::Path;
use std::process::Command;

/// `git push` with the built binaries first on the PATH, as the member.
fn push(dir: &Path, who: &Who, args: &[&str]) -> (bool, String) {
    let bin = binary("ratchet").parent().unwrap().to_path_buf();
    binary("ratchet-git");
    let sep = if cfg!(windows) { ";" } else { ":" };
    let path = format!(
        "{}{sep}{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .arg("push")
        .args(args)
        .env("PATH", path)
        .env("RATCHET_CONFIG_DIR", &who.config)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_hook_proposes_and_syncs_and_never_blocks_a_push() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let out = t.dev_a.ok(a, &["git", "install-hooks"]);
    assert!(out.contains("installed the pre-push hook"), "{out}");
    assert!(
        t.dev_a
            .ok(a, &["git", "install-hooks"])
            .contains("installed already")
    );

    git(a, &["checkout", "--quiet", "-b", "hooked"]);
    write(&a.join("src/hooked.txt"), "x\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "hooked"]);
    let (ok, err) = push(a, &t.dev_a, &["--quiet", "origin", "hooked"]);
    assert!(ok, "{err}");
    // Proposed here, and synced: the other member sees it after a sync of their own.
    let here = t.dev_a.ok(a, &["status"]);
    assert!(here.contains("closed"), "{here}");
    t.dev_b.ok(&t.b, &["sync"]);
    let there = t.dev_b.ok(&t.b, &["status"]);
    assert!(
        there.contains("closed") && there.contains("dev/a"),
        "{there}"
    );
    // Pushing again proposes nothing new.
    let before = t.dev_a.ok(a, &["log", "--all"]);
    git(
        a,
        &["commit", "--quiet", "--allow-empty", "-m", "same tree"],
    );
    let (ok, err) = push(a, &t.dev_a, &["--quiet", "origin", "hooked"]);
    assert!(ok, "{err}");
    let after = t.dev_a.ok(a, &["log", "--all"]);
    assert_eq!(
        before.matches(" proposal ").count(),
        after.matches(" proposal ").count(),
        "{after}"
    );

    // A branch that can't be proposed (it doesn't descend from main) still pushes; why is logged.
    git(a, &["checkout", "--quiet", "--orphan", "stray"]);
    write(&a.join("stray.txt"), "x\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "stray"]);
    let (ok, err) = push(a, &t.dev_a, &["--quiet", "origin", "stray"]);
    assert!(ok, "the hook blocked a push: {err}");
    let log = std::fs::read_to_string(a.join(".git/ratchet/hook.log")).unwrap();
    assert!(log.contains("doesn't descend from"), "{log}");
}

#[test]
fn another_hook_is_left_alone() {
    let t = Team::new(|s| s);
    let hook = t.b.join(".git/hooks/pre-push");
    write(&hook, "#!/bin/sh\necho mine\n");
    let err = t.dev_b.fails(&t.b, &["git", "install-hooks"]);
    assert!(err.contains("is another hook; it wasn't replaced"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&hook).unwrap(),
        "#!/bin/sh\necho mine\n"
    );
    assert!(
        t.dev_b
            .ok(&t.b, &["git", "install-hooks", "--force"])
            .contains("installed")
    );
}
