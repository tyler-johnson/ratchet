//! Round 3 of kept checks: two kernel mutants passed every kernel and sim test. A drain that drops a copy's
//! check when the copy still waits (P347), and a check that stands for any signature of its key and id
//! (P293). Each is pinned here by what the text promises, with the order `arrange` gives copies of one id,
//! which the text left unsaid (P386).
//!
//!     cargo test --release -p sim --test kept_round3
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "tests"
)]

use kernel::cbor::Value;
use kernel::id::EVENT;
use kernel::{Digest, Event, Genesis, Ledger, Offered, Record, Secret, Verified};
use sim::{Draft, Signer, cap, share};

const SECRET: [u8; 32] = [11; 32];
const EVIL: u64 = 4242;
const SEAT: u64 = 100;
const OTHER: u64 = 102;

fn bench() -> (Ledger, Digest, Digest) {
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(SEAT).public(), all.clone(), true, None);
    let b = share(&Signer::new(OTHER).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a), ("b", b)])).unwrap();
    let seats = genesis.seats();
    (Ledger::new(genesis), seats[0].1, seats[1].1)
}

fn note(l: &Ledger, under: Digest, seq: i64, prev: Option<Digest>, text: &str) -> Draft {
    Draft {
        ledger: l.genesis().id,
        kind: "note",
        under,
        seq,
        prev,
        seen: vec![],
        body: Value::Text(text.into()),
        time: seq,
    }
}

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

/// The record the secret's holder makes of any copy, under the key it names.
fn forge(secret: &[u8; 32], key: &kernel::PublicKey, wire: &[u8]) -> Record {
    let (body, signature) = Event::open(wire).unwrap();
    let id = Digest::of(EVENT, &body);
    let key = kernel::cbor::encode(&key.value());
    Record::from_bytes(hmac(
        secret,
        &[b"ratchet kept check v1\0", &key, id.as_bytes(), &signature],
    ))
}

/// P347 ("A copy given a check keeps it": none but one given, carried by a move) and formats §3's P28
/// ("a copy given a check that holds is checked neither by that call nor by a drain or rebuild"): the check
/// stays with a copy through every try while it waits, not only the first. The kernel's tests let a drain
/// that drops a copy's check when the copy still waits live (mutant `drain_drops`): with an honest check it
/// costs a signature check and no answer, but with the secret holder's record (P345, the one thing given
/// that changes an answer) it does. A copy given the holder's record, missing its grant and what it has
/// seen; the grant comes, a drain tries it and it still waits; then what it has seen comes, and the drain
/// admits it on the record it was given.
#[test]
fn a_copy_keeps_its_record_through_a_drain_that_leaves_it_waiting() {
    let secret = Secret::new(&SECRET);
    let (base, a, b) = bench();
    let share_key = Signer::new(300);
    let all = vec![cap(("", ""), ("", ""))];
    let s = Draft {
        ledger: base.genesis().id,
        kind: "share",
        under: a,
        seq: 0,
        prev: None,
        seen: vec![],
        body: share(&share_key.public(), all, false, None),
        time: 0,
    };
    let seen = note(&base, b, 0, None, "seen");
    let under = Draft {
        seen: vec![seen.id()],
        ..note(&base, s.id(), 0, None, "y")
    };
    let evil = under.wire(&Signer::new(EVIL));
    let record = Verified::recorded(&secret, forge(&SECRET, &share_key.public(), &evil));
    let mut both = vec![s.id(), seen.id()];
    both.sort();
    let mut l = base.clone();
    assert_eq!(
        l.offer_verified(&evil, b"p", 0, &record),
        Offered::Waiting(both)
    );
    assert_eq!(
        l.offer(&s.wire(&Signer::new(SEAT)), b"p", 1),
        Offered::Admitted(s.id())
    );
    let first = l.drain();
    assert!(first.admitted.is_empty(), "{:?}", first.admitted);
    assert!(
        first.refused.is_empty(),
        "the first drain refused {:?}",
        first.refused
    );
    assert_eq!(
        l.waiting().count(),
        1,
        "the copy still waits for what it has seen"
    );
    assert_eq!(
        l.offer(&seen.wire(&Signer::new(OTHER)), b"p", 2),
        Offered::Admitted(seen.id())
    );
    let second = l.drain();
    assert!(
        second.refused.is_empty(),
        "the copy lost the record it was given at a try that left it waiting: refused {:?}",
        second.refused.iter().map(|(_, r)| r).collect::<Vec<_>>()
    );
    assert_eq!(
        second.admitted,
        vec![under.id()],
        "admitted on the record it was given"
    );
}

/// Formats §3 (Kept checks): trying takes a check "only where it is of the bytes tried and their
/// grant's key", and a check is of one signature, as A761 says of a record. The kernel's tests pin that for
/// records and for a check under another key, but not for a check of the same key and id with another
/// signature: a check that ignores the signature (mutant `checked_no_sig`) lives, and admits a copy whose
/// signature its key never made. The honest copy's check, given with a forged copy of the same body.
#[test]
fn a_check_stands_for_one_signature() {
    use kernel::Refused;
    use kernel::ledger::Why;
    let (base, a, _) = bench();
    let d = note(&base, a, 0, None, "x");
    let honest = d.wire(&Signer::new(SEAT));
    let evil = d.wire(&Signer::new(EVIL));
    let check = Verified::check(&honest, &Signer::new(SEAT).public()).unwrap();
    let mut l = base.clone();
    assert_eq!(
        l.admit_verified(&evil, &check),
        Err(Refused::NotAnEvent(Why::Signature)),
        "a forged copy admitted on the honest copy's check"
    );
    let mut l = base.clone();
    assert_eq!(
        l.offer_verified(&evil, b"p", 0, &check),
        Offered::Refused(Refused::NotAnEvent(Why::Signature)),
        "a forged copy offered with the honest copy's check"
    );
    assert!(l.is_empty());
}

/// Formats §3, Offering a batch (P386): `arrange` keeps no id's copies together; each item goes by what it names
/// among the batch, then its own `under`, `seq` and place. Two ids at one `under` and `seq`, a fork, one with a
/// forged copy beside it: the copies of `x` are first and last, with `z` between them, in either order given.
#[test]
fn arrange_keeps_no_ids_copies_together() {
    let (base, a, _) = bench();
    let x = note(&base, a, 0, None, "x");
    let z = note(&base, a, 0, None, "z");
    let honest = x.wire(&Signer::new(SEAT));
    let forged = x.wire(&Signer::new(EVIL));
    let fork = z.wire(&Signer::new(SEAT));
    let batch: [&[u8]; 3] = [&honest, &fork, &forged];
    assert_eq!(kernel::arrange(&batch), vec![0, 1, 2]);
    let batch: [&[u8]; 3] = [&forged, &fork, &honest];
    assert_eq!(kernel::arrange(&batch), vec![0, 1, 2]);
}
