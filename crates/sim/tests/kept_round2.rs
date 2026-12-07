//! Round 2 of kept checks (A9): three kernel mutants passed every kernel and sim test. Check 8 reading a
//! charter block's own place as `charter` where its `prev` is no charter block (P325, both ways), and a ledger
//! vouching for the last copy of an id whose signature it checked rather than the copy it admitted (P29,
//! P326). Each answer here is the same in every order of offering, through waiting, a move, a clone and a
//! second copy.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::cast_possible_truncation,
    reason = "tests"
)]

use kernel::cbor::{Map, Value, encode};
use kernel::genesis::seat_id;
use kernel::id::{ENTRY, EVENT};
use kernel::ledger::Why;
use kernel::{
    Bounds, Digest, Event, Genesis, Ledger, Manifest, Offered, Record, Refused, Root, Secret,
    Verified,
};
use sim::make::fields;
use sim::{Draft, Signer, cap, share};
use std::collections::BTreeMap;

fn b(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

fn seat(n: u64) -> Vec<u8> {
    encode(&share(
        &Signer::new(n).public(),
        vec![cap(("", ""), ("", ""))],
        true,
        None,
    ))
}

/// charter.rs's two-seat group, keeping every wire it signs, admitted or not.
struct Group {
    ledger: Ledger,
    tips: BTreeMap<Digest, (i64, Digest)>,
    keys: BTreeMap<Digest, u64>,
    entries: BTreeMap<String, Vec<u8>>,
    charter: Digest,
    time: i64,
    wires: Vec<Vec<u8>>,
}

impl Group {
    fn new() -> Self {
        let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        entries.insert("seat/a".into(), seat(1));
        entries.insert("seat/b".into(), seat(2));
        entries.insert("commons/main".into(), encode(&fields([])));
        entries.insert("root/a".into(), encode(&fields([])));
        entries.insert("root/b".into(), encode(&fields([])));
        entries.insert("rule/charter".into(), encode(&sim::approvals(1)));
        entries.insert("rule/main".into(), encode(&sim::approvals(1)));
        let list: Vec<(String, Vec<u8>)> = entries.clone().into_iter().collect();
        let genesis = Genesis::read(&sim::genesis_of(&list)).unwrap();
        let mut keys = BTreeMap::new();
        keys.insert(seat_id(&genesis.id, b"a"), 1);
        keys.insert(seat_id(&genesis.id, b"b"), 2);
        Group {
            charter: genesis.id,
            ledger: Ledger::new(genesis),
            tips: BTreeMap::new(),
            keys,
            entries,
            time: 0,
            wires: Vec::new(),
        }
    }

    fn seat(&self, name: &str) -> Digest {
        seat_id(&self.ledger.genesis().id, name.as_bytes())
    }

    fn sign(
        &mut self,
        under: Digest,
        kind: &'static str,
        body: Value,
        seen: &[Digest],
    ) -> Result<Digest, Refused> {
        self.time += 1;
        let (seq, prev) = match self.tips.get(&under) {
            Some((seq, prev)) => (seq + 1, Some(*prev)),
            None => (0, None),
        };
        let draft = Draft {
            ledger: self.ledger.genesis().id,
            kind,
            under,
            seq,
            prev,
            seen: seen.to_vec(),
            body,
            time: self.time,
        };
        let wire = draft.wire(&Signer::new(self.keys[&under]));
        self.wires.push(wire.clone());
        let id = self.ledger.admit(&wire)?;
        self.tips.insert(under, (seq, id));
        Ok(id)
    }

    /// A note: an event that is no charter block.
    fn propose(&mut self, by: Digest) -> Digest {
        self.sign(by, "note", Value::Text("x".into()), &[]).unwrap()
    }

    /// A checkpoint block after `self.charter`, pins at genesis.
    fn land(&mut self, by: Digest, seen: &[Digest]) -> Result<Digest, Refused> {
        let root: Manifest = self
            .entries
            .iter()
            .map(|(n, c)| (n.as_bytes().to_vec(), Digest::of(ENTRY, c)))
            .collect();
        let mut pin = Map::new();
        pin.insert(b("main"), self.ledger.genesis().id.value());
        let body = fields([
            (0, self.charter.value()),
            (1, Value::Array(vec![])),
            (2, root.root(Root::Full).value()),
            (3, Value::Null),
            (4, Value::Map(pin)),
        ]);
        let id = self.sign(by, "charter", body, seen)?;
        self.charter = id;
        Ok(id)
    }
}

/// The answer the last wire gets when every wire is offered in `order` to a fresh ledger and drained after
/// each offer that makes a drain due: admitted, or the reason it was refused.
fn answer_in(g: &Group, order: &[usize]) -> Result<(), Refused> {
    let mut l = Ledger::new(g.ledger.genesis().clone());
    l.set_bounds(Bounds::NONE);
    let last = g.wires.len() - 1;
    let mut got: Option<Result<(), Refused>> = None;
    for &i in order {
        let w = &g.wires[i];
        let r = l.offer(w, b"a", 0);
        if i == last {
            match r {
                Offered::Admitted(_) => got = Some(Ok(())),
                Offered::Refused(why) => got = Some(Err(why)),
                _ => {}
            }
        }
        let d = l.drain();
        for (copy, why) in d.refused {
            if copy.wire == g.wires[last] {
                got = Some(Err(why));
            }
        }
        let id = Event::open(&g.wires[last])
            .map(|(body, _)| Digest::of(EVENT, &body))
            .unwrap();
        if d.admitted.contains(&id) {
            got = Some(Ok(()));
        }
    }
    got.unwrap_or(Err(Refused::Missing(vec![])))
}

/// Every order of the wires that are events, the block last or first or in the middle.
fn every_order(g: &Group) -> Vec<Vec<usize>> {
    let n = g.wires.len();
    let mut out = vec![(0..n).collect::<Vec<_>>(), (0..n).rev().collect()];
    for at in 0..n {
        let mut o: Vec<usize> = (0..n - 1).collect();
        o.insert(at, n - 1);
        out.push(o.clone());
        o.reverse();
        out.push(o);
    }
    out
}

fn same_in_every_order(g: &Group, want: &Result<(), Refused>) {
    for o in every_order(g) {
        assert_eq!(&answer_in(g, &o), want, "order {o:?}");
    }
}

/// formats §3 (P325): a block whose `prev` isn't the last block of the line in the rest of its reach is on two
/// lines with that block, `lines`. Here its `prev` is a proposal (no charter block) and its reach holds b1.
#[test]
fn p325_prev_a_proposal_with_a_block_in_reach_is_lines() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    g.land(a, &[]).unwrap();
    let p = g.propose(bb);
    g.charter = p;
    let got = g.land(a, &[]);
    assert_eq!(got, Err(Refused::NotAnEvent(Why::Lines)));
    same_in_every_order(&g, &got.map(|_| ()));
}

