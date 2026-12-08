//! Round 4 of kept checks: three mutants of `arrange` passed every kernel and sim test. One that lets an item go at
//! the first copy placed of what it names, not the last; one that ties by `seq` alone, not `under` and then `seq`;
//! and one that doesn't count a verdict's `at` as named. Each is pinned here by what formats §3, Offering a batch,
//! says (A827 to A829).
//!
//!     cargo test --release -p sim --test kept_round4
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
use kernel::{Digest, Genesis, Ledger, Offered};
use sim::make::fields;
use sim::{Draft, Signer, cap, share};

const EVIL: u64 = 4242;
const SEAT: u64 = 100;
const OTHER: u64 = 102;

/// A ledger of two seats that hold every capability, and the seats, lower id first, each with its signer's seed.
fn bench() -> (Ledger, [(Digest, u64); 2]) {
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(SEAT).public(), all.clone(), true, None);
    let b = share(&Signer::new(OTHER).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a), ("b", b)])).unwrap();
    let seats = genesis.seats();
    let mut seats = [(seats[0].1, SEAT), (seats[1].1, OTHER)];
    seats.sort_by_key(|(d, _)| *d);
    (Ledger::new(genesis), seats)
}

fn draft(l: &Ledger, kind: &'static str, under: Digest, seen: Vec<Digest>, body: Value) -> Draft {
    Draft {
        ledger: l.genesis().id,
        kind,
        under,
        seq: 0,
        prev: None,
        seen,
        body,
        time: 1,
    }
}

fn note(l: &Ledger, under: Digest, seen: Vec<Digest>, text: &str) -> Draft {
    draft(l, "note", under, seen, Value::Text(text.into()))
}

/// Offers a batch in the order given, with no drain: the items that waited, with their lists.
fn waited(l: &mut Ledger, batch: &[&[u8]], order: &[usize]) -> Vec<(usize, Vec<Digest>)> {
    let mut out = Vec::new();
    for &i in order {
        if let Offered::Waiting(list) = l.offer(batch[i], b"", 0) {
            out.push((i, list));
        }
    }
    out
}

/// A827. "Of several copies of one id, an item comes after all of them", so "no event in a batch that holds all it
/// names, with what is held already, waits". A forged copy of `x` first, then the honest copy, then `y`, under the
/// seat whose id sorts first, naming `x` in `seen`. `y` goes after both copies: offered so, with no drain, nothing
/// waits. Let go at the first copy placed (mutant `arrange_first_copy`), `y` goes between them, after the forged
/// copy is refused, and waits for `x`.
#[test]
fn an_item_goes_after_every_copy_of_what_it_names() {
    let (base, [(lo, lo_key), (hi, hi_key)]) = bench();
    let x = note(&base, hi, vec![], "x");
    let x_id = Digest::of(EVENT, &x.bytes());
    let forged = x.wire(&Signer::new(EVIL));
    let honest = x.wire(&Signer::new(hi_key));
    let y = note(&base, lo, vec![x_id], "y").wire(&Signer::new(lo_key));
    for batch in [[&forged, &honest, &y], [&honest, &forged, &y]] {
        let batch: Vec<&[u8]> = batch.iter().map(|w| w.as_slice()).collect();
        let order = kernel::arrange(&batch);
        assert_eq!(order[2], 2, "`y` goes after both copies of `x`: {order:?}");
        let mut l = base.clone();
        let w = waited(&mut l, &batch, &order);
        assert!(w.is_empty(), "arranged {order:?}, offered so: {w:?} waited");
        assert_eq!(l.len(), 2, "`x` and `y` admitted");
    }
}

/// A828. "Then by `under` and `seq`, then as they came." Two events that name nothing in the batch, under two
/// seats, the higher seat's given first: the lower seat's goes first. And a chain of one seat given backwards beside
/// an event of the other: by `under`, then by `seq`. Tied by `seq` alone (mutant `arrange_seq_first`), the higher
/// seat's goes as it came.
#[test]
fn ties_go_by_under_then_seq() {
    let (base, [(lo, lo_key), (hi, hi_key)]) = bench();
    let h = note(&base, hi, vec![], "h").wire(&Signer::new(hi_key));
    let w = note(&base, lo, vec![], "w").wire(&Signer::new(lo_key));
    assert_eq!(
        kernel::arrange(&[h.as_slice(), w.as_slice()]),
        vec![1, 0],
        "by `under` first"
    );
    assert_eq!(kernel::arrange(&[w.as_slice(), h.as_slice()]), vec![0, 1]);
    // `lo`'s chain at 0 and 1, given 1 first, and `hi`'s event at 0 before both: `lo`'s 0 and 1, then `hi`'s.
    let w0 = note(&base, lo, vec![], "w0");
    let w0_id = Digest::of(EVENT, &w0.bytes());
    let w1 = Draft {
        seq: 1,
        prev: Some(w0_id),
        ..note(&base, lo, vec![], "w1")
    }
    .wire(&Signer::new(lo_key));
    let w0 = w0.wire(&Signer::new(lo_key));
    let order = kernel::arrange(&[h.as_slice(), w1.as_slice(), w0.as_slice()]);
    assert_eq!(order, vec![2, 1, 0], "`lo`'s chain, then `hi`'s");
}

/// A829. "What an item names is its references and a verdict's `at`." A verdict under the seat whose id sorts
/// first, of a charter proposal held already, whose `at` is a block `x` in the batch under the other seat, and
/// which names nothing else in it: `x` goes first. Not counting `at` (mutant `arrange_no_at`), the verdict goes
/// first, by `under`.
#[test]
fn a_verdicts_at_is_named() {
    let (base, [(lo, lo_key), (hi, hi_key)]) = bench();
    let x = note(&base, hi, vec![], "x");
    let x_id = Digest::of(EVENT, &x.bytes());
    let x = x.wire(&Signer::new(hi_key));
    let proposal = Digest::of(EVENT, b"a proposal held already");
    let body = fields([
        (0, proposal.value()),
        (1, x_id.value()),
        (2, Value::Null),
        (3, Value::Int(1)),
        (4, Value::Int(0)),
    ]);
    let v = draft(&base, "verdict", lo, vec![], body).wire(&Signer::new(lo_key));
    let ids_named = kernel::Event::open(&v)
        .and_then(|(body, _)| kernel::Event::read(&body))
        .map(|e| e.refs())
        .unwrap();
    assert!(
        !ids_named.contains(&x_id),
        "the verdict names `x` only as its `at`"
    );
    assert_eq!(
        kernel::arrange(&[v.as_slice(), x.as_slice()]),
        vec![1, 0],
        "`x`, then the verdict"
    );
    assert_eq!(kernel::arrange(&[x.as_slice(), v.as_slice()]), vec![0, 1]);
}
