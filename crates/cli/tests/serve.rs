//! `ratchet serve`: daemons in this process, on loopback, carrying the ledger between clones with no git
//! remote between them; refusing strangers and forged items; finding peers through a stand-in for
//! `tailscale status --json`; syncing the remote; starting work runs in slots; and firing hooks on what
//! peers send, so a binding made on one machine reaches the agent's. The same over iroh
//! (`serve/over_iroh.rs`), on loopback with no relay and no discovery.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

mod common;
#[cfg(feature = "iroh")]
#[path = "serve/over_iroh.rs"]
mod over_iroh;

use cli::serve::peer::Session;
use client::keys::Key;
use common::{Team, Who, git, id_after, write};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A daemon in a thread of this process.
fn start(who: &Who, dir: &Path, args: &[&str]) -> JoinHandle<Result<String, String>> {
    let (who, dir) = (who.clone(), dir.to_path_buf());
    let mut all = vec!["serve".to_string()];
    all.extend(args.iter().map(|s| s.to_string()));
    std::thread::spawn(move || {
        let args: Vec<&str> = all.iter().map(String::as_str).collect();
        who.run(&dir, &args)
    })
}

fn status(who: &Who, dir: &Path) -> Json {
    serde_json::from_str(who.ok(dir, &["serve", "status", "--json"]).trim()).unwrap()
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(40);
    while Instant::now() < until {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("timed out waiting: {what}");
}

/// Waits for a daemon to be up, and returns where it listens.
fn listening(who: &Who, dir: &Path) -> String {
    let mut addr = String::new();
    wait("the daemon to listen", || {
        let s = status(who, dir);
        if s["running"] == true
            && let Some(l) = s["listen"].as_str()
        {
            addr = l.to_string();
            return true;
        }
        false
    });
    addr
}

fn peers(who: &Who, dir: &Path) -> Vec<String> {
    status(who, dir)["peers"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| p["seat"].as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn stop(who: &Who, dir: &Path, h: JoinHandle<Result<String, String>>) -> String {
    who.ok(dir, &["serve", "stop"]);
    h.join().unwrap().unwrap()
}

/// The paths a clone's store holds.
fn paths(dir: &Path) -> BTreeSet<String> {
    git(
        dir,
        &["ls-tree", "-r", "--name-only", "refs/ratchet/events"],
    )
    .lines()
    .map(str::to_string)
    .collect()
}

fn propose_local(t: &Team, who: &Who, file: &str) -> String {
    let a = &t.a;
    git(a, &["checkout", "--quiet", "-B", "work", "main"]);
    write(&a.join(file), "content\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", file]);
    id_after(&who.ok(a, &["propose"]), "proposed ")
}

#[test]
fn two_daemons_carry_events_with_no_remote_between_them() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    let hb = start(
        &t.dev_b,
        b,
        &["--peer", &addr, "--remote", "", "--for", "120"],
    );
    wait("both ends to connect", || {
        peers(&t.dev_a, a) == ["dev/b"] && peers(&t.dev_b, b) == ["dev/a"]
    });
    let remote_before = Team::store_tree(&t.remote);

    // A proposal made in a's clone, kept there: b's daemon has it in moments.
    let p = propose_local(&t, &t.dev_a, "src/one.txt");
    wait("b to hold a's proposal", || paths(a).is_subset(&paths(b)));
    let st = t.dev_b.ok(b, &["status", &p]);
    assert!(st.contains("1 more `approve`"), "{st}");

    // b approves in its clone; a's daemon has the approval back.
    t.dev_b.ok(b, &["approve", &p]);
    wait("a to hold b's approval", || paths(b).is_subset(&paths(a)));
    assert_eq!(paths(a), paths(b));
    // Nothing went through the git remote.
    assert_eq!(Team::store_tree(&t.remote), remote_before);

    let text = status_text(&t.dev_b, b);
    assert!(
        text.contains("serve: running as dev/b") && text.contains("peer dev/a"),
        "{text}"
    );
    assert!(text.contains("remote: none; peers only"), "{text}");
    let out_a = stop(&t.dev_a, a, ha);
    let out_b = stop(&t.dev_b, b, hb);
    assert!(
        out_a.contains("peer dev/b") && out_a.contains("received"),
        "{out_a}"
    );
    assert!(
        out_b.contains("received") && out_b.contains("serve: stopping"),
        "{out_b}"
    );
    assert_eq!(status(&t.dev_a, a)["running"], false);
}

fn status_text(who: &Who, dir: &Path) -> String {
    who.ok(dir, &["serve", "status"])
}

// ---- the protocol by hand

fn blob(dir: &Path, path: &str) -> Vec<u8> {
    let oid = git(dir, &["rev-parse", &format!("refs/ratchet/events:{path}")]);
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["cat-file", "blob", &oid])
        .output()
        .unwrap()
        .stdout
}

