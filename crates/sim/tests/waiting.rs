//! Trying bytes, the order of checks and the reason (formats §3); copies that wait, their bounds and the
//! drain; why a genesis isn't one (§9); and grants read through the kernel. Scenarios A700 to A716.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Value, encode};
use kernel::ledger::Why;
use kernel::{
    Bounds, COPY_CHARGE, Digest, Genesis, Ledger, NotGenesis, Offered, REFERENCE_CHARGE, Refused,
    Unkept,
};
use sim::dump::{self, Offered as Made};
use sim::make::fields;
use sim::{Draft, Rng, Signer, cap, share, world};
use std::collections::BTreeSet;

const SEAT: u64 = 100;
const OTHER: u64 = 101;

fn all() -> Vec<Value> {
    vec![cap(("", ""), ("", ""))]
}

fn ghost(n: u8) -> Digest {
    Digest::of("ghost", &[n])
}

struct Bench {
    ledger: Ledger,
    a: Digest,
    b: Digest,
    time: i64,
}

impl Bench {
    fn new() -> Self {
        let a = share(&Signer::new(SEAT).public(), all(), true, None);
        let b = share(&Signer::new(OTHER).public(), all(), true, None);
        let genesis = Genesis::read(&sim::genesis(&[("a", a), ("b", b)])).unwrap();
        let seats = genesis.seats();
        Bench {
            ledger: Ledger::new(genesis),
            a: seats[0].1,
            b: seats[1].1,
            time: 0,
        }
    }

    fn draft(&mut self, under: Digest, seq: i64, prev: Option<Digest>, seen: &[Digest]) -> Draft {
        self.time += 1;
        Draft {
            ledger: self.ledger.genesis().id,
            kind: "note",
            under,
            seq,
            prev,
            seen: seen.to_vec(),
            body: Value::Text("anything".into()),
            time: self.time,
        }
    }

    fn add(&mut self, under: Digest, signer: u64, seq: i64, prev: Option<Digest>) -> Digest {
        let d = self.draft(under, seq, prev, &[]);
        self.ledger.admit(&d.wire(&Signer::new(signer))).unwrap()
    }
}

fn never(why: Why) -> Result<Digest, Refused> {
    Err(Refused::NotAnEvent(why))
}

/// A700, A703, A704, A705: what bytes alone, their grant and their `prev` show is said before missing.
#[test]
fn checks_that_need_only_the_grant_and_prev_come_before_missing() {
    let mut b = Bench::new();
    let (a, seat_b) = (b.a, b.b);
    let d = b.draft(a, 0, None, &[ghost(1)]);
    // A700: a held seat, another key, naming what nobody holds.
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(OTHER))),
        never(Why::Signature)
    );
    // A701: the seat's own key: it waits.
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(SEAT))),
        Err(Refused::Missing(vec![ghost(1)]))
    );
    // A703: a null `prev` with `seq` 3, and a `prev` with `seq` 0.
    let d = b.draft(a, 3, None, &[ghost(1)]);
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(SEAT))),
        never(Why::Chain)
    );
    let d = b.draft(a, 0, Some(ghost(2)), &[ghost(1)]);
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(SEAT))),
        never(Why::Chain)
    );
    // A704: a held `prev` on another grant's chain, a bad signature, and a missing `seen`.
    let p = b.add(seat_b, OTHER, 0, None);
    let d = b.draft(a, 1, Some(p), &[ghost(1)]);
    let wire = d.wire(&Signer::new(OTHER));
    assert_eq!(b.ledger.admit(&wire), never(Why::Chain));
    let d = b.draft(a, 1, Some(ghost(3)), &[ghost(1)]);
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(OTHER))),
        never(Why::Signature)
    );
    let d = b.draft(ghost(4), 1, Some(ghost(3)), &[ghost(1)]);
    let mut list = vec![ghost(1), ghost(3), ghost(4)];
    list.sort();
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(OTHER))),
        Err(Refused::Missing(list))
    );
    // A held `prev` that is a seat.
    let d = b.draft(a, 1, Some(seat_b), &[ghost(1)]);
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(SEAT))),
        never(Why::Chain)
    );
    // A705: `under` a held event that is no share.
    let d = b.draft(p, 0, None, &[ghost(1)]);
    assert_eq!(
        b.ledger.admit(&d.wire(&Signer::new(OTHER))),
        never(Why::Grant)
    );
    // None of it was kept.
    assert_eq!(b.ledger.len(), 1);
    assert_eq!(b.ledger.waiting().count(), 0);
}

