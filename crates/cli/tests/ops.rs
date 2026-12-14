//! Operator controls and the operations a person runs on a line of work (`plugins/ops`), end to end and
//! offline: a machine's pause and the fleet's, refused from a share and a seat without the capability;
//! work taken by hand, given back with a watermark, renewed by a push; review-only, skip, recheck; an
//! item that failed too often held until `now`, through `ratchet holds`; notifications sent once per key
//! through a stand-in command and stand-ins of tmux, Herdr and Rex; `status --machine`; the daemon
//! starting no run while paused, keeping a log, and running notification passes; and `adopt`, a
//! member's own proposal bound to checks frozen from its issue, by a file or a stand-in drafter. No
//! multiplexer, notifier, agent or API is reached.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, git, id_after, python, write};
use serde_json::Value as Json;
use std::path::Path;
use std::time::{Duration, Instant};

fn chmod(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn bin(name: &str) -> String {
    common::binary(name).to_string_lossy().into_owned()
}

/// A team with flow, review, work, ops and `plugins` in `[plugins]`, `more` appended to
/// `ratchet.toml`, and `work` added to `[work]`. Returns the team and a reviewer agent (a share under
/// b's seat holding `oblige`) on b's clone.
fn team_with(plugins: &str, work: &str, more: &str) -> (Team, Who) {
    let (plugins, work, more) = (plugins.to_string(), work.to_string(), more.to_string());
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            &format!(
                "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\nops = \"\"\n{plugins}"
            ),
        )
        .replace("[work]\n", &format!("[work]\ncapacity = \"\"\n{work}\n"))
            + &more
    });
    let reviewer = Who::new(t.root.path(), "reviewer").with("RATCHET_MACHINE", "box-b");
    let key = reviewer.new_key(t.root.path());
    t.dev_b.ok(
        &t.b,
        &["--push", "origin", "review", "grant", "--agent", &key],
    );
    (t, reviewer)
}

fn team(work: &str, more: &str) -> (Team, Who) {
    team_with("", work, more)
}

