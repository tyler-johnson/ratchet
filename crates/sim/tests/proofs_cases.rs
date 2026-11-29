//! What the proofs model can't express, at the level of bytes (`docs/proofs.md` §15, "What the model
//! simplifies"): signatures with more than one valid form, a carried copy with another signature, a kind
//! the kernel doesn't know, a ledger field that isn't a digest, a signature of the wrong length, a
//! genesis that is no ledger, size limits, one encoding, deltas, and the ledger id where it is a reference.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Map, Value, decode, encode};
use kernel::id::{EVENT, GENESIS};
use kernel::proof::{self, Checker, Outcome, Question, Refusal};
use kernel::{Digest, Genesis, Ledger};
use sim::make::fields;
use sim::{Draft, Signer, cap, share};

/// The seat's key: P-256, whose signatures have two valid forms.
const SEAT: u64 = 101;

struct Bench {
    ledger: Ledger,
    seat: Digest,
    last: Option<Digest>,
    seq: i64,
    wires: Vec<Vec<u8>>,
}

impl Bench {
    fn new() -> Self {
        let all = vec![cap(("", ""), ("", ""))];
        let seat = share(&Signer::new(SEAT).public(), all.clone(), true, None);
        let keeper = share(&Signer::new(SEAT + 2).public(), all, true, None);
        let genesis = Genesis::read(&sim::genesis(&[("a", seat), ("zz", keeper)])).unwrap();
        let seat = genesis.seats()[0].1;
        Bench {
            ledger: Ledger::new(genesis),
            seat,
            last: None,
            seq: 0,
            wires: Vec::new(),
        }
    }

    fn lid(&self) -> Digest {
        self.ledger.genesis().id
    }

    /// The next event on the seat's chain, unadmitted.
    fn draft(&self, kind: &'static str, body: Value) -> Draft {
        Draft {
            ledger: self.lid(),
            kind,
            under: self.seat,
            seq: self.seq,
            prev: self.last,
            seen: vec![],
            body,
            time: self.seq,
        }
    }

    fn add(&mut self, kind: &'static str, body: Value) -> Digest {
        let draft = self.draft(kind, body);
        let wire = draft.wire(&Signer::new(SEAT));
        let id = self.ledger.admit(&wire).unwrap();
        self.last = Some(id);
        self.seq += 1;
        self.wires.push(wire);
        id
    }

    fn proposal(&mut self, name: &str) -> Digest {
        let body = fields([
            (0, Value::Bytes(b"main".to_vec())),
            (1, Digest::of("base", b"").value()),
            (
                2,
                Value::Array(vec![Value::Array(vec![
                    Value::Bytes(name.as_bytes().to_vec()),
                    Value::Null,
                    Digest::of("content", name.as_bytes()).value(),
                ])]),
            ),
        ]);
        self.add("proposal", body)
    }

    fn checker(&self) -> Checker {
        Checker::new(self.lid(), None, None, None)
    }

    fn prove(&self, anchors: &[Digest], q: &Question, base: &[Digest]) -> Vec<u8> {
        proof::prove(&self.ledger, anchors, q, base).unwrap()
    }
}

/// A proof's map, to change.
fn parts(proof: &[u8]) -> Vec<(i64, Value)> {
    let Value::Map(map) = decode(proof).unwrap() else {
        panic!()
    };
    map.into_entries()
        .map(|(k, v)| match k {
            Value::Int(k) => (k, v),
            _ => panic!(),
        })
        .collect()
}

fn rebuild(parts: Vec<(i64, Value)>) -> Vec<u8> {
    let mut map = Map::new();
    for (k, v) in parts {
        assert!(map.insert(Value::Int(k), v));
    }
    encode(&Value::Map(map))
}

/// A proof with its events replaced, the rest as it was.
fn with_events(proof: &[u8], events: Vec<Value>) -> Vec<u8> {
    let mut parts = parts(proof);
    for (k, v) in &mut parts {
        if *k == 3 {
            *v = Value::Array(events.clone());
        }
    }
    rebuild(parts)
}

fn events(proof: &[u8]) -> Vec<Value> {
    let parts = parts(proof);
    match parts.into_iter().find(|(k, _)| *k == 3) {
        Some((_, Value::Array(items))) => items,
        _ => panic!(),
    }
}

/// An event's wire with another signature.
fn signed(wire: &Value, signature: Vec<u8>) -> Value {
    let Value::Array(parts) = wire else { panic!() };
    Value::Array(vec![
        parts[0].clone(),
        parts[1].clone(),
        Value::Bytes(signature),
    ])
}

