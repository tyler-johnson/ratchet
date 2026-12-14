//! Landing onto a head that moved since a proposal was made. Two proposals from one base on disjoint
//! files both land, in either order, the second onto the moved head as a block the kernel judges
//! `matched`, its tree exactly the head with its change; proposals whose names overlap are refused
//! with the names; a pass made on the proposal's own tree that doesn't carry keeps it from landing
//! there; `--ff-only` and the commons' setting keep the old rule; the check after landing reports a
//! broken main and the landing that broke it; and two landings racing end with both on the chain.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use client::state::State;
use client::store::GitRefs;
use common::{Team, git, write};
use std::path::Path;

/// A team whose CI may narrow its evidence to what a run read, with `more` in `[commons.main]`.
fn team(more: &str) -> Team {
    team_with(more, |s| s)
}

fn team_with(more: &str, edit: impl Fn(String) -> String + 'static) -> Team {
    let more = more.to_string();
    Team::new(move |s| {
        edit(s).replace(
            "caps = [\"evidence/ci main\", \"evidence/repro main\", \"oblige main\", \"order main\"]",
            "caps = [\"evidence/ci main\", \"narrow/ci main\", \"evidence/repro main\", \"oblige main\", \"order main\"]",
        )
        .replace("branch = \"main\"\n", &format!("branch = \"main\"\n{more}"))
    })
}

/// CI's pass on a branch, naming what it read (`reads`), or the whole tree; and b's approval.
fn open_up(t: &Team, branch: &str, p: &str, reads: Option<&str>) {
    let c = &t.c;
    git(
        c,
        &["fetch", "--quiet", "origin", &format!("+{branch}:{branch}")],
    );
    t.ci.ok(c, &["sync"]);
    let mut args = vec![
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
    ];
    if let Some(r) = reads {
        args.extend(["--reads", r]);
    }
    let out = t.ci.ok(c, &args);
    assert!(out.contains("pass evidence"), "{out}");
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(&t.b, &["approve", p, "--push", "origin"]);
    t.dev_a.ok(&t.a, &["sync"]);
}

/// The kernel's own reading, in a clone: whether the proposal is open landed on the head as it is now,
/// and each block's status by height.
fn kernel_says(dir: &Path, p: &str) -> (bool, Vec<&'static str>) {
    let store = GitRefs::open(dir);
    let state = State::load(&store, None).unwrap();
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let id = state.by_id("main", p).unwrap().unwrap();
    let open = view.judge_landing(&id, chain.len()).unwrap().open;
    let statuses = chain.iter().skip(1).map(|b| view.status(&b.id)).collect();
    (open, statuses)
}

fn remote_main(t: &Team) -> String {
    git(&t.remote, &["rev-parse", "main"])
}

