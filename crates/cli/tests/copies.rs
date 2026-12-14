//! Two copies of one event over git. A member who can push writes, at an event's path, its body with a
//! signature its signer didn't make, ground so its content id sorts below the honest copy's; or drops
//! events; or replaces a detail. Every clone that syncs keeps the copy that proves itself, whatever order
//! the stores meet in, and puts it back on the remote. A clone that only ever saw the forged copy is healed
//! by a peer's daemon.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use client::store::{GitRefs, Listing, Pushed, Store};
use common::{Team, Who, git, id_after, write};
use serde_json::Value as Json;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

fn listing(dir: &Path) -> Listing {
    let s = GitRefs::open(dir);
    s.listing(&s.local().unwrap().unwrap()).unwrap()
}

fn remote_listing(t: &Team) -> Listing {
    let s = GitRefs::open(&t.remote);
    let head = git(&t.remote, &["rev-parse", "refs/ratchet/events"]);
    s.listing(&head).unwrap()
}

fn blob(dir: &Path, oid: &str) -> Vec<u8> {
    GitRefs::open(dir)
        .read(&[oid.to_string()])
        .unwrap()
        .remove(0)
}

/// The content id git gives bytes.
fn oid_of(dir: &Path, bytes: &[u8]) -> String {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    String::from_utf8(child.wait_with_output().unwrap().stdout)
        .unwrap()
        .trim()
        .to_string()
}

/// The event's body with a signature its signer didn't make, ground until its content id sorts below
/// `below`.
fn forge(dir: &Path, wire: &[u8], below: &str) -> Vec<u8> {
    let (body, _) = kernel::Event::open(wire).unwrap();
    for i in 0..=255u8 {
        let forged = kernel::Event::seal(&body, &[i; 64]);
        if oid_of(dir, &forged).as_str() < below {
            return forged;
        }
    }
    panic!("no forged copy sorts below {below}");
}

/// What a member who can push does: a later version of the remote's events, with `edit` made to it.
fn push_edited(dir: &Path, edit: impl FnOnce(&GitRefs, &mut Listing)) -> String {
    let s = GitRefs::open(dir);
    let head = s.local().unwrap().unwrap();
    let mut l = s.listing(&head).unwrap();
    edit(&s, &mut l);
    let c = s
        .commit(&l, std::slice::from_ref(&head), "a member's edit")
        .unwrap();
    assert!(matches!(s.push("origin", &c, &[]).unwrap(), Pushed::Done));
    c
}

/// A proposal by dev/a, synced to the remote, and the path of its event.
fn proposal(t: &Team, who: &Who, file: &str) -> (String, String) {
    let a = &t.a;
    git(a, &["checkout", "--quiet", "-B", "work", "main"]);
    write(&a.join(file), "content\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", file]);
    let p = id_after(&who.ok(a, &["--push", "origin", "propose"]), "proposed ");
    git(a, &["push", "--quiet", "--force", "origin", "work"]);
    let path = listing(a)
        .keys()
        .find(|k| {
            k.strip_prefix("events/01")
                .is_some_and(|h| h.starts_with(&p))
        })
        .unwrap()
        .clone();
    (p, path)
}

#[test]
fn a_forged_copy_pushed_over_an_honest_one_is_put_right_by_the_next_sync() {
    let t = Team::new(|s| s);
    let (b, c) = (&t.b, &t.c);
    let (p, path) = proposal(&t, &t.dev_a, "src/one.txt");
    t.dev_b.ok(b, &["sync"]);
    t.ci.ok(c, &["sync"]);
    let honest = listing(c)[&path].clone();
    // dev/b pushes a later version holding a forged copy, ground to sort below the honest one.
    let forged = forge(b, &blob(b, &honest), &honest);
    push_edited(b, |s, l| {
        l.insert(path.clone(), s.put(&forged).unwrap());
    });
    assert_ne!(
        remote_listing(&t)[&path],
        honest,
        "the forged copy reached the remote"
    );
    // CI's clone, at the version the forgery was made on top of, syncs: it keeps the honest copy, and
    // puts it back on the remote.
    t.ci.ok(c, &["sync"]);
    assert_eq!(listing(c)[&path], honest);
    assert_eq!(remote_listing(&t)[&path], honest);
    assert!(t.ci.ok(c, &["status", &p]).contains(": closed"));
    // dev/b's own clone, which never held the forged copy locally, syncs and agrees.
    t.dev_b.ok(b, &["sync"]);
    assert_eq!(listing(b)[&path], honest);
    assert_eq!(Team::store_tree(b), Team::store_tree(c));
}

#[test]
fn an_agents_event_is_judged_by_its_shares_key() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\n",
        )
    });
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (agent, agent_key) = t.extra["agent"].clone();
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
            "x",
        ],
    );
    let (p, path) = proposal(&t, &agent, "src/fix.txt");
    t.dev_b.ok(b, &["sync"]);
    t.ci.ok(c, &["sync"]);
    let honest = listing(c)[&path].clone();
    let forged = forge(b, &blob(b, &honest), &honest);
    push_edited(b, |s, l| {
        l.insert(path.clone(), s.put(&forged).unwrap());
    });
    t.ci.ok(c, &["sync"]);
    assert_eq!(listing(c)[&path], honest);
    assert_eq!(remote_listing(&t)[&path], honest);
    assert!(t.ci.run(c, &["status", &p]).is_ok());
}