fn body_of(wire: &Value) -> Vec<u8> {
    let Value::Array(parts) = wire else { panic!() };
    let Value::Bytes(body) = &parts[1] else {
        panic!()
    };
    body.clone()
}

fn signature_of(wire: &Value) -> Vec<u8> {
    let Value::Array(parts) = wire else { panic!() };
    let Value::Bytes(s) = &parts[2] else { panic!() };
    s.clone()
}

/// ECDSA's other valid `s`.
fn other_s(signature: &[u8]) -> Vec<u8> {
    let parsed = p256::ecdsa::Signature::from_slice(signature).unwrap();
    let other =
        p256::ecdsa::Signature::from_scalars(parsed.r().to_bytes(), (-parsed.s()).to_bytes())
            .unwrap();
    other.to_bytes().to_vec()
}

fn accepted(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Accepted(_))
}

#[test]
fn two_forms_of_a_signature_make_two_proofs_differing_only_there() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let q = Question::Decision(p);
    let one = b.prove(&[p], &q, &[]);
    let wire = &events(&one)[0];
    let other = signed(wire, other_s(&signature_of(wire)));
    let two = with_events(&one, vec![other.clone()]);
    assert_ne!(one, two);
    assert!(accepted(&b.checker().check(&one)));
    assert!(accepted(&b.checker().check(&two)));
    // Without their signatures, they are one (promise 7).
    let strip = |proof: &[u8]| {
        let events = events(proof).iter().map(|w| signed(w, vec![])).collect();
        with_events(proof, events)
    };
    assert_eq!(strip(&one), strip(&two));
}

#[test]
fn a_carried_copy_never_replaces_the_one_held() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let q = Question::In(p);
    let one = b.prove(&[p], &q, &[]);
    let held = encode(&events(&one)[0]);
    let mut checker = b.checker();
    assert!(accepted(&checker.check(&one)));
    assert_eq!(checker.held(&p), Some(held.as_slice()));
    // Another valid signature on the same bytes: accepted, and the copy held stays (A194).
    let wire = &events(&one)[0];
    let two = with_events(&one, vec![signed(wire, other_s(&signature_of(wire)))]);
    assert!(accepted(&checker.check(&two)));
    assert_eq!(checker.held(&p), Some(held.as_slice()));
    // A bad signature on the bytes carried refuses the proof, and leaves the held copy as it was.
    let bad = with_events(&one, vec![signed(wire, vec![7; 64])]);
    assert_eq!(
        checker.check(&bad),
        Outcome::Refused(Refusal::NotAnEvent(p))
    );
    assert_eq!(checker.held(&p), Some(held.as_slice()));
}

#[test]
fn a_delta_carries_what_is_new_and_whatever_held_is_outside_its_base() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let r = b.proposal("y");
    let s = b.proposal("z");
    let mut checker = b.checker();
    assert!(accepted(&checker.check(&b.prove(
        &[p],
        &Question::In(p),
        &[]
    ))));
    // Against a base it holds, only what is new.
    let delta = b.prove(&[r], &Question::Decision(r), &[p]);
    assert_eq!(events(&delta).len(), 1);
    assert!(accepted(&checker.check(&delta)));
    assert_eq!(checker.len(), 2);
    // A base it doesn't hold.
    let unheld = b.prove(&[s], &Question::In(s), &[s]);
    assert_eq!(
        b.checker().check(&unheld),
        Outcome::Refused(Refusal::NoBase)
    );
    // The same delta read alone: its base's reach is missing.
    let alone = b.prove(&[s], &Question::In(s), &[r]);
    let mut fresh = b.checker();
    assert!(accepted(&fresh.check(&b.prove(
        &[p],
        &Question::In(p),
        &[]
    ))));
    assert_eq!(fresh.check(&alone), Outcome::Refused(Refusal::NoBase));
    // A base of p while r is held: r is outside p's reach, so it must be carried (§9).
    let short = b.prove(&[s], &Question::In(s), &[r]);
    let without_r = with_events(&short, events(&short));
    let mut parts = parts(&without_r);
    for (k, v) in &mut parts {
        if *k == 6 {
            *v = Value::Array(vec![p.value()]);
        }
    }
    assert_eq!(
        checker.check(&rebuild(parts)),
        Outcome::Refused(Refusal::Missing)
    );
    // And with r carried, it is the anchors' reach less p's: accepted.
    let right = b.prove(&[s], &Question::In(s), &[p]);
    assert_eq!(events(&right).len(), 2);
    assert!(accepted(&checker.check(&right)));
}