/// A TCP relay in front of `to`, keeping every byte it carries either way.
fn relay(to: String) -> (String, Arc<Mutex<Vec<u8>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(s) = s else { continue };
            let Ok(t) = TcpStream::connect(&to) else {
                continue;
            };
            pump(s.try_clone().unwrap(), t.try_clone().unwrap(), kept.clone());
            pump(t, s, kept.clone());
        }
    });
    (addr, seen)
}

fn pump(mut from: TcpStream, mut to: TcpStream, seen: Arc<Mutex<Vec<u8>>>) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            match from.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let _ = to.shutdown(Shutdown::Both);
                    break;
                }
                Ok(n) => {
                    seen.lock().unwrap().extend_from_slice(&buf[..n]);
                    if to.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn strangers_learn_nothing_and_a_relay_reads_nothing() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    let ledger = status(&t.dev_a, a)["ledger"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // A key no seat or share holds is told only `refused`.
    let err = Session::connect(&addr, Key::generate("stranger").unwrap(), &ledger)
        .err()
        .unwrap();
    assert_eq!(err.0, "the peer refused: refused");
    let member = || Key::parse(&t.dev_b.key_text(), "dev-b").unwrap();
    // The ledger's id is the handshake's key: one who doesn't know it can't finish the handshake at all.
    let err = Session::connect(&addr, member(), &"00".repeat(33))
        .err()
        .unwrap();
    assert!(!err.0.contains("refused"), "{}", err.0);

    // b's daemon reaches a's through a relay that keeps every byte: the two connect and sync, and the
    // relay holds nothing it can read.
    let (via, seen) = relay(addr.clone());
    let hb = start(
        &t.dev_b,
        b,
        &["--peer", &via, "--remote", "", "--for", "120"],
    );
    wait("both ends to connect through the relay", || {
        peers(&t.dev_a, a) == ["dev/b"]
    });
    propose_local(&t, &t.dev_a, "src/one.txt");
    wait("b to hold a's proposal", || paths(a).is_subset(&paths(b)));
    let bytes = seen.lock().unwrap().clone();
    assert!(bytes.len() > 1000, "{}", bytes.len());
    for plain in ["events/", "hello", "ed25519:", ledger.as_str()] {
        assert!(
            !contains(&bytes, plain.as_bytes()),
            "the relay read `{plain}`"
        );
    }
    let out = stop(&t.dev_a, a, ha);
    assert!(
        out.contains("refused a connection") && out.contains("not a live member"),
        "{out}"
    );
    stop(&t.dev_b, b, hb);
}

#[test]
fn what_a_member_forges_is_not_kept() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    let ledger = status(&t.dev_a, a)["ledger"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let p = propose_local(&t, &t.dev_a, "src/one.txt");
    t.dev_a.ok(a, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &["approve", &p]);
    let honest: Vec<String> = paths(b).difference(&paths(a)).cloned().collect();
    let event = honest
        .iter()
        .find(|p| p.starts_with("events/"))
        .unwrap()
        .clone();
    let detail = honest
        .iter()
        .find(|p| p.starts_with("details/"))
        .unwrap()
        .clone();
    let held = paths(a)
        .into_iter()
        .find(|p| p.starts_with("events/"))
        .unwrap();

    let mut s = Session::connect(
        &addr,
        Key::parse(&t.dev_b.key_text(), "dev-b").unwrap(),
        &ledger,
    )
    .unwrap();
    assert_eq!(s.recv().unwrap()["op"], "sum");
    let wire = blob(b, &event);
    let (body, _) = kernel::Event::open(&wire).unwrap();
    let unsigned = kernel::Event::seal(&body, &[0u8; 64]);
    let hexed = |b: &[u8]| client::hex::encode(b);
    let forged = vec![
        // The approval's body with a signature that isn't its signer's, at its own path, ahead of it.
        json!({ "path": event, "data": hexed(&unsigned) }),
        // A held event again, at its path in capitals.
        json!({ "path": format!("events/{}", held["events/".len()..].to_uppercase()), "data": hexed(&blob(a, &held)) }),
        // The approval's reason, as other bytes at its path with a space after it.
        json!({ "path": format!("{detail} "), "data": hexed(b"FORGED") }),
        // Bytes whose digest isn't their path's.
        json!({ "path": format!("details/01{}", "ab".repeat(32)), "data": hexed(b"junk") }),
        json!({ "path": "genesis", "data": "00" }),
    ];
    s.send(&json!({ "op": "items", "items": forged })).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let now = paths(a);
    assert!(!now.contains(&event), "the unsigned copy was kept");
    assert!(
        now.iter()
            .all(|p| !p.ends_with(' ') && p.chars().all(|c| !c.is_ascii_uppercase())),
        "{now:?}"
    );
    assert!(!now.iter().any(|p| p.ends_with(&"ab".repeat(32))));
    assert!(t.dev_a.ok(a, &["status", &p]).contains("1 more `approve`"));

    // The honest copies are kept then, though the forged one came first.
    let honest_items: Vec<Json> = honest
        .iter()
        .map(|h| json!({ "path": h, "data": hexed(&blob(b, h)) }))
        .collect();
    s.send(&json!({ "op": "items", "items": honest_items }))
        .unwrap();
    wait("a to keep the honest approval", || {
        honest.iter().all(|h| paths(a).contains(h))
    });
    assert!(!t.dev_a.ok(a, &["status", &p]).contains("1 more `approve`"));
    // The unsigned copy was never taken: its grant is held here, so a precheck refused it (formats §3).
    let out = stop(&t.dev_a, a, ha);
    assert!(!out.contains("refused 1 item(s)"), "{out}");
}

/// Round 1's F4 (A720): a copy of an event under a grant the daemon doesn't hold may be forged, so it never
/// stops the daemon asking another peer for that event.
#[test]
fn a_copy_nobody_can_check_doesnt_stop_the_asking() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    let ledger = status(&t.dev_a, a)["ledger"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let lid = client::hex::parse_digest(&ledger).unwrap();
    // An event under a share nobody here holds, with a signature nobody made.
    let share = kernel::Digest::of("a share not held", b"1");
    let body = kernel::cbor::encode(&client::constitution::fields([
        (0, lid.value()),
        (1, kernel::cbor::Value::Text("note".into())),
        (2, share.value()),
        (3, kernel::cbor::Value::Int(0)),
        (4, kernel::cbor::Value::Null),
        (5, kernel::cbor::Value::Array(vec![])),
        (
            6,
            kernel::cbor::Value::Array(vec![
                kernel::cbor::Value::Int(0),
                kernel::cbor::Value::Text("x".into()),
            ]),
        ),
    ]));
    let id = kernel::Digest::of(kernel::id::EVENT, &body);
    let path = client::store::event_path(&id);
    let forged = kernel::Event::seal(&body, &[7u8; 64]);
    let mut s = Session::connect(
        &addr,
        Key::parse(&t.dev_b.key_text(), "dev-b").unwrap(),
        &ledger,
    )
    .unwrap();
    assert_eq!(s.recv().unwrap()["op"], "sum");
    let hexed = client::hex::encode(&forged);
    s.send(&json!({ "op": "items", "items": [{ "path": path, "data": hexed }] }))
        .unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    // Another peer says it holds the event: the daemon asks for it, though a copy waits.
    s.send(&json!({ "op": "new", "paths": [path] })).unwrap();
    let mut asked = false;
    for _ in 0..20 {
        let m = s.recv().unwrap();
        if m["op"] == "want" {
            asked = m["paths"]
                .as_array()
                .is_some_and(|p| p.iter().any(|x| x == &json!(path)));
            break;
        }
    }
    assert!(
        asked,
        "the daemon didn't ask for an event only a forged copy of waits"
    );
    // Once the merge has run (after items stop coming for a moment), the copy waits in the kernel.
    wait("the copy to wait in the kernel", || {
        status(&t.dev_a, a)["ledger"]["held"] == 1
    });
    stop(&t.dev_a, a, ha);
}

#[test]
fn bytes_before_proving_are_bounded_in_size_and_time() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    // Closed: the read ends, or the socket was reset (on macOS, so far that a timeout can't be set on it).
    let closed = |mut s: TcpStream, within: Duration| {
        let started = Instant::now();
        if s.set_read_timeout(Some(within)).is_err() {
            return started.elapsed();
        }
        let mut buf = [0u8; 64];
        loop {
            match s.read(&mut buf) {
                Ok(0) => return started.elapsed(),
                Ok(_) => {}
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    panic!("still open after {within:?}")
                }
                Err(_) => return started.elapsed(),
            }
        }
    };
    // Megabytes of junk: dropped at the first frame that isn't a handshake.
    let mut s = TcpStream::connect(&addr).unwrap();
    let junk = vec![0x41u8; 1024 * 1024];
    let _ = s.write_all(&junk);
    closed(s, Duration::from_secs(5));
    // Nothing at all: dropped once its time for a first frame is up.
    let s = TcpStream::connect(&addr).unwrap();
    let took = closed(s, Duration::from_secs(15));
    assert!(
        took >= Duration::from_secs(2) && took < Duration::from_secs(8),
        "{took:?}"
    );
    assert_eq!(status(&t.dev_a, a)["running"], true);
    stop(&t.dev_a, a, ha);
}