fn json_of(text: &str) -> Json {
    let line = text
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{') || l.trim_start().starts_with('['))
        .unwrap_or_else(|| panic!("no JSON in: {text}"));
    serde_json::from_str(line).unwrap()
}

#[test]
fn a_machine_and_the_fleet_pause_and_resume() {
    let (t, reviewer) = team("", "");
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (p, _) = t.propose_branch("fix", "src/fix.txt");
    t.dev_b.ok(b, &["sync"]);
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(next.contains(&format!("next: review {p}")), "{next}");

    // This machine: nothing is claimed, and status says why; pausing again doubles nothing.
    let out = t.dev_b.ok(b, &["pause", "deploying", "the", "stack"]);
    assert!(
        out.contains("paused this machine (deploying the stack)"),
        "{out}"
    );
    assert!(
        t.dev_b
            .ok(b, &["pause", "deploying"])
            .contains("still pausing")
    );
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(
        next.contains("work: paused: paused here by dev/b"),
        "{next}"
    );
    assert!(next.contains("nothing this machine may take"), "{next}");
    let claim = reviewer.ok(b, &["work", "claim", "--actions", "review"]);
    assert!(!claim.contains("claimed"), "{claim}");
    let st = t.dev_b.ok(b, &["status"]);
    assert!(st.contains("paused: paused here by dev/b"), "{st}");
    assert!(st.contains("deploying"), "{st}");
    // Another machine isn't paused by this one's file.
    t.ci.ok(c, &["sync"]);
    assert!(!t.ci.ok(c, &["status"]).contains("paused"));
    assert!(t.dev_b.ok(b, &["resume"]).contains("resumed this machine"));
    assert!(t.dev_b.ok(b, &["resume"]).contains("isn't paused"));
    assert!(
        reviewer
            .ok(b, &["work", "next", "--actions", "review"])
            .contains("next: review")
    );

    // The fleet: a share can't, nor CI, whose seat lacks `refine`; a member can, and every machine honors it.
    let e = reviewer.fails(b, &["pause", "--fleet", "mine"]);
    assert!(e.contains("a share can't pause the fleet"), "{e}");
    let e =
        t.ci.fails(c, &["pause", "--fleet", "--key-env", "RATCHET_CI_KEY"]);
    assert!(e.contains("may not pause the fleet"), "{e}");
    let out = t.dev_a.ok(
        a,
        &["--push", "origin", "pause", "--fleet", "an", "incident"],
    );
    assert!(out.contains("paused the fleet (an incident)"), "{out}");
    let again = t.dev_a.ok(
        a,
        &["--push", "origin", "pause", "--fleet", "an", "incident"],
    );
    assert!(again.contains("already paused so"), "{again}");
    t.dev_b.ok(b, &["sync"]);
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(next.contains("paused fleet-wide by dev/a"), "{next}");
    let machine = reviewer.ok(b, &["status", "--machine"]);
    assert!(
        machine.contains("paused: paused fleet-wide by dev/a") && machine.contains("an incident"),
        "{machine}"
    );
    let all = json_of(&reviewer.ok(b, &["status", "--machine", "--json"]));
    for k in [
        "daemon", "pause", "gates", "sessions", "holds", "queue", "outcomes", "log",
    ] {
        assert!(all.get(k).is_some(), "{k} missing: {all}");
    }
    assert_eq!(all["pause"]["fleet"][0]["seat"], "dev/a");
    // Lifted by a seat that may: b holds `refine` too.
    let out = t.dev_b.ok(b, &["--push", "origin", "resume", "--fleet"]);
    assert!(out.contains("lifted 1 fleet pause"), "{out}");
    assert!(
        t.dev_b
            .ok(b, &["resume", "--fleet"])
            .contains("the fleet isn't paused")
    );
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(next.contains("next: review"), "{next}");
    t.dev_a.ok(a, &["sync"]);
    assert!(!t.dev_a.ok(a, &["status"]).contains("paused"));
}

#[test]
fn a_line_is_taken_by_hand_skipped_review_only_and_rechecked() {
    let (t, reviewer) = team("", "");
    let (a, b) = (&t.a, &t.b);
    let (p, _) = t.propose_branch("fix", "src/fix.txt");
    let short = &p[..10];
    t.dev_b.ok(b, &["sync"]);

    // b takes the review by hand: no machine takes it, b's own agent included.
    let out = t
        .dev_b
        .ok(b, &["--push", "origin", "take", short, "--lease", "2h"]);
    assert!(
        out.contains(&format!("took {short} by hand (review)")),
        "{out}"
    );
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(next.contains("waits: taken by hand by dev/b"), "{next}");
    let st = json_of(&t.dev_b.ok(b, &["ops", "status", "--json"]));
    assert_eq!(st["takes"][0]["seat"], "dev/b");
    assert_eq!(st["takes"][0]["actions"][0], "review");
    // a can't take what b holds.
    t.dev_a.ok(a, &["sync"]);
    let e = t.dev_a.fails(a, &["take", short]);
    assert!(e.contains("taken by hand by dev/b"), "{e}");
    // Given back, with a watermark; again, it's nothing.
    let out = t.dev_b.ok(b, &["--push", "origin", "give-back", short]);
    assert!(out.contains("gave") && out.contains("back"), "{out}");
    assert!(t.dev_b.ok(b, &["give-back", short]).contains("nothing of"));
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(next.contains("next: review"), "{next}");

    // Skipped: nobody takes that item until it's undone, or it changes.
    let out = t.dev_b.ok(b, &["--push", "origin", "skip", short]);
    assert!(out.contains("skipped review"), "{out}");
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(next.contains("waits: skipped by dev/b"), "{next}");
    assert!(
        t.dev_b.ok(b, &["skip", short]).contains("skipped review"),
        "skipping again signs nothing new"
    );
    t.dev_b
        .ok(b, &["--push", "origin", "skip", short, "--undo"]);
    let next = reviewer.ok(b, &["work", "next", "--actions", "review"]);
    assert!(next.contains("next: review"), "{next}");

    // Review only, by the author alone: a blocking finding gives the author no agent round.
    let e = t.dev_b.fails(b, &["review-only", short]);
    assert!(e.contains("its author"), "{e}");
    t.dev_a.ok(a, &["sync"]);
    let out = t.dev_a.ok(a, &["--push", "origin", "review-only", short]);
    assert!(out.contains("is review only"), "{out}");
    assert!(
        t.dev_a
            .ok(a, &["review-only", short])
            .contains("already review only")
    );
    t.dev_b.ok(b, &["sync"]);
    reviewer.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p,
            "--severity",
            "high",
            "--summary",
            "breaks login",
            "--blocking",
        ],
    );
    // The round recorded, so the author's work isn't batched behind a review still due.
    reviewer.ok(
        b,
        &["--push", "origin", "review", "done", &p, "--scope", "full"],
    );
    t.dev_a.ok(a, &["sync"]);
    let next = t.dev_a.ok(a, &["work", "next", "--actions", "respond"]);
    assert!(next.contains("waits: review only"), "{next}");
    t.dev_a
        .ok(a, &["--push", "origin", "review-only", short, "--off"]);
    let next = t.dev_a.ok(a, &["work", "next", "--actions", "respond"]);
    assert!(next.contains("next: respond on"), "{next}");

    // a takes its own line; its next push renews the take onto the new proposal.
    t.dev_a.ok(a, &["--push", "origin", "take", short]);
    git(a, &["checkout", "--quiet", "fix"]);
    write(&a.join("src/fix.txt"), "fixed again\n");
    git(a, &["commit", "--quiet", "-am", "again"]);
    let out = t.dev_a.ok(a, &["--push", "origin", "propose"]);
    let p2 = id_after(&out, "proposed ");
    let st = json_of(&t.dev_a.ok(a, &["ops", "status", "--json"]));
    let renewed: Vec<&Json> = st["takes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["proposal"].as_str().unwrap().contains(&p2))
        .collect();
    assert_eq!(renewed.len(), 1, "{st}");
    assert_eq!(renewed[0]["actions"][0], "respond");
    t.dev_a.ok(a, &["--push", "origin", "give-back", &p2]);

    // A recheck: a sweep for the author's voice, asked once.
    t.dev_b.ok(b, &["sync"]);
    let out = t.dev_b.ok(b, &["--push", "origin", "recheck", &p2]);
    assert!(out.contains("asked for a recheck"), "{out}");
    assert!(
        t.dev_b
            .ok(b, &["recheck", &p2])
            .contains("already asked for")
    );
    let q = t.dev_b.ok(b, &["review", "queue"]);
    assert!(q.contains("recheck (request:"), "{q}");
    t.dev_a.ok(a, &["sync"]);
    let next = t.dev_a.ok(a, &["work", "next", "--actions", "recheck"]);
    assert!(next.contains("next: recheck"), "{next}");
}

#[test]
fn an_item_that_failed_too_often_is_held_until_a_person_says_now() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the ops test needs it");
        return;
    };
    let fail = tempfile::tempdir().unwrap();
    let script = fail.path().join("fail.py");
    write(&script, "import sys\nprint('no')\nsys.exit(1)\n");
    let script = script.to_string_lossy().into_owned();
    let session = bin("ratchet-session");
    // The session plugin by path: it lists holds; nothing here runs a session.
    let (t, reviewer) = team_with(
        &format!("session = '{session}'\n"),
        "max_failures = 1\n",
        &format!("\n[work.run]\nreview = ['{py}', '{script}']\n"),
    );
    let b = &t.b;
    let (p, _) = t.propose_branch("fix", "src/fix.txt");
    t.dev_b.ok(b, &["sync"]);
    let ran = reviewer.ok(
        b,
        &["--push", "origin", "work", "run", "--actions", "review"],
    );
    assert!(ran.contains("failed (exit 1)"), "{ran}");
    assert!(
        reviewer
            .ok(b, &["work", "next", "--actions", "review"])
            .contains("nothing this machine may take")
    );
    let holds = reviewer.ok(b, &["holds"]);
    let id = holds
        .split_whitespace()
        .find(|w| w.starts_with("failed:"))
        .unwrap_or_else(|| panic!("no failed hold: {holds}"))
        .to_string();
    assert!(
        holds.contains("failed    review ") && holds.contains(&p),
        "{holds}"
    );
    assert!(holds.contains("failed 1 time(s)"), "{holds}");
    let rows = json_of(&reviewer.ok(b, &["holds", "--json"]));
    assert_eq!(rows[0]["cause"], "failed");
    // A share can't say `now`: a person releases it.
    let e = reviewer.fails(b, &["hold", "release", &id]);
    assert!(e.contains("a person runs this"), "{e}");
    let out = t.dev_b.ok(b, &["--push", "origin", "hold", "release", &id]);
    assert!(out.contains("tried again"), "{out}");
    let again = t.dev_b.ok(b, &["hold", "release", &id]);
    assert!(
        again.contains("not held"),
        "releasing again is safe: {again}"
    );
    assert!(!reviewer.ok(b, &["holds"]).contains("failed:"));
    let ran = reviewer.ok(
        b,
        &["--push", "origin", "work", "run", "--actions", "review"],
    );
    assert!(ran.contains("claimed review"), "{ran}");
    let e = t.dev_b.fails(b, &["hold", "release", "nothing-like-it"]);
    assert!(e.contains("no hold"), "{e}");
}

