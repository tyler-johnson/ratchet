//! Live checks, end to end and offline. A member freezes an intent's checks, one of them live
//! (`live:browser`), one live but for a person (`live:visible`), one an inspection. The agent proposes;
//! another member's machine, whose browser gate and stack lease are stand-in scripts in a temp dir, runs
//! the live one: deferred (exit 75) while another session holds the only browser, run once that
//! session's process is gone and its slot reclaimed, under the gate's port and the lease's slot, and
//! signed as one evidence event naming what it read and the screenshot it left, kept in a local bare
//! repository. A docs-only revision carries the pass with no run; a revision that breaks what it read
//! fails twice, passes on main, and is signed a regression; a flaky pass is signed a pass on its retry.
//! The person's checks are never run. `gate run` passes on its command's status, and defers when full.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

mod common;

use common::{Team, Who};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn script(path: &Path, body: &str) -> String {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.display().to_string()
}

/// Runs `ratchet` and gives the status it would exit with, and what it wrote.
fn status_of(who: &Who, dir: &Path, args: &[&str]) -> (u8, String) {
    let out = common::Buffer::default();
    let mut ctx = cli::Ctx {
        env: client::Env {
            vars: who.env.clone(),
            cwd: dir.to_path_buf(),
        },
        launcher: Box::new(common::plugins(common::refusing(), common::refusing())),
        out: Box::new(out.clone()),
    };
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let code = match cli::run_status(&args, &mut ctx) {
        Ok(c) => c,
        Err(e) => panic!("ratchet {args:?}: {e}"),
    };
    let text = String::from_utf8_lossy(&out.0.borrow()).into_owned();
    (code, text)
}

struct Live {
    t: Team,
    scripts: tempfile::TempDir,
    runner: Who,
}

impl Live {
    fn log(&self) -> String {
        std::fs::read_to_string(self.scripts.path().join("log")).unwrap_or_default()
    }

    fn evidence_repo(&self) -> PathBuf {
        self.scripts.path().join("evidence.git")
    }
}

fn live_team() -> Live {
    let scripts = tempfile::tempdir().unwrap();
    let d = scripts.path();
    let stack = script(
        &d.join("stack"),
        "echo \"$1 $RATCHET_LEASE_SLOT\" >> \"$LIVE_LOG\"",
    );
    let e2e = script(
        &d.join("e2e"),
        "echo \"run $1 $RATCHET_LIVE_SIDE $RATCHET_LIVE_ATTEMPT gate=$RATCHET_GATE_BROWSER_VALUE lease=$RATCHET_LEASE_STACK_VALUE\" >> \"$LIVE_LOG\"\n\
         if [ \"$(cat \"$LIVE_MODE\" 2>/dev/null)\" = flaky ] && [ \"$RATCHET_LIVE_ATTEMPT\" = 1 ]; then exit 1; fi\n\
         printf 'png' > \"$RATCHET_LIVE_ARTIFACTS/$1.png\"\n\
         if grep -q broken src/login.txt 2>/dev/null; then exit 1; fi\n\
         exit 0",
    );
    let out = Command::new("git")
        .args(["init", "--quiet", "--bare"])
        .arg(d.join("evidence.git"))
        .output()
        .unwrap();
    assert!(out.status.success());
    let evidence = d.join("evidence.git").display().to_string();
    let t = Team::new(move |s| {
        s.replace(
            "\"evidence/answer main\",",
            "\"evidence/answer main\", \"evidence/live main\", \"narrow/live main\",",
        )
        .replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\ngate = \"\"\nlive = \"\"\n",
        ) + &format!(
            r#"
[flow.live]
kinds = ["live"]
by = "dev/*"
apart = "author"

[gate.browser]
slots = 1
base = 9222

[gate.stack]
values = ["alpha"]
up = ["{stack}", "up"]
ready = ["{stack}", "ready"]
down = ["{stack}", "down"]
cleanup = [["{stack}", "cleanup"]]

[live.tools.browser]
command = ["{e2e}"]
gates = ["browser"]
lease = "stack"
reads = ["src/*"]
retries = 1
compare_base = true

[live.tools.visible]
person = "needs a visible window"

[live.artifacts]
store = "git"
repo = "{evidence}"
branch = "evidence/{{yyyy}}-{{mm}}"
author = "tester <tester@localhost>"
link = "https://forge.example.org/evidence/blob/{{commit}}/{{path}}"
"#
        )
    });
    let runner = t
        .dev_b
        .with("RATCHET_GATE_DIR", &d.join("gates").display().to_string())
        .with(
            "RATCHET_GATE_FILE",
            &d.join("no-local.toml").display().to_string(),
        )
        .with(
            "RATCHET_ARTIFACTS_CACHE",
            &d.join("cache").display().to_string(),
        )
        .with("LIVE_LOG", &d.join("log").display().to_string())
        .with("LIVE_MODE", &d.join("mode").display().to_string());
    Live { t, scripts, runner }
}