/// A701, A708, A716: what waits is admitted by a drain, in arrival order, and an offer settles its own bytes.
#[test]
fn copies_wait_and_drain_in_arrival_order() {
    let mut b = Bench::new();
    let a = b.a;
    let mut chain = Vec::new();
    let mut prev = None;
    for seq in 0..50 {
        let d = b.draft(a, seq, prev, &[]);
        prev = Some(d.id());
        chain.push(d.wire(&Signer::new(SEAT)));
    }
    for (n, wire) in chain.iter().enumerate().skip(1).rev() {
        let answer = b.ledger.offer(wire, b"peer", n as u64);
        assert!(
            matches!(answer, Offered::Waiting(ref l) if l.len() == 1),
            "{answer:?}"
        );
    }
    assert_eq!(b.ledger.waiting().count(), 49);
    let arrivals: Vec<u64> = b.ledger.waiting().map(|w| w.arrival).collect();
    assert!(arrivals.windows(2).all(|w| w[0] < w[1]));
    let first = b.ledger.offer(&chain[0], b"peer", 0);
    assert!(matches!(first, Offered::Admitted(_)));
    let drained = b.ledger.drain();
    let ids: Vec<Digest> = chain
        .iter()
        .skip(1)
        .map(|w| {
            kernel::Event::open(w)
                .map(|(body, _)| Digest::of(kernel::id::EVENT, &body))
                .unwrap()
        })
        .collect();
    assert_eq!(drained.admitted, ids, "in the chain's order");
    assert!(drained.refused.is_empty());
    assert_eq!(b.ledger.waiting().count(), 0);
    assert_eq!(b.ledger.waiting_bytes(), 0);
    // A716: the same bytes offered again, once what they named arrived through admit.
    let mut b = Bench::new();
    let a = b.a;
    let p = b.draft(a, 0, None, &[]);
    let d = b.draft(a, 1, Some(p.id()), &[]);
    let wire = d.wire(&Signer::new(SEAT));
    assert_eq!(
        b.ledger.offer(&wire, b"x", 1),
        Offered::Waiting(vec![p.id()])
    );
    assert_eq!(
        b.ledger.offer(&wire, b"y", 2),
        Offered::Waiting(vec![p.id()])
    );
    let w: Vec<_> = b.ledger.waiting().collect();
    assert_eq!(
        (w.len(), w[0].account.as_slice(), w[0].stamp),
        (1, &b"x"[..], 1),
        "kept as it was"
    );
    b.ledger.admit(&p.wire(&Signer::new(SEAT))).unwrap();
    assert_eq!(b.ledger.offer(&wire, b"y", 3), Offered::Admitted(d.id()));
    assert_eq!(b.ledger.waiting().count(), 0);
}

/// A702, A715: a forged copy beside an honest one, under a share nobody holds yet.
#[test]
fn a_forged_copy_never_keeps_the_honest_one_out() {
    for forged_first in [true, false] {
        let mut b = Bench::new();
        let a = b.a;
        let s = b.draft(a, 0, None, &[]);
        let s = Draft {
            kind: "share",
            body: share(&Signer::new(200).public(), all(), true, None),
            ..s
        };
        let e = b.draft(s.id(), 0, None, &[]);
        let (honest, forged) = (e.wire(&Signer::new(200)), e.wire(&Signer::new(201)));
        let order = if forged_first {
            [&forged, &honest]
        } else {
            [&honest, &forged]
        };
        for wire in order {
            assert_eq!(
                b.ledger.offer(wire, b"p", 0),
                Offered::Waiting(vec![s.id()])
            );
        }
        // A715: a forged copy that also waits for what never comes.
        let e2 = b.draft(s.id(), 0, None, &[ghost(9)]);
        let lone = e2.wire(&Signer::new(201));
        assert!(matches!(
            b.ledger.offer(&lone, b"p", 0),
            Offered::Waiting(_)
        ));
        assert!(matches!(
            b.ledger.offer(&s.wire(&Signer::new(SEAT)), b"p", 0),
            Offered::Admitted(_)
        ));
        let drained = b.ledger.drain();
        assert_eq!(drained.admitted, vec![e.id()]);
        let why: Vec<&Refused> = drained.refused.iter().map(|(_, r)| r).collect();
        assert_eq!(why, vec![&Refused::NotAnEvent(Why::Signature); 2]);
        assert_eq!(b.ledger.wire(&e.id()), Some(honest.as_slice()));
        assert_eq!(b.ledger.waiting().count(), 0);
    }
}

