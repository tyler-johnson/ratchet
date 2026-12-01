//! `ratchet mux`, through the `ratchet` binary as `[work.run]` starts it. tmux, Rex and Herdr are fakes
//! (`fake_mux.py`) that record every call and run a session's command as a process of its own, so no test
//! opens a session in a person's real multiplexer; one test uses a real tmux, on a server and socket
//! directory of its own, killed at the end. Covered: the exact arguments each backend gets, the command's
//! status passed on (0, 3, a signal), a person closing the session told apart, `ratchet work run`
//! through `mux run`, refused labels, a foreign session never closed, kept sessions, worktrees, and how
//! the backend is chosen.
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

use common::{Team, Who, python, write};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const FAKE: &str = include_str!("fake_mux.py");

struct Fakes {
    log: PathBuf,
    state: PathBuf,
    bin: BTreeMap<&'static str, PathBuf>,
}

fn fakes(root: &Path, py: &str) -> Fakes {
    use std::os::unix::fs::PermissionsExt;
    let dir = root.join("fakes");
    let (log, state) = (dir.join("calls.jsonl"), dir.join("state"));
    let mut bin = BTreeMap::new();
    for kind in ["tmux", "rex", "herdr"] {
        let path = dir.join(kind);
        write(
            &path,
            &format!(
                "#!/usr/bin/env {py}\nKIND = {kind:?}\nSTATE = {:?}\nLOG = {:?}\n{FAKE}",
                state.to_string_lossy(),
                log.to_string_lossy()
            ),
        );
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        bin.insert(kind, path);
    }
    Fakes { log, state, bin }
}

/// The same environment, for calls the test makes as a person: not recorded.
fn as_person(who: &Who) -> Who {
    who.with("FAKE_MUX_QUIET", "1")
}