/// Reads the stand-in notifier's lines.
fn sent(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn notifications_go_once_per_key_until_their_cause_clears() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the ops test needs it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("notify.py");
    write(
        &script,
        "import sys\nopen(sys.argv[1], 'a').write('|'.join(sys.argv[2:]) + '\\n')\n",
    );
    let log = dir.path().join("sent.txt");
    let (script_s, log_s) = (
        script.to_string_lossy().into_owned(),
        log.to_string_lossy().into_owned(),
    );
    let (t, reviewer) = team(
        "",
        &format!(
            "\n[ops.notify]\nbackend = \"command\"\ncommand = ['{py}', '{script_s}', '{log_s}', '{{event}}', '{{title}}', '{{text}}']\nno_reviewer_after = 0\n"
        ),
    );
    let (a, b) = (&t.a, &t.b);
    let (p, _) = t.propose_branch("fix", "src/fix.txt");
    let short = &p[..10];

    // a's proposal has no reviewer: a hears it once.
    t.dev_a.ok(a, &["notify", "--once"]);
    let got = sent(&log);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].starts_with("no-reviewer|ratchet: no-reviewer|") && got[0].contains(short),
        "{got:?}"
    );
    let out = t.dev_a.ok(a, &["notify", "--once"]);
    assert!(
        out.contains("nothing new (1 notice(s) already sent)"),
        "{out}"
    );
    assert_eq!(sent(&log).len(), 1);

    // A pause is a notice; once lifted, it clears, and pausing again tells again.
    t.dev_a.ok(a, &["pause", "lunch"]);
    t.dev_a.ok(a, &["notify"]);
    assert_eq!(sent(&log).len(), 2);
    assert!(sent(&log)[1].starts_with("pause|"), "{:?}", sent(&log));
    t.dev_a.ok(a, &["notify"]);
    t.dev_a.ok(a, &["resume"]);
    t.dev_a.ok(a, &["notify"]);
    assert_eq!(sent(&log).len(), 2);
    t.dev_a.ok(a, &["pause", "lunch"]);
    t.dev_a.ok(a, &["notify"]);
    assert_eq!(sent(&log).len(), 3);
    t.dev_a.ok(a, &["resume"]);

    // b, who didn't write it: once it is reviewed and CI passed, only an approval is missing, the
    // last mile.
    t.dev_b.ok(b, &["sync"]);
    reviewer.ok(
        b,
        &["--push", "origin", "review", "done", &p, "--scope", "full"],
    );
    let out = t.dev_b.ok(b, &["notify", "--dry-run"]);
    assert!(!out.contains("approve"), "CI hasn't passed yet: {out}");
    let c = &t.c;
    git(c, &["fetch", "--quiet", "origin", "+fix:fix"]);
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
            "fix",
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
    t.dev_b.ok(b, &["sync"]);
    let out = t.dev_b.ok(b, &["notify", "--dry-run"]);
    assert!(out.contains("would send ratchet: approve"), "{out}");
    assert_eq!(sent(&log).len(), 3, "a dry run sends nothing");
    t.dev_b.ok(b, &["notify"]);
    let got = sent(&log);
    assert!(got[3].starts_with("approve|"), "{got:?}");

    // Through the multiplexer: stand-ins of tmux and Herdr record their arguments, and Rex's OSC 777
    // goes to the configured terminal.
    let fake = dir.path().join("fake-mux");
    let args = dir.path().join("mux-args.txt");
    write(
        &fake,
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> '{}'; done\n",
            args.display()
        ),
    );
    chmod(&fake);
    let tty = dir.path().join("tty");
    write(&tty, "");
    let toml = b.join("ratchet.toml");
    let base = std::fs::read_to_string(&toml).unwrap();
    for (kind, expect) in [
        (
            "tmux",
            vec![
                "-L",
                "private",
                "display-message",
                "ratchet: test: notifications reach this machine",
            ],
        ),
        (
            "herdr",
            vec![
                "notification",
                "show",
                "ratchet: test",
                "--body",
                "notifications reach this machine",
            ],
        ),
    ] {
        let _ = std::fs::remove_file(&args);
        std::fs::write(
            &toml,
            base.replace(
                "backend = \"command\"",
                &format!("backend = \"mux\"\nmux = \"{kind}\"\ntmux_socket = \"private\""),
            ),
        )
        .unwrap();
        let who = t
            .dev_b
            .with("RATCHET_MUX_TMUX", fake.to_str().unwrap())
            .with("RATCHET_MUX_HERDR", fake.to_str().unwrap());
        let out = who.ok(b, &["notify", "test"]);
        assert!(out.contains("sent a test notification"), "{out}");
        let got: Vec<String> = std::fs::read_to_string(&args)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(got, expect, "{kind}");
    }
    std::fs::write(
        &toml,
        base.replace(
            "backend = \"command\"",
            &format!(
                "backend = \"mux\"\nmux = \"rex\"\ntty = '{}'",
                tty.display()
            ),
        ),
    )
    .unwrap();
    t.dev_b.ok(b, &["notify", "test"]);
    assert_eq!(
        std::fs::read_to_string(&tty).unwrap(),
        "\u{1b}]777;notify;ratchet: test;notifications reach this machine\u{7}"
    );
    std::fs::write(
        &toml,
        base.replace("backend = \"command\"", "backend = \"none\""),
    )
    .unwrap();
    assert!(
        t.dev_b
            .ok(b, &["notify", "test"])
            .contains("backend is `none`")
    );
}