#[test]
fn a_restarted_peer_is_back_at_once_and_one_clone_runs_one_daemon() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    let err = t.dev_a.fails(a, &["serve", "--remote", "", "--for", "5"]);
    assert!(err.contains("a daemon already serves this clone"), "{err}");
    let hb = start(
        &t.dev_b,
        b,
        &["--peer", &addr, "--remote", "", "--for", "120"],
    );
    wait("both ends to connect", || peers(&t.dev_a, a) == ["dev/b"]);
    stop(&t.dev_b, b, hb);
    let hb = start(
        &t.dev_b,
        b,
        &["--peer", &addr, "--remote", "", "--for", "120"],
    );
    let began = Instant::now();
    wait("b's new run to connect", || {
        peers(&t.dev_b, b) == ["dev/a"] && peers(&t.dev_a, a) == ["dev/b"]
    });
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    stop(&t.dev_b, b, hb);
    stop(&t.dev_a, a, ha);
}

// ---- the tailnet

/// A stand-in for `tailscale`, which prints a tailnet's status; none without Python 3.
fn fake_tailscale(root: &Path) -> Option<PathBuf> {
    let status = json!({
        "Self": { "HostName": "self", "TailscaleIPs": ["127.0.0.1"], "Online": true },
        "Peer": {
            "nodekey:a": { "HostName": "dev-a", "TailscaleIPs": ["127.0.0.1"], "Online": true, "Tags": ["tag:ratchet"] },
            "nodekey:x": { "HostName": "printer", "TailscaleIPs": ["100.64.0.9"], "Online": true }
        }
    });
    let file = root.join("tailnet.json");
    std::fs::write(&file, status.to_string()).unwrap();
    let file = file.to_string_lossy().replace('\\', "/");
    common::python_program(
        root,
        "fake-tailscale",
        &format!("import sys\nsys.stdout.write(open('{file}').read())\n"),
    )
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn peers_are_found_on_the_tailnet_by_tag() {
    let port = free_port();
    let t = Team::new(move |s| {
        format!("{s}\n[serve]\nport = {port}\ndiscover = \"tailscale\"\ntag = \"tag:ratchet\"\n")
    });
    let (a, b) = (&t.a, &t.b);
    let Some(ts) = fake_tailscale(t.root.path()) else {
        eprintln!("no Python 3 here: the tailnet's stand-in needs it");
        return;
    };
    let ts = ts.to_str().unwrap();
    let dev_a = t.dev_a.with("RATCHET_TAILSCALE", ts);
    let dev_b = t.dev_b.with("RATCHET_TAILSCALE", ts);
    let ha = start(
        &dev_a,
        a,
        &["--listen", "tailscale", "--remote", "", "--for", "120"],
    );
    assert_eq!(listening(&dev_a, a), format!("127.0.0.1:{port}"));
    let hb = start(&dev_b, b, &["--remote", "", "--for", "120"]);
    wait("b to find a on the tailnet", || {
        peers(&dev_b, b) == ["dev/a"]
    });
    let s = status(&dev_b, b);
    let dialing: Vec<&str> = s["dialing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["addr"].as_str().unwrap())
        .collect();
    assert!(
        dialing.is_empty(),
        "only the tagged machine is dialed: {dialing:?}"
    );
    // a found only itself, and dials nothing.
    assert!(status(&dev_a, a)["dialing"].as_array().unwrap().is_empty());
    let p = propose_local(&t, &t.dev_a, "src/two.txt");
    wait("b to hold a's proposal", || paths(a).is_subset(&paths(b)));
    assert!(t.dev_b.run(b, &["status", &p]).is_ok());
    stop(&dev_b, b, hb);
    stop(&dev_a, a, ha);
}

#[test]
fn a_tailnet_with_no_filter_is_refused() {
    let t = Team::new(|s| format!("{s}\n[serve]\ndiscover = \"tailscale\"\n"));
    let err = t.dev_a.fails(&t.a, &["serve", "--for", "1"]);
    assert!(err.contains("needs [serve] tag, hosts or users"), "{err}");
}

// ---- the git remote, and work

#[test]
fn the_daemon_syncs_the_remote_every_so_often() {
    let t = Team::new(|s| format!("{s}\n[serve]\nremote_every = 1\n"));
    let a = &t.a;
    let ha = start(&t.dev_a, a, &["--for", "120"]);
    wait("the first sync", || {
        status(&t.dev_a, a)["remote"]["last"].is_u64()
    });
    let p = propose_local(&t, &t.dev_a, "src/three.txt");
    wait("origin to hold a's proposal", || {
        paths(a).is_subset(&paths(&t.remote))
    });
    t.dev_b.ok(&t.b, &["sync"]);
    assert!(t.dev_b.run(&t.b, &["status", &p]).is_ok());
    assert!(status_text(&t.dev_a, a).contains("remote origin: synced"));
    stop(&t.dev_a, a, ha);
}

/// A stand-in for `ratchet` as the daemon's work slots start it: it writes down its start, with its
/// process and arguments, and a second later its end.
const FAKE_RATCHET: &str = "import os, sys, time

def note(line):
    with open('@LOG@', 'a', newline='') as f:
        f.write(line + '\\n')

settle = os.environ.get('RATCHET_WORK_SETTLE', '')
note('start %d settle=%s %s' % (os.getpid(), settle, ' '.join(sys.argv[1:])))
time.sleep(1)
note('end %d' % os.getpid())
";

#[test]
fn work_slots_start_runs_one_at_a_time_per_slot() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let log = t.root.path().join("runs.log");
    let log_s = log.to_string_lossy().replace('\\', "/");
    let Some(script) = common::python_program(
        t.root.path(),
        "fake-ratchet",
        &FAKE_RATCHET.replace("@LOG@", &log_s),
    ) else {
        eprintln!("no Python 3 here: the work slots' stand-in needs it");
        return;
    };
    let who = t.dev_a.with("RATCHET_SELF", script.to_str().unwrap());
    let h = start(
        &who,
        a,
        &[
            "--remote",
            "",
            "--work",
            "review=1",
            "--work-every",
            "1",
            "--for",
            "5",
        ],
    );
    let out = h.join().unwrap().unwrap();
    assert!(out.contains("work review=1"), "{out}");
    let text = std::fs::read_to_string(&log).unwrap();
    let starts = text.lines().filter(|l| l.starts_with("start")).count();
    assert!(starts >= 2, "{text}");
    // One slot: every run ended before the next began.
    let mut open = 0i32;
    for l in text.lines() {
        open += if l.starts_with("start") { 1 } else { -1 };
        assert!((0..=1).contains(&open), "{text}");
    }
    let first = text.lines().next().unwrap();
    assert!(
        first.contains("work run --actions review") && first.contains("-C"),
        "{first}"
    );
    assert!(
        first.contains("settle=3") && !first.contains("--push"),
        "{first}"
    );
    let s = status(&t.dev_a, a);
    assert_eq!(s["work"]["review"]["slots"], 1);
}

// ---- hooks on what peers send

const CHECKS: &str = "# Acceptance checks: ENG-9\n\n\
    - **C1** (unit test) The fix is in the tree, run: `git ls-files --error-unmatch src/fix.txt`\n";

#[test]
fn a_binding_made_on_a_members_machine_reaches_the_agents_by_peers() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\n",
        )
    });
    let (a, b) = (&t.a, &t.b);
    let (agent, agent_key) = t.extra["agent"].clone();
    write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    t.dev_a.ok(
        a,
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
            "It is fixed",
            "--checks",
            checks.to_str().unwrap(),
        ],
    );
    t.dev_b.ok(b, &["sync"]);
    // b's machine binds checks (it holds `oblige`); the agent works in a's clone, which a's daemon serves.
    let hb = start(
        &t.dev_b,
        b,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_b, b);
    let ha = start(
        &t.dev_a,
        a,
        &["--peer", &addr, "--remote", "", "--for", "120"],
    );
    wait("both ends to connect", || peers(&t.dev_b, b) == ["dev/a"]);
    let p = propose_local(&t, &agent, "src/fix.txt");
    wait("the agent's proposal to carry C1", || {
        t.dev_a.ok(a, &["status", &p]).contains("obligation C1")
    });
    let out_b = stop(&t.dev_b, b, hb);
    assert!(out_b.contains("received"), "{out_b}");
    stop(&t.dev_a, a, ha);
}

