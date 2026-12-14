//! `ratchet session`, the runner between a claimed item and its agent's teardown, end to end and
//! offline. The agent is `fake_agent.py`, a plugin of the `agent` role whose sessions play a scenario;
//! the multiplexer is `fake_mux.py` playing tmux; no real coding agent, multiplexer, Linear or GitHub is
//! reached. Covered: an author's private branch pushed and its worktree removed; settings and charter
//! rendered read-only; the prompt sent again when `started` doesn't come; restarts up to the cap, then a
//! hold that closes the item until `session release` gives it back; the memory of earlier attempts; a
//! question asked on the ledger, answered with `ratchet answer`, and typed in; a deferral until a gate
//! opens; a dirty worktree held; the self-check refusing `ready` until a frozen check passes; the cap on
//! sessions; an agent that isn't ready, and one whose limits are spent; a hosted agent from hand-over to
//! a fetched branch; Linear as the ask channel; a role with no agent; a pause that stops a session until
//! it is lifted.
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

use common::{Team, Who, git, python, write};
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const FAKE_MUX: &str = include_str!("fake_mux.py");
const FAKE_AGENT: &str = include_str!("fake_agent.py");

/// A team whose agent's machine runs sessions through the fakes.
struct Rig {
    t: Team,
    dir: tempfile::TempDir,
    /// The fake agent's state: its calls, its sessions' log.
    state: PathBuf,
    /// The fake multiplexer's: its sessions, and what was typed into each.
    mux: PathBuf,
    scenario: PathBuf,
    agent: Who,
    agent_key: String,
}

fn bin(name: &str) -> String {
    common::binary(name).to_string_lossy().into_owned()
}

/// A rig: `session` adds to `[session]`, `author` to the author role, and `more` to ratchet.toml.
fn rig(session: &str, author: &str, more: &str, scenario: Json) -> Option<Rig> {
    rig_with(session, author, more, scenario, "")
}

/// A rig whose `[review]` also gets `review`.
fn rig_with(session: &str, author: &str, more: &str, scenario: Json, review: &str) -> Option<Rig> {
    use std::os::unix::fs::PermissionsExt;
    let py = python()?;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().to_path_buf();
    let (state, mux, scenario_path) = (d.join("agent"), d.join("mux"), d.join("scenario.json"));
    std::fs::create_dir_all(&state).unwrap();
    std::fs::create_dir_all(&mux).unwrap();
    write(&scenario_path, &scenario.to_string());
    let tmux = d.join("tmux");
    write(
        &tmux,
        &format!(
            "#!/usr/bin/env {py}\nKIND = \"tmux\"\nSTATE = {:?}\nLOG = {:?}\n{FAKE_MUX}",
            mux.to_string_lossy(),
            d.join("mux-calls.jsonl").to_string_lossy()
        ),
    );
    std::fs::set_permissions(&tmux, std::fs::Permissions::from_mode(0o755)).unwrap();
    let fake_agent = d.join("fake_agent.py");
    write(&fake_agent, FAKE_AGENT);
    write(
        &d.join("settings.json"),
        "{ \"session\": \"{session}\", \"role\": \"{role}\", \"allow\": [\"{worktree}\"] }\n",
    );
    write(
        &d.join("charter.md"),
        "You work unattended on {item} as the {role}. Keep names out of questions.\n",
    );
    let p = |x: &Path| x.to_string_lossy().into_owned();
    let (session, author, more) = (session.to_string(), author.to_string(), more.to_string());
    let review = review.to_string();
    let (state_s, mux_s, scen_s, tmux_s, agent_s, d_s) = (
        p(&state),
        p(&mux),
        p(&scenario_path),
        p(&tmux),
        p(&fake_agent),
        p(&d),
    );
    let (ratchet, session_bin, mux_bin) =
        (bin("ratchet"), bin("ratchet-session"), bin("ratchet-mux"));
    // Quick defaults for tests, each unless the test sets its own.
    let session: String = [
        "poll_ms = 100",
        "grace = 20",
        "answer_poll = 0",
        "gate_poll = 0",
        "status_poll = 0",
        "max_restarts = 1",
    ]
    .iter()
    .filter(|d| {
        let key = d.split(' ').next().unwrap_or("");
        !session.lines().any(|l| l.starts_with(&format!("{key} ")))
    })
    .map(|d| format!("{d}\n"))
    .collect::<String>()
        + &session;
    let t = Team::new(move |s| {
        s.replace("\n[review]\n", &format!("\n[review]\n{review}\n"))
            .replace(
            "[plugins]\ngit = \"\"\n",
            &format!(
                "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\nsession = '{session_bin}'\n\
                 mux = '{mux_bin}'\nfake-agent = ['{py}', '{agent_s}', 'plugin', 'fake-agent']\n"
            ),
        ) + &format!(
            "\n[session]\nratchet = ['{ratchet}']\n{session}\n\
             [session.stuck]\nafter = 0\n\n\
             [session.role.author]\nagents = [\"fake-agent\"]\nsettings = '{d_s}/settings.json'\n\
             charter = '{d_s}/charter.md'\nenv = {{ FAKE_MUX_STATE = '{mux_s}' }}\n{author}\n\n\
             [session.role.reviewer]\nagents = [\"fake-agent\"]\nenv = {{ FAKE_MUX_STATE = '{mux_s}' }}\n\n\
             [fake-agent]\nstate = '{state_s}'\nscenario = '{scen_s}'\n\n\
             [mux]\nbackend = \"tmux\"\ntmux = '{tmux_s}'\n\n\
             [work.run]\nimplement = ['{ratchet}', 'session', 'run']\n{more}\n"
        )
    });
    // The worktrees push to the remote by its path, wherever they are.
    let remote = t.remote.to_string_lossy().into_owned();
    git(&t.a, &["remote", "set-url", "origin", &remote]);
    git(&t.a, &["fetch", "--quiet", "origin"]);
    let (agent, agent_key) = t.extra["agent"].clone();
    let mut agent = agent.with("RATCHET_MACHINE", "agent-box");
    let bins = common::binary("ratchet")
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let path = format!(
        "{bins}:{}",
        agent.env.get("PATH").cloned().unwrap_or_default()
    );
    agent.env.insert("PATH".into(), path);
    Some(Rig {
        t,
        dir,
        state,
        mux,
        scenario: scenario_path,
        agent,
        agent_key,
    })
}

