//! Large ledgers: a state advanced to a newer version is the one a load of it gives, whichever way the
//! version came about; and, ignored, timing on N events in a temp repository: where one load's time goes
//! (git, CBOR, signatures, admission) and how long commands take. Run the timing in release:
//!
//! ```text
//! cargo test --release -p cli --test scale -- --ignored --nocapture
//! RATCHET_SCALE=10000,50000 cargo test --release -p cli --test scale -- --ignored --nocapture
//! ```
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::print_stdout,
    reason = "tests and a benchmark"
)]

use crate::common;

use client::state::{Advanced, State};
use client::store::{GitRefs, Listing, Store};
use common::ledger::{Chains, grow, now_ms, write_items};
use common::{Team, Who};
use kernel::{Digest, Event};
use std::path::Path;
use std::time::{Duration, Instant};

/// Two states are alike: the same version, listing, ledger and events in the same order, details, and
/// the same entries not admitted.
fn same(a: &State, b: &State) {
    assert_eq!(a.head, b.head);
    assert_eq!(a.listing, b.listing);
    assert_eq!(a.ledger.len(), b.ledger.len());
    let order =
        |s: &State| -> Vec<(Digest, i64)> { s.events.iter().map(|l| (l.id, l.time)).collect() };
    assert!(order(a) == order(b), "the events stand in another order");
    assert_eq!(a.details, b.details);
    let mut ua = a.unadmitted.clone();
    let mut ub = b.unadmitted.clone();
    ua.sort();
    ub.sort();
    assert_eq!(ua, ub);
    assert!(a.frontier() == b.frontier());
    assert_eq!(a.ledger.lines().len(), b.ledger.lines().len());
}

#[test]
fn an_advanced_state_is_the_one_a_load_gives() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let (p, _) = t.propose_branch("fix", "src/fix.txt");
    let store = GitRefs::open(a);
    grow(a, &[&t.dev_a, &t.dev_b], 40);
    let mut s = State::load(&store, None).unwrap();

    // Newer events, and an approval made by a command: only what they add is read.
    let h1 = grow(a, &[&t.dev_a, &t.dev_b], 25);
    assert_eq!(
        s.advance(&store, &h1).unwrap(),
        Advanced::Added {
            events: 25,
            paths: 25
        }
    );
    same(&s, &State::load(&store, Some(&h1)).unwrap());
    t.dev_b.ok(a, &["approve", &p, "-m", "reviewed"]);
    let h2 = store.local().unwrap().unwrap();
    assert!(matches!(
        s.advance(&store, &h2).unwrap(),
        Advanced::Added {
            events: 1,
            paths: 2
        }
    ));
    same(&s, &State::load(&store, Some(&h2)).unwrap());
    assert_eq!(s.advance(&store, &h2).unwrap(), Advanced::Same);

    // An event that refers to one not here yet waits, and goes in once that one comes.
    let mut c = Chains::of(a, &[&t.dev_a]);
    let now = now_ms();
    let first = c.sign(0, 0, now);
    let second = c.sign(0, 1, now + 1);
    let h3 = write_items(a, std::slice::from_ref(&second));
    assert!(matches!(
        s.advance(&store, &h3).unwrap(),
        Advanced::Added { events: 0, .. }
    ));
    let loaded = State::load(&store, Some(&h3)).unwrap();
    same(&s, &loaded);
    assert!(loaded.unadmitted.iter().any(|(p, _)| *p == second.0));
    let h4 = write_items(a, std::slice::from_ref(&first));
    assert!(matches!(
        s.advance(&store, &h4).unwrap(),
        Advanced::Added { events: 2, .. }
    ));
    same(&s, &State::load(&store, Some(&h4)).unwrap());
    assert!(s.unadmitted.is_empty(), "{:?}", s.unadmitted);
}