// ---- a store holding paths that aren't their content's

#[test]
fn a_store_reads_only_paths_that_are_their_contents() {
    use client::store::{GitRefs, Store};
    let t = Team::new(|s| s);
    let a = &t.a;
    let p = propose_local(&t, &t.dev_a, "src/one.txt");
    let store = GitRefs::open(a);
    let head = store.local().unwrap().unwrap();
    let mut listing = store.listing(&head).unwrap();
    let before = client::state::State::load(&store, None).unwrap();
    let (event, oid) = listing
        .iter()
        .find(|(p, _)| p.starts_with("events/"))
        .map(|(p, o)| (p.clone(), o.clone()))
        .unwrap();
    // The same event again under its path in capitals, and other bytes at a held detail's path with a space.
    listing.insert(
        format!("events/{}", event["events/".len()..].to_uppercase()),
        oid,
    );
    let detail = listing
        .keys()
        .find(|p| p.starts_with("details/"))
        .cloned()
        .expect("a detail to forge");
    listing.insert(format!("{detail} "), store.put(b"FORGED").unwrap());
    let new = store
        .commit(&listing, std::slice::from_ref(&head), "forged paths")
        .unwrap();
    store.advance(&new, Some(&head)).unwrap();
    let after = client::state::State::load(&store, None).unwrap();
    assert_eq!(after.events.len(), before.events.len());
    assert_eq!(after.details, before.details);
    assert!(
        after
            .unadmitted
            .iter()
            .any(|(_, why)| why == "not at its own path")
    );
    assert!(t.dev_a.run(a, &["status", &p]).is_ok());
}