/// Every call the plugin made of a fake, as `[kind, args...]`.
fn calls(f: &Fakes) -> Vec<Vec<String>> {
    std::fs::read_to_string(&f.log)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn sessions(f: &Fakes) -> Vec<Json> {
    std::fs::read_to_string(f.state.join("sessions.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Json>(&t).ok())
        .and_then(|j| j["sessions"].as_array().cloned())
        .unwrap_or_default()
}

fn session(f: &Fakes, label: &str) -> Json {
    sessions(f)
        .into_iter()
        .rfind(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no fake session {label}: {:?}", sessions(f)))
}

/// The directory `ratchet` and its plugins are built in, first on the `PATH`.
fn path_with_binaries(env: &BTreeMap<String, String>) -> String {
    let bin = common::binary("ratchet");
    let dir = bin.parent().unwrap().to_string_lossy().into_owned();
    format!("{dir}:{}", env.get("PATH").cloned().unwrap_or_default())
}

/// Someone whose `ratchet mux` finds the fakes.
fn with_fakes(who: &Who, f: &Fakes) -> Who {
    let mut w = who.clone();
    let path = path_with_binaries(&w.env);
    w.env.insert("PATH".into(), path);
    for (kind, bin) in &f.bin {
        w.env.insert(
            format!("RATCHET_MUX_{}", kind.to_uppercase()),
            bin.to_string_lossy().into_owned(),
        );
    }
    w
}

fn ratchet(who: &Who, dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(common::binary("ratchet"));
    c.args(args)
        .current_dir(dir)
        .env_clear()
        .envs(&who.env)
        .stdin(Stdio::null());
    c
}

/// Runs `ratchet` and gives its status and what it printed.
fn mux(who: &Who, dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = ratchet(who, dir, args).output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn finish(mut child: Child) -> (i32, String, String) {
    let start = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let out = child.wait_with_output().unwrap();
            panic!(
                "mux run didn't end: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_string()).collect()
}

/// The call of `kind` whose arguments start with `prefix`, the last one.
fn call(f: &Fakes, kind: &str, prefix: &[&str]) -> Vec<String> {
    calls(f)
        .into_iter()
        .rfind(|c| c[0] == kind && c[1..].starts_with(&strs(prefix)))
        .unwrap_or_else(|| panic!("no {kind} {prefix:?} in {:?}", calls(f)))
}

#[test]
fn each_backend_runs_the_command_and_passes_its_status_on() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the mux fakes need it");
        return;
    };
    let t = Team::new(|s| s);
    let f = fakes(t.root.path(), &py);
    let me = with_fakes(&t.dev_a, &f);
    for kind in ["tmux", "rex", "herdr"] {
        for (label, script, want, says) in [
            ("ok", "exit 0", 0, "exited with 0".to_string()),
            (
                "three",
                "echo some output; exit 3",
                3,
                "exited with 3".to_string(),
            ),
            (
                "signal",
                "kill -TERM $$",
                143,
                "killed by signal 15 (exit 143)".to_string(),
            ),
        ] {
            let label = format!("{label}-{kind}");
            let (code, out, err) = mux(
                &me,
                &t.a,
                &[
                    "mux",
                    "run",
                    "--backend",
                    kind,
                    "--label",
                    &label,
                    "--",
                    "sh",
                    "-c",
                    script,
                ],
            );
            assert_eq!(code, want, "{kind} {label}: {out}{err}");
            assert!(out.contains(&format!("mux: {label}: {says}")), "{out}{err}");
            assert!(out.contains(&format!("{label} runs in {kind}")), "{out}");
            // Closed after, by the ids the backend gave.
            let s = session(&f, &label);
            assert_eq!(s["open"], false, "{s}");
            let (id, pane) = (s["id"].as_str().unwrap(), s["pane"].as_str().unwrap());
            let opened = match kind {
                "tmux" => call(&f, "tmux", &["new-session", "-d", "-s", &label]),
                "rex" => call(&f, "rex", &["new", &label]),
                _ => call(&f, "herdr", &["workspace", "create"]),
            };
            let run_file = |a: &str| a.ends_with(&format!("ratchet/mux/{label}.run"));
            let exe = |a: &str| a.ends_with("/ratchet-mux");
            match kind {
                "tmux" => {
                    assert_eq!(
                        opened[1..6],
                        strs(&["new-session", "-d", "-s", &label, "-c"])
                    );
                    assert!(opened[6].ends_with("/a"), "{opened:?}");
                    assert_eq!(
                        opened[7..11],
                        strs(&["-P", "-F", "#{session_id} #{pane_id} #{session_name}", "--"])
                    );
                    assert!(exe(&opened[11]) && opened[12] == "--child" && run_file(&opened[13]));
                    assert_eq!(
                        opened[14..],
                        strs(&[";", "set-option", "-w", "remain-on-exit", "on"])
                    );
                    // Closed by its id, once that id still has the label.
                    assert_eq!(
                        call(&f, "tmux", &["display-message", "-p", "-t", id]),
                        strs(&["tmux", "display-message", "-p", "-t", id, "#{session_name}"])
                    );
                    assert_eq!(
                        call(&f, "tmux", &["kill-session"]),
                        strs(&["tmux", "kill-session", "-t", id])
                    );
                    assert!(pane.starts_with('%'));
                }
                "rex" => {
                    assert_eq!(opened[1..4], strs(&["new", &label, "-c"]));
                    assert_eq!(
                        opened[5..10],
                        strs(&["--keep-open", "--window", &label, "--json", "--"])
                    );
                    assert!(exe(&opened[10]) && opened[11] == "--child" && run_file(&opened[12]));
                    assert_eq!(opened.len(), 13, "{opened:?}");
                    // Killed by its full id, never a label.
                    assert_eq!(call(&f, "rex", &["kill"]), strs(&["rex", "kill", id]));
                    assert!(id.starts_with("session:") && pane.starts_with("block:"));
                }
                _ => {
                    assert_eq!(opened[1..4], strs(&["workspace", "create", "--cwd"]));
                    assert_eq!(opened[5..], strs(&["--label", &label, "--no-focus"]));
                    let typed = call(&f, "herdr", &["pane", "run", pane]);
                    let line = &typed[4];
                    assert!(
                        line.starts_with(" '/") && line.contains("/ratchet-mux' '--child' '"),
                        "{line}"
                    );
                    assert!(
                        line.ends_with(&format!("ratchet/mux/{label}.run'")),
                        "{line}"
                    );
                    assert_eq!(
                        call(&f, "herdr", &["workspace", "close"]),
                        strs(&["herdr", "workspace", "close", id])
                    );
                }
            }
        }
    }
    // Nothing is left behind: no records, no run files with the environment in them.
    let state = common::git(&t.a, &["rev-parse", "--git-common-dir"]);
    let dir = t.a.join(state).join("ratchet/mux");
    let left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(left.is_empty(), "{left:?}");
    let (code, out, _) = mux(&me, &t.a, &["mux", "list"]);
    assert_eq!(code, 0);
    assert!(out.contains("no sessions"), "{out}");
}

#[test]
fn a_person_closing_the_session_is_told_apart_from_an_exit() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the mux fakes need it");
        return;
    };
    let t = Team::new(|s| s);
    let f = fakes(t.root.path(), &py);
    let me = with_fakes(&t.dev_a, &f);
    let person = as_person(&me);
    for kind in ["tmux", "rex", "herdr"] {
        let label = format!("closed-{kind}");
        let child = ratchet(
            &me,
            &t.a,
            &[
                "mux",
                "run",
                "--backend",
                kind,
                "--label",
                &label,
                "--",
                "sleep",
                "30",
            ],
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
        wait_for(&format!("{label} to start"), || {
            sessions(&f)
                .iter()
                .any(|s| s["label"] == label.as_str() && s["pgid"].is_i64())
        });
        let s = session(&f, &label);
        let id = s["id"].as_str().unwrap().to_string();
        let pane = s["pane"].as_str().unwrap().to_string();
        // How each looks at the running command: tmux's pane, Rex's terminal (then `rex wait` on it),
        // Herdr's workspace.
        let probe = match kind {
            "tmux" => strs(&[
                "tmux",
                "display-message",
                "-p",
                "-t",
                &pane,
                "#{pane_dead} #{pane_dead_status} #{pane_dead_signal}",
            ]),
            "rex" => strs(&["rex", "block", "call", "process", "-s", &id, "-b", &pane]),
            _ => strs(&["herdr", "workspace", "get", &id]),
        };
        wait_for(&format!("{kind} to be looked at"), || {
            calls(&f).contains(&probe)
        });
        if kind == "rex" {
            let wait = strs(&["rex", "wait", &pane, "-s", &id]);
            wait_for("rex wait", || calls(&f).contains(&wait));
        }
        let close: Vec<&str> = match kind {
            "tmux" => vec!["kill-session", "-t", &id],
            "rex" => vec!["kill", &id],
            _ => vec!["workspace", "close", &id],
        };
        let st = Command::new(&f.bin[kind])
            .args(&close)
            .env_clear()
            .envs(&person.env)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(st.success());
        let (code, out, err) = finish(child);
        assert_eq!(code, i32::from(ratchet_mux::CLOSED), "{out}{err}");
        assert!(
            out.contains(&format!(
                "mux: {label}: the {} was closed before its command ended (exit 129)",
                if kind == "herdr" {
                    "workspace"
                } else {
                    "session"
                }
            )),
            "{out}{err}"
        );
        // It doesn't close what's already gone.
        let closes = calls(&f)
            .into_iter()
            .filter(|c| {
                c.contains(&id)
                    && (c.contains(&"kill".to_string())
                        || c.contains(&"kill-session".to_string())
                        || c.contains(&"close".to_string()))
            })
            .count();
        assert_eq!(closes, 0, "{:?}", calls(&f));
    }
}

#[test]
fn labels_are_checked_and_foreign_sessions_never_touched() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the mux fakes need it");
        return;
    };
    let t = Team::new(|s| s + "\n[mux]\nbackend = \"rex\"\nkeep_failed = true\n");
    let f = fakes(t.root.path(), &py);
    let me = with_fakes(&t.dev_a, &f);

    for bad in ["bad label", "-rf", "a;b", "$(id)"] {
        let (code, out, err) = mux(&me, &t.a, &["mux", "run", "--label", bad, "--", "true"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("must be 1 to 100 letters"), "{err}");
    }
    assert!(calls(&f).is_empty(), "{:?}", calls(&f));

    // A session someone else opened with the label.
    let person = as_person(&me);
    let st = Command::new(&f.bin["rex"])
        .args([
            "new",
            "theirs",
            "-c",
            "/",
            "--keep-open",
            "--json",
            "--",
            "true",
        ])
        .env_clear()
        .envs(&person.env)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success());
    let (code, _, err) = mux(
        &me,
        &t.a,
        &["mux", "run", "--label", "theirs", "--", "true"],
    );
    assert_eq!(code, 1);
    assert!(err.contains("ratchet-mux didn't start it"), "{err}");
    let (code, _, err) = mux(&me, &t.a, &["mux", "close", "theirs"]);
    assert_eq!(code, 1);
    assert!(err.contains("started no session called theirs"), "{err}");
    let (code, _, err) = mux(&me, &t.a, &["mux", "attach", "theirs"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(session(&f, "theirs")["open"], true);
    assert!(
        !calls(&f).iter().any(|c| c[1] == "kill" || c[1] == "new"),
        "{:?}",
        calls(&f)
    );

    // [mux] keep_failed: a success is closed, a failure kept for a person, under its label, until
    // it's closed.
    let (code, out, _) = mux(&me, &t.a, &["mux", "run", "--label", "fine", "--", "true"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(session(&f, "fine")["open"], false);
    let (code, out, err) = mux(
        &me,
        &t.a,
        &["mux", "run", "--label", "broke", "--", "sh", "-c", "exit 4"],
    );
    assert_eq!(code, 4, "{out}{err}");
    assert!(out.contains("kept broke for a look"), "{out}");
    let s = session(&f, "broke");
    assert_eq!(s["open"], true);
    let (id, block) = (
        s["id"].as_str().unwrap().to_string(),
        s["pane"].as_str().unwrap().to_string(),
    );
    let (_, out, _) = mux(&me, &t.a, &["mux", "list"]);
    assert!(
        out.lines()
            .any(|l| l.starts_with("broke ") && l.contains(" kept ") && l.contains("exit 4")),
        "{out}"
    );
    let (_, out, _) = mux(&me, &t.a, &["mux", "list", "--json"]);
    let rows: Json = serde_json::from_str(out.lines().next().unwrap()).unwrap();
    assert_eq!(rows[0]["label"], "broke");
    assert_eq!(rows[0]["state"], "kept");
    assert_eq!(rows[0]["id"], id.as_str());
    let (code, _, err) = mux(&me, &t.a, &["mux", "run", "--label", "broke", "--", "true"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("broke is open, kept from an earlier run"),
        "{err}"
    );
    let (code, out, _) = mux(&me, &t.a, &["mux", "attach", "broke"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        call(&f, "rex", &["focus"]),
        strs(&["rex", "focus", &block, "-s", &id])
    );
    let (code, out, _) = mux(&me, &t.a, &["mux", "attach", "broke", "--print"]);
    assert_eq!(code, 0);
    assert!(out.contains(&format!("rex focus {block} -s {id}")), "{out}");
    let (code, out, _) = mux(&me, &t.a, &["mux", "close", "broke"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("closed broke"), "{out}");
    assert_eq!(call(&f, "rex", &["kill"]), strs(&["rex", "kill", &id]));
    assert_eq!(session(&f, "broke")["open"], false);
    let (_, out, _) = mux(&me, &t.a, &["mux", "list"]);
    assert!(out.contains("no sessions"), "{out}");
    // The foreign session is still open, and was never killed.
    assert_eq!(session(&f, "theirs")["open"], true);
    let theirs = session(&f, "theirs")["id"].as_str().unwrap().to_string();
    assert!(
        !calls(&f).iter().any(|c| c.contains(&theirs)),
        "{:?}",
        calls(&f)
    );
}

#[test]
fn a_worktree_for_a_revision_is_made_and_removed_after() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the mux fakes need it");
        return;
    };
    let t = Team::new(|s| s);
    let f = fakes(t.root.path(), &py);
    let me = with_fakes(&t.dev_a, &f);
    let out_file = t.root.path().join("where.txt");
    let o = out_file.to_string_lossy().into_owned();
    let script = format!("pwd > '{o}' && test -f README.md && test -d src");
    let (code, out, err) = mux(
        &me,
        &t.a,
        &[
            "mux",
            "run",
            "--backend",
            "tmux",
            "--label",
            "wt-one",
            "--worktree",
            "main",
            "--",
            "sh",
            "-c",
            &script,
        ],
    );
    assert_eq!(code, 0, "{out}{err}");
    let ran_in = std::fs::read_to_string(&out_file).unwrap();
    assert!(
        ran_in.trim().ends_with("ratchet/mux/worktrees/wt-one"),
        "{ran_in}"
    );
    assert!(!Path::new(ran_in.trim()).exists(), "removed after");
    let list = common::git(&t.a, &["worktree", "list"]);
    assert!(!list.contains("wt-one"), "{list}");

    // --cwd is inside the worktree; kept, the worktree stays with the session until it's closed.
    let (code, out, err) = mux(
        &me,
        &t.a,
        &[
            "mux",
            "run",
            "--backend",
            "herdr",
            "--label",
            "wt-two",
            "--worktree",
            "HEAD",
            "--cwd",
            "src",
            "--keep",
            "--",
            "sh",
            "-c",
            &format!("pwd > '{o}'"),
        ],
    );
    assert_eq!(code, 0, "{out}{err}");
    let ran_in = std::fs::read_to_string(&out_file).unwrap();
    assert!(
        ran_in.trim().ends_with("ratchet/mux/worktrees/wt-two/src"),
        "{ran_in}"
    );
    let wt = Path::new(ran_in.trim()).parent().unwrap().to_path_buf();
    assert!(wt.is_dir());
    assert!(common::git(&t.a, &["worktree", "list"]).contains("wt-two"));
    let (code, out, _) = mux(&me, &t.a, &["mux", "close", "wt-two"]);
    assert_eq!(code, 0, "{out}");
    assert!(!wt.exists(), "removed with the session");
    assert!(!common::git(&t.a, &["worktree", "list"]).contains("wt-two"));

    // A revision that isn't one, or isn't safe to hand git, opens nothing.
    for rev in ["no-such-branch", "--orphan=x"] {
        let (code, _, err) = mux(
            &me,
            &t.a,
            &[
                "mux",
                "run",
                "--backend",
                "tmux",
                "--label",
                "wt-bad",
                "--worktree",
                rev,
                "--",
                "true",
            ],
        );
        assert_eq!(code, 1, "{err}");
    }
    assert!(!sessions(&f).iter().any(|s| s["label"] == "wt-bad"));
}

#[test]
fn a_session_that_never_starts_its_command_fails_and_is_closed() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the mux fakes need it");
        return;
    };
    let t = Team::new(|s| s + "\n[mux]\nstart_within = 2\n");
    let f = fakes(t.root.path(), &py);
    let me = with_fakes(&t.dev_a, &f).with("FAKE_MUX_DEAF", "1");
    let (code, out, err) = mux(
        &me,
        &t.a,
        &[
            "mux",
            "run",
            "--backend",
            "herdr",
            "--label",
            "deaf",
            "--",
            "true",
        ],
    );
    assert_eq!(code, 127, "{out}{err}");
    assert!(
        out.contains("mux: deaf: the workspace didn't start its command within 2 s (exit 127)"),
        "{out}"
    );
    let s = session(&f, "deaf");
    assert_eq!(s["open"], false, "closed: {s}");
    let state = common::git(&t.a, &["rev-parse", "--git-common-dir"]);
    let dir = t.a.join(state).join("ratchet/mux");
    assert!(
        std::fs::read_dir(&dir).unwrap().next().is_none(),
        "no run file with the environment left behind"
    );
}

#[test]
fn the_backend_comes_from_the_flag_the_configuration_or_the_environment() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the mux fakes need it");
        return;
    };
    let t = Team::new(|s| s);
    let f = fakes(t.root.path(), &py);
    let me = with_fakes(&t.dev_a, &f);
    for (n, vars, want) in [
        (1, vec![("HERDR_ENV", "1"), ("TMUX", "/t,1,0")], "herdr"),
        (
            2,
            vec![("REX_SERVER", "unix:///fake"), ("TMUX", "/t,1,0")],
            "rex",
        ),
        (3, vec![("REX_BLOCK", "block:x")], "rex"),
        (4, vec![("TMUX", "/t,1,0")], "tmux"),
        (
            5,
            vec![("RATCHET_MUX_BACKEND", "tmux"), ("HERDR_ENV", "1")],
            "tmux",
        ),
        // Nothing to go by, and tmux installed: tmux.
        (6, vec![], "tmux"),
    ] {
        let mut who = me.clone();
        for (k, v) in vars {
            who.env.insert(k.into(), v.into());
        }
        let label = format!("pick-{n}");
        let (code, out, err) = mux(&who, &t.a, &["mux", "run", "--label", &label, "--", "true"]);
        assert_eq!(code, 0, "{n}: {out}{err}");
        assert!(out.contains(&format!("runs in {want}")), "{n}: {out}");
    }
    let mut none = me.clone();
    none.env
        .insert("RATCHET_MUX_TMUX".into(), "/no/such/tmux".into());
    let (code, _, err) = mux(&none, &t.a, &["mux", "run", "--label", "x", "--", "true"]);
    assert_eq!(code, 1);
    assert!(err.contains("no multiplexer"), "{err}");
    let (code, _, err) = mux(
        &me,
        &t.a,
        &[
            "mux",
            "run",
            "--backend",
            "screen",
            "--label",
            "x",
            "--",
            "true",
        ],
    );
    assert_eq!(code, 1);
    assert!(err.contains("no backend `screen`"), "{err}");
}

#[test]
fn work_run_runs_the_items_command_through_mux_run() {
    let Some(py) = python() else {
        eprintln!("no Python 3 here: the mux fakes need it");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let code_file = dir.path().join("code");
    write(&code_file, "3");
    let saw = dir.path().join("saw.txt");
    let (cf, sw) = (
        code_file.to_string_lossy().into_owned(),
        saw.to_string_lossy().into_owned(),
    );
    let script =
        format!("printf '%s %s' \"$RATCHET_WORK_CLAIM\" \"$PWD\" > '{sw}'; exit $(cat '{cf}')");
    // In this process the work plugin starts its command with the test's own environment, so the fake
    // and the plugin are named in ratchet.toml, where nothing else can reach a real Rex.
    let f = fakes(dir.path(), &py);
    let rex = f.bin["rex"].to_string_lossy().into_owned();
    let ratchet = common::binary("ratchet").to_string_lossy().into_owned();
    let plugin = common::binary("ratchet-mux").to_string_lossy().into_owned();
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            &format!(
                "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\nmux = '{plugin}'\n"
            ),
        ) + &format!(
            "\n[mux]\nbackend = \"rex\"\nrex = '{rex}'\n\n[work.run]\nimplement = ['{ratchet}', '-C', '@A@', \
             'mux', 'run', '--label', 'implement-{{issue}}', '--', 'sh', '-c', '''{script}''']\n"
        )
    });
    // The clone's path is known only now; [work.run] is read on every run.
    let toml = t.a.join("ratchet.toml");
    let text = std::fs::read_to_string(&toml)
        .unwrap()
        .replace("@A@", &t.a.to_string_lossy());
    std::fs::write(&toml, text).unwrap();
    let (agent, agent_key) = t.extra["agent"].clone();
    let agent = agent.with("RATCHET_MACHINE", "agent-box");
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &agent_key,
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
        ],
    );
    let out = agent.ok(
        &t.a,
        &["--push", "origin", "work", "run", "--actions", "implement"],
    );
    assert!(out.contains("failed (exit 3)"), "{out}");
    let (claim, cwd) = std::fs::read_to_string(&saw)
        .unwrap()
        .split_once(' ')
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap();
    assert!(!claim.is_empty(), "the command has the claim: {claim}");
    assert!(cwd.ends_with("/a"), "{cwd}");
    let opened = call(&f, "rex", &["new", "implement-ENG-9"]);
    assert_eq!(opened[3], "-c");
    // Failed once; it may be taken again, and this time the command succeeds.
    write(&code_file, "0");
    let out = agent.ok(
        &t.a,
        &["--push", "origin", "work", "run", "--actions", "implement"],
    );
    assert!(out.contains("done (exit 0)"), "{out}");
    let list = agent.ok(&t.a, &["work", "list"]);
    assert!(list.contains("failed") && list.contains("done"), "{list}");
}