/// A707, A709: bounds keep the oldest and say which bound; nothing waits for the ledger id.
#[test]
fn bounds_keep_the_oldest_and_say_which() {
    let mut b = Bench::new();
    let (a, seat_b) = (b.a, b.b);
    let x = b.draft(a, 1, Some(ghost(1)), &[]).wire(&Signer::new(SEAT));
    let y = b
        .draft(seat_b, 1, Some(ghost(1)), &[])
        .wire(&Signer::new(OTHER));
    // Each waits for one reference: its charge is its length, its account's (1), 1,280 and 160. An account's share holds one, not
    // both.
    let (cx, cy) = (
        x.len() + 1 + COPY_CHARGE + REFERENCE_CHARGE,
        y.len() + 1 + COPY_CHARGE + REFERENCE_CHARGE,
    );
    let per = cx.max(cy) + 1;
    b.ledger.set_bounds(Bounds {
        share: 2,
        bytes: 2 * per,
        ..Bounds::default()
    });
    assert!(matches!(b.ledger.offer(&x, b"p", 0), Offered::Waiting(_)));
    assert!(matches!(
        b.ledger.offer(&y, b"p", 0),
        Offered::Unkept(Unkept::Account, _)
    ));
    assert!(matches!(b.ledger.offer(&y, b"q", 0), Offered::Waiting(_)));
    let out = b.ledger.release(|w| w.account != b"p");
    assert_eq!(out.len(), 1);
    assert!(
        matches!(b.ledger.offer(&y, b"p", 0), Offered::Waiting(_)),
        "the same bytes, another account"
    );
    let w: Vec<_> = b.ledger.waiting().collect();
    assert_eq!(
        (w.len(), w[0].account.as_slice()),
        (1, &b"q"[..]),
        "still q's"
    );
    assert_eq!(b.ledger.waiting_bytes(), cy);
    // Copies of one id, then copies and bytes in all.
    let mut b = Bench::new();
    let a = b.a;
    b.ledger.set_bounds(Bounds {
        copies: 2,
        share: 2,
        events: 3,
        ..Bounds::default()
    });
    let d = b.draft(ghost(5), 0, None, &[]);
    for k in 0..2u8 {
        assert!(matches!(
            b.ledger
                .offer(&d.wire(&Signer::new(300 + u64::from(k))), &[b'p', k], 0),
            Offered::Waiting(_)
        ));
    }
    assert!(matches!(
        b.ledger.offer(&d.wire(&Signer::new(302)), b"p2", 0),
        Offered::Unkept(Unkept::Copies, _)
    ));
    let e = b.draft(a, 1, Some(ghost(1)), &[]).wire(&Signer::new(SEAT));
    assert!(matches!(b.ledger.offer(&e, b"q", 0), Offered::Waiting(_)));
    let f = b.draft(a, 2, Some(ghost(2)), &[]).wire(&Signer::new(SEAT));
    assert!(matches!(
        b.ledger.offer(&f, b"q2", 0),
        Offered::Unkept(Unkept::Events, _)
    ));
    b.ledger.set_bounds(Bounds {
        share: 2,
        bytes: b.ledger.waiting_bytes() + 1,
        ..Bounds::default()
    });
    assert!(matches!(
        b.ledger.offer(&f, b"q3", 0),
        Offered::Unkept(Unkept::Bytes, _)
    ));
    assert_eq!(
        b.ledger.waiting().count(),
        3,
        "lowering a bound puts nothing out"
    );
    // A709.
    let lid = b.ledger.genesis().id;
    let l = b.draft(a, 0, None, &[lid]).wire(&Signer::new(SEAT));
    assert_eq!(
        b.ledger.offer(&l, b"p", 0),
        Offered::Unkept(Unkept::Ledger, vec![lid])
    );
}