#[test]
fn idle_strangers_dont_keep_a_daemon_from_its_own_dials() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let b_addr = format!("127.0.0.1:{}", free_port());
    // a dials b, which isn't up yet, and listens for strangers.
    let ha = start(
        &t.dev_a,
        a,
        &[
            "--listen",
            "127.0.0.1:0",
            "--peer",
            &b_addr,
            "--remote",
            "",
            "--for",
            "120",
        ],
    );
    let a_addr = listening(&t.dev_a, a);
    // Strangers keep forty connections that say nothing open at a, opening them again as a drops them.
    let flooding = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let f = flooding.clone();
    let flood = std::thread::spawn(move || {
        while f.load(std::sync::atomic::Ordering::Relaxed) {
            let idle: Vec<TcpStream> = (0..40)
                .filter_map(|_| TcpStream::connect(&a_addr).ok())
                .collect();
            std::thread::sleep(Duration::from_millis(500));
            drop(idle);
        }
    });
    std::thread::sleep(Duration::from_millis(500));
    let hb = start(
        &t.dev_b,
        b,
        &["--listen", &b_addr, "--remote", "", "--for", "120"],
    );
    wait("a's own dial to reach b through the flood", || {
        peers(&t.dev_a, a) == ["dev/b"]
    });
    flooding.store(false, std::sync::atomic::Ordering::Relaxed);
    flood.join().unwrap();
    assert!(
        status(&t.dev_a, a)["refused"]["turned_away"]
            .as_u64()
            .unwrap()
            > 0
    );
    stop(&t.dev_a, a, ha);
    stop(&t.dev_b, b, hb);
}