#[test]
fn the_daemon_starts_no_run_while_paused_keeps_a_log_and_notifies() {
    let dir = tempfile::tempdir().unwrap();
    let calls = dir.path().join("calls.txt");
    let script = dir.path().join("fake-ratchet");
    write(
        &script,
        &format!("#!/bin/sh\necho \"$*\" >> '{}'\n", calls.display()),
    );
    chmod(&script);
    let (t, _) = team(
        "",
        "\n[ops.notify]\nbackend = \"command\"\ncommand = [\"true\"]\nevery = 1\n",
    );
    let a = &t.a;
    t.dev_a.ok(a, &["pause", "maintenance"]);
    let who = t.dev_a.with("RATCHET_SELF", script.to_str().unwrap());
    let run = |secs: &str| {
        who.run(
            a,
            &[
                "serve",
                "--remote",
                "",
                "--work",
                "review=1",
                "--work-every",
                "1",
                "--for",
                secs,
            ],
        )
        .unwrap()
    };
    run("3");
    let got = std::fs::read_to_string(&calls).unwrap_or_default();
    assert!(
        !got.contains("work run"),
        "a paused daemon started a run: {got}"
    );
    assert!(got.contains("notify --once"), "{got}");
    let status = json_of(&t.dev_a.ok(a, &["serve", "status", "--json"]));
    assert_eq!(status["chores"]["paused"]["paused"], true, "{status}");
    let text = t.dev_a.ok(a, &["serve", "status"]);
    assert!(text.contains("paused: paused here by dev/a"), "{text}");
    let log = status["log"].as_str().unwrap().to_string();
    let kept = std::fs::read_to_string(&log).unwrap();
    assert!(kept.contains("serve: as dev/a"), "{kept}");
    assert!(
        kept.lines().all(|l| l.starts_with("20")),
        "each line has its time: {kept}"
    );
    t.dev_a.ok(a, &["resume"]);
    let until = Instant::now() + Duration::from_secs(1);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    run("3");
    let got = std::fs::read_to_string(&calls).unwrap();
    assert!(got.contains("work run --actions review"), "{got}");
    let machine = t.dev_a.ok(a, &["status", "--machine"]);
    assert!(
        machine.contains("not paused") && machine.contains("serve: as dev/a"),
        "{machine}"
    );
}

