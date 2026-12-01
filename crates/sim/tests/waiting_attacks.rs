//! Round 1's and round 2's attacks on the waiting set, kept as tests: a drain's cost (P311), an account's share
//! (P310), a move that keeps the oldest (P312) and its rules (P317), signed copies (P313), the charge (P314), and
//! a catch-up that never waits (P315). Scenarios A717 to A721, A725, A726 and A728 to A730.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::Value;
use kernel::ledger::Why;
use kernel::{
    Bounds, COPY_CHARGE, Digest, Genesis, Ledger, NotGenesis, Offered, REFERENCE_CHARGE, Refused,
    Unkept,
};
use sim::{Draft, Signer, cap, share, unshare};
use std::time::Instant;

const SEAT: u64 = 100;
const OTHER: u64 = 101;

fn ghost(n: u64) -> Digest {
    Digest::of("ghost", &n.to_be_bytes())
}

fn bench() -> (Ledger, Digest, Digest) {
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(SEAT).public(), all.clone(), true, None);
    let b = share(&Signer::new(OTHER).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a), ("b", b)])).unwrap();
    let seats = genesis.seats();
    (Ledger::new(genesis), seats[0].1, seats[1].1)
}

fn draft(
    l: &Ledger,
    under: Digest,
    seq: i64,
    prev: Option<Digest>,
    body: Value,
    time: i64,
) -> Draft {
    Draft {
        ledger: l.genesis().id,
        kind: if matches!(body, Value::Map(_)) {
            "unshare"
        } else {
            "note"
        },
        under,
        seq,
        prev,
        seen: vec![],
        body,
        time,
    }
}

/// A chain of `m` events under seat `a`.
fn chain(l: &Ledger, a: Digest, m: usize) -> Vec<(Digest, Vec<u8>)> {
    let mut out: Vec<(Digest, Vec<u8>)> = Vec::new();
    for i in 0..m {
        let prev = out.last().map(|(id, _)| *id);
        let d = draft(l, a, i as i64, prev, Value::Text("c".into()), i as i64);
        out.push((d.id(), d.wire(&Signer::new(SEAT))));
    }
    out
}

/// Junk nobody signed, under a grant nobody holds, an `unshare` whose `honor` names each of `refs`.
fn junk(l: &Ledger, refs: &[Digest], n: u64) -> Vec<u8> {
    let pairs: Vec<(Digest, Digest)> = refs
        .chunks(2)
        .filter(|p| p.len() == 2)
        .map(|p| (p[0], p[1]))
        .collect();
    let body = unshare(&ghost(1_000_000), &pairs);
    draft(l, ghost(7_000_000 + n), 0, None, body, n as i64).wire(&Signer::new(999))
}

/// `n` junk copies naming a chain of `m`, the chain offered last first, then its first; one drain. Its
/// seconds.
fn drain_time(n: usize, m: usize) -> f64 {
    let (mut l, a, _) = bench();
    l.set_bounds(Bounds::NONE);
    let c = chain(&l, a, m);
    let ids: Vec<Digest> = c.iter().map(|(id, _)| *id).collect();
    for k in 0..n {
        assert!(matches!(
            l.offer(&junk(&l, &ids, k as u64), b"evil", 0),
            Offered::Waiting(_)
        ));
    }
    for (_, w) in c.iter().skip(1).rev() {
        assert!(matches!(l.offer(w, b"evil", 0), Offered::Waiting(_)));
    }
    assert!(matches!(l.offer(&c[0].1, b"evil", 0), Offered::Admitted(_)));
    let t = Instant::now();
    let d = l.drain();
    let s = t.elapsed().as_secs_f64();
    assert_eq!(d.admitted.len(), m - 1);
    assert_eq!(l.waiting().count(), n, "the junk waits on its grant");
    // Each junk copy waits only for its grant and the share it ends now: every chain event left its list.
    assert!(l.waiting().all(|w| w.list.len() == 2 && !w.signed));
    s
}

/// A717, round 1's F1: 200 junk copies naming 800 events took 90 s; each reference now leaves each list once,
/// and no junk copy is tried.
#[test]
fn a_drain_costs_what_its_lists_add_up_to() {
    let small = drain_time(50, 200);
    let large = drain_time(200, 800);
    // 16 times the references: linear, with room for a slow machine; quadratic would be 64 times.
    assert!(large < 2.0, "200 x 800 drained in {large:.3}s");
    assert!(large < small * 40.0 + 0.5, "{small:.3}s, then {large:.3}s");
}