#[test]
fn disjoint_proposals_land_in_either_order_the_second_onto_the_moved_head() {
    for first_a in [true, false] {
        let t = team("");
        let (pa, ca) = t.propose_branch("pa", "pa/a.txt");
        let (pb, cb) = t.propose_branch("pb", "pb/b.txt");
        open_up(&t, "pa", &pa, Some("pa/*"));
        open_up(&t, "pb", &pb, Some("pb/*"));
        let ((p1, c1, f1), (p2, c2, f2)) = if first_a {
            ((&pa, &ca, "pa/a.txt"), (&pb, &cb, "pb/b.txt"))
        } else {
            ((&pb, &cb, "pb/b.txt"), (&pa, &ca, "pa/a.txt"))
        };
        let out = t.dev_a.ok(&t.a, &["land", p1]);
        assert!(
            out.contains("landed") && !out.contains("moved head"),
            "{out}"
        );
        assert_eq!(remote_main(&t), *c1, "the first fast-forwards");

        // The second's base is gone from the head, but nothing it changes moved: it can land there.
        let status = t.dev_a.ok(&t.a, &["status", p2]);
        assert!(status.contains(": open"), "{status}");
        assert!(status.contains("it can land on the moved head"), "{status}");
        let list = t.dev_a.ok(&t.a, &["status"]);
        assert!(list.contains("lands on the moved head"), "{list}");
        let (open, _) = kernel_says(&t.a, p2);
        assert!(open, "the kernel judges it open on the landed tree");

        let out = t.dev_a.ok(&t.a, &["land", p2]);
        assert!(out.contains("onto the moved head"), "{out}");

        // Both blocks matched, as the kernel judges them.
        let log = t.dev_a.ok(&t.a, &["log"]);
        assert_eq!(log.matches("matched").count(), 2, "{log}");
        let (_, statuses) = kernel_says(&t.a, p2);
        assert_eq!(statuses, ["uncertified", "matched", "matched"]);
        let status = t.dev_a.ok(&t.a, &["status", p2]);
        assert!(status.contains(": landed"), "{status}");

        // The landed commit: the first landing, then exactly the second's change, its own commit kept.
        let main = remote_main(&t);
        assert_eq!(git(&t.remote, &["rev-parse", "main^1"]), *c1);
        assert_eq!(git(&t.remote, &["rev-parse", "main^2"]), *c2);
        let changed = git(
            &t.remote,
            &["diff", "--name-status", "--no-renames", c1, &main],
        );
        assert_eq!(changed, format!("A\t{f2}"));
        let files = git(&t.remote, &["ls-tree", "-r", "--name-only", &main]);
        assert!(files.contains(f1) && files.contains(f2), "{files}");
        // The ledger's head has the branch's tree: observing it reports nothing new.
        git(&t.a, &["checkout", "--quiet", "main"]);
        assert_eq!(git(&t.a, &["rev-parse", "main"]), main);
        let out = t.dev_a.ok(&t.a, &["observe", "main"]);
        assert!(out.contains("nothing new"), "{out}");
        // Another member's clone agrees.
        t.dev_b.ok(&t.b, &["sync"]);
        let log_b = t.dev_b.ok(&t.b, &["log"]);
        assert_eq!(log_b.matches("matched").count(), 2, "{log_b}");
    }
}

