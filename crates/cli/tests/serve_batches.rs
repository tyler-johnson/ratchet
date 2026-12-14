//! `ratchet serve`: what peers send, batched by connection (round 4's attacks on the daemon, kept as tests). A
//! reply is merged alone, on its own connection's quiet time, whatever another peer sends meanwhile; a message
//! that brings nothing holds no merge back; a detail is kept back only while a copy whose signature was checked
//! names it by its body; one account's forged copies leave room for the honest one; a reply gives events
//! before details and never a message past the limit.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use cli::serve::peer::Session;
use client::keys::Key;
use client::store::{GitRefs, Store};
use common::{Team, Who, git, id_after, write};
use kernel::cbor::Value;
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

fn start(who: &Who, dir: &Path, args: &[&str]) -> JoinHandle<Result<String, String>> {
    let (who, dir) = (who.clone(), dir.to_path_buf());
    let mut all = vec!["serve".to_string()];
    all.extend(args.iter().map(|s| (*s).to_string()));
    std::thread::spawn(move || {
        let args: Vec<&str> = all.iter().map(String::as_str).collect();
        who.run(&dir, &args)
    })
}

fn status(who: &Who, dir: &Path) -> Json {
    serde_json::from_str(who.ok(dir, &["serve", "status", "--json"]).trim()).unwrap()
}

/// Seconds until `done`, if within `secs`.
fn wait_for(secs: u64, mut done: impl FnMut() -> bool) -> Option<f64> {
    let t = Instant::now();
    let until = t + Duration::from_secs(secs);
    while Instant::now() < until {
        if done() {
            return Some(t.elapsed().as_secs_f64());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

fn paths(dir: &Path) -> BTreeSet<String> {
    git(
        dir,
        &["ls-tree", "-r", "--name-only", "refs/ratchet/events"],
    )
    .lines()
    .map(str::to_string)
    .collect()
}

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

fn propose_local(t: &Team, who: &Who, file: &str) -> String {
    let a = &t.a;
    git(a, &["checkout", "--quiet", "-B", "work", "main"]);
    write(&a.join(file), "content\n");
    git(a, &["add", "."]);
    git(a, &["commit", "--quiet", "-m", file]);
    id_after(&who.ok(a, &["propose"]), "proposed ")
}

/// An event of a kind the kernel doesn't know, signed by a key, with its body as given: `[0, inline]` or
/// `[1, digest]`.
fn note_with(
    key: &Key,
    lid: &kernel::Digest,
    under: &kernel::Digest,
    (seq, prev, seen): (i64, Option<kernel::Digest>, Option<kernel::Digest>),
    body: Value,
) -> (kernel::Digest, Vec<u8>) {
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
        (6, body),
    ]));
    let id = kernel::Digest::of(kernel::id::EVENT, &body);
    (id, kernel::Event::seal(&body, &key.sign(&body)))
}

fn note(
    key: &Key,
    lid: &kernel::Digest,
    under: &kernel::Digest,
    seq: i64,
    prev: Option<kernel::Digest>,
    seen: Option<kernel::Digest>,
) -> (kernel::Digest, Vec<u8>) {
    let inline = Value::Array(vec![Value::Int(0), Value::Text("x".into())]);
    note_with(key, lid, under, (seq, prev, seen), inline)
}

fn item(path: &str, wire: &[u8]) -> Json {
    json!({ "path": path, "data": client::hex::encode(wire) })
}

/// Keeps items in a clone's store directly, as a command run beside the daemon does.
fn put_in_store(dir: &Path, items: &[(String, Vec<u8>)]) {
    let s = GitRefs::open(dir);
    let head = s.local().unwrap().unwrap();
    let mut listing = s.listing(&head).unwrap();
    for (p, b) in items {
        listing.insert(p.clone(), s.put(b).unwrap());
    }
    let new = s
        .commit(&listing, std::slice::from_ref(&head), "beside the daemon")
        .unwrap();
    s.advance(&new, Some(&head)).unwrap();
}

/// A daemon on a's clone, on loopback, with no remote.
struct Setup {
    t: Team,
    h: Option<JoinHandle<Result<String, String>>>,
    addr: String,
    ledger: String,
    lid: kernel::Digest,
    key_a: Key,
    key_b: Key,
    sa: kernel::Digest,
    sb: kernel::Digest,
}