/// formats §3 (P325): check 13 fails a block's place only where its `prev` is neither genesis nor a charter
/// block and its reach holds no other block: `charter`.
#[test]
fn p325_prev_a_proposal_reaching_no_block_is_charter() {
    let mut g = Group::new();
    let bb = g.seat("b");
    let p = g.propose(bb);
    g.charter = p;
    let got = g.land(bb, &[]);
    assert_eq!(got, Err(Refused::NotAnEvent(Why::Charter)));
    same_in_every_order(&g, &got.map(|_| ()));
}

/// A block whose `prev` is b1 while its reach holds b2 after b1: `lines`; the same block from b1 reaching
/// only b1 is a fork, and an event.
#[test]
fn p325_prev_below_the_reachs_last_is_lines_in_every_order() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let b1 = g.land(a, &[]).unwrap();
    let b2 = g.land(a, &[]).unwrap();
    g.charter = b1;
    let got = g.land(bb, &[b2]);
    assert_eq!(got, Err(Refused::NotAnEvent(Why::Lines)));
    same_in_every_order(&g, &got.map(|_| ()));
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let b1 = g.land(a, &[]).unwrap();
    g.land(a, &[]).unwrap();
    g.charter = b1;
    let got = g.land(bb, &[b1]);
    assert!(got.is_ok(), "{got:?}");
    same_in_every_order(&g, &Ok(()));
}