/// Random worlds, offered in any order, with forged copies, versions a kernel lacks and references that
/// never come: offering everything and draining admits exactly what admitting each after what it refers
/// to does; nothing refused is an event there; after each drain, a copy waits for exactly what trying it
/// finds missing; and the same calls give the same results.
#[test]
fn offering_in_any_order_admits_what_admission_does() {
    let mut held_for_version = 0;
    for seed in 0..64 {
        let w = world::generate(seed, 240);
        let made = dump::read(&w);
        let mut rng = Rng::new(seed);
        let mut reference = dump::ledger(&w, w.lacking.as_deref());
        let order = dump::topological(&made, &mut rng);
        dump::admit(&mut reference, &made, &order);
        let calls = dump::shuffled(&made, &mut rng);
        let run = |bounds: Bounds, drain_every: usize| {
            let mut ledger = dump::ledger(&w, w.lacking.as_deref());
            ledger.set_bounds(bounds);
            let mut refused: Vec<(Vec<u8>, Refused)> = Vec::new();
            let mut admitted = Vec::new();
            let mut held = 0;
            for (n, i) in calls.iter().enumerate() {
                let m: &Made = &made[*i];
                let account = [b'a' + (n % 3) as u8];
                match ledger.offer(&m.wire, &account, n as u64) {
                    Offered::Admitted(id) => admitted.push(id),
                    Offered::Refused(r) => {
                        if matches!(r, Refused::Held(_)) {
                            held += 1;
                            let id = m.event.as_ref().unwrap().id;
                            assert_eq!(
                                ledger.waiting_of(&id).count(),
                                0,
                                "A710: held for a version never waits"
                            );
                        }
                        assert!(!matches!(r, Refused::Missing(_)));
                        refused.push((m.wire.clone(), r));
                    }
                    Offered::Waiting(list) | Offered::Unkept(_, list) => {
                        assert!(!list.is_empty());
                    }
                }
                if n % drain_every == drain_every - 1 {
                    let d = ledger.drain();
                    admitted.extend(d.admitted);
                    refused.extend(d.refused.into_iter().map(|(c, r)| (c.wire, r)));
                    settled(&ledger, false);
                }
            }
            let d = ledger.drain();
            admitted.extend(d.admitted);
            refused.extend(d.refused.into_iter().map(|(c, r)| (c.wire, r)));
            settled(&ledger, true);
            (ledger, admitted, refused, held)
        };
        let (ledger, admitted, refused, held) = run(Bounds::NONE, 7);
        held_for_version += held;
        let ids = |l: &Ledger| -> BTreeSet<Digest> {
            made.iter()
                .filter_map(|m| m.event.as_ref().map(|e| e.id))
                .filter(|id| l.event(id).is_some())
                .collect()
        };
        assert_eq!(ids(&ledger), ids(&reference), "seed {seed}");
        let once: BTreeSet<&Digest> = admitted.iter().collect();
        assert_eq!(
            (once.len(), admitted.len()),
            (ledger.len(), ledger.len()),
            "each admitted once"
        );
        for (wire, r) in &refused {
            if let Refused::NotAnEvent(why) = r {
                let id =
                    kernel::Event::open(wire).map(|(body, _)| Digest::of(kernel::id::EVENT, &body));
                let event = id.and_then(|id| reference.wire(&id).map(|w| w == wire.as_slice()));
                assert_ne!(
                    event,
                    Some(true),
                    "seed {seed}: refused {why:?}, but an event"
                );
            }
        }
        // The same calls again: the same order, the same copies waiting.
        let (again, admitted2, _, _) = run(Bounds::NONE, 7);
        assert_eq!(admitted, admitted2);
        let waits = |l: &Ledger| -> Vec<(Digest, u64, BTreeSet<Digest>)> {
            l.waiting()
                .map(|c| (c.id, c.arrival, c.list.clone()))
                .collect()
        };
        assert_eq!(waits(&ledger), waits(&again));
        // Tight bounds, then none: offered again, exactly the events.
        let tight = Bounds {
            copies: 1,
            share: 3,
            events: 6,
            bytes: 3_000,
        };
        let (mut small, _, _, _) = run(tight, 3);
        small.set_bounds(Bounds::NONE);
        for i in &calls {
            small.offer(&made[*i].wire, b"again", 0);
        }
        small.drain();
        assert_eq!(
            ids(&small),
            ids(&reference),
            "seed {seed}: not kept is never final"
        );
    }
    assert!(
        held_for_version > 0,
        "some world held a charter block for a version"
    );
}

/// After a drain, each copy waits for exactly what trying it finds missing, none of it held.
fn settled(ledger: &Ledger, tried: bool) {
    let mut again = tried.then(|| ledger.clone());
    for c in ledger.waiting() {
        let held = |id: &Digest| ledger.event(id).is_some() || ledger.grant(id).is_some();
        assert!(!c.list.iter().any(held), "a copy waits for something held");
        if let Some(l) = again.as_mut() {
            let list: Vec<Digest> = c.list.iter().copied().collect();
            assert_eq!(l.admit(&c.wire), Err(Refused::Missing(list)));
        }
    }
}