#[test]
fn a_members_own_proposal_is_adopted_with_checks_from_its_issue() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the ops test needs it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let drafter = dir.path().join("drafter.py");
    write(
        &drafter,
        "import sys\nsys.stdin.read()\nprint('# Acceptance checks\\n\\n- **C1** (unit test) The page loads, run: `true`\\n\\n# Plan\\n\\n1. Load it.')\n",
    );
    let drafter_s = drafter.to_string_lossy().into_owned();
    let (t, reviewer) = team(
        "",
        &format!(
            "\n[flow.roles]\ndrafter = [\"d\"]\n\n[flow.agents.d]\ncommand = ['{py}', '{drafter_s}']\n"
        ),
    );
    let (a, b) = (&t.a, &t.b);
    let (p, _) = t.propose_branch("login", "src/login.txt");
    let short = p[..10].to_string();
    let checks = dir.path().join("checks.md");
    write(
        &checks,
        "# Acceptance checks: ENG-7\n\n- **C1** (unit test) Logging in works, run: `true`\n- **C2** (inspection) The form reads well\n",
    );
    let checks_s = checks.to_string_lossy().into_owned();

    // Frozen from a checks file by the member, and bound to the proposal.
    let e = t.dev_a.fails(a, &["adopt", &short]);
    assert!(e.contains("names no issue"), "{e}");
    let out = t.dev_a.ok(
        a,
        &[
            "--push", "origin", "adopt", &short, "--issue", "ENG-7", "--checks", &checks_s,
        ],
    );
    assert!(
        out.contains("adopting") && out.contains("2 frozen check(s)"),
        "{out}"
    );
    let st = json_of(&t.dev_a.ok(a, &["status", &short, "--json"]));
    let names: Vec<&str> = st["obligations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"C1") && names.contains(&"C2"), "{names:?}");
    assert!(
        !st["open"].as_bool().unwrap(),
        "two more obligations to meet"
    );
    let again = t.dev_a.ok(a, &["adopt", &short]);
    assert!(again.contains("was adopted for ENG-7 by dev/a"), "{again}");
    assert!(again.contains("0 new binding(s)"), "{again}");
    // A share can't adopt; a revision of the line is bound when a member's clone sees it.
    t.dev_b.ok(b, &["sync"]);
    git(a, &["checkout", "--quiet", "login"]);
    write(&a.join("src/login.txt"), "better\n");
    git(a, &["commit", "--quiet", "-am", "better"]);
    let out = t.dev_a.ok(a, &["--push", "origin", "propose"]);
    let p2 = id_after(&out, "proposed ");
    let st = json_of(&t.dev_a.ok(a, &["status", &p2, "--json"]));
    let bound = st["obligations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["name"] == "C1" || o["name"] == "C2")
        .count();
    assert_eq!(bound, 2, "{st}");

    // From a draft: the drafter writes the checks from the issue, a member freezes them.
    let (q, _) = t.propose_branch("signup", "src/signup.txt");
    let qs = q[..10].to_string();
    let issue = dir.path().join("issue.md");
    write(&issue, "Signing up should work.\n");
    t.dev_b.ok(b, &["sync"]);
    let e = reviewer.fails(
        b,
        &["adopt", &qs, "--issue", "ENG-8", "--checks", &checks_s],
    );
    assert!(e.contains("can't adopt"), "{e}");
    let out = t.dev_a.ok(
        a,
        &[
            "--push",
            "origin",
            "adopt",
            &qs,
            "--issue",
            "ENG-8",
            "--text",
            issue.to_str().unwrap(),
        ],
    );
    assert!(out.contains("waits for a member to freeze it"), "{out}");
    let out = t.dev_a.ok(
        a,
        &[
            "--push", "origin", "adopt", &qs, "--issue", "ENG-8", "--accept", "latest",
        ],
    );
    assert!(out.contains("1 frozen check(s)"), "{out}");
    let st = json_of(&t.dev_a.ok(a, &["status", &qs, "--json"]));
    assert!(
        st["obligations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["name"] == "C1"),
        "{st}"
    );
}

/// The board offers a person's operations: recheck, take, skip and now on each line of work, a pause
/// or resume of this machine, and giving back a line taken by hand; the core checks each panel's
/// shape, and refuses none.
#[test]
fn the_board_offers_a_persons_operations() {
    let (t, _) = team("", "");
    let a = &t.a;
    let (p, _) = t.propose_branch("fix", "src/fix.txt");
    let board = |t: &Team| -> Json { json_of(&t.dev_a.ok(&t.a, &["board", "data", "--json"])) };
    let find = |b: &Json, id: &str| -> Json {
        b["panels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("no {id}: {}", b["notes"]))
    };
    let b = board(&t);
    let notes = b["notes"].to_string();
    assert!(
        !notes.contains("ops") && !notes.contains("lines"),
        "{notes}"
    );
    let lines = find(&b, "ratchet.lines");
    let card = &lines["items"][0];
    let offered: Vec<&str> = card["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["action"].as_str().unwrap())
        .collect();
    for op in ["recheck", "take", "skip", "now"] {
        assert!(offered.contains(&op), "{op}: {offered:?}");
    }
    let controls = find(&b, "ops.controls");
    assert_eq!(controls["buttons"][0]["action"], "pause");
    // Paused here, and a line taken: Resume, and Give back on the taken line.
    t.dev_a.ok(a, &["pause", "lunch"]);
    t.dev_a.ok(a, &["take", &p]);
    let controls = find(&board(&t), "ops.controls");
    assert_eq!(controls["buttons"][0]["action"], "resume");
    assert_eq!(controls["items"][0]["title"], "paused");
    let taken = &controls["items"][1];
    assert_eq!(taken["actions"][0]["action"], "give-back");
    assert!(
        taken["title"]
            .as_str()
            .unwrap()
            .contains("taken by hand by dev/a")
    );
}