// P326's flag.

fn hmac(key: &[u8; 32], parts: &[&[u8]]) -> [u8; 32] {
    use sha2::{Digest as _, Sha256};
    let pad = |x: u8| {
        let mut block = [x; 64];
        for (b, k) in block.iter_mut().zip(key) {
            *b ^= k;
        }
        block
    };
    let mut inner = Sha256::new();
    inner.update(pad(0x36));
    for part in parts {
        inner.update(part);
    }
    let mut outer = Sha256::new();
    outer.update(pad(0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

fn forge(secret: &[u8; 32], key: &kernel::PublicKey, wire: &[u8]) -> Record {
    let (body, signature) = Event::open(wire).unwrap();
    let id = Digest::of(EVENT, &body);
    let key = encode(&key.value());
    Record::from_bytes(hmac(
        secret,
        &[b"ratchet kept check v1\0", &key, id.as_bytes(), &signature],
    ))
}

/// A forged copy, offered with the secret holder's record while it waits for a reference, then moved to a
/// rebuilt ledger and drained there: admitted on the record. Neither the rebuilt ledger, a clone of it, nor
/// the honest copy offered after gives a check; and an honest event's check survives the same path.
#[test]
fn p326_the_flag_through_waiting_a_move_a_clone_and_a_second_copy() {
    const S: [u8; 32] = [21; 32];
    let secret = Secret::new(&S);
    let mut g = Group::new();
    let a = g.seat("a");
    let genesis = g.ledger.genesis().clone();
    let first = g.propose(a);
    let first_wire = g.wires[0].clone();
    // A note that has seen `first`, so it waits for it.
    let honest_id = g
        .sign(a, "note", Value::Text("y".into()), &[first])
        .unwrap();
    let honest = g.wires[1].clone();
    let (bytes, _) = Event::open(&honest).unwrap();
    let evil = Event::seal(&bytes, &Signer::new(4242).sign(&bytes));
    let key = Signer::new(1).public();
    let forged = Verified::recorded(&secret, forge(&S, &key, &evil));
    let mut old = Ledger::new(genesis.clone());
    assert!(matches!(
        old.offer_verified(&evil, b"p", 0, &forged),
        Offered::Waiting(_)
    ));
    let mut rebuilt = Ledger::new(genesis.clone());
    assert!(rebuilt.take_waiting(&mut old));
    assert!(matches!(
        rebuilt.offer(&first_wire, b"p", 1),
        Offered::Admitted(_)
    ));
    let d = rebuilt.drain();
    assert_eq!(
        d.admitted,
        vec![honest_id],
        "the forged copy admitted on its record"
    );
    assert!(
        rebuilt.verified(&honest_id).is_none(),
        "a check of a signature never made"
    );
    let cloned = rebuilt.clone();
    assert!(cloned.verified(&honest_id).is_none(), "a clone vouches");
    assert!(matches!(
        rebuilt.offer(&honest, b"q", 2),
        Offered::Admitted(_)
    ));
    assert!(matches!(
        rebuilt.offer_verified(&honest, b"q", 3, &Verified::check(&honest, &key).unwrap()),
        Offered::Admitted(_)
    ));
    assert!(
        rebuilt.verified(&honest_id).is_none(),
        "a second copy made it vouch"
    );
    // The honest copy, offered and moved with a junk record, keeps its check.
    let mut old = Ledger::new(genesis.clone());
    let junk = Verified::recorded(&secret, Record::from_bytes([1; 32]));
    assert!(matches!(
        old.offer_verified(&honest, b"p", 0, &junk),
        Offered::Waiting(_)
    ));
    let mut rebuilt = Ledger::new(genesis);
    assert!(rebuilt.take_waiting(&mut old));
    rebuilt.offer(&first_wire, b"p", 1);
    rebuilt.drain();
    assert!(
        rebuilt.clone().verified(&honest_id).is_some(),
        "an honest check lost"
    );
}

/// n - s for P-256's order n, big-endian (kept.rs's).
fn negate_s(sig: &[u8; 64]) -> [u8; 64] {
    const N: [u8; 32] = [
        0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xBC, 0xE6, 0xFA, 0xAD, 0xA7, 0x17, 0x9E, 0x84, 0xF3, 0xB9, 0xCA, 0xC2, 0xFC, 0x63,
        0x25, 0x51,
    ];
    let mut out = *sig;
    let mut borrow = 0u16;
    for i in (0..32).rev() {
        let take = u16::from(sig[32 + i]) + borrow;
        let have = u16::from(N[i]);
        borrow = u16::from(have < take);
        out[32 + i] = (have + (borrow << 8) - take) as u8;
    }
    out
}

/// formats §3 and the model's P29: a ledger gives a check "of the copy admitted". With a P-256 copy and its
/// twin both offered to one ledger, in either order and through waiting, the check is the admitted copy's,
/// whatever the second copy's signature check found. The model has no two copies of one id that both
/// verify, so its P29 can't tell; this is the kernel's.
#[test]
fn p29_the_check_is_of_the_copy_admitted_when_a_twin_is_tried_after() {
    let secret = Secret::new(&[5; 32]);
    let p256 = Signer::new(301);
    let genesis = Genesis::read(&sim::genesis(&[(
        "a",
        share(&p256.public(), vec![cap(("", ""), ("", ""))], true, None),
    )]))
    .unwrap();
    let a = genesis.seats()[0].1;
    let draft = |seq: i64, prev: Option<Digest>, seen: Vec<Digest>, text: &str| Draft {
        ledger: genesis.id,
        kind: "note",
        under: a,
        seq,
        prev,
        seen,
        body: Value::Text(text.into()),
        time: seq,
    };
    let first = draft(0, None, vec![], "first").wire(&p256);
    let first_id = Event::open(&first)
        .map(|(b, _)| Digest::of(EVENT, &b))
        .unwrap();
    let honest = draft(1, Some(first_id), vec![], "x").wire(&p256);
    let (body, sig) = Event::open(&honest).unwrap();
    let twin = Event::seal(&body, &negate_s(&sig));
    let id = Digest::of(EVENT, &body);
    let record_of = |copy: &[u8]| {
        let mut l = Ledger::new(genesis.clone());
        l.admit(&first).unwrap();
        l.admit(copy).unwrap();
        l.record_of(&id, &secret).unwrap()
    };
    let (rh, rt) = (record_of(&honest), record_of(&twin));
    assert_ne!(rh, rt);
    for (one, two, want) in [(&honest, &twin, rh), (&twin, &honest, rt)] {
        // Admitted, then the other copy tried.
        let mut l = Ledger::new(genesis.clone());
        l.admit(&first).unwrap();
        l.admit(one).unwrap();
        l.admit(two).unwrap();
        assert_eq!(
            l.record_of(&id, &secret),
            Some(want),
            "admit, then the twin"
        );
        // Both waiting for `first`, then drained.
        let mut l = Ledger::new(genesis.clone());
        l.set_bounds(Bounds::NONE);
        l.offer(one, b"p", 0);
        l.offer(two, b"q", 1);
        l.offer(&first, b"p", 2);
        l.drain();
        assert_eq!(l.record_of(&id, &secret), Some(want), "both waiting");
        // Admitted on a record, then the twin checked: still no check.
        let mut l = Ledger::new(genesis.clone());
        l.admit(&first).unwrap();
        l.admit_verified(one, &Verified::recorded(&secret, want))
            .unwrap();
        l.admit(two).unwrap();
        assert!(l.verified(&id).is_none(), "on a record, then the twin");
    }
}