const CHECKS: &str = "# Acceptance checks: ENG-7\n\n\
    - **C1** (e2e) Logging in works on the running stack, run: `live:browser login`\n\
    - **C2** (e2e) The login window looks right at full size, run: `live:visible look`\n\
    - **C3** (inspection) The login page reads well\n";

/// The agent commits a file on its branch, proposes it and pushes; the runner syncs (binding the checks)
/// and fetches the branch. Returns the proposal.
fn agent_proposes(l: &Live, file: &str, text: &str) -> String {
    let t = &l.t;
    let (agent, _) = t.extra["agent"].clone();
    common::write(&t.a.join(file), text);
    common::git(&t.a, &["add", "."]);
    common::git(
        &t.a,
        &["commit", "--quiet", "-m", &format!("change {file}")],
    );
    let out = agent.ok(&t.a, &["--push", "origin", "propose"]);
    let p = common::id_after(&out, "proposed ");
    common::git(
        &t.a,
        &["push", "--quiet", "--force", "origin", "agent-work"],
    );
    // Nobody binds it: it carries its intent's checks from its share.
    let out = l.runner.ok(&t.b, &["sync"]);
    assert!(!out.contains("bound to"), "{out}");
    common::git(
        &t.b,
        &["fetch", "--quiet", "origin", "+agent-work:agent-work"],
    );
    p
}

