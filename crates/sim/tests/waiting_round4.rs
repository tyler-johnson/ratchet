//! Round 4's point on the kernel: `drain_due` says due only when some waiting copy's list names a reference held
//! since it named it, so it never says due when a drain would do nothing (formats §3, Drain).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::Value;
use kernel::{Digest, Genesis, Ledger, Offered};
use sim::{Draft, Signer, cap, share};

const SEAT: u64 = 100;
const OTHER: u64 = 101;

fn bench() -> (Ledger, Digest, Digest) {
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(SEAT).public(), all.clone(), true, None);
    let b = share(&Signer::new(OTHER).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a), ("b", b)])).unwrap();
    let seats = genesis.seats();
    (Ledger::new(genesis), seats[0].1, seats[1].1)
}

fn draft(l: &Ledger, under: Digest, body: i64, seen: Vec<Digest>) -> Draft {
    Draft {
        ledger: l.genesis().id,
        kind: "note",
        under,
        seq: 0,
        prev: None,
        seen,
        body: Value::Int(body),
        time: 0,
    }
}

/// Round 4's D1: an admission marks what a list waits for, and a release then takes the copy out. Draft 4 said a
/// drain was due though no list named anything held; now it says due only while one does, and a drain then
/// takes the reference out of the list.
#[test]
fn a_drain_is_due_only_while_a_list_names_what_is_held() {
    let (mut l, a, b) = bench();
    let e = draft(&l, a, 0, vec![]);
    let ghost = Digest::of("ghost", b"1");
    // x waits for e alone; y waits for e and for what never comes, so its list doesn't empty.
    let x = draft(&l, b, 1, vec![e.id()]);
    let mut seen = vec![e.id(), ghost];
    seen.sort();
    let y = draft(&l, b, 2, seen);
    let (xw, yw, ew) = (
        x.wire(&Signer::new(OTHER)),
        y.wire(&Signer::new(OTHER)),
        e.wire(&Signer::new(SEAT)),
    );
    assert!(matches!(l.offer(&xw, b"p", 0), Offered::Waiting(_)));
    assert!(!l.drain_due(), "nothing held that a list names");
    assert!(matches!(l.offer(&ew, b"p", 1), Offered::Admitted(_)));
    assert!(l.drain_due(), "x's list names e, held now");
    // x is released: no list names e any more, so a drain would do nothing.
    assert_eq!(l.release(|_| false).len(), 1);
    assert!(!l.drain_due(), "due with nothing waiting");
    let d = l.drain();
    assert!(d.admitted.is_empty() && d.refused.is_empty());
    // y names e, held already: an offer lists only what isn't held, so nothing is due.
    assert!(matches!(l.offer(&yw, b"p", 2), Offered::Waiting(_)));
    assert!(!l.drain_due());
    // Both wait, then e is held: due, and a drain that admits x and takes e out of y's list ends it.
    let (mut l, ..) = bench();
    assert!(matches!(l.offer(&xw, b"p", 0), Offered::Waiting(_)));
    assert!(matches!(l.offer(&yw, b"p", 1), Offered::Waiting(_)));
    assert!(matches!(l.offer(&ew, b"p", 2), Offered::Admitted(_)));
    assert!(l.drain_due());
    let d = l.drain();
    assert_eq!(d.admitted.len(), 1, "x is admitted");
    assert!(
        !l.drain_due(),
        "y's list lost e and waits for the ghost alone"
    );
    assert_eq!(l.waiting().count(), 1);
}