#[test]
fn a_second_machine_on_one_key_is_dialed_again_after_it_restarts() {
    let t = Team::new(|s| s);
    let (a, b, c) = (&t.a, &t.b, &t.c);
    // dev/a's key serves two clones, as on two machines; b dials both and doesn't listen.
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let a_addr = listening(&t.dev_a, a);
    let c_port = free_port();
    let c_addr = format!("127.0.0.1:{c_port}");
    let hc = start(
        &t.dev_a,
        c,
        &["--listen", &c_addr, "--remote", "", "--for", "120"],
    );
    listening(&t.dev_a, c);
    let peers_arg = format!("{a_addr},{c_addr}");
    let dev_b = t.dev_b.with("RATCHET_SERVE_PEERS", &peers_arg);
    let hb = start(&dev_b, b, &["--remote", "", "--for", "120"]);
    wait("b to reach both", || peers(&dev_b, b).len() == 2);
    stop(&t.dev_a, c, hc);
    wait("b to see c go", || peers(&dev_b, b).len() == 1);
    let hc = start(
        &t.dev_a,
        c,
        &["--listen", &c_addr, "--remote", "", "--for", "120"],
    );
    wait("b to reach c's new run", || peers(&dev_b, b).len() == 2);
    stop(&dev_b, b, hb);
    stop(&t.dev_a, c, hc);
    stop(&t.dev_a, a, ha);
}