/// A tmux server of the test's own: a socket name and directory nobody else uses, killed at the end.
struct PrivateTmux {
    socket: String,
    env: BTreeMap<String, String>,
}

impl PrivateTmux {
    fn tmux(&self, args: &[&str]) -> std::process::Output {
        Command::new("tmux")
            .arg("-L")
            .arg(&self.socket)
            .args(args)
            .env_clear()
            .envs(&self.env)
            .output()
            .unwrap()
    }
}

impl Drop for PrivateTmux {
    fn drop(&mut self) {
        let _ = self.tmux(&["kill-server"]);
    }
}

#[test]
fn a_real_tmux_on_a_private_socket() {
    let has_tmux = Command::new("tmux")
        .arg("-V")
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_tmux {
        eprintln!("no tmux here: skipping the real tmux test");
        return;
    }
    let t = Team::new(|s| s);
    // A socket's path has to be short: under /tmp, not the system's temp directory.
    let short = tempfile::Builder::new()
        .prefix("rmux")
        .tempdir_in("/tmp")
        .unwrap();
    let home = short.path().to_path_buf();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let mut me = t.dev_a.clone();
    let path = path_with_binaries(&me.env);
    me.env.insert("PATH".into(), path);
    for (k, v) in [
        ("HOME", home.to_string_lossy().into_owned()),
        ("TMUX_TMPDIR", home.to_string_lossy().into_owned()),
        (
            "RATCHET_MUX_TMUX_SOCKET",
            format!("ratchet-test-{}-{nanos}", std::process::id()),
        ),
    ] {
        me.env.insert(k.into(), v);
    }
    me.env.remove("TMUX");
    let server = PrivateTmux {
        socket: me.env["RATCHET_MUX_TMUX_SOCKET"].clone(),
        env: me.env.clone(),
    };
    let (code, out, err) = mux(
        &me,
        &t.a,
        &[
            "mux",
            "run",
            "--backend",
            "tmux",
            "--label",
            "real-three",
            "--",
            "sh",
            "-c",
            "echo hello; exit 3",
        ],
    );
    assert_eq!(code, 3, "{out}{err}");
    assert!(out.contains("mux: real-three: exited with 3"), "{out}");
    assert!(
        !server
            .tmux(&["has-session", "-t", "=real-three"])
            .status
            .success()
    );

    // A person kills the session while the command runs.
    let child = ratchet(
        &me,
        &t.a,
        &[
            "mux",
            "run",
            "--backend",
            "tmux",
            "--label",
            "real-gone",
            "--",
            "sleep",
            "30",
        ],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
    wait_for("the real session", || {
        server
            .tmux(&["has-session", "-t", "=real-gone"])
            .status
            .success()
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        server
            .tmux(&["kill-session", "-t", "=real-gone"])
            .status
            .success()
    );
    let (code, out, err) = finish(child);
    assert_eq!(code, 129, "{out}{err}");
    assert!(out.contains("closed before its command ended"), "{out}");

    // Kept, the dead pane shows what ran until it's closed.
    let (code, out, err) = mux(
        &me,
        &t.a,
        &[
            "mux",
            "run",
            "--backend",
            "tmux",
            "--label",
            "real-kept",
            "--keep",
            "--",
            "sh",
            "-c",
            "echo visible; exit 0",
        ],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("tmux -L ratchet-test-"), "{out}");
    let shown = server.tmux(&["capture-pane", "-p", "-S", "-", "-t", "=real-kept:"]);
    assert!(
        String::from_utf8_lossy(&shown.stdout).contains("visible"),
        "{}",
        String::from_utf8_lossy(&shown.stdout)
    );
    let (_, out, _) = mux(&me, &t.a, &["mux", "list"]);
    assert!(out.contains("real-kept") && out.contains("kept"), "{out}");
    let (code, out, _) = mux(&me, &t.a, &["mux", "close", "real-kept"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        !server
            .tmux(&["has-session", "-t", "=real-kept"])
            .status
            .success()
    );
    drop(server);
}