#[test]
fn events_out_of_time_order_stand_where_a_load_puts_them() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let store = GitRefs::open(a);
    grow(a, &[&t.dev_a], 10);
    let mut s = State::load(&store, None).unwrap();
    let now = now_ms();
    let mut c = Chains::of(a, &[&t.dev_a, &t.dev_b]);
    // Rounds of events on two chains, claiming times before, between and after what is held, two in one
    // millisecond, a later one on a chain claiming an earlier time than the one before it, and one held
    // back a round, so what refers to it waits for it.
    let times: [[i64; 4]; 6] = [
        [-3_600_000, 5, 5, 4],
        [2, -10, 7, 7],
        [1, 1, 1, -3_000_000],
        [9, 8, -5, 6],
        [3, 3, 20, 2],
        [-1, 30, 30, 29],
    ];
    let mut withheld: Option<(String, Vec<u8>)> = None;
    let mut n = 0;
    for (round, ts) in times.iter().enumerate() {
        let mut items: Vec<(String, Vec<u8>)> = Vec::new();
        items.extend(withheld.take());
        for (i, dt) in ts.iter().enumerate() {
            n += 1;
            let item = c.sign(i % 2, n, now + dt);
            if round % 2 == 0 && i == 1 {
                withheld = Some(item);
            } else {
                items.push(item);
            }
        }
        let h = write_items(a, &items);
        let how = s.advance(&store, &h).unwrap();
        assert!(
            matches!(how, Advanced::Added { .. }),
            "round {round}: {how:?}"
        );
        let loaded = State::load(&store, Some(&h)).unwrap();
        same(&s, &loaded);
        assert_eq!(s.differs(&loaded), None);
        // What refers to the one held back waits for it, and goes in the round after.
        assert_eq!(s.unadmitted.is_empty(), round % 2 == 1, "round {round}");
    }

    // A version that drops a path is loaded in full.
    let h = store.local().unwrap().unwrap();
    let mut listing: Listing = store.listing(&h).unwrap();
    let gone = listing
        .keys()
        .find(|p| p.starts_with("events/"))
        .cloned()
        .unwrap();
    listing.remove(&gone);
    let dropped = store
        .commit(&listing, std::slice::from_ref(&h), "drops one")
        .unwrap();
    assert_eq!(
        s.advance(&store, &dropped).unwrap(),
        Advanced::Loaded("the version changes or drops paths")
    );
    same(&s, &State::load(&store, Some(&dropped)).unwrap());
}

