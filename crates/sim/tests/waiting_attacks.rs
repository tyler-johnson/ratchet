//! Round 1's attacks on the waiting set, kept as tests of what draft 2 promises: a drain's cost (P311), an
//! account's share (P310), a move that keeps the oldest (P312), signed copies (P313), and the charge (P314).
//! Scenarios A717 to A721 and A725.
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
        w.len() + COPY_CHARGE + 1_802 * REFERENCE_CHARGE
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