#[test]
fn live_checks_run_under_their_gates_and_are_signed_once_each() {
    let l = live_team();
    let t = &l.t;
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    t.dev_a.ok(
        a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-7",
            "--agent",
            &agent_key,
            "--names",
            "*",
            "--criteria",
            "Logging in works",
            "--checks",
            checks.to_str().unwrap(),
        ],
    );
    // CI and `intent check` leave live checks alone: they need a machine's stack and browser.
    let shown = t.dev_a.ok(a, &["intent", "show", "ENG-7"]);
    assert!(shown.contains("[runs: live:browser login]"), "{shown}");
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    let p = agent_proposes(&l, "src/login.txt", "fixed\n");
    let c = &t.c;
    common::git(c, &["fetch", "--quiet", "origin", "+agent-work:agent-work"]);
    t.ci.ok(c, &["sync"]);
    let out = t.ci.ok(c, &["intent", "check", &p]);
    assert!(
        !out.contains("C1") && !out.contains("signing"),
        "CI runs no live check: {out}"
    );
    let err =
        t.ci.fails(c, &["--key-env", "RATCHET_CI_KEY", "live", "check", &p]);
    assert!(
        err.contains("signing key is in this process's environment"),
        "{err}"
    );

    // The plan: C1 would run; C2 and C3 are for the user, and never run here.
    let (_, plan) = status_of(&l.runner, b, &["live", "plan", &p]);
    assert!(plan.contains("C1: unmet: would run"), "{plan}");
    assert!(
        plan.contains("C2: for the user: needs a visible window"),
        "{plan}"
    );
    assert!(
        plan.contains("C3: for the user: shown by inspection"),
        "{plan}"
    );

    // Another session holds the only browser: the check is deferred, with why, and nothing is signed.
    let mut session = Command::new("sleep").arg("60").spawn().unwrap();
    let pid = session.id().to_string();
    let (code, out) = status_of(
        &l.runner,
        b,
        &[
            "gate",
            "acquire",
            "browser",
            "--pid",
            &pid,
            "--label",
            "another-session",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("browser.1.") && out.contains(" 9222"), "{out}");
    let (code, out) = status_of(&l.runner, b, &["--push", "origin", "live", "check", &p]);
    assert_eq!(code, ratchet_gate::DEFER, "{out}");
    assert!(
        out.contains("deferred:") && out.contains("all 1 of `browser` are held: another-session"),
        "{out}"
    );
    assert!(!out.contains("signing evidence"), "{out}");
    assert!(!l.log().contains("run login"), "{}", l.log());

    // Its process ends: the slot is reclaimed, and the check runs under the gate and the lease.
    session.kill().unwrap();
    session.wait().unwrap();
    let (_, st) = status_of(&l.runner, b, &["gate", "status"]);
    assert!(st.contains("reclaimed from another-session"), "{st}");
    let (code, out) = status_of(&l.runner, b, &["--push", "origin", "live", "check", &p]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out.matches("signing evidence").count(),
        1,
        "one event, for C1 only: {out}"
    );
    assert!(out.contains("C1: live:browser"), "{out}");
    assert!(out.contains(": pass"), "{out}");
    assert!(
        out.contains("login.png at https://forge.example.org/evidence/blob/"),
        "{out}"
    );
    assert_eq!(
        l.log(),
        "up alpha\nready alpha\nrun login proposal 1 gate=9222 lease=alpha\n",
        "the stack up once, then the check, with the gate's port and the lease's slot"
    );
    let st = l.runner.ok(b, &["status", &p]);
    assert!(st.contains("obligation C1: met"), "{st}");
    assert!(
        st.contains("obligation C2: unmet") && st.contains("obligation C3: unmet"),
        "{st}"
    );
    // The evidence's detail: what it read, its attempts, and the screenshot's digest and link.
    let detail = common::git(
        b,
        &[
            "grep",
            "-h",
            "attempts",
            "refs/ratchet/events",
            "--",
            "details",
        ],
    );
    assert!(detail.contains(r#""reads":["src/*"]"#), "{detail}");
    assert!(detail.contains(r#""tool":"browser""#), "{detail}");
    assert!(detail.contains(r#""digest":"sha256:"#), "{detail}");
    let branch = common::git(
        &l.evidence_repo(),
        &["for-each-ref", "--format=%(refname:short)"],
    );
    assert!(branch.starts_with("evidence/"), "{branch}");
    let files = common::git(
        &l.evidence_repo(),
        &["ls-tree", "-r", "--name-only", &branch],
    );
    assert!(files.ends_with("/login.png"), "{files}");
    // Due no more: C1 is met, the rest are a person's.
    let (code, out) = status_of(&l.runner, b, &["live", "check", &p]);
    assert_eq!(code, 0);
    assert!(!out.contains("signing"), "{out}");

    // A docs-only revision: C1's pass read only src/, so it carries, and nothing runs.
    let p2 = agent_proposes(&l, "README.md", "a project, documented\n");
    let (_, plan) = status_of(&l.runner, b, &["live", "plan", &p2]);
    assert!(
        plan.contains("C1: met: evidence current here counts, not run"),
        "{plan}"
    );
    let (_, out) = status_of(&l.runner, b, &["live", "check", &p2]);
    assert!(!out.contains("signing"), "{out}");
    assert_eq!(l.log().matches("run login").count(), 1, "{}", l.log());

    // A revision that breaks what it read: it fails, fails again, passes on main: a regression.
    let p3 = agent_proposes(&l, "src/login.txt", "broken\n");
    let (code, out) = status_of(&l.runner, b, &["--push", "origin", "live", "check", &p3]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(": fail (2 attempts); regression on the commons' head"),
        "{out}"
    );
    assert!(
        l.log().ends_with("run login proposal 1 gate=9222 lease=alpha\nrun login proposal 2 gate=9222 lease=alpha\nrun login base 1 gate=9222 lease=alpha\n"),
        "{}",
        l.log()
    );
    assert!(
        l.runner
            .ok(b, &["status", &p3])
            .contains("obligation C1: refuted")
    );
    // The fail is current: a pass later would only dispute it, so it isn't run again.
    let (_, plan) = status_of(&l.runner, b, &["live", "plan", &p3]);
    assert!(
        plan.contains("C1: refuted: a current fail stays current"),
        "{plan}"
    );

    // Fixed, and flaky: it fails once and passes on its retry, signed a pass that says so.
    std::fs::write(l.scripts.path().join("mode"), "flaky").unwrap();
    let p4 = agent_proposes(&l, "src/login.txt", "fixed again\n");
    let (_, out) = status_of(&l.runner, b, &["--push", "origin", "live", "check", &p4]);
    assert!(
        out.contains(": pass (passed on attempt 2 of 2: flaky)"),
        "{out}"
    );
    assert!(
        l.runner
            .ok(b, &["status", &p4])
            .contains("obligation C1: met")
    );

    // The stack comes down with its cleanup told the slot's name.
    let (code, out) = status_of(&l.runner, b, &["lease", "down", "stack"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        l.log().ends_with("down alpha\ncleanup alpha\n"),
        "{}",
        l.log()
    );
}

#[test]
fn gate_run_passes_on_the_status_and_defers_when_full() {
    let l = live_team();
    let b = &l.t.b;
    let (code, out) = status_of(
        &l.runner,
        b,
        &[
            "gate",
            "run",
            "browser",
            "--",
            "sh",
            "-c",
            "test \"$RATCHET_GATE_VALUE\" = 9222 && exit 3",
        ],
    );
    assert_eq!(
        code, 3,
        "the command's own status, with the slot's value: {out}"
    );
    assert!(out.contains("holding browser slot 1 (9222)"), "{out}");
    let (_, out) = status_of(&l.runner, b, &["gate", "acquire", "browser", "--ttl", "60"]);
    let token = out.split_whitespace().next().unwrap().to_string();
    let (code, out) = status_of(&l.runner, b, &["gate", "run", "browser", "--", "true"]);
    assert_eq!(code, ratchet_gate::DEFER, "{out}");
    let (code, _) = status_of(&l.runner, b, &["gate", "check", "browser"]);
    assert_eq!(code, ratchet_gate::DEFER);
    let (_, out) = status_of(&l.runner, b, &["gate", "release", &token]);
    assert!(out.contains("released"), "{out}");
    let (code, _) = status_of(&l.runner, b, &["gate", "run", "browser", "--", "true"]);
    assert_eq!(code, 0);
}