#[test]
fn events_a_pushed_version_dropped_come_back() {
    let t = Team::new(|s| s);
    let (b, c) = (&t.b, &t.c);
    let (p, path) = proposal(&t, &t.dev_a, "src/one.txt");
    t.dev_b.ok(b, &["sync"]);
    t.ci.ok(c, &["sync"]);
    let all = listing(c);
    let dropped: Vec<String> = all
        .keys()
        .filter(|k| k.starts_with("events/"))
        .take(3)
        .cloned()
        .chain([path.clone()])
        .collect();
    push_edited(b, |_, l| {
        for d in &dropped {
            l.remove(d);
        }
    });
    assert!(!remote_listing(&t).contains_key(&path));
    t.ci.ok(c, &["sync"]);
    assert_eq!(listing(c), all);
    assert_eq!(remote_listing(&t), all);
    assert!(t.ci.run(c, &["status", &p]).is_ok());
}

#[test]
fn a_forged_detail_doesnt_replace_the_real_one() {
    let t = Team::new(|s| s);
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (p, _) = proposal(&t, &t.dev_a, "src/one.txt");
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(
        b,
        &["--push", "origin", "approve", &p, "-m", "the honest reason"],
    );
    t.ci.ok(c, &["sync"]);
    let detail = listing(c)
        .keys()
        .find(|k| k.starts_with("details/"))
        .unwrap()
        .clone();
    let honest = listing(c)[&detail].clone();
    // Other bytes, ground to sort below the honest ones.
    let fake = (0..10_000)
        .map(|i| format!("not the reason {i}").into_bytes())
        .find(|f| oid_of(a, f) < honest)
        .unwrap();
    push_edited(b, |s, l| {
        l.insert(detail.clone(), s.put(&fake).unwrap());
    });
    t.ci.ok(c, &["sync"]);
    assert_eq!(listing(c)[&detail], honest);
    assert_eq!(remote_listing(&t)[&detail], honest);
}

#[test]
fn joins_in_any_order_keep_the_honest_copy_and_two_forgeries_keep_the_lower() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let (_, path) = proposal(&t, &t.dev_a, "src/one.txt");
    let s = GitRefs::open(a);
    let base = listing(a);
    let honest = base[&path].clone();
    let wire = blob(a, &honest);
    let f1 = forge(a, &wire, &honest);
    let (body, _) = kernel::Event::open(&wire).unwrap();
    let f2 = (0..=255u8)
        .map(|i| kernel::Event::seal(&body, &[i; 64]))
        .find(|f| *f != f1)
        .unwrap();
    // Three versions with no history between them, one copy each.
    let version = |bytes: &[u8]| {
        let mut l = base.clone();
        l.insert(path.clone(), s.put(bytes).unwrap());
        s.commit(&l, &[], "a copy").unwrap()
    };
    let (x, y, z) = (version(&wire), version(&f1), version(&f2));
    let j = |p: &str, q: &str| s.join(Some(p), Some(q)).unwrap().unwrap();
    let tree = |c: &str| git(a, &["rev-parse", &format!("{c}^{{tree}}")]);
    let orders = [
        j(&j(&x, &y), &z),
        j(&x, &j(&y, &z)),
        j(&j(&z, &y), &x),
        j(&j(&y, &x), &z),
        j(&z, &j(&x, &y)),
    ];
    for o in &orders {
        assert_eq!(tree(o), tree(&orders[0]));
        assert_eq!(s.listing(o).unwrap()[&path], honest);
    }
    // With no honest copy, the lower of the two forged ones, either way.
    let (oy, oz) = (oid_of(a, &f1), oid_of(a, &f2));
    let low = if oy < oz { oy } else { oz };
    assert_eq!(s.listing(&j(&y, &z)).unwrap()[&path], low);
    assert_eq!(s.listing(&j(&z, &y)).unwrap()[&path], low);
}

// ---- a clone that only ever saw the forged copy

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

#[test]
fn a_clone_that_only_saw_the_forged_copy_is_put_right_by_a_peer() {
    let t = Team::new(|s| s);
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (p, path) = proposal(&t, &t.dev_a, "src/one.txt");
    let honest = listing(a)[&path].clone();
    t.dev_b.ok(b, &["sync"]);
    let forged = forge(b, &blob(b, &honest), &honest);
    push_edited(b, |s, l| {
        l.insert(path.clone(), s.put(&forged).unwrap());
    });
    // CI's clone hadn't synced since before the proposal: all it ever sees is the forged copy.
    t.ci.ok(c, &["sync"]);
    assert_ne!(listing(c)[&path], honest);
    assert!(t.ci.run(c, &["status", &p]).is_err());
    // a's daemon, holding the honest copy, and CI's, with no remote between them.
    let ha = start(
        &t.dev_a,
        a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", "120"],
    );
    let mut addr = String::new();
    wait("a to listen", || {
        let s = status(&t.dev_a, a);
        addr = s["listen"].as_str().unwrap_or("").to_string();
        s["running"] == true && !addr.is_empty()
    });
    let hc = start(&t.ci, c, &["--peer", &addr, "--remote", "", "--for", "120"]);
    wait("CI's clone to hold the honest copy", || {
        listing(c)[&path] == honest
    });
    assert!(t.ci.run(c, &["status", &p]).is_ok());
    t.ci.ok(c, &["serve", "stop"]);
    hc.join().unwrap().unwrap();
    t.dev_a.ok(a, &["serve", "stop"]);
    ha.join().unwrap().unwrap();
    // Its next sync puts the honest copy back on the remote too.
    t.ci.ok(c, &["sync"]);
    assert_eq!(remote_listing(&t)[&path], honest);
}
