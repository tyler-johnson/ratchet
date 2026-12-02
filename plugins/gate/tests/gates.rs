//! Gates and leases through the library a runner calls, on a state directory in a temp dir, with
//! stand-in commands that are shell scripts there: slots taken, values assigned, deferral with why, a
//! dead holder's slot reclaimed, a time-limited hold, the conditions (a command, memory, a pool kept
//! free), and a lease brought up once, shared, used, brought down when idle with its cleanup told the
//! slot's name, and brought down again when its `up` fails.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

use ratchet_gate::slots::{self, Taken, Who};
use ratchet_gate::{Config, lease};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

struct Setup {
    dir: tempfile::TempDir,
}

impl Setup {
    fn new() -> Setup {
        Setup {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn env(&self) -> BTreeMap<String, String> {
        let mut e = BTreeMap::new();
        e.insert("PATH".into(), std::env::var("PATH").unwrap_or_default());
        e.insert(
            "RATCHET_GATE_DIR".into(),
            self.path().join("state").display().to_string(),
        );
        e.insert(
            "RATCHET_GATE_FILE".into(),
            self.path().join("local.toml").display().to_string(),
        );
        e.insert("LOG".into(), self.log().display().to_string());
        e
    }

    fn log(&self) -> PathBuf {
        self.path().join("log")
    }

    fn logged(&self) -> String {
        std::fs::read_to_string(self.log()).unwrap_or_default()
    }

    /// A script in the temp dir, run as a command.
    fn script(&self, name: &str, body: &str) -> String {
        let p = self.path().join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.display().to_string()
    }

    fn config(&self, section: Json) -> Config {
        Config::load(&section, &self.env(), self.path()).unwrap()
    }
}

fn names(n: &[&str]) -> Vec<String> {
    n.iter().map(|s| s.to_string()).collect()
}

fn held(t: Taken) -> slots::Guard {
    match t {
        Taken::Held(g) => g,
        Taken::Deferred(why) => panic!("deferred: {why:?}"),
    }
}

fn deferred(t: Taken) -> Vec<String> {
    match t {
        Taken::Held(g) => panic!("held {:?}", g.holds()),
        Taken::Deferred(why) => why,
    }
}

#[test]
fn slots_are_taken_with_their_values_and_deferred_when_full() {
    let s = Setup::new();
    let cfg = s.config(json!({ "browser": { "slots": 2, "base": 9222 } }));
    let b = names(&["browser"]);
    let one = held(slots::try_take(&cfg, &b, &Who::me("one")).unwrap());
    let two = held(slots::try_take(&cfg, &b, &Who::me("two")).unwrap());
    assert_eq!(one.holds()[0].value, "9222");
    assert_eq!(two.holds()[0].value, "9223");
    assert!(
        one.env()
            .contains(&("RATCHET_GATE_BROWSER_VALUE".into(), "9222".into()))
    );
    assert!(
        one.env()
            .contains(&("RATCHET_GATE_VALUE".into(), "9222".into()))
    );
    let why = deferred(slots::try_take(&cfg, &b, &Who::me("three")).unwrap());
    assert!(
        why[0].contains("all 2 of `browser` are held: one, two"),
        "{why:?}"
    );
    let st = slots::status(&cfg).unwrap();
    assert_eq!(st["resources"][0]["free"], 0);
    drop(one);
    let three = held(slots::try_take(&cfg, &b, &Who::me("three")).unwrap());
    assert_eq!(
        three.holds()[0].value,
        "9222",
        "the slot let go is taken again"
    );
    // Waiting: the take looks again until the slot is free, or gives up.
    let started = std::time::Instant::now();
    let why = deferred(
        slots::take(
            &cfg,
            &b,
            &Who::me("four"),
            Duration::from_millis(300),
            &mut |_| {},
        )
        .unwrap(),
    );
    assert!(started.elapsed() >= Duration::from_millis(300), "it waited");
    assert!(!why.is_empty());
    // A lease isn't taken as a gate.
    let cfg2 = s.config(json!({ "stack": { "up": ["true"] } }));
    assert!(
        slots::try_take(&cfg2, &names(&["stack"]), &Who::me("x"))
            .err()
            .unwrap()
            .0
            .contains("is a lease")
    );
}

#[test]
fn a_dead_holder_or_one_past_its_time_is_reclaimed_and_a_token_releases() {
    let s = Setup::new();
    let cfg = s.config(json!({ "browser": { "slots": 1 } }));
    let b = names(&["browser"]);
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    let who = Who {
        label: "a session".into(),
        pid: child.id(),
        ttl: None,
    };
    let kept = held(slots::try_take(&cfg, &b, &who).unwrap()).keep();
    assert_eq!(kept.len(), 1);
    assert!(!deferred(slots::try_take(&cfg, &b, &Who::me("x")).unwrap()).is_empty());
    child.kill().unwrap();
    child.wait().unwrap();
    let st = slots::status(&cfg).unwrap();
    let reclaimed = st["resources"][0]["reclaimed"][0].as_str().unwrap();
    assert!(
        reclaimed.contains("reclaimed from a session") && reclaimed.contains("is gone"),
        "{reclaimed}"
    );
    // A hold until a time, by a process that lives on: free once its time is up.
    let who = Who {
        label: "a script".into(),
        pid: std::process::id(),
        ttl: Some(0),
    };
    let _ = held(slots::try_take(&cfg, &b, &who).unwrap()).keep();
    let again = held(slots::try_take(&cfg, &b, &Who::me("y")).unwrap());
    let token = again.holds()[0].token.clone();
    let _ = again.keep();
    assert!(slots::release(&cfg, &token).unwrap());
    assert!(!slots::release(&cfg, &token).unwrap(), "released once");
    assert_eq!(slots::free(&cfg, cfg.resource("browser").unwrap()), 1);
}

#[test]
fn conditions_hold_a_gate_closed_with_why() {
    let s = Setup::new();
    let flag = s.path().join("display-up");
    let ready = s.script("ready", &format!("test -f {}", flag.display()));
    let used = s.path().join("used");
    let memory = s.script("memory", &format!("cat {}", used.display()));
    std::fs::write(&used, "91%\n").unwrap();
    let cfg = s.config(json!({
        "browser": { "slots": 2, "when": [ready], "memory": { "max_percent": 85, "command": [memory] }, "keep_free": 1 },
        "stack": { "slots": 1 },
        "agent": { "slots": 3, "keep_free": { "stack": 1 } },
    }));
    let b = names(&["browser"]);
    let why = deferred(slots::try_take(&cfg, &b, &Who::me("x")).unwrap());
    assert!(
        why[0].contains("memory use is 91%, above browser's 85%"),
        "{why:?}"
    );
    std::fs::write(&used, "40\n").unwrap();
    let why = deferred(slots::try_take(&cfg, &b, &Who::me("x")).unwrap());
    assert!(
        why[0].contains("ready") && why[0].contains("exited 1"),
        "{why:?}"
    );
    std::fs::write(&flag, "").unwrap();
    let one = held(slots::try_take(&cfg, &b, &Who::me("one")).unwrap());
    // One of two taken; the other is kept free for a person.
    let why = deferred(slots::try_take(&cfg, &b, &Who::me("two")).unwrap());
    assert!(
        why[0].contains("keeps 1 of `browser` free, and 0 would be"),
        "{why:?}"
    );
    drop(one);
    // Another pool kept free: `agent` opens only while a `stack` slot is free.
    let st = held(slots::try_take(&cfg, &names(&["stack"]), &Who::me("s")).unwrap());
    let why = deferred(slots::try_take(&cfg, &names(&["agent"]), &Who::me("a")).unwrap());
    assert!(why[0].contains("keeps 1 of `stack` free"), "{why:?}");
    drop(st);
    let _a = held(slots::try_take(&cfg, &names(&["agent"]), &Who::me("a")).unwrap());
    // Two resources at once: all, or none held.
    let both = held(slots::try_take(&cfg, &names(&["stack", "browser"]), &Who::me("b")).unwrap());
    assert_eq!(both.holds().len(), 2);
    assert!(
        both.env()
            .iter()
            .any(|(k, _)| k == "RATCHET_GATE_STACK_VALUE")
    );
    let why =
        deferred(slots::try_take(&cfg, &names(&["browser", "stack"]), &Who::me("c")).unwrap());
    assert!(!why.is_empty());
    assert_eq!(
        slots::free(&cfg, cfg.resource("browser").unwrap()),
        1,
        "none kept of a take deferred"
    );
}

#[test]
fn the_local_file_changes_a_machine_s_counts() {
    let s = Setup::new();
    std::fs::write(s.path().join("local.toml"), "[gate.browser]\nslots = 3\n").unwrap();
    let cfg = s.config(json!({ "browser": { "slots": 1 } }));
    assert_eq!(cfg.resource("browser").unwrap().slots(), 3);
}

#[test]
fn a_lease_comes_up_once_is_shared_and_comes_down_idle_with_its_cleanup() {
    let s = Setup::new();
    let stack = s.script(
        "stack",
        "echo \"$1 $RATCHET_LEASE_SLOT $RATCHET_LEASE_INDEX\" >> \"$LOG\"",
    );
    let cfg = s.config(json!({ "stack": {
        "values": ["alpha", "beta"],
        "up": [stack, "up"], "ready": [stack, "ready"], "down": [stack, "down"],
        "cleanup": [[stack, "cleanup"]], "idle": 1,
    } }));
    let opts = lease::UpOpts {
        label: "test".into(),
        new: false,
        wait: Duration::ZERO,
        dir: s.path().display().to_string(),
    };
    let lease::Upped::Up { hold, reused } = lease::up(&cfg, "stack", &opts, &mut |_| {}).unwrap()
    else {
        panic!("deferred")
    };
    assert!(!reused);
    assert_eq!(hold.value, "alpha");
    assert_eq!(s.logged(), "up alpha 1\nready alpha 1\n");
    let lease::Upped::Up {
        hold: again,
        reused,
    } = lease::up(&cfg, "stack", &opts, &mut |_| {}).unwrap()
    else {
        panic!("deferred")
    };
    assert!(
        reused && again.value == "alpha",
        "shared, not brought up twice"
    );
    assert_eq!(s.logged().matches("up alpha").count(), 1);
    // In use, it isn't idle, and isn't brought down without --force.
    let using = lease::using(&cfg, &hold).unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    assert!(lease::reap(&cfg, &mut |_| {}).unwrap().is_empty());
    assert!(lease::down(&cfg, "stack", None, false, false, &mut |_| {}).is_err());
    drop(using);
    std::thread::sleep(Duration::from_millis(1100));
    let reaped = lease::reap(&cfg, &mut |_| {}).unwrap();
    assert!(
        reaped[0].contains("stack alpha brought down: unused for"),
        "{reaped:?}"
    );
    assert!(
        s.logged().ends_with("down alpha 1\ncleanup alpha 1\n"),
        "{}",
        s.logged()
    );
    let st = slots::status(&cfg).unwrap();
    assert_eq!(st["resources"][0]["free"], 2);
}

#[test]
fn a_lease_whose_up_fails_comes_down_and_a_new_one_takes_the_next_slot() {
    let s = Setup::new();
    let fail = s.path().join("fail");
    let stack = s.script(
        "stack",
        &format!(
            "echo \"$1 $RATCHET_LEASE_SLOT\" >> \"$LOG\"\nif [ \"$1\" = up ] && [ -f {} ]; then exit 4; fi",
            fail.display()
        ),
    );
    let cfg = s.config(json!({ "stack": {
        "values": ["alpha", "beta"], "up": [stack, "up"], "down": [stack, "down"],
    } }));
    let mut opts = lease::UpOpts {
        label: "test".into(),
        new: false,
        wait: Duration::ZERO,
        dir: String::new(),
    };
    std::fs::write(&fail, "").unwrap();
    let err = lease::up(&cfg, "stack", &opts, &mut |_| {})
        .err()
        .unwrap()
        .0;
    assert!(
        err.contains("didn't come up")
            && err.contains("exited 4")
            && err.contains("brought down again"),
        "{err}"
    );
    assert_eq!(s.logged(), "up alpha\ndown alpha\n");
    std::fs::remove_file(&fail).unwrap();
    let lease::Upped::Up { hold, .. } = lease::up(&cfg, "stack", &opts, &mut |_| {}).unwrap()
    else {
        panic!()
    };
    assert_eq!(hold.value, "alpha");
    opts.new = true;
    let lease::Upped::Up { hold, .. } = lease::up(&cfg, "stack", &opts, &mut |_| {}).unwrap()
    else {
        panic!()
    };
    assert_eq!(hold.value, "beta", "--new brings up the next slot");
    let lease::Upped::Deferred(why) = lease::up(&cfg, "stack", &opts, &mut |_| {}).unwrap() else {
        panic!()
    };
    assert!(why[0].contains("all 2 of `stack`"), "{why:?}");
    let down = lease::down(&cfg, "stack", Some("beta"), false, false, &mut |_| {}).unwrap();
    assert_eq!(down, vec!["stack beta brought down"]);
    let down = lease::down(&cfg, "stack", None, false, true, &mut |_| {}).unwrap();
    assert!(down[0].contains("forgotten"), "{down:?}");
}