fn setup_with(t: Team, secs: &str) -> Setup {
    let h = start(
        &t.dev_a,
        &t.a,
        &["--listen", "127.0.0.1:0", "--remote", "", "--for", secs],
    );
    let mut addr = String::new();
    wait_for(40, || {
        let s = status(&t.dev_a, &t.a);
        if s["running"] == true
            && let Some(l) = s["listen"].as_str()
        {
            addr = l.to_string();
            return true;
        }
        false
    })
    .expect("the daemon listens");
    let ledger = status(&t.dev_a, &t.a)["ledger"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let lid = client::hex::parse_digest(&ledger).unwrap();
    let genesis = kernel::Genesis::read(&blob(&t.a, "genesis")).unwrap();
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
    Setup {
        t,
        h: Some(h),
        addr,
        ledger,
        lid,
        key_a,
        key_b,
        sa,
        sb,
    }
}

fn setup(secs: &str) -> Setup {
    setup_with(Team::new(|s| s), secs)
}

impl Setup {
    fn session(&self, who: &Who, name: &str) -> Session {
        let k = Key::parse(&who.key_text(), name).unwrap();
        let mut s = Session::connect(&self.addr, k, &self.ledger).unwrap();
        assert_eq!(s.recv().unwrap()["op"], "sum");
        s
    }

    fn status(&self) -> Json {
        status(&self.t.dev_a, &self.t.a)
    }

    /// Asks the daemon to stop, again while it is busy keeping what came, and waits for it.
    fn stop(&mut self) -> String {
        let h = self.h.take().unwrap();
        let until = Instant::now() + Duration::from_secs(120);
        while self.t.dev_a.run(&self.t.a, &["serve", "stop"]).is_err() && Instant::now() < until {}
        h.join().unwrap().unwrap_or_else(|e| e)
    }
}

/// A thread that sends an `items` message every 1.5 s from ci until stopped: empty, or each with one new junk
/// event under a grant nobody holds (anyone can make it, and a precheck can't refuse it, so `take()` keeps it).
fn trickle(s: &Setup, junk: bool) -> (Arc<AtomicBool>, JoinHandle<usize>) {
    let mut session = s.session(&s.t.ci, "ci");
    let stopping = Arc::new(AtomicBool::new(false));
    let flag = stopping.clone();
    let (lid, key) = (s.lid, Key::parse(&s.t.ci.key_text(), "ci").unwrap());
    let h = std::thread::spawn(move || {
        let mut n = 0u64;
        while !flag.load(Ordering::Relaxed) {
            let items = if junk {
                let ghost = kernel::Digest::of("ghost", &n.to_be_bytes());
                let (id, w) = note(&key, &lid, &ghost, 0, None, None);
                vec![item(&client::store::event_path(&id), &w)]
            } else {
                vec![]
            };
            if session
                .send(&json!({ "op": "items", "items": items }))
                .is_err()
            {
                break;
            }
            n += 1;
            std::thread::sleep(Duration::from_millis(1500));
        }
        usize::try_from(n).unwrap()
    });
    (stopping, h)
}

/// Round 4's R4-C (A732 beside another peer): ci sends a junk event every 1.5 s from the start; b's reply to a
/// catch-up, two chains of 1,500 each naming the other's latest, comes in 64 KiB messages 100 ms apart, starting
/// as ci's first item has waited nearly 30 s. Draft 4's gate was one for all: ci's items fired the hold in the
/// middle of b's reply, and split it. Each connection's batch now waits for its own quiet: the reply is kept in
/// one version, and nothing of it waits.
#[test]
fn another_peers_trickle_doesnt_split_a_reply() {
    let mut s = setup("400");
    let mut items: Vec<(String, Vec<u8>)> = Vec::new();
    let (mut la, mut lb): (Option<kernel::Digest>, Option<kernel::Digest>) = (None, None);
    for i in 0..1_500 {
        let (ia, wa) = note(&s.key_a, &s.lid, &s.sa, i, la, lb);
        la = Some(ia);
        items.push((client::store::event_path(&ia), wa));
        let (ib, wb) = note(&s.key_b, &s.lid, &s.sb, i, lb, la);
        lb = Some(ib);
        items.push((client::store::event_path(&ib), wb));
    }
    items.sort();
    let (flag, h) = trickle(&s, true);
    std::thread::sleep(Duration::from_millis(28_600));
    let mut b = s.session(&s.t.dev_b, "b");
    let (mut message, mut size) = (Vec::new(), 0usize);
    for (path, wire) in &items {
        let data = client::hex::encode(wire);
        size += data.len();
        message.push(json!({ "path": path, "data": data }));
        if size > 64 * 1024 {
            b.send(&json!({ "op": "items", "items": std::mem::take(&mut message) }))
                .unwrap();
            size = 0;
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    b.send(&json!({ "op": "items", "items": message })).unwrap();
    let wanted: BTreeSet<String> = items.iter().map(|(p, _)| p.clone()).collect();
    let a = s.t.a.clone();
    let all = wait_for(300, || wanted.is_subset(&paths(&a)));
    println!("the reply kept after {all:?} s");
    flag.store(true, Ordering::Relaxed);
    let junk = h.join().unwrap();
    let log = git(&a, &["log", "--format=%s", "refs/ratchet/events"]);
    let st = s.status();
    s.stop();
    assert!(junk >= 20, "ci sent {junk} messages");
    assert!(all.is_some(), "the reply was not kept whole: {st}");
    assert!(
        log.lines().any(|l| l == "ratchet: 3000 item(s) from peers"),
        "the reply was split: {log}"
    );
}

/// b's note names a's note, which isn't here: it waits in the kernel. Then a's note is kept beside the daemon
/// (a command, a sync), and the reload makes a drain due. Seconds until b's note is kept, and then until an item
/// admitted at once is.
fn drain_after_reload(trickling: bool, secs: u64) -> (Option<f64>, Option<f64>) {
    let mut s = setup("300");
    let (n1, w1) = note(&s.key_a, &s.lid, &s.sa, 0, None, None);
    let (n2, w2) = note(&s.key_b, &s.lid, &s.sb, 0, None, Some(n1));
    let p2 = client::store::event_path(&n2);
    let mut b = s.session(&s.t.dev_b, "b");
    b.send(&json!({ "op": "items", "items": [item(&p2, &w2)] }))
        .unwrap();
    wait_for(20, || s.status()["ledger"]["held"] == 1).expect("b's note waits");
    let tr = trickling.then(|| trickle(&s, false));
    std::thread::sleep(Duration::from_secs(3));
    put_in_store(&s.t.a, &[(client::store::event_path(&n1), w1)]);
    let a = s.t.a.clone();
    let first = wait_for(secs, || paths(&a).contains(&p2));
    let (n3, w3) = note(&s.key_b, &s.lid, &s.sb, 1, Some(n2), None);
    let p3 = client::store::event_path(&n3);
    b.send(&json!({ "op": "items", "items": [item(&p3, &w3)] }))
        .unwrap();
    let second = wait_for(60, || paths(&a).contains(&p3));
    if let Some((flag, h)) = tr {
        flag.store(true, Ordering::Relaxed);
        assert!(h.join().unwrap() >= 3);
    }
    s.stop();
    (first, second)
}

/// Round 4's R4-B: an empty `items` message every 1.5 s from another peer. Draft 4 took any `items` message as
/// items coming: the drain a reload made due never ran, and every merge waited the full 30 s. Only an item taken
/// moves a batch's quiet time now, and a drain waits for no batch.
#[test]
fn messages_that_bring_nothing_hold_back_no_merge() {
    let (first, second) = drain_after_reload(true, 45);
    assert!(
        first.is_some_and(|t| t < 5.0),
        "b's note kept after {first:?} s"
    );
    assert!(
        second.is_some_and(|t| t < 6.0),
        "an item admitted at once kept after {second:?} s"
    );
}

/// Round 4's R4-A (P321, A735): a junk copy under a grant nobody holds, whose inline body carries the digests of
/// 64 MiB of valid details, waits in the kernel; then the details, then the member's honest approval and its
/// reason. Draft 4 kept the details back for the hour, by a pattern in the copy's bytes, so the seat's room
/// stayed full and the approval wasn't taken. A copy names a detail only by its body now: the details are
/// dropped at their batch's merge, and the approval is taken and kept.
#[test]
fn a_waiting_junk_copy_keeps_no_details() {
    let mut s = setup("200");
    let (a, bdir) = (s.t.a.clone(), s.t.b.clone());
    let p = propose_local(&s.t, &s.t.dev_a, "src/one.txt");
    s.t.dev_a.ok(&a, &["sync"]);
    s.t.dev_b.ok(&bdir, &["sync"]);
    s.t.dev_b.ok(&bdir, &["approve", &p]);
    let honest: Vec<String> = paths(&bdir).difference(&paths(&a)).cloned().collect();
    assert!(honest.iter().any(|p| p.starts_with("events/")));
    assert!(honest.iter().any(|p| p.starts_with("details/")));
    let mut details: Vec<(String, Vec<u8>, kernel::Digest)> = Vec::new();
    let mut left = (64usize << 20) - 100;
    let mut k = 0u8;
    while left > 0 {
        let n = left.min(7_000_000);
        let mut bytes = vec![b'x'; n];
        bytes[0] = k;
        k += 1;
        let d = kernel::Digest::of(client::constitution::QUESTION, &bytes);
        details.push((client::store::detail_path(&d), bytes, d));
        left -= n;
    }
    let ghost = kernel::Digest::of("ghost", b"r4a");
    let body = Value::Array(details.iter().map(|(_, _, d)| d.value()).collect());
    let inline = Value::Array(vec![Value::Int(0), body]);
    let (jid, jw) = note_with(&s.key_b, &s.lid, &ghost, (0, None, None), inline);
    let mut b = s.session(&s.t.dev_b, "b");
    b.send(&json!({ "op": "items", "items": [item(&client::store::event_path(&jid), &jw)] }))
        .unwrap();
    wait_for(20, || s.status()["ledger"]["held"] == 1).expect("the junk copy waits");
    for (path, bytes, _) in &details {
        b.send(&json!({ "op": "items", "items": [item(path, bytes)] }))
            .unwrap();
    }
    wait_for(20, || s.status()["ledger"]["pending"] == 0).expect("the details are dropped");
    let items: Vec<Json> = honest.iter().map(|h| item(h, &blob(&bdir, h))).collect();
    b.send(&json!({ "op": "items", "items": items })).unwrap();
    let kept = wait_for(20, || {
        let now = paths(&a);
        honest.iter().all(|h| now.contains(h))
    });
    let st = s.status();
    s.stop();
    assert!(
        kept.is_some(),
        "the honest approval and its reason weren't kept: {st}"
    );
    let now = paths(&a);
    assert!(details.iter().all(|(p, _, _)| !now.contains(p)));
}

/// P321's other half: a detail that a waiting copy whose signature was checked names by its body (an unknown
/// kind given by digest) is kept back, and kept once the copy is admitted; the same from a copy nobody can
/// check is dropped.
#[test]
fn a_detail_a_signed_waiting_copy_names_is_kept_with_it() {
    let mut s = setup("200");
    let a = s.t.a.clone();
    let detail = |text: &str| {
        let bytes = text.as_bytes().to_vec();
        let d = kernel::Digest::of(client::constitution::QUESTION, &bytes);
        (client::store::detail_path(&d), bytes, d)
    };
    let (dp, db, d) = detail("a question a waiting note names");
    let (jp, jb, j) = detail("a question only junk names");
    let (n1, w1) = note(&s.key_a, &s.lid, &s.sa, 0, None, None);
    let by_digest = |d: kernel::Digest| Value::Array(vec![Value::Int(1), d.value()]);
    let (n2, w2) = note_with(&s.key_b, &s.lid, &s.sb, (0, None, Some(n1)), by_digest(d));
    let ghost = kernel::Digest::of("ghost", b"p321");
    let (n3, w3) = note_with(&s.key_b, &s.lid, &ghost, (0, None, None), by_digest(j));
    let (p2, p3) = (
        client::store::event_path(&n2),
        client::store::event_path(&n3),
    );
    let mut b = s.session(&s.t.dev_b, "b");
    b.send(&json!({ "op": "items", "items": [item(&p2, &w2), item(&p3, &w3)] }))
        .unwrap();
    wait_for(20, || s.status()["ledger"]["held"] == 2).expect("both notes wait");
    b.send(&json!({ "op": "items", "items": [item(&dp, &db), item(&jp, &jb)] }))
        .unwrap();
    // Merged: the signed note's detail is kept back, the junk's dropped.
    std::thread::sleep(Duration::from_secs(5));
    let st = s.status();
    assert_eq!(st["ledger"]["pending"], 1, "{st}");
    // n1 comes beside the daemon: the reload's drain admits n2, which is kept with its detail.
    put_in_store(&a, &[(client::store::event_path(&n1), w1)]);
    let kept = wait_for(20, || {
        let now = paths(&a);
        now.contains(&p2) && now.contains(&dp)
    });
    // The junk copy still waits; nothing waits to be tried.
    let settled = wait_for(10, || {
        let st = s.status();
        st["ledger"]["pending"] == 0 && st["ledger"]["held"] == 1
    });
    let st = s.status();
    s.stop();
    assert!(kept.is_some(), "{st}");
    assert!(!paths(&a).contains(&jp));
    assert!(settled.is_some(), "{st}");
}

/// Round 4's R4-D: ci sends three forged copies of the first event under a share a's daemon doesn't hold yet,
/// just before b's honest reply that holds the share and its chain. Draft 4 took at most three copies of a path
/// to be tried, whoever sent them, so the honest copy wasn't taken and the chain after it waited. One account has
/// at most one copy of a path to be tried now: the honest copy is taken, and the whole reply kept.
#[test]
fn forged_copies_from_one_account_leave_room_for_the_honest_one() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\n",
        )
    });
    let (agent, agent_key) = t.extra["agent"].clone();
    let bdir = t.b.clone();
    let before = paths(&bdir);
    // b grants the agent a share, kept only in b's clone.
    t.dev_b.ok(
        &bdir,
        &[
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &agent_key,
            "--names",
            "src/*",
            "--criteria",
            "It is fixed",
        ],
    );
    let mut s = setup_with(t, "300");
    let a = s.t.a.clone();
    let mut honest: Vec<(String, Vec<u8>)> = paths(&bdir)
        .difference(&before)
        .map(|p| (p.clone(), blob(&bdir, p)))
        .collect();
    let share = honest
        .iter()
        .filter_map(|(p, w)| {
            let e = kernel::Event::open(w).and_then(|(b, _)| kernel::Event::read(&b))?;
            (p.starts_with("events/") && e.kind == "share").then_some(e.id)
        })
        .next()
        .expect("a share");
    let agent = Key::parse(&agent.key_text(), "agent").unwrap();
    let mut prev = None;
    let mut first = None;
    for i in 0..300 {
        let (id, w) = note(&agent, &s.lid, &share, i, prev, None);
        if i == 0 {
            first = Some(id);
        }
        prev = Some(id);
        honest.push((client::store::event_path(&id), w));
    }
    honest.sort();
    // The first note's body, signed by three keys that aren't the agent's.
    let first = client::store::event_path(&first.unwrap());
    let (_, honest_first) = honest.iter().find(|(p, _)| *p == first).unwrap();
    let (body, _) = kernel::Event::open(honest_first).unwrap();
    let forged: Vec<Json> = [
        &s.key_a,
        &s.key_b,
        &Key::parse(&s.t.ci.key_text(), "ci").unwrap(),
    ]
    .iter()
    .map(|k| item(&first, &kernel::Event::seal(&body, &k.sign(&body))))
    .collect();
    let mut ci = s.session(&s.t.ci, "ci");
    let mut b = s.session(&s.t.dev_b, "b");
    ci.send(&json!({ "op": "items", "items": forged })).unwrap();
    let items: Vec<Json> = honest.iter().map(|(p, w)| item(p, w)).collect();
    b.send(&json!({ "op": "items", "items": items })).unwrap();
    let wanted: BTreeSet<String> = honest.iter().map(|(p, _)| p.clone()).collect();
    let all = wait_for(60, || wanted.is_subset(&paths(&a)));
    let st = wait_for(20, || s.status()["ledger"]["held"] == 0);
    let last = s.status();
    s.stop();
    assert!(all.is_some(), "the honest reply wasn't kept whole: {last}");
    assert!(st.is_some(), "something waits: {last}");
}