#[test]
fn overlapping_proposals_are_refused_with_the_names() {
    let t = team("");
    let a = &t.a;
    // Both change shared.txt, identically; the second also adds its own file.
    let (pa, _) = t.propose_branch("pa", "shared.txt");
    git(a, &["checkout", "--quiet", "-B", "pb", "main"]);
    write(&a.join("shared.txt"), "content\n");
    write(&a.join("pb/own.txt"), "own\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "pb"]);
    let out = t.dev_a.ok(a, &["propose"]);
    let pb = common::id_after(&out, "proposed ");
    git(a, &["push", "--quiet", "origin", "pb"]);
    t.dev_a.ok(a, &["sync"]);
    open_up(&t, "pa", &pa, Some("*"));
    open_up(&t, "pb", &pb, Some("pb/*"));
    t.dev_a.ok(a, &["land", &pa]);

    let status = t.dev_a.ok(a, &["status", &pb]);
    assert!(
        status.contains("what landed since changed shared.txt too: propose it again"),
        "{status}"
    );
    let err = t.dev_a.fails(a, &["land", &pb]);
    assert!(
        err.contains("changed 1 of the names it changes: shared.txt"),
        "{err}"
    );
    assert!(
        err.contains("rebases onto the new head and proposes again"),
        "{err}"
    );
    assert!(!err.contains("own.txt"), "{err}");
    // The kernel agrees: its change doesn't apply there, so no version, and closed.
    assert!(!kernel_says(a, &pb).0);
    let log = t.dev_a.ok(a, &["log"]);
    assert!(log.contains("#2") && !log.contains("#3"), "{log}");
}

#[test]
fn a_pass_made_on_its_own_tree_doesnt_count_on_the_landed_one() {
    // CI's pass names the whole tree it ran on, so it counts only there (judging §3): on the moved head,
    // the landed tree has no evidence, and a block landing it would be unmatched. The approval carries.
    let t = team("");
    let (pa, _) = t.propose_branch("pa", "pa/a.txt");
    let (pb, _) = t.propose_branch("pb", "pb/b.txt");
    open_up(&t, "pa", &pa, None);
    open_up(&t, "pb", &pb, None);
    t.dev_a.ok(&t.a, &["land", &pa]);
    assert!(!kernel_says(&t.a, &pb).0);
    let status = t.dev_a.ok(&t.a, &["status", &pb]);
    assert!(status.contains(": open"), "{status}");
    assert!(
        status.contains("on the landed tree obligation `tests` is unmet"),
        "{status}"
    );
    let err = t.dev_a.fails(&t.a, &["land", &pb]);
    assert!(err.contains("would be unmatched"), "{err}");
    assert!(err.contains("obligation `tests` is unmet"), "{err}");
    let log = t.dev_a.ok(&t.a, &["log"]);
    assert!(!log.contains("#3"), "{log}");
}

#[test]
fn ff_only_by_flag_and_by_the_commons_setting() {
    let t = team("");
    let (pa, _) = t.propose_branch("pa", "pa/a.txt");
    let (pb, _) = t.propose_branch("pb", "pb/b.txt");
    open_up(&t, "pa", &pa, Some("pa/*"));
    open_up(&t, "pb", &pb, Some("pb/*"));
    t.dev_a.ok(&t.a, &["land", &pa]);
    let err = t.dev_a.fails(&t.a, &["land", &pb, "--ff-only"]);
    assert!(err.contains("lands fast-forward only"), "{err}");

    // The setting, read on every run: the same refusal, and status says so.
    let path = t.a.join("ratchet.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replace(
            "branch = \"main\"\n",
            "branch = \"main\"\nfast_forward_only = true\n",
        ),
    )
    .unwrap();
    let status = t.dev_a.ok(&t.a, &["status", &pb]);
    assert!(!status.contains("warning"), "{status}");
    assert!(
        status.contains("`main` lands fast-forward only: rebase and propose again"),
        "{status}"
    );
    let err = t.dev_a.fails(&t.a, &["land", &pb]);
    assert!(err.contains("lands fast-forward only"), "{err}");
    // Off again, it lands.
    std::fs::write(&path, text).unwrap();
    let out = t.dev_a.ok(&t.a, &["land", &pb]);
    assert!(out.contains("onto the moved head"), "{out}");
}

#[test]
fn the_check_after_landing_reports_a_broken_main_and_the_landing_that_broke_it() {
    // The check passes only where FIXED is: so it fails on the tree the second landing makes.
    let t = team_with("check_after_land = \"tests\"\n", |s| {
        s.replace(
            "command = [\"cargo\", \"test\"]",
            "command = [\"git\", \"ls-files\", \"--error-unmatch\", \"FIXED\"]",
        )
    });
    let (pa, _) = t.propose_branch("pa", "pa/a.txt");
    let (pb, _) = t.propose_branch("pb", "pb/b.txt");
    open_up(&t, "pa", &pa, Some("pa/*"));
    open_up(&t, "pb", &pb, Some("pb/*"));
    // A fast-forward runs no check: its tree is the one the proposal's evidence was made on.
    let out = t.dev_a.ok(&t.a, &["land", &pa]);
    assert!(!out.contains("checking"), "{out}");
    let out = t.dev_a.ok(&t.a, &["land", &pb]);
    assert!(out.contains("onto the moved head"), "{out}");
    assert!(
        out.contains("check `tests` FAILED on the landed tree"),
        "{out}"
    );

    // Everyone sees it, pointing at the landing.
    t.dev_b.ok(&t.b, &["sync"]);
    let status = t.dev_b.ok(&t.b, &["status"]);
    let short_pb = &pb[..10];
    assert!(
        status.contains("broken: `tests` fails on the landed tree since block")
            && status.contains(&format!("which landed {short_pb} onto a moved head")),
        "{status}"
    );
    let one = t.dev_b.ok(&t.b, &["status", &pb]);
    assert!(
        one.contains("checked    `tests` failed on the landed tree (by dev/a)"),
        "{one}"
    );
    let json = t.dev_b.ok(&t.b, &["status", "--json"]);
    assert!(json.contains("\"broken\":\"`tests` fails"), "{json}");

    // A fix lands; CI checks the head again, and main is no longer broken.
    git(&t.a, &["checkout", "--quiet", "main"]);
    let (pc, _) = t.propose_branch("fix", "FIXED");
    open_up(&t, "fix", &pc, Some("FIXED"));
    t.dev_a.ok(&t.a, &["land", &pc]);
    git(&t.c, &["fetch", "--quiet", "origin", "main"]);
    let out = t.ci.ok(
        &t.c,
        &[
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
            "check-landed",
        ],
    );
    assert!(out.contains("check `tests` passed"), "{out}");
    t.dev_a.ok(&t.a, &["sync"]);
    let status = t.dev_a.ok(&t.a, &["status"]);
    assert!(!status.contains("broken"), "{status}");
    // A check that fails fails the command, once recorded.
    let err = t.ci.fails(
        &t.c,
        &[
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
            "check-landed",
            "--",
            "git",
            "ls-files",
            "--error-unmatch",
            "MISSING",
        ],
    );
    assert!(err.contains("FAILED"), "{err}");
    t.dev_a.ok(&t.a, &["sync"]);
    assert!(t.dev_a.ok(&t.a, &["status"]).contains("broken"));
    // A share can't speak for main's health: an agent's key isn't read.
    let (agent, _) = &t.extra["agent"];
    let err = agent.fails(&t.a, &["check-landed"]);
    assert!(
        err.contains("may not order") || err.contains("no seat"),
        "{err}"
    );
}