// ---- genesis

fn seat(n: u64, caps: Vec<Value>) -> Vec<u8> {
    encode(&share(&Signer::new(n).public(), caps, true, None))
}

fn base() -> Vec<(String, Vec<u8>)> {
    vec![
        ("seat/a".into(), seat(1, all())),
        ("seat/b".into(), seat(2, all())),
        ("root/a".into(), encode(&fields([]))),
        ("root/b".into(), encode(&fields([]))),
        ("commons/main".into(), encode(&fields([]))),
        ("rule/charter".into(), encode(&sim::approvals(1))),
        ("rule/main".into(), encode(&sim::approvals(1))),
    ]
}

fn with(mut entries: Vec<(String, Vec<u8>)>, set: &[(&str, Option<Vec<u8>>)]) -> Vec<u8> {
    for (name, content) in set {
        entries.retain(|(n, _)| n != name);
        if let Some(c) = content {
            entries.push((name.to_string(), c.clone()));
        }
    }
    sim::genesis_of(&entries)
}

fn reason(bytes: &[u8]) -> Result<(), NotGenesis> {
    let parsed = Genesis::parse(bytes).map(|_| ());
    assert_eq!(parsed.is_ok(), Genesis::read(bytes).is_some());
    parsed
}

fn obligation(commons: &str, kind: &str) -> Vec<u8> {
    encode(&fields([
        (0, Value::Bytes(commons.as_bytes().to_vec())),
        (1, Value::Bytes(vec![])),
        (2, Value::Null),
        (
            3,
            Value::Array(vec![Value::Bytes(kind.as_bytes().to_vec())]),
        ),
    ]))
}

fn reading(commons: &str, reads: &str) -> Vec<u8> {
    encode(&fields([
        (0, Value::Bytes(commons.as_bytes().to_vec())),
        (1, Value::Bytes(vec![])),
        (2, Value::Null),
        (3, Value::Array(vec![Value::Bytes(b"ci".to_vec())])),
        (
            7,
            Value::Array(vec![Value::Bytes(reads.as_bytes().to_vec())]),
        ),
    ]))
}