/// A reply gives events before details, so a detail comes after what names it; and an item too large to go in
/// a message alone isn't given, so no message passes the limit and the connection stays up. Draft 4 gave details
/// first, and an item of about 8 MiB or more in a message the other end refuses.
#[test]
fn a_reply_gives_events_first_and_no_message_past_the_limit() {
    let mut s = setup("120");
    let a = s.t.a.clone();
    propose_local(&s.t, &s.t.dev_a, "src/one.txt");
    let event = paths(&a)
        .into_iter()
        .find(|p| p.starts_with("events/"))
        .unwrap();
    let detail = |n: usize, k: u8| {
        let mut bytes = vec![b'q'; n];
        bytes[0] = k;
        let d = kernel::Digest::of(client::constitution::QUESTION, &bytes);
        (client::store::detail_path(&d), bytes)
    };
    let (small, small_bytes) = detail(7 << 20, 1);
    let (large, _) = detail(9 << 20, 2);
    put_in_store(&a, &[detail(7 << 20, 1), detail(9 << 20, 2)]);
    let mut c = s.session(&s.t.dev_b, "b");
    c.send(&json!({ "op": "want", "paths": [small, large, event] }))
        .unwrap();
    let mut got: Vec<(String, usize)> = Vec::new();
    while got.len() < 2 {
        let m = c.recv().expect("a message within the limit");
        if m["op"] != "items" {
            continue;
        }
        for it in m["items"].as_array().unwrap() {
            let data = it["data"].as_str().unwrap();
            got.push((it["path"].as_str().unwrap().to_string(), data.len() / 2));
        }
    }
    s.stop();
    assert_eq!(got[0].0, event, "{got:?}");
    assert_eq!(got[1], (small, small_bytes.len()), "{got:?}");
}
