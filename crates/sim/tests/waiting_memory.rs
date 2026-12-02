//! Round 1's F5 (A721): the kernel's memory for what waits stays under the copies' charge, which the bounds
//! bound. Heap counted by a wrapping allocator, so this file is a test binary of its own.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_wrap
)]

use kernel::{Bounds, Digest, Genesis, Ledger, Offered};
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

/// Copies each naming `per` references no other names, filling `total` bytes of wire.
fn fill(per: u64, total: usize) {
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
    let before = LIVE.load(Ordering::Relaxed);
    for w in &wires {
        assert!(matches!(l.offer(w, b"evil", 0), Offered::Waiting(_)));
    }
    let after = LIVE.load(Ordering::Relaxed);
    let grew = (after - before) as f64;
    let charge = l.waiting_bytes() as f64;
    // The memory a copy takes: its bytes, kept once, and its indexes. The charge must cover it.
    eprintln!(
        "{per} references a copy, {} copies: heap {grew}, charge {charge}, {:.2} of it",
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
