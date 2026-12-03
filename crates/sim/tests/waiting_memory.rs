//! Round 1's F5 (A721): the kernel's memory for what waits stays under the copies' charge, which the bounds
//! bound. Heap counted by a wrapping allocator, so this file is a test binary of its own.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_wrap
)]

use kernel::{Bounds, Digest, Genesis, Ledger, Offered, Record, Secret, Verified};
use sim::{Draft, Signer, cap, share, unshare};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};

struct Counting;
static LIVE: AtomicIsize = AtomicIsize::new(0);

// SAFETY: forwards to the system allocator, only counting.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size() as isize, Ordering::Relaxed);
        // SAFETY: the caller's layout, as given.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as isize, Ordering::Relaxed);
        // SAFETY: the pointer and layout the caller had from `alloc`.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Counting = Counting;

/// The heap is counted for the whole process, so one test measures at a time.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn ghost(n: u64) -> Digest {
    Digest::of("ghost", &n.to_be_bytes())
}

/// What is given with each copy offered: nothing, a keyed record, or a check made apart.
#[derive(Clone, Copy, Debug)]
enum Given {
    Nothing,
    Record,
    Check,
}

/// Offers each wire, with what is given, and gives the heap it grew by and the charge of what waits.
fn offer_all(l: &mut Ledger, wires: &[Vec<u8>], account: &[u8], given: Given) -> (f64, f64) {
    let secret = Secret::new(&[3; 32]);
    let checks: Vec<Option<Verified>> = wires
        .iter()
        .map(|w| match given {
            Given::Nothing => None,
            Given::Record => Some(Verified::recorded(&secret, Record::from_bytes([7; 32]))),
            Given::Check => Some(Verified::check(w, &Signer::new(999).public()).unwrap()),
        })
        .collect();
    let before = LIVE.load(Ordering::Relaxed);
    for (w, v) in wires.iter().zip(&checks) {
        let r = match v {
            Some(v) => l.offer_verified(w, account, 0, v),
            None => l.offer(w, account, 0),
        };
        assert!(matches!(r, Offered::Waiting(_)));
    }
    let grew = (LIVE.load(Ordering::Relaxed) - before) as f64;
    (grew, l.waiting_bytes() as f64)
}

/// Copies each naming `per` references no other names, filling `total` bytes of wire.
fn fill(per: u64, total: usize) {
    fill_with(per, total, Given::Nothing);
}

/// As [`fill`], each copy offered with what is given.
fn fill_with(per: u64, total: usize, given: Given) {
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(100).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a)])).unwrap();
    let mut l = Ledger::new(genesis);
    l.set_bounds(Bounds::NONE);
    let lid = l.genesis().id;
    let mut k = 0u64;
    let mut wires = Vec::new();
    let mut size = 0usize;
    while size < total {
        k += 2;
        let pairs: Vec<(Digest, Digest)> = (0..per / 2)
            .map(|_| {
                k += 2;
                (ghost(k), ghost(k + 1))
            })
            .collect();
        let d = Draft {
            ledger: lid,
            kind: "unshare",
            under: ghost(u64::MAX - k),
            seq: 0,
            prev: None,
            seen: vec![],
            body: unshare(&ghost(0), &pairs),
            time: 0,
        };
        let w = d.wire(&Signer::new(999));
        size += w.len();
        wires.push(w);
    }
    let (grew, charge) = offer_all(&mut l, &wires, b"evil", given);
    // The memory a copy takes: its bytes, kept once, and its indexes, and a check given with it. The charge
    // must cover it.
    eprintln!(
        "{per} references a copy, {} copies, {given:?} given: heap {grew}, charge {charge}, {:.2} of it",
        wires.len(),
        grew / charge
    );
    assert!(
        grew <= charge,
        "{per} references a copy: heap grew {grew}, charge {charge}"
    );
    drop(wires);
}

#[test]
fn memory_stays_under_the_charge() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    fill(1_800, 8 << 20);
    fill(40, 4 << 20);
    fill(2, 2 << 20);
    fill(0, 2 << 20);
}