impl Rig {
    fn a(&self) -> &Path {
        &self.t.a
    }

    fn intent(&self, extra: &[&str]) {
        let mut args = vec![
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &self.agent_key,
            "--names",
            "src/*",
        ];
        args.extend_from_slice(&["--criteria", "Logging in works"]);
        args.extend_from_slice(extra);
        self.t.dev_a.ok(self.a(), &args);
    }

    fn work(&self) -> String {
        self.agent.ok(
            self.a(),
            &["--push", "origin", "work", "run", "--actions", "implement"],
        )
    }

    fn scenario(&self, s: Json) {
        write(&self.scenario, &s.to_string());
    }

    fn lines(&self, file: &str) -> Vec<Json> {
        std::fs::read_to_string(self.state.join(file))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    fn calls(&self, method: &str) -> Vec<Json> {
        self.lines("calls.jsonl")
            .into_iter()
            .filter(|c| c["method"] == method)
            .collect()
    }

    fn mux_calls(&self) -> Vec<Vec<String>> {
        std::fs::read_to_string(self.dir.path().join("mux-calls.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn sessions(&self) -> Vec<Json> {
        let out = self.agent.ok(self.a(), &["session", "list", "--json"]);
        out.lines()
            .find_map(|l| serde_json::from_str::<Json>(l).ok().filter(Json::is_array))
            .and_then(|j| j.as_array().cloned())
            .unwrap_or_default()
    }

    fn results(&self) -> Vec<Json> {
        let dir = self.a().join(".git/ratchet/session/results");
        let mut out: Vec<Json> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                    .filter_map(|t| serde_json::from_str(&t).ok())
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by_key(|r: &Json| r["ended"].as_u64());
        out
    }

    fn worktrees(&self) -> usize {
        git(self.a(), &["worktree", "list"]).lines().count()
    }

    /// Types text into a session as a person would.
    fn type_into(&self, session: &str, text: &str) {
        let path = self.mux.join(format!("{session}.in"));
        let mut t = std::fs::read_to_string(&path).unwrap_or_default();
        t.push_str(text);
        write(&path, &t);
    }
}

fn wait_for<T>(what: &str, secs: u64, mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(
            start.elapsed() < Duration::from_secs(secs),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

const BRANCH: &str = "ratchet/agent-box/implement-ENG-9";

#[test]
fn an_author_session_runs_from_its_claim_to_its_teardown() {
    let Some(r) = rig("", "", "", json!({})) else {
        eprintln!("no Python 3 here: the session tests need it");
        return;
    };
    let env_file = r.dir.path().join("env.json");
    r.scenario(json!({ "launch": [
        ["env", env_file.to_string_lossy()], ["report", "started"], ["commit", "src/login.txt", "fixed\n"],
        ["push"], ["report", "ready", "fixed the login"]
    ] }));
    r.intent(&[]);
    let out = r.work();
    assert!(out.contains("done (exit 0)"), "{out}");
    assert!(out.contains("ready and cleaned up"), "{out}");

    // The private branch is on the remote, the worktree and the local branch are gone.
    let pushed = git(&r.t.remote, &["rev-parse", &format!("refs/heads/{BRANCH}")]);
    assert_eq!(pushed.len(), 40);
    assert_eq!(r.worktrees(), 1, "only the clone's own checkout is left");
    assert!(git(r.a(), &["branch", "--list", BRANCH]).is_empty());
    assert!(r.sessions().is_empty());
    let results = r.results();
    assert_eq!(results.len(), 1, "{results:?}");
    assert_eq!(results[0]["outcome"], "ready");
    assert_eq!(results[0]["summary"], "fixed the login");
    assert_eq!(results[0]["usage"]["input_tokens"], 1200);

    // The agent was launched with settings and a charter rendered for it, which it can't edit.
    let launch = &r.calls("launch")[0];
    let id = launch["params"]["session"].as_str().unwrap().to_string();
    assert!(id.starts_with("author-implement-ENG-9-"), "{id}");
    let settings = launch["settings_text"].as_str().unwrap();
    assert!(
        settings.contains(&format!("\"session\": \"{id}\""))
            && settings.contains("\"role\": \"author\""),
        "{settings}"
    );
    assert!(!settings.contains("{worktree}"), "{settings}");
    assert_eq!(launch["settings_writable"], false);
    assert_eq!(launch["charter_writable"], false);
    assert!(
        launch["charter_text"]
            .as_str()
            .unwrap()
            .contains("on implement-ENG-9 as the author")
    );
    assert!(
        launch["params"]["prompt"]
            .as_str()
            .unwrap()
            .contains("git push origin HEAD:refs/heads/ratchet/agent-box/implement-ENG-9"),
        "{launch}"
    );
    // It ran in a session labeled by its id, in its own worktree.
    let opened = r
        .mux_calls()
        .into_iter()
        .find(|c| c.get(1).map(String::as_str) == Some("new-session"))
        .unwrap();
    assert_eq!(
        opened[opened.iter().position(|a| a == "-s").unwrap() + 1],
        id
    );
    let ran = r.lines("sessions.jsonl");
    assert!(ran[0]["cwd"].as_str().unwrap().ends_with(&id), "{ran:?}");

    // Its environment came from the identity running ratchet, never from this test process.
    let env: Json = serde_json::from_str(&std::fs::read_to_string(&env_file).unwrap()).unwrap();
    assert_eq!(env["RATCHET_SESSION"], id.as_str());
    for leak in [
        "CARGO_MANIFEST_DIR",
        "CARGO_PKG_NAME",
        "REX_BLOCK",
        "HERDR_ENV",
        "TMUX_PANE",
    ] {
        if std::env::var(leak).is_ok() && !r.agent.env.contains_key(leak) {
            assert!(
                env.get(leak).is_none(),
                "the test runner's {leak} reached the agent"
            );
        }
    }
}

#[test]
fn a_session_that_keeps_stopping_is_held_until_released_and_remembered_after() {
    let Some(r) = rig("grace = 2\nresend = 1", "memory = true", "", json!({})) else {
        return;
    };
    // It reports `started` only once the prompt is typed again, then stops without `ready`, twice.
    r.scenario(json!({
        "launch": [["wait", "unattended"], ["report", "started"], ["exit", 0]],
        "resume": [[["report", "started"], ["exit", 0]]]
    }));
    r.intent(&[]);
    let out = r.work();
    assert!(
        out.contains("no `started` within 2 s; sending the prompt again"),
        "{out}"
    );
    assert!(out.contains("starting it again (1 of 1)"), "{out}");
    assert!(out.contains("held (exit 76)"), "{out}");
    assert!(
        r.mux_calls()
            .iter()
            .any(|c| c.get(1).map(String::as_str) == Some("send-keys")),
        "the prompt was typed into the session: {:?}\n{out}",
        r.mux_calls()
    );
    let list = r.agent.ok(r.a(), &["session", "list"]);
    assert!(
        list.contains("held: the agent stopped 2 time(s) without reporting ready"),
        "{list}"
    );
    // Held, the item is closed to every machine; the work list says so.
    let next = r
        .agent
        .ok(r.a(), &["work", "next", "--actions", "implement"]);
    assert!(next.contains("nothing this machine may take"), "{next}");
    assert!(r.agent.ok(r.a(), &["work", "list"]).contains("held"));

    let id = r.sessions()[0]["session"].as_str().unwrap().to_string();
    let out = r.agent.ok(r.a(), &["session", "release", &id]);
    assert!(
        out.contains("released; its item may be taken again"),
        "{out}"
    );
    assert_eq!(r.worktrees(), 1);
    let next = r
        .agent
        .ok(r.a(), &["work", "next", "--actions", "implement"]);
    assert!(next.contains("next: implement intent ENG-9"), "{next}");

    // The next session on the same work is told what the last one did.
    r.scenario(json!({ "launch": [
        ["report", "started"], ["commit", "src/login.txt", "fixed\n"], ["push"], ["report", "ready"]
    ] }));
    let out = r.work();
    assert!(out.contains("done (exit 0)"), "{out}");
    let launches = r.calls("launch");
    let memory = launches.last().unwrap()["memory_text"].as_str().unwrap();
    assert!(memory.contains("## Earlier attempts"), "{memory}");
    assert!(
        memory.contains(&format!("session `{id}`")) && memory.contains("held"),
        "{memory}"
    );
    assert!(memory.contains("stopped 2 time(s)"), "{memory}");
    assert!(
        launches.last().unwrap()["params"]["prompt"]
            .as_str()
            .unwrap()
            .contains("memory.md"),
        "the default prompt points at it"
    );
}

#[test]
fn a_question_goes_out_on_the_ledger_and_its_answer_is_typed_in() {
    let Some(r) = rig(
        "",
        "",
        "",
        json!({ "launch": [
            ["report", "started"], ["report", "blocked", "Which database should the fix use?"],
            ["wait", "Use the fake one"], ["report", "answered", "using the fake one"],
            ["commit", "src/login.txt", "fixed\n"], ["push"], ["report", "ready"]
        ] }),
    ) else {
        return;
    };
    r.intent(&[]);
    let agent = r.agent.clone();
    let a = r.a().to_path_buf();
    let runner = std::thread::spawn(move || {
        agent.ok(
            &a,
            &["--push", "origin", "work", "run", "--actions", "implement"],
        )
    });
    let short = wait_for("the question", 60, || {
        let out = r.t.dev_a.run(r.a(), &["answer"]).ok()?;
        out.lines()
            .find(|l| l.contains("Which database"))
            .map(|l| l.split_whitespace().next().unwrap().to_string())
    });
    // A person sees it as a session's question, from the agent's seat.
    let shown = r.sessions();
    assert_eq!(shown[0]["state"], "blocked", "{shown:?}");
    r.t.dev_a
        .ok(r.a(), &["answer", &short, "Use", "the", "fake", "one"]);
    let out = runner.join().unwrap();
    assert!(
        out.contains("got an answer; re-prompting") && out.contains("done (exit 0)"),
        "{out}"
    );
    let typed = std::fs::read_to_string(r.mux.join(format!(
        "{}.in",
        r.calls("launch")[0]["params"]["session"].as_str().unwrap()
    )))
    .unwrap();
    assert!(
        typed.contains("A person answered your question: Use the fake one"),
        "{typed}"
    );
    // Nothing is waiting any more.
    assert!(
        r.t.dev_a
            .ok(r.a(), &["answer"])
            .contains("no question waits")
    );
}

#[test]
fn a_deferred_session_starts_again_when_its_gate_opens() {
    let Some(r) = rig(
        "",
        "",
        "",
        json!({
            "launch": [["report", "started"], ["report", "deferred", "stack-slot", "no slot free"], ["sleep", 30]],
            "resume": [[["report", "started"], ["commit", "src/login.txt", "fixed\n"], ["push"], ["report", "ready"]]]
        }),
    ) else {
        return;
    };
    r.intent(&[]);
    let agent = r.agent.clone();
    let a = r.a().to_path_buf();
    let runner = std::thread::spawn(move || {
        agent.ok(
            &a,
            &["--push", "origin", "work", "run", "--actions", "implement"],
        )
    });
    wait_for("the deferral", 60, || {
        r.sessions()
            .first()
            .filter(|s| s["state"] == "deferred" && s["gate"] == "stack-slot")
            .cloned()
    });
    // Stopped while it waits: no session open, its worktree kept.
    assert_eq!(r.worktrees(), 2);
    let out = r
        .agent
        .ok(r.a(), &["session", "gate", "open", "stack-slot"]);
    assert!(out.contains("gate stack-slot open"), "{out}");
    let out = runner.join().unwrap();
    assert!(
        out.contains("the gate stack-slot is open") && out.contains("done (exit 0)"),
        "{out}"
    );
    let resumed = r.calls("resume");
    assert_eq!(resumed.len(), 1);
    assert!(
        resumed[0]["params"]["prompt"]
            .as_str()
            .unwrap()
            .contains("The gate stack-slot")
    );
}

#[test]
fn a_dirty_worktree_is_held_and_released_only_by_force() {
    let Some(r) = rig(
        "",
        "",
        "",
        json!({ "launch": [
            ["report", "started"], ["commit", "src/login.txt", "fixed\n"], ["push"],
            ["write", "src/scratch.txt", "half done\n"], ["report", "ready"]
        ] }),
    ) else {
        return;
    };
    r.intent(&[]);
    let out = r.work();
    assert!(out.contains("held (exit 76)"), "{out}");
    assert!(out.contains("uncommitted change"), "{out}");
    let id = r.sessions()[0]["session"].as_str().unwrap().to_string();
    let wt = r.sessions()[0]["worktree"].as_str().unwrap().to_string();
    assert!(Path::new(&wt).join("src/scratch.txt").exists());
    let refused = r.agent.fails(r.a(), &["session", "release", &id]);
    assert!(
        refused.contains("still holds work") && refused.contains("--force"),
        "{refused}"
    );
    let out = r.agent.ok(r.a(), &["session", "release", &id, "--force"]);
    assert!(out.contains("released"), "{out}");
    assert!(!Path::new(&wt).exists());
}

#[test]
fn ready_waits_for_the_checks_the_delta_touches() {
    let Some(r) = rig(
        "",
        "",
        "",
        json!({ "launch": [
            ["report", "started"], ["commit", "src/login.txt", "fixed\n"], ["push"], ["propose"],
            ["report", "ready"], ["wait", "C1"], ["commit", "src/fixed.txt", "yes\n"], ["push"], ["propose"],
            ["report", "ready"]
        ] }),
    ) else {
        return;
    };
    write(
        &r.dir.path().join("checks.md"),
        "# Checks\n\n- **C1** (unit test) The fix is in, run: `git ls-files --error-unmatch src/fixed.txt`\n",
    );
    let checks = r
        .dir
        .path()
        .join("checks.md")
        .to_string_lossy()
        .into_owned();
    r.intent(&["--checks", &checks]);
    let out = r.work();
    assert!(
        out.contains("`ready` refused, 1 check(s) fail; telling it (1 of 2)"),
        "{out}"
    );
    assert!(out.contains("self-check passed (1 command(s))"), "{out}");
    assert!(out.contains("done (exit 0)"), "{out}");
    let id = r.calls("launch")[0]["params"]["session"]
        .as_str()
        .unwrap()
        .to_string();
    let typed = std::fs::read_to_string(r.mux.join(format!("{id}.in"))).unwrap();
    assert!(
        typed.contains("check C1") && typed.contains("src/fixed.txt"),
        "{typed}"
    );
}

#[test]
fn sessions_wait_for_room_and_work_isnt_claimed_without_it() {
    let Some(r) = rig(
        "max_sessions = 1",
        "",
        "",
        json!({ "launch": [["report", "started"], ["wait", "go"], ["report", "ready"]] }),
    ) else {
        return;
    };
    r.intent(&[]);
    let start = |item: &str| {
        Command::new(bin("ratchet"))
            .args([
                "session",
                "run",
                "--role",
                "reviewer",
                "--action",
                "review",
                &format!("item={item}"),
            ])
            .current_dir(r.a())
            .env_clear()
            .envs(&r.agent.env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let one = start("cap-one");
    let first = wait_for("the first session", 60, || {
        r.sessions()
            .into_iter()
            .find(|s| s["state"] == "running")
            .map(|s| s["session"].as_str().unwrap().to_string())
    });
    let two = start("cap-two");
    // No room: the work queue doesn't claim the item, and the second run waits.
    let next = r
        .agent
        .ok(r.a(), &["work", "next", "--actions", "implement"]);
    assert!(next.contains("waits: 1 of 1 sessions open"), "{next}");
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(r.sessions().len(), 1, "the second has no session yet");
    r.type_into(&first, "go\n");
    let second = wait_for("the second session", 60, || {
        r.sessions()
            .into_iter()
            .find(|s| s["state"] == "running" && s["session"] != first.as_str())
            .map(|s| s["session"].as_str().unwrap().to_string())
    });
    r.type_into(&second, "go\n");
    for (child, waited) in [(one, false), (two, true)] {
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            text.contains("waits for room: 1 of 1 sessions open"),
            waited,
            "{text}"
        );
    }
}

#[test]
fn an_agent_not_ready_is_held_and_one_out_of_budget_waits_on_its_gate() {
    let Some(r) = rig(
        "",
        "",
        "",
        json!({ "launch": [["report", "started"], ["commit", "src/login.txt", "fixed\n"], ["push"], ["report", "ready"]] }),
    ) else {
        return;
    };
    r.intent(&[]);
    write(&r.state.join("broken"), "");
    let out = r.work();
    assert!(
        out.contains("agent fake-agent isn't ready: not logged in") && out.contains("held"),
        "{out}"
    );
    let doctor = r.agent.ok(r.a(), &["session", "doctor"]);
    assert!(doctor.contains("not ready: not logged in"), "{doctor}");
    assert!(
        doctor.contains("drafter") && doctor.contains("no agent: a person does it"),
        "{doctor}"
    );
    let id = r.sessions()[0]["session"].as_str().unwrap().to_string();
    r.agent.ok(r.a(), &["session", "release", &id]);
    std::fs::remove_file(r.state.join("broken")).unwrap();

    write(&r.state.join("exhausted"), "");
    let agent = r.agent.clone();
    let a = r.a().to_path_buf();
    let runner = std::thread::spawn(move || {
        agent.ok(
            &a,
            &["--push", "origin", "work", "run", "--actions", "implement"],
        )
    });
    wait_for("the agent's gate", 60, || {
        r.sessions()
            .first()
            .filter(|s| s["gate"] == "agent:fake-agent")
            .cloned()
    });
    assert!(
        r.calls("launch").is_empty(),
        "nothing launched while its limits are spent"
    );
    std::fs::remove_file(r.state.join("exhausted")).unwrap();
    let out = runner.join().unwrap();
    assert!(
        out.contains("has spent its limits (they reset in an hour)"),
        "{out}"
    );
    assert!(out.contains("done (exit 0)"), "{out}");
    assert_eq!(
        r.calls("launch").len(),
        1,
        "launched, not resumed: it never ran"
    );
}

#[test]
fn a_hosted_agent_is_handed_the_work_asked_through_the_runner_and_its_branch_fetched() {
    let Some(r) = rig("max_hosted = 1", "", "", json!({})) else {
        return;
    };
    let toml = r.a().join("ratchet.toml");
    let text = std::fs::read_to_string(&toml)
        .unwrap()
        .replace("[fake-agent]\n", "[fake-agent]\nkind = \"hosted\"\n");
    std::fs::write(&toml, text).unwrap();
    r.intent(&[]);
    let agent = r.agent.clone();
    let a = r.a().to_path_buf();
    let runner = std::thread::spawn(move || {
        agent.ok(
            &a,
            &["--push", "origin", "work", "run", "--actions", "implement"],
        )
    });
    let hosted = r.state.join("hosted-1.json");
    wait_for("the hand-over", 60, || hosted.exists().then_some(()));
    // It waits on a person, and can't ask one itself: the runner asks on the ledger.
    write(
        &hosted,
        &json!({ "state": "waiting", "question": "Which port?" }).to_string(),
    );
    let short = wait_for("the question", 60, || {
        let out = r.t.dev_a.run(r.a(), &["answer"]).ok()?;
        out.lines()
            .find(|l| l.contains("Which port?"))
            .map(|l| l.split_whitespace().next().unwrap().to_string())
    });
    r.t.dev_a.ok(r.a(), &["answer", &short, "8080"]);
    wait_for("the prompt", 60, || {
        r.calls("prompt")
            .into_iter()
            .find(|c| c["params"]["text"].as_str().unwrap_or("").contains("8080"))
    });
    // It pushes a branch of its own, and is done.
    let b = &r.t.b;
    git(b, &["fetch", "--quiet", "origin"]);
    git(
        b,
        &["checkout", "--quiet", "-b", "hosted/run-1", "origin/main"],
    );
    write(&b.join("src/login.txt"), "fixed elsewhere\n");
    git(b, &["add", "."]);
    git(b, &["commit", "--quiet", "-m", "hosted fix"]);
    git(b, &["push", "--quiet", "origin", "hosted/run-1"]);
    let theirs = git(b, &["rev-parse", "HEAD"]);
    write(
        &hosted,
        &json!({ "state": "done", "result": { "branch": "hosted/run-1" } }).to_string(),
    );
    let out = runner.join().unwrap();
    assert!(
        out.contains("works at https://agents.example/run/1"),
        "{out}"
    );
    assert!(
        out.contains("1200 tokens in, 340 out, cost 0.02 USD"),
        "{out}"
    );
    assert!(out.contains("done (exit 0)"), "{out}");
    assert_eq!(
        git(r.a(), &["rev-parse", BRANCH]),
        theirs,
        "fetched as the role's branch"
    );
    assert_eq!(r.worktrees(), 1, "a hosted agent has no worktree here");
    assert!(
        !r.mux_calls()
            .iter()
            .any(|c| c.get(1).map(String::as_str) == Some("new-session")),
        "nor a session"
    );
    let res = &r.results()[0];
    assert_eq!(res["url"], "https://agents.example/run/1");
    assert_eq!(res["fetched"]["head"], theirs.as_str());
}

#[test]
fn linear_carries_a_question_to_the_issues_owner_and_back() {
    let Some(r) = rig(
        "",
        "",
        "[linear.ask]\nprefix = \"**Agent question**\"\nanswered = \"**Taken**:\"\n",
        json!({ "launch": [
            ["report", "started"], ["report", "blocked", "Which port?"], ["wait", "Port 8080"],
            ["report", "answered", "using 8080"], ["report", "ready"]
        ] }),
    ) else {
        return;
    };
    let toml = r.a().join("ratchet.toml");
    let text = std::fs::read_to_string(&toml).unwrap().replace(
        "[session.role.reviewer]\n",
        "[session.role.reviewer]\nask = \"linear\"\n",
    );
    std::fs::write(&toml, text).unwrap();
    let polls = Arc::new(AtomicUsize::new(0));
    let seen = polls.clone();
    let (linear, log) = common::fake(move |req| {
        let body = req.json().unwrap();
        let q = body["query"].as_str().unwrap_or("");
        let data = if q.contains("AskIssue") {
            json!({ "issue": { "id": "iss-9", "identifier": "ENG-9",
                    "assignee": { "id": "u-dev", "displayName": "dev", "url": "https://linear.app/o/profiles/dev" },
                    "creator": null } })
        } else if q.contains("AskPost") {
            json!({ "commentCreate": { "success": true, "comment": { "id": "c-1" } } })
        } else if q.contains("AskComment") {
            let n = seen.fetch_add(1, Ordering::SeqCst);
            let mut children = vec![
                json!({ "id": "c-0", "body": "**Taken**: an old one", "createdAt": "1", "user": { "id": "u-dev" } }),
            ];
            if n >= 1 {
                children.push(json!({ "id": "c-2", "body": "Port 8080", "createdAt": "2", "user": { "id": "u-dev" } }));
                children.push(json!({ "id": "c-3", "body": "me again", "createdAt": "3", "user": { "id": "u-agent" } }));
            }
            json!({ "comment": { "id": "c-1", "user": { "id": "u-agent" }, "children": { "nodes": children } } })
        } else {
            json!({})
        };
        ratchet_http::Response {
            status: 200,
            body: json!({ "data": data }).to_string(),
        }
    });
    let launcher = common::plugins(common::refusing(), linear)
        .serve("session", Arc::new(ratchet_session::serve));
    // Only the in-process plugin, through the fake, sees these: nothing else may reach Linear.
    let who = r
        .agent
        .with("LINEAR_API_KEY", "not-a-real-key")
        .with("LINEAR_API_URL", "http://127.0.0.1:9/graphql");
    let out = who
        .run_with(
            r.a(),
            &[
                "session",
                "run",
                "--role",
                "reviewer",
                "--action",
                "review",
                "issue=ENG-9",
                "item=review-ENG-9",
            ],
            Box::new(launcher),
        )
        .unwrap();
    assert!(out.contains("asks: Which port? through linear"), "{out}");
    assert!(out.contains("ready and cleaned up"), "{out}");
    let sent: Vec<Json> = common::sent(&log)
        .iter()
        .map(|q| q.json().unwrap())
        .collect();
    let post = sent
        .iter()
        .find(|q| {
            q["query"].as_str().unwrap().contains("AskPost")
                && q["variables"]["input"]["parentId"].is_null()
        })
        .unwrap();
    let body = post["variables"]["input"]["body"].as_str().unwrap();
    assert!(
        body.starts_with("**Agent question** https://linear.app/o/profiles/dev"),
        "{body}"
    );
    assert!(body.contains("Which port?"), "{body}");
    assert_eq!(post["variables"]["input"]["issueId"], "iss-9");
    let reply = sent
        .iter()
        .find(|q| q["variables"]["input"]["parentId"] == "c-1")
        .unwrap();
    assert_eq!(reply["variables"]["input"]["body"], "**Taken**: using 8080");
    assert!(polls.load(Ordering::SeqCst) >= 2);
}

#[test]
fn a_role_with_no_agent_is_a_persons() {
    let Some(r) = rig("", "", "", json!({})) else {
        return;
    };
    let (code, out) = {
        let o = Command::new(bin("ratchet"))
            .args(["session", "run", "--role", "drafter", "--action", "draft"])
            .current_dir(r.a())
            .env_clear()
            .envs(&r.agent.env)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    assert_eq!(code, Some(76), "{out}");
    assert!(
        out.contains("no agent does the drafter role here: a person does it"),
        "{out}"
    );
}

#[test]
fn a_drafter_is_named_like_any_role_and_asked_through_its_agent_plugin() {
    let Some(r) = rig("", "", "", json!({})) else {
        return;
    };
    let toml = r.a().join("ratchet.toml");
    let text = std::fs::read_to_string(&toml).unwrap().replace(
        "[fake-agent]\n",
        "[session.role.drafter]\nagents = [\"fake-agent\"]\n\n[fake-agent]\nask_waits = true\n\
         ask_answer = \"- **C1** (unit test) It starts in a second\\n\\n# Plan\\n\\nCache the index.\"\n",
    );
    std::fs::write(&toml, text).unwrap();
    let issue = r.dir.path().join("issue.md");
    write(
        &issue,
        "# ENG-12: Faster start\n\nIt should start faster.\n",
    );
    let issue = issue.to_string_lossy().into_owned();
    let a = &r.t.dev_a;
    // The agent answers later: the draft waits, and its handle is used the next time.
    let out = a.ok(r.a(), &["intent", "draft", "ENG-12", "--text", &issue]);
    assert!(out.contains("waiting on drafter `fake-agent`"), "{out}");
    let out = a.ok(r.a(), &["intent", "draft", "ENG-12", "--text", &issue]);
    assert!(out.contains("`fake-agent` drafted 1 check(s)"), "{out}");
    let asks = r.calls("ask");
    assert_eq!(asks.len(), 2);
    assert_eq!(asks[0]["params"]["role"], "drafter");
    assert!(asks[0]["params"]["resume"].is_null());
    assert_eq!(asks[1]["params"]["resume"], "fake-handle");
    assert!(
        asks[0]["params"]["input"]
            .as_str()
            .unwrap()
            .contains("Faster start")
    );
}

#[test]
fn a_session_holds_its_gate_resources_and_waits_while_they_are_taken() {
    let gate = bin("ratchet-gate");
    let Some(r) = rig(
        "",
        "",
        "\n[gate.agent]\nslots = 1\nvalues = [\"slot-a\"]\n",
        json!({}),
    ) else {
        return;
    };
    let env_file = r.dir.path().join("env.json");
    r.scenario(json!({ "launch": [
        ["env", env_file.to_string_lossy()], ["report", "started"], ["report", "ready"]
    ] }));
    let toml = r.a().join("ratchet.toml");
    let text = std::fs::read_to_string(&toml)
        .unwrap()
        .replace("[plugins]\n", &format!("[plugins]\ngate = '{gate}'\n"))
        .replace(
            "[session.role.reviewer]\n",
            "[session.role.reviewer]\nresources = [\"agent\"]\n",
        );
    std::fs::write(&toml, text).unwrap();
    // A person's process holds the only slot first.
    let me = std::process::id().to_string();
    let took = r
        .agent
        .ok(r.a(), &["gate", "acquire", "agent", "--pid", &me]);
    let token = took.split_whitespace().next().unwrap().to_string();
    let child = Command::new(bin("ratchet"))
        .args([
            "session",
            "run",
            "--role",
            "reviewer",
            "--action",
            "review",
            "item=gated",
        ])
        .current_dir(r.a())
        .env_clear()
        .envs(&r.agent.env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        r.calls("launch").is_empty(),
        "nothing starts while the slot is taken"
    );
    r.agent.ok(r.a(), &["gate", "release", &token]);
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("waits for agent"), "{text}");
    let env: Json = serde_json::from_str(&std::fs::read_to_string(&env_file).unwrap()).unwrap();
    assert_eq!(env["RATCHET_GATE_AGENT_VALUE"], "slot-a");
    // Released with the pass: the slot is free again.
    let again = r
        .agent
        .ok(r.a(), &["gate", "acquire", "agent", "--pid", &me]);
    let token = again.split_whitespace().next().unwrap().to_string();
    r.agent.ok(r.a(), &["gate", "release", &token]);
}

/// A pause that says stop (`ratchet pause --stop`, `ratchet-ops`) stops a running session where it is:
/// it waits on the gate `ops:pause`, and starts again with its agent's resume once the pause is lifted.
#[test]
fn a_pause_that_stops_defers_a_running_session_until_resumed() {
    let Some(r) = rig(
        "pause_poll = 1\nstop_wait = 5",
        "",
        "",
        json!({
            "launch": [["report", "started"], ["sleep", 30]],
            "resume": [[["report", "started"], ["commit", "src/login.txt", "fixed\n"], ["push"], ["report", "ready"]]]
        }),
    ) else {
        return;
    };
    r.intent(&[]);
    let agent = r.agent.clone();
    let a = r.a().to_path_buf();
    let runner = std::thread::spawn(move || {
        agent.ok(
            &a,
            &["--push", "origin", "work", "run", "--actions", "implement"],
        )
    });
    wait_for("the session to run", 60, || {
        r.sessions()
            .first()
            .filter(|s| s["state"] == "running")
            .cloned()
    });
    let out =
        r.t.dev_a
            .ok(r.a(), &["ops", "pause", "--stop", "a", "drill"]);
    assert!(out.contains("its running sessions stop"), "{out}");
    wait_for("the pause to stop it", 60, || {
        r.sessions()
            .first()
            .filter(|s| s["state"] == "deferred" && s["gate"] == "ops:pause")
            .cloned()
    });
    r.t.dev_a.ok(r.a(), &["ops", "resume"]);
    let out = runner.join().unwrap();
    assert!(
        out.contains("the gate ops:pause is open") && out.contains("done (exit 0)"),
        "{out}"
    );
    assert_eq!(r.calls("resume").len(), 1);
}

#[test]
fn a_session_for_the_person_with_what_they_need_and_their_answers_signed_by_them() {
    let more = "[session.role.person]\nattended = true\nagents = [\"fake-agent\"]\n";
    let Some(r) = rig_with(
        "",
        "",
        more,
        json!({ "launch": [["exit", 0]] }),
        "ready = true\nready_requires = [\"asks\"]\nperson_answers = [\"question\"]",
    ) else {
        return;
    };
    let (a, b) = (r.a(), &r.t.b);
    r.intent(&[]);
    // The agent's proposal, by hand: a branch with a line the question is about.
    git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    write(
        &a.join("src/login.txt"),
        "one\ntwo\nthree\naccept expired tokens\nfive\n",
    );
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", "login"]);
    let out = r.agent.ok(a, &["--push", "origin", "propose"]);
    let p = common::id_after(&out, "proposed ");
    git(a, &["push", "--quiet", "origin", "agent-work"]);
    git(a, &["checkout", "--quiet", "main"]);
    r.t.dev_b.ok(b, &["sync"]);
    let out = r.t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p,
            "--severity",
            "medium",
            "--category",
            "question",
            "--summary",
            "should an expired token still count here?",
            "--path",
            "src/login.txt",
            "--lines",
            "4",
            "--site",
            "src/lib.txt:1",
        ],
    );
    let at = out.find("finding F").unwrap();
    let f = out[at + 8..].split_whitespace().next().unwrap().to_string();
    r.t.dev_b.ok(
        b,
        &[
            "--push", "origin", "review", "done", &p, "--scope", "full", "--asks", &f,
        ],
    );
    r.t.dev_a.ok(a, &["sync"]);

    // The session's agent writes the answers it drafted with its person, then the person closes it.
    r.scenario(json!({ "launch": [
        ["output", { "decisions": [{ "finding": f, "decision": "wontfix", "reason": "they never count",
                                     "rule": "expired tokens never sign anyone in",
                                     "applies_to": ["src/*"] }],
                     "ready": { "note": "answered" } }],
        ["exit", 0],
    ] }));
    // The board offers an Answer button on the line, which the board accepts.
    let board = r.t.dev_a.ok(a, &["board", "data", "--json"]);
    assert!(
        board.contains("\"label\":\"Answer\"") && board.contains(&format!("\"proposal\":\"{p}\"")),
        "{board}"
    );
    assert!(!board.contains("refused"), "{board}");
    let out = r.t.dev_a.ok(a, &["answer", "--open", &p, "--wait"]);
    assert!(out.contains("closed by its person"), "{out}");
    assert!(out.contains("answer --apply"), "{out}");
    // What the session was given: the question, its sites, and the code at each.
    let short = &p;
    let dir = a.join(".git/ratchet/session/answers").join(short);
    let ctx: Json =
        serde_json::from_str(&std::fs::read_to_string(dir.join("context.json")).unwrap()).unwrap();
    let ask = &ctx["asks"][0];
    assert_eq!(ask["name"], f.as_str(), "{ctx}");
    assert_eq!(ask["person"], true, "{ctx}");
    assert_eq!(ask["sites"][0]["path"], "src/login.txt");
    assert!(
        ask["sites"][0]["code"]
            .as_str()
            .unwrap()
            .contains("4  accept expired tokens"),
        "{ctx}"
    );
    assert_eq!(ask["sites"][1]["path"], "src/lib.txt");
    assert!(
        strings(&ctx["waits"]).contains(&"answer".to_string()),
        "{ctx}"
    );
    let md = std::fs::read_to_string(dir.join("context.md")).unwrap();
    assert!(
        md.contains("yours to answer") && md.contains("`src/login.txt:4`"),
        "{md}"
    );
    let calls = r.calls("launch");
    let values = &calls.last().unwrap()["params"]["values"];
    assert!(
        values["context_md"]
            .as_str()
            .unwrap()
            .ends_with("context.md"),
        "{values}"
    );
    assert!(
        values["proposal"].as_str().unwrap().contains(p.as_str()),
        "{values}"
    );
    assert_eq!(values["item"], format!("answer-{p}"), "{values}");
    let prompt = values["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("A person works in this session") && prompt.contains("context.md"),
        "{prompt}"
    );

    // Shown, then signed by the person's own key; the line is ready.
    // The person's shell has the plugins on its PATH, as an install puts them.
    let person =
        r.t.dev_a
            .with("PATH", r.agent.env.get("PATH").map_or("", String::as_str));
    let shown = person.ok(a, &["answer", "--apply", &p]);
    assert!(
        shown.contains(&format!("would sign: ratchet finding decide {f} wontfix")),
        "{shown}"
    );
    assert!(shown.contains("would sign: ratchet ready"), "{shown}");
    let signed = person.ok(a, &["answer", "--apply", &p, "--sign"]);
    assert!(
        signed.contains(&format!("decision on {f}: wontfix")),
        "{signed}"
    );
    assert!(signed.contains(": ready"), "{signed}");
    let q = r.t.dev_a.ok(a, &["review", "queue", "--json"]);
    let items: Json =
        serde_json::from_str(q.lines().find(|l| l.starts_with('[')).unwrap()).unwrap();
    let item = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["short"] == p.as_str())
        .unwrap();
    assert_eq!(item["ready"], true, "{item}");
    let again = person.fails(a, &["answer", "--apply", &p]);
    assert!(again.contains("no answers"), "{again}");
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}