#[test]
fn a_kind_the_kernel_doesnt_know_is_an_event_in_a_proof() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let note = b.add("note", fields([(0, Value::Text("anything".into()))]));
    for q in [Question::In(note), Question::Level(note), Question::In(p)] {
        let proof = b.prove(&[note], &q, &[]);
        assert!(accepted(&b.checker().check(&proof)), "{q:?}");
    }
    let Outcome::Accepted(level) =
        b.checker()
            .check(&b.prove(&[note], &Question::Level(note), &[]))
    else {
        panic!()
    };
    assert_eq!(
        level.said,
        proof::Said::Level(kernel::Level::None, Some(kernel::Level::None))
    );
}

#[test]
fn a_ledger_field_that_isnt_a_digest_is_no_event() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let proof = b.prove(&[p], &Question::In(p), &[]);
    let wire = &events(&proof)[0];
    let Value::Map(map) = decode(&body_of(wire)).unwrap() else {
        panic!()
    };
    let mut changed = Map::new();
    for (k, v) in map.into_entries() {
        let v = match (&k, v) {
            (Value::Int(0), Value::Bytes(mut lid)) => {
                lid.push(0);
                Value::Bytes(lid)
            }
            (_, v) => v,
        };
        changed.insert(k, v);
    }
    let body = encode(&Value::Map(changed));
    let id = Digest::of(EVENT, &body);
    let forged = Value::Array(vec![
        Value::Int(1),
        Value::Bytes(body.clone()),
        Value::Bytes(Signer::new(SEAT).sign(&body).to_vec()),
    ]);
    let bad = with_events(&proof, vec![forged]);
    assert_eq!(
        b.checker().check(&bad),
        Outcome::Refused(Refusal::NotAnEvent(id)),
        "step 3, A315"
    );
}

#[test]
fn a_signature_of_the_wrong_length_is_refused_at_admission() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let proof = b.prove(&[p], &Question::In(p), &[]);
    let wire = &events(&proof)[0];
    for length in [0, 63, 65] {
        let bad = with_events(&proof, vec![signed(wire, vec![1; length])]);
        assert_eq!(
            b.checker().check(&bad),
            Outcome::Refused(Refusal::NotAnEvent(p)),
            "length {length}: bytes, so step 1 passes it"
        );
    }
}

#[test]
fn a_genesis_that_is_no_ledger() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let proof = b.prove(&[p], &Question::In(p), &[]);
    // Genesis bytes that `Genesis::read` refuses: a parent, key 4, which forks aren't built.
    let Value::Map(map) = decode(b.ledger.genesis().bytes()).unwrap() else {
        panic!()
    };
    let mut forked = map.clone();
    assert!(forked.insert(Value::Int(4), Digest::of("parent", b"").value()));
    let genesis = encode(&Value::Map(forked));
    assert!(Genesis::read(&genesis).is_none());
    let mut parts = parts(&proof);
    for (k, v) in &mut parts {
        if *k == 1 {
            *v = Value::Bytes(genesis.clone());
        }
    }
    let bytes = rebuild(parts);
    let mut checker = Checker::new(Digest::of(GENESIS, &genesis), None, None, None);
    assert_eq!(checker.check(&bytes), Outcome::Refused(Refusal::NotALedger));
    assert_eq!(
        b.checker().check(&bytes),
        Outcome::Refused(Refusal::OtherLedger)
    );
}

#[test]
fn one_encoding_and_the_limits_of_size() {
    let mut b = Bench::new();
    let ids: Vec<Digest> = (0..65).map(|n| b.proposal(&format!("n{n}"))).collect();
    let q = Question::In(ids[0]);
    // The prover writes one encoding: strict reading takes it, and it is the same every time.
    let proof = b.prove(&ids[..64], &q, &[]);
    assert_eq!(encode(&decode(&proof).unwrap()), proof);
    assert_eq!(b.prove(&ids[..64], &q, &[]), proof);
    let mut reversed = ids[..64].to_vec();
    reversed.reverse();
    assert_eq!(b.prove(&reversed, &q, &[]), proof);
    // 64 anchors are fine, 65 aren't.
    assert!(accepted(&b.checker().check(&proof)));
    assert_eq!(
        proof::prove(&b.ledger, &ids, &q, &[]),
        Err(proof::Unprovable::Anchors)
    );
    let mut parts = parts(&proof);
    for (k, v) in &mut parts {
        if *k == 2 {
            let mut all: Vec<Digest> = ids.clone();
            all.sort();
            *v = Value::Array(all.iter().map(Digest::value).collect());
        }
    }
    let wide = rebuild(parts);
    assert_eq!(
        b.checker().check(&wide),
        Outcome::Refused(Refusal::Malformed)
    );
    // A limit on events is the checker's own.
    let mut small = Checker::new(b.lid(), None, None, Some(63));
    assert_eq!(small.check(&proof), Outcome::Refused(Refusal::TooLarge));
    let mut enough = Checker::new(b.lid(), None, None, Some(64));
    assert!(accepted(&enough.check(&proof)));
    // Every order of admission gives the same outcome.
    for seed in 0..5u64 {
        let mut rng = sim::Rng::new(seed);
        let mut checker = b.checker();
        let got = checker.check_in_order(&proof, &mut |n| rng.below(n));
        assert_eq!(got, b.checker().check(&proof));
    }
}