/// A718, round 1's F2: one account stops at its share of `events`; another's copies are still kept.
#[test]
fn one_account_never_fills_a_total() {
    let (mut l, a, _) = bench();
    let d = Bounds::default();
    assert_eq!(d.per_account(), (25_000, 16 << 20));
    l.set_bounds(Bounds { events: 400, ..d });
    let mut kept = 0usize;
    let mut n = 0u64;
    let why = loop {
        let w = draft(&l, ghost(n), 0, None, Value::Int(0), 0).wire(&Signer::new(999));
        n += 1;
        match l.offer(&w, b"evil", 0) {
            Offered::Waiting(_) => kept += 1,
            Offered::Unkept(why, _) => break why,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!((kept, why), (100, Unkept::Account), "a quarter of 400");
    let honest = draft(
        &l,
        a,
        1,
        Some(ghost(u64::MAX)),
        Value::Text("honest".into()),
        1,
    )
    .wire(&Signer::new(SEAT));
    assert!(matches!(
        l.offer(&honest, b"honest", 0),
        Offered::Waiting(_)
    ));
    // A share below 2 counts as 2.
    l.set_bounds(Bounds { share: 1, ..d });
    assert_eq!(l.bounds().per_account(), (50_000, 32 << 20));
}

/// A719, round 1's F3: what waits moves to a rebuilt ledger in its order, the oldest kept, none put out;
/// a newer copy is the one refused.
#[test]
fn a_move_keeps_the_oldest() {
    let bounds = Bounds {
        copies: 3,
        share: 2,
        events: 10,
        bytes: 512 << 20,
    };
    let (mut old, a, _) = bench();
    old.set_bounds(bounds);
    let honest = draft(
        &old,
        a,
        1,
        Some(ghost(u64::MAX)),
        Value::Text("honest".into()),
        1,
    )
    .wire(&Signer::new(SEAT));
    assert!(matches!(
        old.offer(&honest, b"honest", 1),
        Offered::Waiting(_)
    ));
    let low = |k: u64| {
        let mut d = [0u8; 33];
        d[0] = 1;
        d[31] = (k >> 8) as u8;
        d[32] = k as u8;
        Digest::from_bytes(&d).unwrap()
    };
    let junk =
        |l: &Ledger, k: u64| draft(l, low(k), 0, None, Value::Int(0), 0).wire(&Signer::new(999));
    for k in 0..5 {
        assert!(matches!(
            old.offer(&junk(&old, k), b"evil", 2 + k),
            Offered::Waiting(_)
        ));
    }
    for k in 5..9 {
        assert!(matches!(
            old.offer(&junk(&old, k), b"evil2", 2 + k),
            Offered::Waiting(_)
        ));
    }
    let before: Vec<(Digest, u64, Vec<u8>, u64)> = old
        .waiting()
        .map(|w| (w.id, w.arrival, w.account.clone(), w.stamp))
        .collect();
    // The store moved: a rebuilt ledger takes what waits.
    let (mut new, _, _) = bench();
    new.set_bounds(bounds);
    assert!(new.take_waiting(&mut old));
    assert_eq!(old.waiting().count(), 0);
    let after: Vec<(Digest, u64, Vec<u8>, u64)> = new
        .waiting()
        .map(|w| (w.id, w.arrival, w.account.clone(), w.stamp))
        .collect();
    assert_eq!(
        before, after,
        "the same copies, arrivals, accounts and stamps"
    );
    let r = new.offer(&junk(&new, 9), b"evil3", 21);
    assert!(matches!(r, Offered::Unkept(Unkept::Events, _)), "{r:?}");
    assert_eq!(
        new.waiting().next().map(|w| w.account.clone()),
        Some(b"honest".to_vec())
    );
    // What the new ledger holds leaves lists at the next drain.
    let (mut held, a2, _) = bench();
    let p = draft(&held, a2, 0, None, Value::Text("p".into()), 0);
    let q = draft(&held, a2, 1, Some(p.id()), Value::Text("q".into()), 0);
    assert!(matches!(
        held.offer(&q.wire(&Signer::new(SEAT)), b"x", 0),
        Offered::Waiting(_)
    ));
    let (mut rebuilt, _, _) = bench();
    rebuilt.admit(&p.wire(&Signer::new(SEAT))).unwrap();
    rebuilt.take_waiting(&mut held);
    assert_eq!(rebuilt.drain().admitted, vec![q.id()]);
}

/// A720's kernel half, round 1's F4: a copy under a grant nobody holds isn't signed; one under a held grant
/// is, and a bad signature there is refused by a precheck before anything is kept.
#[test]
fn signed_copies_and_the_precheck() {
    let (mut l, a, _) = bench();
    let forged = draft(&l, ghost(1), 0, None, Value::Int(0), 0).wire(&Signer::new(999));
    assert!(matches!(l.precheck(&forged), Err(Refused::Missing(_))));
    assert!(matches!(l.offer(&forged, b"p", 0), Offered::Waiting(_)));
    let honest = draft(&l, a, 1, Some(ghost(2)), Value::Int(0), 0);
    assert!(matches!(
        l.offer(&honest.wire(&Signer::new(SEAT)), b"p", 0),
        Offered::Waiting(_)
    ));
    let signed: Vec<bool> = l.waiting().map(|w| w.signed).collect();
    assert_eq!(signed, vec![false, true]);
    assert_eq!(
        l.precheck(&honest.wire(&Signer::new(OTHER))),
        Err(Refused::NotAnEvent(Why::Signature))
    );
    let p = draft(&l, a, 0, None, Value::Int(0), 0);
    let wire = p.wire(&Signer::new(SEAT));
    assert_eq!(l.precheck(&wire), Ok(p.id()));
    assert_eq!(l.len(), 0, "a precheck admits nothing");
}

/// A721, round 1's F5: a copy's charge counts what it waits for.
#[test]
fn the_charge_counts_references() {
    let (mut l, _, _) = bench();
    let refs: Vec<Digest> = (0..1_800u64).map(|i| ghost(1_000 + i)).collect();
    let w = junk(&l, &refs, 0);
    let Offered::Waiting(list) = l.offer(&w, b"p", 0) else {
        panic!()
    };
    assert_eq!(
        list.len(),
        1_802,
        "the honor map's ids, the share it ends and the grant"
    );
    assert_eq!(
        l.waiting_bytes(),
        w.len() + 1 + COPY_CHARGE + 1_802 * REFERENCE_CHARGE
    );
    assert_eq!(
        l.waiting().next().map(|c| c.charge),
        Some(l.waiting_bytes())
    );
}

/// A725, round 1's F7: of two entries that don't read, the lowest name as bytes, not the first in the map.
#[test]
fn a_genesis_names_the_lowest_entry() {
    use kernel::cbor::encode;
    let all = vec![cap(("", ""), ("", ""))];
    let seat = |n: u64| encode(&share(&Signer::new(n).public(), all.clone(), true, None));
    let mut e: Vec<(String, Vec<u8>)> = vec![
        ("seat/a".into(), seat(1)),
        ("seat/b".into(), seat(2)),
        ("root/a".into(), encode(&sim::make::fields([]))),
        ("root/b".into(), encode(&sim::make::fields([]))),
        ("commons/main".into(), encode(&sim::make::fields([]))),
        ("rule/charter".into(), encode(&sim::approvals(1))),
        ("rule/main".into(), encode(&sim::approvals(1))),
    ];
    let bad = encode(&Value::Int(5));
    e.push(("seat/c".into(), bad.clone()));
    e.push(("seat/bb".into(), bad));
    let r = Genesis::parse(&sim::genesis_of(&e)).map(|_| ());
    assert_eq!(r, Err(NotGenesis::Entry(b"seat/bb".to_vec())));
    // A `kernel` entry outside the list reads, and is check 9.
    let mut k = e[..7].to_vec();
    k.push(("kernel".into(), encode(&Value::Int(5))));
    assert_eq!(
        Genesis::parse(&sim::genesis_of(&k)).map(|_| ()),
        Err(NotGenesis::Kernel)
    );
    let mut k = e[..7].to_vec();
    k.push(("kernel".into(), encode(&Value::Text("5".into()))));
    assert_eq!(
        Genesis::parse(&sim::genesis_of(&k)).map(|_| ()),
        Err(NotGenesis::Entry(b"kernel".to_vec()))
    );
}

/// The daemon's bounds (`crates/cli/src/serve/mod.rs`, `WAITING`).
const WAITING: Bounds = Bounds {
    copies: 3,
    share: 8,
    events: 10_000,
    bytes: 512 << 20,
};

/// Two members talking: A_i names B_{i-1} in `seen`, B_i names A_i.
fn talk(l: &Ledger, a: Digest, b: Digest, n: usize) -> Vec<(Digest, Vec<u8>)> {
    let mut out = Vec::new();
    let (mut la, mut lb): (Option<Digest>, Option<Digest>) = (None, None);
    for i in 0..n {
        let mut da = draft(l, a, i as i64, la, Value::Text("a".into()), i as i64);
        da.seen = lb.into_iter().collect();
        la = Some(da.id());
        out.push((da.id(), da.wire(&Signer::new(SEAT))));
        let mut db = draft(l, b, i as i64, lb, Value::Text("b".into()), i as i64);
        db.seen = la.into_iter().collect();
        lb = Some(db.id());
        out.push((db.id(), db.wire(&Signer::new(OTHER))));
    }
    out
}

/// A726, round 2's F1: a node catching up from one peer under the daemon's bounds. The daemon asks for every
/// path it lacks that no signed copy waits at, and offers the batch as `arrange` orders it, each after what it
/// names; then drains. Draft 2 offered by chain and crawled at about two events a comparison.
#[test]
fn a_catch_up_never_waits() {
    let (mut l, a, b) = bench();
    l.set_bounds(WAITING);
    let mut h = talk(&l, a, b, 1_500);
    // As a peer lists them: by path, which is by id.
    h.sort();
    let mut comparisons = 0;
    while l.len() < h.len() && comparisons < 10 {
        comparisons += 1;
        let signed: std::collections::BTreeSet<Digest> =
            l.waiting().filter(|w| w.signed).map(|w| w.id).collect();
        let want: Vec<&Vec<u8>> = h
            .iter()
            .filter(|(id, _)| l.event(id).is_none() && !signed.contains(id))
            .map(|(_, w)| w)
            .collect();
        let batch: Vec<&[u8]> = want.iter().map(|w| w.as_slice()).collect();
        for i in kernel::arrange(&batch) {
            l.offer(batch[i], b"the seat of the peer", 0);
        }
        l.drain();
    }
    assert_eq!(l.len(), 3_000);
    assert!(comparisons <= 2, "{comparisons} comparisons");
    assert_eq!(l.waiting().count(), 0, "nothing waited");
}

/// A728, round 2's D-dup: the same bytes wait in both ledgers at a move. The copy here keeps waiting.
#[test]
fn a_move_leaves_the_same_bytes_once() {
    let (mut old, a, _) = bench();
    let (mut new, _, _) = bench();
    let honest =
        draft(&old, a, 1, Some(ghost(1)), Value::Text("h".into()), 1).wire(&Signer::new(SEAT));
    assert!(matches!(new.offer(&honest, b"b", 0), Offered::Waiting(_)));
    assert!(matches!(old.offer(&honest, b"a", 1), Offered::Waiting(_)));
    assert!(new.take_waiting(&mut old));
    let same = |l: &Ledger| l.waiting().filter(|w| w.wire == honest).count();
    assert_eq!(same(&new), 1);
    assert_eq!(
        new.waiting().next().map(|w| w.account.clone()),
        Some(b"b".to_vec())
    );
    assert_eq!(new.release(|w| w.account != b"a").len(), 0);
    assert!(matches!(new.offer(&honest, b"c", 2), Offered::Waiting(_)));
    assert_eq!(same(&new), 1, "offered again, still once");
}

/// A729, round 2's D-counter, D-next and the move into a ledger that holds less: refused, nothing moved; the
/// next arrival here is the larger of the two; the other ledger goes on from its own.
#[test]
fn a_move_keeps_arrivals_unique_and_needs_what_the_other_holds() {
    let (mut old, a, b) = bench();
    let p = draft(&old, b, 0, None, Value::Text("p".into()), 0);
    old.admit(&p.wire(&Signer::new(OTHER))).unwrap();
    let h = draft(&old, a, 1, Some(ghost(1)), Value::Text("h".into()), 1).wire(&Signer::new(SEAT));
    assert!(matches!(old.offer(&h, b"a", 0), Offered::Waiting(_)));
    let (mut lacking, _, _) = bench();
    assert!(!lacking.take_waiting(&mut old), "it lacks p");
    assert_eq!(old.waiting().count(), 1, "nothing moved");
    let (mut new, _, _) = bench();
    for k in 0..5u64 {
        let j = draft(&new, ghost(100 + k), 0, None, Value::Int(0), 0).wire(&Signer::new(9));
        assert!(matches!(new.offer(&j, b"x", 0), Offered::Waiting(_)));
    }
    assert_eq!(new.release(|_| false).len(), 5);
    new.admit(&p.wire(&Signer::new(OTHER))).unwrap();
    assert!(new.take_waiting(&mut old));
    let j = draft(&new, ghost(200), 0, None, Value::Int(0), 0).wire(&Signer::new(9));
    assert!(matches!(new.offer(&j, b"x", 0), Offered::Waiting(_)));
    let arrivals: Vec<u64> = new.waiting().map(|w| w.arrival).collect();
    assert_eq!(arrivals, vec![0, 5], "the larger of the two next arrivals");
    let k = draft(&old, ghost(300), 0, None, Value::Int(0), 0).wire(&Signer::new(9));
    assert!(matches!(old.offer(&k, b"x", 0), Offered::Waiting(_)));
    assert_eq!(
        old.waiting().next().map(|w| w.arrival),
        Some(1),
        "the old ledger goes on from its own"
    );
}

/// A730, round 2's D-wake: wake-ups pending in the other ledger stay there.
#[test]
fn a_move_brings_no_wake_ups() {
    let (mut old, a, b) = bench();
    let p = draft(&old, a, 0, None, Value::Text("p".into()), 0);
    let x = draft(&old, b, 0, None, Value::Text("x".into()), 0);
    let mut c = draft(&old, a, 1, Some(p.id()), Value::Text("c".into()), 0);
    c.seen = vec![x.id()];
    let cw = c.wire(&Signer::new(SEAT));
    assert!(matches!(old.offer(&cw, b"a", 0), Offered::Waiting(_)));
    // x is admitted there with no drain, so a wake-up waits there. A ledger without x refuses the move; one with
    // x takes the copy and drains to what trying finds missing.
    old.admit(&x.wire(&Signer::new(OTHER))).unwrap();
    let (mut new, _, _) = bench();
    assert!(!new.take_waiting(&mut old));
    new.admit(&x.wire(&Signer::new(OTHER))).unwrap();
    assert!(new.take_waiting(&mut old));
    new.drain();
    let list: Vec<Digest> = new.waiting().next().unwrap().list.iter().copied().collect();
    let mut tried = new.clone();
    assert_eq!(tried.admit(&cw), Err(Refused::Missing(list.clone())));
    assert_eq!(list, vec![p.id()]);
}

/// Round 2's item 5: random worlds offered shuffled with re-offers, drained at random, and moved into a
/// rebuilt ledger at random as the daemon does. After every drain each copy that waits is what trying it finds
/// missing, and at the end the events are those admitted in order.
#[test]
fn moves_and_reoffers_in_random_worlds() {
    use sim::dump;
    use sim::{Rng, world};
    use std::collections::BTreeSet;
    let mut moves = 0;
    for seed in 1_000..1_040u64 {
        let w = world::generate(seed, 200);
        let made = dump::read(&w);
        let mut rng = Rng::new(seed);
        let mut reference = dump::ledger(&w, w.lacking.as_deref());
        let order = dump::topological(&made, &mut rng);
        dump::admit(&mut reference, &made, &order);
        let mut calls = dump::shuffled(&made, &mut rng);
        let extra: Vec<usize> = (0..calls.len() / 4)
            .map(|_| calls[rng.below(calls.len())])
            .collect();
        calls.extend(extra);
        let mut l = dump::ledger(&w, w.lacking.as_deref());
        l.set_bounds(Bounds::NONE);
        let mut admitted: Vec<Digest> = Vec::new();
        let check = |l: &Ledger| {
            let mut t = l.clone();
            for c in l.waiting() {
                let list: Vec<Digest> = c.list.iter().copied().collect();
                assert_eq!(t.admit(&c.wire), Err(Refused::Missing(list)), "seed {seed}");
            }
        };
        for (n, i) in calls.iter().enumerate() {
            if let Offered::Admitted(id) = l.offer(&made[*i].wire, &[(n % 5) as u8], n as u64)
                && !admitted.contains(&id)
            {
                admitted.push(id);
            }
            if rng.below(6) == 0 {
                admitted.extend(l.drain().admitted);
                check(&l);
            }
            if rng.below(40) == 0 {
                let mut new = dump::ledger(&w, w.lacking.as_deref());
                for id in &admitted {
                    new.admit(l.wire(id).unwrap()).unwrap();
                }
                new.set_bounds(Bounds::NONE);
                let before: Vec<(Digest, u64)> = l.waiting().map(|c| (c.id, c.arrival)).collect();
                assert!(new.take_waiting(&mut l));
                let after: Vec<(Digest, u64)> = new.waiting().map(|c| (c.id, c.arrival)).collect();
                assert_eq!(before, after);
                l = new;
                moves += 1;
            }
        }
        admitted.extend(l.drain().admitted);
        check(&l);
        let ids = |l: &Ledger| -> BTreeSet<Digest> {
            made.iter()
                .filter_map(|m| m.event.as_ref().map(|e| e.id))
                .filter(|id| l.event(id).is_some())
                .collect()
        };
        assert_eq!(ids(&l), ids(&reference), "seed {seed}");
        assert_eq!(admitted.len(), l.len(), "seed {seed}");
    }
    assert!(moves > 20, "{moves} moves");
}