#[test]
fn two_landings_racing_both_land_one_onto_the_other() {
    let t = team("");
    let (pa, ca) = t.propose_branch("pa", "pa/a.txt");
    let (pb, cb) = t.propose_branch("pb", "pb/b.txt");
    open_up(&t, "pa", &pa, Some("pa/*"));
    open_up(&t, "pb", &pb, Some("pb/*"));
    git(&t.b, &["fetch", "--quiet", "origin", "+pa:pa", "+pb:pb"]);
    t.dev_b.ok(&t.b, &["sync"]);
    let (ra, rb) = std::thread::scope(|s| {
        let a = s.spawn(|| t.dev_a.run(&t.a, &["land", &pa]));
        let b = s.spawn(|| t.dev_b.run(&t.b, &["land", &pb]));
        (a.join().unwrap(), b.join().unwrap())
    });
    let (ra, rb) = (ra.unwrap(), rb.unwrap());
    let onto = [&ra, &rb]
        .iter()
        .filter(|o| o.contains("onto the moved head"))
        .count();
    assert_eq!(
        onto, 1,
        "one fast-forwards, the other lands onto it:\n{ra}\n{rb}"
    );
    for (who, dir) in [(&t.dev_a, &t.a), (&t.dev_b, &t.b)] {
        who.ok(dir, &["sync"]);
        let log = who.ok(dir, &["log"]);
        assert_eq!(log.matches("matched").count(), 2, "{log}");
        assert!(log.contains("#3") && !log.contains("#4"), "{log}");
    }
    let (_, statuses) = kernel_says(&t.a, &pa);
    assert_eq!(statuses, ["uncertified", "matched", "matched"]);
    // The branch on the remote holds both, and is the ledger's head.
    let main = remote_main(&t);
    let first = git(&t.remote, &["rev-parse", "main^1"]);
    assert!(first == ca || first == cb, "{first}");
    let files = git(&t.remote, &["ls-tree", "-r", "--name-only", &main]);
    assert!(
        files.contains("pa/a.txt") && files.contains("pb/b.txt"),
        "{files}"
    );
    git(&t.a, &["checkout", "--quiet", "main"]);
    git(&t.a, &["fetch", "--quiet", "origin", "main"]);
    let out = t.dev_a.ok(&t.a, &["observe", &main]);
    assert!(out.contains("nothing new"), "{out}");
}