/// An event's wire bytes, of a kind the kernel doesn't know, signed by a key.
fn note(
    key: &Key,
    lid: &kernel::Digest,
    under: &kernel::Digest,
    seq: i64,
    prev: Option<kernel::Digest>,
    seen: Option<kernel::Digest>,
) -> (kernel::Digest, Vec<u8>) {
    use kernel::cbor::Value;
    let body = kernel::cbor::encode(&client::constitution::fields([
        (0, lid.value()),
        (1, Value::Text("note".into())),
        (2, under.value()),
        (3, Value::Int(seq)),
        (4, prev.map_or(Value::Null, |p| p.value())),
        (
            5,
            Value::Array(seen.into_iter().map(|d| d.value()).collect()),
        ),
        (
            6,
            Value::Array(vec![Value::Int(0), Value::Text("x".into())]),
        ),
    ]));
    let id = kernel::Digest::of(kernel::id::EVENT, &body);
    (id, kernel::Event::seal(&body, &key.sign(&body)))
}

/// Round 3's F1 (A726 through the daemon): a peer's reply to a catch-up comes in messages of about 1 MiB, in
/// path order, so each message is a random slice of each chain. The daemon merges once the reply has come, as
/// one batch, so no event in it waits and the seat's share never fills: two chains of 1,500, each event naming
/// the other's latest, all kept without asking again.
#[test]
fn a_catch_up_in_many_messages_is_one_batch() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "400"],
    );
    let addr = listening(&t.dev_a, a);
    let ledger = status(&t.dev_a, a)["ledger"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let lid = client::hex::parse_digest(&ledger).unwrap();
    let genesis = kernel::Genesis::read(&blob(a, "genesis")).unwrap();
    let key_a = Key::parse(&t.dev_a.key_text(), "a").unwrap();
    let key_b = Key::parse(&t.dev_b.key_text(), "b").unwrap();
    let seat = |k: &Key| {
        genesis
            .seats()
            .into_iter()
            .find(|(name, _)| genesis.seat(name).map(|s| s.key) == k.public().ok())
            .unwrap()
            .1
    };
    let (sa, sb) = (seat(&key_a), seat(&key_b));
    let mut items: Vec<(String, Vec<u8>)> = Vec::new();
    let (mut la, mut lb): (Option<kernel::Digest>, Option<kernel::Digest>) = (None, None);
    for i in 0..1_500 {
        // Each on a chain of its own from 0: a second chain beside any the seat has is still events.
        let (ia, wa) = note(&key_a, &lid, &sa, i, la, lb);
        la = Some(ia);
        items.push((client::store::event_path(&ia), wa));
        let (ib, wb) = note(&key_b, &lid, &sb, i, lb, la);
        lb = Some(ib);
        items.push((client::store::event_path(&ib), wb));
    }
    items.sort();
    let mut s = Session::connect(
        &addr,
        Key::parse(&t.dev_b.key_text(), "dev-b").unwrap(),
        &ledger,
    )
    .unwrap();
    assert_eq!(s.recv().unwrap()["op"], "sum");
    // As `give` sends them: in path order, a moment apart; in messages of 256 KiB of hex, smaller than its
    // 1 MiB, so the reply comes in more slices.
    let mut message: Vec<Json> = Vec::new();
    let mut size = 0usize;
    let mut messages = 0;
    for (path, wire) in &items {
        let data = client::hex::encode(wire);
        size += data.len();
        message.push(json!({ "path": path, "data": data }));
        if size > 256 * 1024 {
            s.send(&json!({ "op": "items", "items": std::mem::take(&mut message) }))
                .unwrap();
            messages += 1;
            size = 0;
            std::thread::sleep(Duration::from_millis(400));
        }
    }
    s.send(&json!({ "op": "items", "items": message })).unwrap();
    assert!(messages >= 4, "{messages} messages");
    let wanted: BTreeSet<String> = items.iter().map(|(p, _)| p.clone()).collect();
    // Keeping 3,000 items writes 3,000 objects to the store one at a time, which takes a while.
    let until = Instant::now() + Duration::from_secs(200);
    while !wanted.is_subset(&paths(a)) {
        assert!(
            Instant::now() < until,
            "not every event of the reply was kept"
        );
        std::thread::sleep(Duration::from_secs(1));
    }
    let st = status(&t.dev_a, a);
    assert_eq!(st["ledger"]["held"], 0, "nothing waited: {st}");
    stop(&t.dev_a, a, ha);
}