#[test]
fn a_grant_is_a_reference_though_nothing_else_names_it() {
    let mut b = Bench::new();
    let to = Signer::new(SEAT + 4);
    let s = b.add(
        "share",
        share(&to.public(), vec![cap(("", ""), ("", ""))], true, None),
    );
    // The share's first event names it only as its grant: no `prev`, nothing seen.
    let draft = Draft {
        ledger: b.lid(),
        kind: "note",
        under: s,
        seq: 0,
        prev: None,
        seen: vec![],
        body: fields([]),
        time: 99,
    };
    let e = b.ledger.admit(&draft.wire(&to)).unwrap();
    let proof = b.prove(&[e], &Question::In(e), &[]);
    assert_eq!(events(&proof).len(), 2, "the share and its event");
    assert!(accepted(&b.checker().check(&proof)));
    let without: Vec<Value> = events(&proof)
        .into_iter()
        .filter(|w| Digest::of(EVENT, &body_of(w)) != s)
        .collect();
    assert_eq!(
        b.checker().check(&with_events(&proof, without)),
        Outcome::Refused(Refusal::Missing)
    );
}

#[test]
fn a_status_needs_a_report_of_the_block_in_the_reach() {
    let mut b = Bench::new();
    let p = b.proposal("x");
    let change = Value::Array(vec![Value::Array(vec![
        Value::Bytes(b"x".to_vec()),
        Value::Null,
        Digest::of("content", b"x").value(),
    ])]);
    let manifest: kernel::Manifest = [(b"x".to_vec(), Digest::of("content", b"x"))]
        .into_iter()
        .collect();
    let root = manifest.root(kernel::Root::Full);
    let report = kernel::Report {
        commons: b"main".to_vec(),
        height: 1,
        prev: b.lid(),
        change: Vec::new(),
        root,
        outside: None,
        proposal: None,
    };
    let r = b.add(
        "block",
        fields([
            (0, Value::Bytes(b"main".to_vec())),
            (1, Value::Int(1)),
            (2, b.lid().value()),
            (3, change),
            (4, root.value()),
            (5, Value::Null),
            (6, Value::Null),
        ]),
    );
    let q = Question::Status {
        commons: b"main".to_vec(),
        block: report.id(),
    };
    assert!(accepted(&b.checker().check(&b.prove(&[r], &q, &[]))));
    // From before the report, the block is no subject, at the prover as at the checker.
    assert_eq!(
        proof::prove(&b.ledger, &[p], &q, &[]),
        Err(proof::Unprovable::NoSubject)
    );
}

#[test]
fn the_ledger_id_is_a_reference_but_where_an_at_a_base_or_a_prev_names_it() {
    // Genesis is no event, so wherever else the ledger id is named it is missing for good, at admission
    // as in a proof (proofs §8 step 6, formats §3).
    let mut b = Bench::new();
    let lid = b.lid();
    let mut seen = b.draft(
        "ruling",
        fields([
            (0, Value::Bytes(b"approve".to_vec())),
            (1, Value::Array(vec![Value::Int(0), b.lid().value()])),
            (2, Digest::of("reason", b"").value()),
        ]),
    );
    assert_eq!(
        b.ledger.admit(&seen.wire(&Signer::new(SEAT))),
        Err(kernel::Refused::Missing(vec![lid])),
        "a ruling on the ledger id"
    );
    let p = b.proposal("x");
    seen = b.draft("note", fields([]));
    seen.seen = vec![lid, p];
    seen.seen.sort();
    assert_eq!(
        b.ledger.admit(&seen.wire(&Signer::new(SEAT))),
        Err(kernel::Refused::Missing(vec![lid])),
        "the ledger id seen"
    );
}