/// Kept checks (formats §3, Kept checks): a load that gives the kernel records of the checks an earlier load
/// made is the load that checks every signature, and so is an advance through them; and so it stays with the
/// records file cut short, reordered, made under another secret, or with every record changed, each of which the
/// seal passes over (decisions P397). A forged
/// event in the store stays out whatever the file holds.
#[test]
fn kept_checks_give_the_state_a_load_gives() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let store = GitRefs::open(a);
    grow(a, &[&t.dev_a, &t.dev_b], 40);
    // A forged event: one more on dev_a's chain, its signature junk.
    let mut c = Chains::of(a, &[&t.dev_a]);
    let (path, wire) = c.sign(0, 1000, now_ms());
    let (body, _) = Event::open(&wire).unwrap();
    let forged = Event::seal(&body, &[1; 64]);
    let head = write_items(a, &[(path.clone(), forged)]);
    let plain = State::load(&store, Some(&head)).unwrap();
    assert!(
        plain
            .unadmitted
            .iter()
            .any(|(p, why)| *p == path && why.contains("Signature")),
        "{:?}",
        plain.unadmitted
    );
    let dir = std::env::temp_dir().join(format!("ratchet-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("checks");
    let secret = [5u8; 32];
    let load = || {
        let checks = client::cache::Checks::at(&secret, file.clone());
        let cached = client::cache::Cached::with_checks(&store, Some(&checks));
        let s = State::load(&cached, Some(&head)).unwrap();
        (s, checks.len())
    };
    // The first load keeps a record of each event it admitted; the next gives them.
    let (first, kept) = load();
    same(&first, &plain);
    assert_eq!(kept, plain.ledger.len());
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(bytes.len(), HEAD + 65 * kept);
    let (again, _) = load();
    same(&again, &plain);
    // Cut short, mid-record: the seal no longer matches, so none stand, and the load keeps them all again.
    std::fs::write(&file, &bytes[..bytes.len() - 100]).unwrap();
    let (cut, held) = load();
    same(&cut, &plain);
    assert_eq!(held, kept);
    assert_eq!(std::fs::read(&file).unwrap().len(), HEAD + 65 * kept);
    // Reordered: the seal no longer matches, so the load checks every signature, and gives the same state.
    let mut entries: Vec<&[u8]> = bytes[HEAD..].chunks(65).collect();
    entries.reverse();
    let mut reordered = bytes[..HEAD].to_vec();
    reordered.extend(entries.concat());
    std::fs::write(&file, &reordered).unwrap();
    let (r, _) = load();
    same(&r, &plain);
    // Every record changed: passed over, and every signature checked.
    let mut junk = bytes.clone();
    for at in (HEAD..junk.len()).step_by(65) {
        junk[at + 40] ^= 0xff;
    }
    std::fs::write(&file, &junk).unwrap();
    let (j, _) = load();
    same(&j, &plain);
    // Another secret's file reads as none, and is written anew under this one.
    let ledger = plain.ledger.genesis().id;
    let held = |secret: &[u8; 32]| {
        let checks = client::cache::Checks::at(secret, file.clone());
        checks.load(&ledger, 0);
        checks.len()
    };
    assert_eq!(held(&[6; 32]), 0);
    let other = client::cache::Checks::at(&[6; 32], file.clone());
    let cached = client::cache::Cached::with_checks(&store, Some(&other));
    same(&State::load(&cached, Some(&head)).unwrap(), &plain);
    assert_eq!(held(&[6; 32]), kept);
    assert_eq!(held(&secret), 0);
    // An advance through the records is the load of the newer version.
    let checks = client::cache::Checks::at(&secret, file.clone());
    let cached = client::cache::Cached::with_checks(&store, Some(&checks));
    let mut s = State::load(&cached, Some(&head)).unwrap();
    let h = grow(a, &[&t.dev_a, &t.dev_b], 12);
    assert!(matches!(
        s.advance(&cached, &h).unwrap(),
        Advanced::Added { events: 12, .. }
    ));
    same(&s, &State::load(&store, Some(&h)).unwrap());
    assert_eq!(checks.len(), kept + 12);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A records file's header: the MAC under the secret of its ledger, place and bound, then the bound, the count of
/// records and the seal over them (decisions P397).
const HEAD: usize = 80;

// ---- timing

fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let t = Instant::now();
    let out = f();
    (out, t.elapsed())
}

fn ms(d: Duration) -> String {
    format!("{} ms", d.as_millis())
}

/// Where one load's time goes.
fn breakdown(dir: &Path) {
    let store = GitRefs::open(dir);
    let head = store.local().unwrap().unwrap();
    let (listing, t_list) = timed(|| store.listing(&head).unwrap());
    let ids: Vec<String> = listing.values().cloned().collect();
    let (blobs, t_read) = timed(|| store.read(&ids).unwrap());
    let wires: Vec<&Vec<u8>> = listing
        .keys()
        .zip(&blobs)
        .filter(|(p, _)| p.starts_with("events/"))
        .map(|(_, b)| b)
        .collect();
    let (opened, t_cbor) = timed(|| {
        wires
            .iter()
            .filter_map(|w| {
                let (body, sig) = Event::open(w)?;
                let e = Event::read(&body)?;
                Some((body, sig, e))
            })
            .collect::<Vec<_>>()
    });
    let state = State::load(&store, None).unwrap();
    let (ok, t_sig) = timed(|| {
        opened
            .iter()
            .filter(|(body, sig, e)| {
                let key = state
                    .charter
                    .seats
                    .iter()
                    .find(|s| s.id == e.under)
                    .map(|s| s.key);
                key.is_some_and(|k| k.verify(kernel::id::EVENT, body, sig))
            })
            .count()
    });
    let (_, t_load) = timed(|| State::load(&store, None).unwrap());
    let (_, t_clone) = timed(|| state.clone());
    let cached = client::cache::Cached::new(&store);
    let (_, t_cold) = timed(|| cached.read(&ids).unwrap());
    let (_, t_warm) = timed(|| cached.read(&ids).unwrap());
    let (_, t_cached_load) = timed(|| State::load(&cached, None).unwrap());
    // Kept checks: a load that makes the records, then one that gives them, through the content cache.
    let file = store
        .local_dir()
        .unwrap()
        .join("cache")
        .join("bench-checks");
    let _ = std::fs::remove_file(&file);
    let checks = client::cache::Checks::at(&[3; 32], file.clone());
    let kept = client::cache::Cached::with_checks(&store, Some(&checks));
    let (_, t_keeping) = timed(|| State::load(&kept, None).unwrap());
    let (checks, t_read_records) = timed(|| client::cache::Checks::at(&[3; 32], file.clone()));
    let kept = client::cache::Cached::with_checks(&store, Some(&checks));
    let (_, t_kept) = timed(|| State::load(&kept, None).unwrap());
    let _ = std::fs::remove_file(&file);
    println!(
        "  one load of {} paths, {} events: {} in all; ls-tree {}, cat-file {}, CBOR {}, signatures ({ok} \
         checked) {}, the rest of admission {}; a copy of the state {}",
        listing.len(),
        state.events.len(),
        ms(t_load),
        ms(t_list),
        ms(t_read),
        ms(t_cbor),
        ms(t_sig),
        ms(t_load.saturating_sub(t_list + t_read + t_cbor + t_sig)),
        ms(t_clone),
    );
    println!(
        "  the content cache: filled in {}, read back (each entry checked against its id) in {}; a load \
         through it {}",
        ms(t_cold),
        ms(t_warm),
        ms(t_cached_load),
    );
    println!(
        "  kept checks: a load through the cache that keeps a record of each check {}; the records read in \
         {}, and a load given them {}",
        ms(t_keeping),
        ms(t_read_records),
        ms(t_kept),
    );
}

fn command(who: &Who, dir: &Path, args: &[&str]) -> Duration {
    let (out, t) = timed(|| who.run(dir, args));
    if let Err(e) = out {
        panic!("{args:?}: {e}");
    }
    t
}

#[test]
#[ignore = "a benchmark: cargo test --release -p cli --test scale -- --ignored --nocapture"]
fn time_commands_on_a_large_ledger() {
    let sizes: Vec<usize> = std::env::var("RATCHET_SCALE")
        .unwrap_or_else(|_| "10000,50000".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    for n in sizes {
        let t = Team::new(|s| s);
        let (p, _) = t.propose_branch("fix", "src/fix.txt");
        let (_, t_grow) = timed(|| grow(&t.a, &[&t.dev_a, &t.dev_b], n));
        println!("{n} events (made in {}):", ms(t_grow));
        breakdown(&t.a);
        let store = GitRefs::open(&t.a);
        let mut s = State::load(&store, None).unwrap();
        let h = grow(&t.a, &[&t.dev_a, &t.dev_b], 10);
        let (how, t_adv) = timed(|| s.advance(&store, &h).unwrap());
        println!("  an advance by 10 events: {} ({how:?})", ms(t_adv));
        // Commands as a person runs them: no check of each advance against a load.
        let plain = |w: &Who| {
            let mut w = w.clone();
            w.env.remove("RATCHET_CHECK_STATE");
            w
        };
        let (dev_a, dev_b) = (plain(&t.dev_a), plain(&t.dev_b));
        let cache = store.local_dir().unwrap().join("cache");
        let _ = std::fs::remove_file(cache.join("blobs"));
        let _ = std::fs::remove_dir_all(cache.join("checks"));
        // Every signature checked, as before kept checks: `RATCHET_CHECK_ALL`.
        let all = |w: &Who| {
            let mut w = w.clone();
            w.env.insert("RATCHET_CHECK_ALL".into(), "1".into());
            w
        };
        let (all_a, all_b) = (all(&dev_a), all(&dev_b));
        let cold = command(&all_a, &t.a, &["status"]);
        let warm = command(&all_a, &t.a, &["status"]);
        let one = command(&all_a, &t.a, &["status", &p]);
        let approve = command(&all_b, &t.a, &["approve", &p, "-m", "reviewed"]);
        let after = command(&all_a, &t.a, &["status", &p]);
        println!(
            "  checking every signature: `status`: {} with no cache, {} with it; `status <p>`: {}, `approve`: {}, \
             `status <p>` after it: {}",
            ms(cold),
            ms(warm),
            ms(one),
            ms(approve),
            ms(after)
        );
        // With kept checks: each user's first run keeps them, under their own secret, and the rest give them.
        let first = command(&dev_a, &t.a, &["status"]);
        let _ = command(&dev_b, &t.a, &["status"]);
        let warm = command(&dev_a, &t.a, &["status"]);
        let one = command(&dev_a, &t.a, &["status", &p]);
        let approve = command(&dev_b, &t.a, &["approve", &p, "-m", "again"]);
        let after = command(&dev_a, &t.a, &["status", &p]);
        println!(
            "  with kept checks: `status`: {} keeping them, {} given them; `status <p>`: {}, `approve`: {}, \
             `status <p>` after it: {}",
            ms(first),
            ms(warm),
            ms(one),
            ms(approve),
            ms(after)
        );
    }
}