/// A713: each reason, and which wins where several apply.
#[test]
fn a_genesis_says_why_it_isnt_one() {
    let ok = sim::genesis_of(&base());
    assert_eq!(reason(&ok), Ok(()));
    let top = |set: &[(i64, Value)], drop: &[i64]| {
        let kernel::cbor::Value::Map(mut map) = kernel::cbor::decode(&ok).unwrap() else {
            panic!()
        };
        for k in drop {
            map.take(*k);
        }
        for (k, v) in set {
            map.take(*k);
            map.insert(Value::Int(*k), v.clone());
        }
        encode(&Value::Map(map))
    };
    let n = |v: i64| Value::Int(v);
    assert_eq!(reason(b"\xff"), Err(NotGenesis::Bytes));
    assert_eq!(
        reason(&top(&[(7, n(0))], &[])),
        Err(NotGenesis::Bytes),
        "an unknown key"
    );
    assert_eq!(reason(&top(&[], &[6])), Err(NotGenesis::Bytes), "no nonce");
    assert_eq!(
        reason(&top(&[(4, n(0)), (0, n(2))], &[])),
        Err(NotGenesis::Parent)
    );
    assert_eq!(
        reason(&top(&[(0, n(2)), (6, Value::Bytes(vec![1; 8]))], &[])),
        Err(NotGenesis::Protocol)
    );
    assert_eq!(
        reason(&top(&[(1, n(2)), (2, Value::Array(vec![]))], &[])),
        Err(NotGenesis::Hash)
    );
    assert_eq!(
        reason(&top(&[(2, Value::Array(vec![n(0)]))], &[])),
        Err(NotGenesis::Versions)
    );
    assert_eq!(
        reason(&top(&[(2, Value::Array(vec![n(2), n(1)]))], &[])),
        Err(NotGenesis::Versions)
    );
    assert_eq!(
        reason(&top(&[(6, Value::Bytes(vec![1; 15]))], &[])),
        Err(NotGenesis::Nonce)
    );
    // Entries: the lowest name that fails either check.
    let bad = encode(&n(5));
    let ended = encode(&fields([
        (0, ghost(1).value()),
        (1, Value::Map(kernel::cbor::Map::new())),
    ]));
    assert_eq!(
        reason(&with(
            base(),
            &[
                ("seat/zz", Some(bad.clone())),
                ("ended/x", Some(ended.clone()))
            ]
        )),
        Err(NotGenesis::Ended(b"ended/x".to_vec()))
    );
    assert_eq!(
        reason(&with(
            base(),
            &[("rule/x", Some(bad.clone())), ("seat/c", Some(bad))]
        )),
        Err(NotGenesis::Entry(b"rule/x".to_vec()))
    );
    assert_eq!(
        reason(&with(base(), &[("kernel", Some(encode(&n(2))))])),
        Err(NotGenesis::Kernel)
    );
    assert_eq!(
        reason(&with(base(), &[("root/zz", Some(encode(&fields([]))))])),
        Err(NotGenesis::Root(b"root/zz".to_vec()))
    );
    assert_eq!(
        reason(&with(
            base(),
            &[("oblige/t", Some(reading("main", "other")))]
        )),
        Err(NotGenesis::Reads(b"oblige/t".to_vec()))
    );
    assert_eq!(
        reason(&with(base(), &[("rule/charter", None)])),
        Err(NotGenesis::Rule)
    );
    let only = |actions: (&str, &str)| vec![cap(actions, ("", ""))];
    let no_order = with(
        base(),
        &[
            ("seat/a", Some(seat(1, only(("p", ""))))),
            ("seat/b", Some(seat(2, only(("a", "o"))))),
        ],
    );
    assert_eq!(reason(&no_order), Err(NotGenesis::Order));
    let no_propose = with(
        base(),
        &[
            ("seat/a", Some(seat(1, only(("", "p"))))),
            ("seat/b", Some(seat(2, only(("q", "r"))))),
        ],
    );
    assert_eq!(reason(&no_propose), Err(NotGenesis::Propose));
    // One seat may waive the charter's obligation: the other holds everything but `rule/waive`.
    let but_waive = vec![
        cap(("", "rule/waive"), ("", "")),
        cap(("rule/waive\0", ""), ("", "")),
    ];
    let one_waiver = with(
        base(),
        &[
            ("seat/b", Some(seat(2, but_waive))),
            ("oblige/zz", Some(obligation("charter", "ci"))),
        ],
    );
    assert_eq!(
        reason(&one_waiver),
        Err(NotGenesis::Waive(b"oblige/zz".to_vec()))
    );
    assert_eq!(
        reason(&with(
            base(),
            &[("rule/charter", Some(encode(&sim::approvals(3))))]
        )),
        Err(NotGenesis::Open),
        "three approvals from two seats"
    );
    // Sealed: adoption's checks after the text's don't run.
    let sealed = with(
        base(),
        &[
            ("rule/charter", None),
            ("sealed", Some(encode(&fields([])))),
        ],
    );
    assert_eq!(reason(&sealed), Ok(()));
}

/// A714: grants and genesis's first charter, read through the kernel.
#[test]
fn grants_are_read_through_the_kernel() {
    let mut b = Bench::new();
    let a = b.a;
    let genesis = b.ledger.genesis().clone();
    let first = genesis.seat(b"a").unwrap();
    assert_eq!(first.key, Signer::new(SEAT).public());
    let g = b.ledger.grant(&a).unwrap();
    assert_eq!(
        (g.key, &g.caps, g.may_share),
        (first.key, &first.caps, first.may_share)
    );
    assert_eq!(
        (g.seat, g.seat_name.as_slice(), g.path.as_slice()),
        (a, &b"a"[..], &[a][..])
    );
    let narrow = vec![cap(("propose", "propose\0"), ("src/", "src0"))];
    let s = b.draft(a, 0, None, &[]);
    let s = Draft {
        kind: "share",
        body: share(&Signer::new(200).public(), narrow, false, Some(5)),
        ..s
    };
    let id = b.ledger.admit(&s.wire(&Signer::new(SEAT))).unwrap();
    let g = b.ledger.grant(&id).unwrap();
    assert_eq!(g.key, Signer::new(200).public());
    assert_eq!(g.caps.len(), 1);
    assert!(!g.may_share && g.max_events == Some(5) && g.sound);
    assert_eq!((g.seat, g.path.clone()), (a, vec![a, id]));
    assert!(b.ledger.grant(&ghost(1)).is_none());
    assert_eq!(
        genesis.commons().iter().cloned().collect::<Vec<_>>(),
        vec![b"main".to_vec()]
    );
    assert!(genesis.rules().contains_key(&b"charter"[..]));
    assert!(genesis.obligations().is_empty() && !genesis.sealed());
}