/// Round 3's F3 (A735): details nothing names, nearly a seat's whole room to be tried, then the member's
/// honest approval and its reason. The merge drops the details, so the approval is taken and kept.
#[test]
fn details_nothing_names_hold_no_room() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "180"],
    );
    let addr = listening(&t.dev_a, a);
    let ledger = status(&t.dev_a, a)["ledger"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let p = propose_local(&t, &t.dev_a, "src/one.txt");
    t.dev_a.ok(a, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &["approve", &p]);
    let honest: Vec<String> = paths(b).difference(&paths(a)).cloned().collect();
    assert!(honest.iter().any(|p| p.starts_with("events/")));
    let mut s = Session::connect(
        &addr,
        Key::parse(&t.dev_b.key_text(), "dev-b").unwrap(),
        &ledger,
    )
    .unwrap();
    assert_eq!(s.recv().unwrap()["op"], "sum");
    // 64 MiB less 100 bytes of details nothing names, each a valid detail at its own path.
    let mut left = (64usize << 20) - 100;
    let mut k = 0u8;
    while left > 0 {
        let n = left.min(7_000_000);
        let mut bytes = vec![b'x'; n];
        bytes[0] = k;
        k += 1;
        let d = kernel::Digest::of(client::constitution::QUESTION, &bytes);
        let path = client::store::detail_path(&d);
        s.send(&json!({ "op": "items", "items": [{ "path": path, "data": client::hex::encode(&bytes) }] }))
            .unwrap();
        left -= n;
    }
    // A merge after the details have all come drops them.
    std::thread::sleep(Duration::from_millis(4000));
    let items: Vec<Json> = honest
        .iter()
        .map(|h| json!({ "path": h, "data": client::hex::encode(&blob(b, h)) }))
        .collect();
    s.send(&json!({ "op": "items", "items": items })).unwrap();
    wait("the honest approval and its reason kept", || {
        let now = paths(a);
        honest.iter().all(|h| now.contains(h))
    });
    stop(&t.dev_a, a, ha);
}

// ---- comparing large stores, and one key on two machines

#[test]
fn peers_that_differ_by_a_few_paths_exchange_kilobytes_not_their_lists() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    common::ledger::grow(a, &[&t.dev_a, &t.dev_b], 5000);
    t.dev_a.ok(a, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    assert_eq!(paths(a), paths(b));
    // Each clone then holds a few events the other doesn't, before either daemon starts.
    common::ledger::grow(a, &[&t.dev_a], 2);
    common::ledger::grow(b, &[&t.dev_b], 3);
    let held = paths(a).len();
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    let hb = start(
        &t.dev_b,
        b,
        &["--peer", &addr, "--remote", "", "--for", "120"],
    );
    wait("the two to hold the same paths", || {
        paths(a) == paths(b) && paths(a).len() == held + 3
    });
    // What comparing took, as each end counted it, once their statuses catch up.
    let compared = |who: &Who, dir: &Path| -> (u64, u64) {
        let s = status(who, dir);
        let p = &s["peers"][0]["bytes"];
        (
            p["compare_sent"].as_u64().unwrap(),
            p["compare_received"].as_u64().unwrap(),
        )
    };
    std::thread::sleep(Duration::from_millis(2500));
    let (sent, received) = compared(&t.dev_b, b);
    let (a_sent, a_received) = compared(&t.dev_a, a);
    assert_eq!((sent, received), (a_received, a_sent));
    // One whole list of the paths: what each end sent before.
    let list: u64 = paths(a).iter().map(|p| p.len() as u64 + 3).sum();
    assert!(list > 350_000, "{list}");
    eprintln!("comparing took {sent} + {received} bytes, against {list} for one list");
    assert!(
        sent + received < 40 * 1024,
        "comparing took {sent} + {received} bytes, against {list} for one list"
    );
    let text = status_text(&t.dev_b, b);
    assert!(
        text.contains("peer dev/a") && text.contains("received"),
        "{text}"
    );
    stop(&t.dev_b, b, hb);
    stop(&t.dev_a, a, ha);
}

#[test]
fn a_machine_that_meets_its_own_key_elsewhere_warns_once() {
    let t = Team::new(|s| s);
    let (a, c) = (&t.a, &t.c);
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let addr = listening(&t.dev_a, a);
    let hc = start(
        &t.dev_a,
        c,
        &["--peer", &addr, "--remote", "", "--for", "120"],
    );
    wait("the two runs on one key to connect", || {
        peers(&t.dev_a, a).len() == 1 && peers(&t.dev_a, c).len() == 1
    });
    for dir in [a, c] {
        let text = status_text(&t.dev_a, dir);
        assert!(
            text.contains("warning: ") && text.contains("own key") && text.contains("gap 4"),
            "{text}"
        );
        let warnings = status(&t.dev_a, dir)["warnings"].as_array().unwrap().len();
        assert_eq!(warnings, 1);
    }
    let out = stop(&t.dev_a, c, hc);
    let warned = out.matches("two machines signing with one key").count();
    assert_eq!(warned, 1, "{out}");
    stop(&t.dev_a, a, ha);
}