/// Round 2's F6: accounts of 2 KiB, each copy its own. The charge counts the account's length, and the kernel
/// keeps each account once, with its copy.
#[test]
fn long_accounts_stay_under_the_charge() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(100).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a)])).unwrap();
    let mut l = Ledger::new(genesis);
    l.set_bounds(Bounds::default());
    let lid = l.genesis().id;
    let wires: Vec<Vec<u8>> = (0..2_000u64)
        .map(|k| {
            Draft {
                ledger: lid,
                kind: "note",
                under: ghost(k),
                seq: 0,
                prev: None,
                seen: vec![],
                body: kernel::cbor::Value::Int(0),
                time: 0,
            }
            .wire(&Signer::new(999))
        })
        .collect();
    let accounts: Vec<Vec<u8>> = (0..2_000u64)
        .map(|k| {
            let mut v = vec![b'x'; 2_048];
            v[..8].copy_from_slice(&k.to_be_bytes());
            v
        })
        .collect();
    let before = LIVE.load(Ordering::Relaxed);
    for (w, acc) in wires.iter().zip(&accounts) {
        assert!(matches!(l.offer(w, acc, 0), Offered::Waiting(_)));
    }
    let grew = (LIVE.load(Ordering::Relaxed) - before) as f64;
    let charge = l.waiting_bytes() as f64;
    eprintln!(
        "2 KiB accounts: heap {grew}, charge {charge}, {:.2} of it",
        grew / charge
    );
    assert!(grew <= charge, "heap {grew}, charge {charge}");
}

/// Round 1 of kept checks (A4): a copy that waits keeps the check or record given with it (formats §3, Kept
/// checks), and a check changes no charge, so what it keeps must fit under the charge too: a record holds
/// its secret's 32 bytes, nothing more. The smallest copies, a note under a grant nobody
/// holds with an empty account, leave the least room.
#[test]
fn copies_with_kept_checks_stay_under_the_charge() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for given in [Given::Record, Given::Check] {
        fill_with(1_800, 8 << 20, given);
        fill_with(40, 4 << 20, given);
        fill_with(2, 2 << 20, given);
        fill_with(0, 2 << 20, given);
        for account in [&b""[..], b"a"] {
            let all = vec![cap(("", ""), ("", ""))];
            let a = share(&Signer::new(100).public(), all, true, None);
            let genesis = Genesis::read(&sim::genesis(&[("a", a)])).unwrap();
            let mut l = Ledger::new(genesis);
            l.set_bounds(Bounds::NONE);
            let lid = l.genesis().id;
            let wires: Vec<Vec<u8>> = (0..10_000u64)
                .map(|k| {
                    Draft {
                        ledger: lid,
                        kind: "n",
                        under: ghost(k),
                        seq: 0,
                        prev: None,
                        seen: vec![],
                        body: kernel::cbor::Value::Int(0),
                        time: 0,
                    }
                    .wire(&Signer::new(999))
                })
                .collect();
            let (grew, charge) = offer_all(&mut l, &wires, account, given);
            eprintln!(
                "notes of {} bytes, account {} bytes, {given:?} given: heap {grew}, charge {charge}, {:.3} of it",
                wires[0].len(),
                account.len(),
                grew / charge
            );
            assert!(grew <= charge, "{given:?}: heap {grew}, charge {charge}");
        }
    }
}

/// Round 2 of kept checks (A5, P341): each copy offered with a record under a secret of its own, as a caller
/// with a secret for each peer or session, or one made anew, would give, the caller dropping both once
/// offered. Draft 16's record shared its caller's keyed hashes, so what waits held a secret's two hashes for
/// each copy alone: 1.05 of the charge. A record now holds the secret's 32 bytes inline, so a copy holds no
/// more than with a check.
#[test]
fn copies_each_with_a_secret_of_their_own_stay_under_the_charge() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(100).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a)])).unwrap();
    let mut l = Ledger::new(genesis);
    l.set_bounds(Bounds::NONE);
    let lid = l.genesis().id;
    let wires: Vec<Vec<u8>> = (0..10_000u64)
        .map(|k| {
            Draft {
                ledger: lid,
                kind: "n",
                under: ghost(k),
                seq: 0,
                prev: None,
                seen: vec![],
                body: kernel::cbor::Value::Int(0),
                time: 0,
            }
            .wire(&Signer::new(999))
        })
        .collect();
    let before = LIVE.load(Ordering::Relaxed);
    for (k, w) in (0u64..).zip(&wires) {
        let mut bytes = [0u8; 32];
        bytes[..8].copy_from_slice(&k.to_be_bytes());
        let v = Verified::recorded(&Secret::new(&bytes), Record::from_bytes([7; 32]));
        assert!(matches!(
            l.offer_verified(w, b"", 0, &v),
            Offered::Waiting(_)
        ));
    }
    let grew = (LIVE.load(Ordering::Relaxed) - before) as f64;
    let charge = l.waiting_bytes() as f64;
    eprintln!(
        "a secret for each copy: heap {grew}, charge {charge}, {:.3} of it",
        grew / charge
    );
    assert!(grew <= charge, "heap {grew}, charge {charge}");
}