#[test]
fn a_branch_behind_the_head_is_proposed_on_the_block_it_descends_from_and_merges_matched() {
    let t = team("");
    git(&t.a, &["checkout", "--quiet", "main"]);
    let old = git(&t.a, &["rev-parse", "main"]);
    let (pa, _) = t.propose_branch("pa", "pa/a.txt");
    open_up(&t, "pa", &pa, Some("pa/*"));
    t.dev_a.ok(&t.a, &["land", &pa]);

    // Cut from main before pa landed, and never rebased: proposed on that block, not refused.
    git(&t.a, &["checkout", "--quiet", "-B", "late", &old]);
    write(&t.a.join("late/c.txt"), "content\n");
    git(&t.a, &["add", "."]);
    git(&t.a, &["commit", "--quiet", "-m", "add late/c.txt"]);
    let out = t.dev_a.ok(&t.a, &["propose"]);
    assert!(out.contains("1 file(s)"), "only its own file: {out}");
    assert!(out.contains("on the block 1 below the head"), "{out}");
    let pl = common::id_after(&out, "proposed ");
    // Proposing it again finds the same proposal.
    let again = t.dev_a.ok(&t.a, &["propose"]);
    assert!(again.contains("already proposes"), "{again}");
    git(&t.a, &["push", "--quiet", "origin", "late"]);
    t.dev_a.ok(&t.a, &["sync"]);
    open_up(&t, "late", &pl, Some("late/*"));
    let status = t.dev_a.ok(&t.a, &["status", &pl]);
    assert!(status.contains("it can land on the moved head"), "{status}");

    // Merged on the host, as GitHub does, then observed: named, onto the moved head, and matched.
    git(&t.a, &["checkout", "--quiet", "main"]);
    git(&t.a, &["fetch", "--quiet", "origin", "main"]);
    git(&t.a, &["reset", "--quiet", "--hard", "origin/main"]);
    git(
        &t.a,
        &["merge", "--quiet", "--no-ff", "-m", "merge late", "late"],
    );
    git(&t.a, &["push", "--quiet", "origin", "main"]);
    let out = t.dev_a.ok(&t.a, &["observe", "main"]);
    assert!(
        out.contains("onto a head that moved since its base"),
        "{out}"
    );
    let (_, statuses) = kernel_says(&t.a, &pl);
    assert_eq!(statuses, ["uncertified", "matched", "matched"]);
}

#[test]
fn a_merge_on_the_host_without_approval_names_the_proposal_and_what_it_lacked() {
    let t = team("");
    git(&t.a, &["checkout", "--quiet", "main"]);
    let old = git(&t.a, &["rev-parse", "main"]);
    let (pa, _) = t.propose_branch("pa", "pa/a.txt");
    open_up(&t, "pa", &pa, Some("pa/*"));
    t.dev_a.ok(&t.a, &["land", &pa]);

    // Proposed on the block before, never approved or tested, and merged on the host anyway.
    git(&t.a, &["checkout", "--quiet", "-B", "rushed", &old]);
    write(&t.a.join("rushed/r.txt"), "content\n");
    git(&t.a, &["add", "."]);
    git(&t.a, &["commit", "--quiet", "-m", "add rushed/r.txt"]);
    let out = t.dev_a.ok(&t.a, &["propose"]);
    let pr = common::id_after(&out, "proposed ");
    git(&t.a, &["checkout", "--quiet", "main"]);
    git(&t.a, &["fetch", "--quiet", "origin", "main"]);
    git(&t.a, &["reset", "--quiet", "--hard", "origin/main"]);
    git(
        &t.a,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "merge rushed",
            "rushed",
        ],
    );
    git(&t.a, &["push", "--quiet", "origin", "main"]);
    let out = t.dev_a.ok(&t.a, &["observe", "main"]);
    assert!(out.contains(&format!("naming {pr}")), "{out}");
    assert!(
        out.contains("wasn't open, so the block is unmatched"),
        "{out}"
    );
    assert!(
        out.contains("approve"),
        "it says the approval is missing: {out}"
    );
    let (_, statuses) = kernel_says(&t.a, &pr);
    assert_eq!(statuses, ["uncertified", "matched", "unmatched"]);
}
