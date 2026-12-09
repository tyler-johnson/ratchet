//! R9-1 of K1's ninth round (P440, P445): what a sync's one reach over every key's shares holds. Heap counted
//! by a wrapping allocator, so this file is a test binary of its own, and one test measures at a time.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::float_arithmetic
)]

use kernel::cbor::{Value, encode};
use kernel::genesis::seat_id;
use kernel::{Digest, Genesis, Ledger};
use sim::make::fields;
use sim::{Draft, Signer};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(by: usize) {
    let n = NOW.fetch_add(by, Relaxed) + by;
    PEAK.fetch_max(n, Relaxed);
}

// SAFETY: forwards to the system allocator, only counting.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        // SAFETY: the caller's layout, as given.
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            grew(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        // SAFETY: the caller's layout, as given.
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            grew(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the pointer and layout the caller had from `alloc`.
        unsafe { System.dealloc(p, l) };
        NOW.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        // SAFETY: the pointer and layout the caller had from `alloc`, and its new size.
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() {
            if new >= l.size() {
                grew(new - l.size());
            } else {
                NOW.fetch_sub(l.size() - new, Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static A: Counting = Counting;

/// The heap is counted for the whole process, so one test measures at a time.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What `f` returns, and the most the heap held above what it held before, in bytes.
fn peak<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let base = NOW.load(Relaxed);
    PEAK.store(base, Relaxed);
    let out = f();
    (out, PEAK.load(Relaxed).saturating_sub(base))
}

fn env(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn int(n: i64) -> Value {
    Value::Int(n)
}

fn everything() -> Vec<Value> {
    vec![sim::cap(("", ""), ("", ""))]
}

/// Seats a and b, each a root, on a ledger whose genesis lists versions 1 to 3, with `kernel` set to 3.
struct Group {
    ledger: Ledger,
    entries: Vec<(String, Vec<u8>)>,
    keys: BTreeMap<Digest, u64>,
    tips: BTreeMap<Digest, (i64, Digest)>,
    time: i64,
}

impl Group {
    fn new() -> Group {
        let mut all: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for (n, name) in ["a", "b"].iter().enumerate() {
            let public = Signer::new(100 + n as u64).public();
            all.insert(
                format!("seat/{name}"),
                encode(&sim::share(&public, everything(), true, None)),
            );
            all.insert(format!("root/{name}"), encode(&fields([])));
        }
        let every = Value::Array(vec![Value::Bytes(Vec::new()), Value::Null]);
        let one = Value::Array(vec![
            int(3),
            Value::Bytes(b"approve".to_vec()),
            every,
            int(1),
            int(0),
        ]);
        all.insert("commons/main".into(), encode(&fields([])));
        all.insert("rule/charter".into(), encode(&one));
        all.insert("kernel".into(), encode(&int(3)));
        let entries: Vec<(String, Vec<u8>)> = all.into_iter().collect();
        let versions = vec![int(1), int(2), int(3)];
        let genesis = Genesis::read(&sim::genesis_listing(&entries, versions)).unwrap();
        let ledger = Ledger::new(genesis);
        let id = ledger.genesis().id;
        let keys = ["a", "b"]
            .iter()
            .enumerate()
            .map(|(n, name)| (seat_id(&id, name.as_bytes()), 100 + n as u64))
            .collect();
        Group {
            ledger,
            entries,
            keys,
            tips: BTreeMap::new(),
            time: 0,
        }
    }

    fn seat(&self, name: &str) -> Digest {
        seat_id(&self.ledger.genesis().id, name.as_bytes())
    }

    fn add(&mut self, under: Digest, kind: &'static str, body: Value, seen: &[Digest]) -> Digest {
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
        let id = self
            .ledger
            .admit(&draft.wire(&Signer::new(self.keys[&under])))
            .unwrap();
        self.tips.insert(under, (draft.seq, id));
        id
    }

    /// A share under a grant for a key, naming these besides its chain.
    fn share(&mut self, under: Digest, key: u64, may_share: bool, seen: &[Digest]) -> Digest {
        let public = Signer::new(key).public();
        let max = (!may_share).then_some(20);
        let id = self.add(
            under,
            "share",
            sim::share(&public, everything(), may_share, max),
            seen,
        );
        self.keys.insert(id, key);
        id
    }
}

struct Mem {
    blobs: BTreeMap<String, Vec<u8>>,
    listing: BTreeMap<String, String>,
}

impl client::store::Store for Mem {
    fn local(&self) -> client::Result<Option<String>> {
        Ok(Some("v".into()))
    }
    fn listing(&self, _: &str) -> client::Result<client::store::Listing> {
        Ok(self.listing.clone())
    }
    fn read(&self, ids: &[String]) -> client::Result<Vec<Vec<u8>>> {
        Ok(ids.iter().map(|i| self.blobs[i].clone()).collect())
    }
    fn put(&self, _: &[u8]) -> client::Result<String> {
        unimplemented!()
    }
    fn commit(&self, _: &client::store::Listing, _: &[String], _: &str) -> client::Result<String> {
        unimplemented!()
    }
    fn advance(&self, _: &str, _: Option<&str>) -> client::Result<()> {
        unimplemented!()
    }
    fn fetch(&self, _: &str) -> client::Result<Option<String>> {
        unimplemented!()
    }
    fn join(&self, _: Option<&str>, _: Option<&str>) -> client::Result<Option<String>> {
        unimplemented!()
    }
    fn push(
        &self,
        _: &str,
        _: &str,
        _: &[client::store::Update],
    ) -> client::Result<client::store::Pushed> {
        unimplemented!()
    }
    fn has_remote(&self, _: &str) -> client::Result<bool> {
        Ok(false)
    }
    fn local_dir(&self) -> client::Result<std::path::PathBuf> {
        Ok(std::env::temp_dir())
    }
}

/// The client's state of the group's ledger, holding these events.
fn client_state(g: &Group, made: &[Digest]) -> client::state::State {
    let mut blobs = BTreeMap::new();
    let mut listing = BTreeMap::new();
    let versions = vec![int(1), int(2), int(3)];
    blobs.insert("g".to_string(), sim::genesis_listing(&g.entries, versions));
    listing.insert(client::store::GENESIS.to_string(), "g".to_string());
    for id in made {
        let k = client::hex::digest(id);
        blobs.insert(k.clone(), g.ledger.wire(id).unwrap().to_vec());
        listing.insert(client::store::event_path(id), k);
    }
    client::state::State::load(&Mem { blobs, listing }, None).unwrap()
}

/// What a sync reads of every share key: the choice for each, read together (P440).
fn every_choice(state: &client::state::State) -> usize {
    let view = state.view().unwrap();
    let keys: Vec<(kernel::PublicKey, Option<Digest>)> =
        state.share_keys().into_iter().map(|k| (k, None)).collect();
    state
        .key_choices(&view, &keys)
        .iter()
        .filter(|c| c.stuck())
        .count()
}

/// The sizes a reach bound is measured at, from `REACH_K` (as `REACH_K=40000`): 5,000 to 40,000 shares by
/// default, each twice the last.
fn sizes() -> Vec<usize> {
    std::env::var("REACH_K")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![5_000, 10_000, 20_000, 40_000])
}

/// What a sync's choice over every key holds at most, for a world of `made`: the bytes, and the state's own.
fn measure(label: &str, k: usize, g: &Group, made: &[Digest]) -> (usize, usize, usize) {
    let base = NOW.load(Relaxed);
    let state = client_state(g, made);
    let held = NOW.load(Relaxed).saturating_sub(base);
    let t = std::time::Instant::now();
    let (stuck, bytes) = peak(|| every_choice(&state));
    let secs = t.elapsed().as_secs_f64();
    eprintln!(
        "{label}: {k} shares, {} events: the state holds {:.1} MB; every key's choice at once held {:.2} MB more \
         at most ({:.3} of the state), {secs:.2}s, {stuck} stuck; K x K bits would be {:.1} MB",
        made.len(),
        held as f64 / 1e6,
        bytes as f64 / 1e6,
        bytes as f64 / held as f64,
        (k * k) as f64 / 8e6,
    );
    (k, bytes, held)
}

/// P456's bound on what a sync's choice holds: at most half what the state holds, at every size, and growing
/// about as the shares do, at most 2.5 times for each doubling of them, never as their square.
fn bounded(label: &str, rows: &[(usize, usize, usize)]) {
    for (k, bytes, held) in rows {
        assert!(
            *bytes * 2 <= *held,
            "{label}: at {k} shares the sync's choice held {bytes} bytes, more than half the state's {held}"
        );
    }
    for pair in rows.windows(2) {
        let ((k0, b0, _), (k1, b1, _)) = (pair[0], pair[1]);
        let grew = b1 as f64 / b0.max(1) as f64;
        let more = k1 as f64 / k0 as f64;
        eprintln!("{label}: {k0} to {k1} shares, memory grew {grew:.2}x for {more:.1}x the shares");
        assert!(
            grew <= 1.25 * more,
            "{label}: from {k0} to {k1} shares the sync's memory grew {grew:.2}x for {more:.1}x the shares"
        );
    }
}

/// R9-1 of K1's ninth round, ported (P440, P445, P456): one reach over every key's shares kept, for each
/// share, a bit for every share of every key, so a sync over K keys' shares held K * K / 8 bytes: 72 MB at
/// 20,000 keys of a share each, beside a state of 81 MB, and 244 MB at 40,000, more than the state's 163 MB,
/// one `may_share` share's events making it so. Now no share's names of the others are kept at all, but a
/// bit a share for whether another of its key's names it, and what a sync's choice over every key holds at
/// most stays a small part of the state it reads, growing as the shares do.
#[test]
fn a_syncs_reach_holds_each_keys_shares_squared_not_every_shares() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut rows = Vec::new();
    for k in sizes() {
        let mut g = Group::new();
        let b = g.seat("b");
        let q = g.share(b, 7021, true, &[]);
        let mut made = vec![q];
        for i in 0..k {
            made.push(g.share(q, 1_000_000 + i as u64, false, &[]));
        }
        rows.push(measure("keys a share each", k, &g, &made));
    }
    bounded("keys a share each", &rows);
}

/// R10-1 of K1's tenth round, ported (P456): P445 kept each share's names among its own key's shares, so a
/// griefer's `may_share` share Q under seat b making ONE key K shares on its chain, each naming the last, for
/// the same K events, made that key's names K x K bits: 63.8 MB at 20,000 shares, 0.78 of the state, and
/// 227 MB at 40,000, 1.39 of it, growing 25.3 times for 8 times the shares. Now the sync holds a bit a share
/// for whether another of the key's names it, and no share's names of the others.
#[test]
fn a_sync_over_one_key_with_many_shares_holds_about_a_bit_a_share() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut rows = Vec::new();
    for k in sizes() {
        let mut g = Group::new();
        let b = g.seat("b");
        let q = g.share(b, 7021, true, &[]);
        let mut made = vec![q];
        for _ in 0..k {
            made.push(g.share(q, 5_000_000, false, &[]));
        }
        rows.push(measure("one key", k, &g, &made));
    }
    bounded("one key", &rows);
}

/// R10-1 of K1's tenth round, ported (P456): R9-1's shape, K keys a share each on Q's chain, plus sweepers
/// naming the K shares 63 at a time (about K/62 events) and one late share for a fresh key naming the
/// sweepers' tops, kept every share's bits alive until the sweepers were read, each as wide as every key's
/// shares: 73.6 MB at 20,000 shares, 0.88 of the state, and 247 MB at 40,000, 1.47 of it. Now nothing is kept
/// of what an event reaches where no key has two shares, and what is kept is a bit a share.
#[test]
fn a_sync_over_late_names_holds_about_a_bit_a_share() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut rows = Vec::new();
    for k in sizes() {
        let mut g = Group::new();
        let b = g.seat("b");
        let q = g.share(b, 7021, true, &[]);
        let mut made = vec![q];
        let mut shares = Vec::new();
        for i in 0..k {
            let s = g.share(q, 1_000_000 + i as u64, false, &[]);
            made.push(s);
            shares.push(s);
        }
        let mut level = shares;
        while level.len() > 63 {
            let mut next = Vec::new();
            for chunk in level.chunks(63) {
                let w = g.add(b, "x.sweep", int(0), chunk);
                made.push(w);
                next.push(w);
            }
            level = next;
        }
        made.push(g.share(q, 3_000_000, false, &level));
        rows.push(measure("late names", k, &g, &made));
    }
    bounded("late names", &rows);
}

/// R9-1's late names, kept as a bound (P440, P445): what an event reaches is kept until the last event
/// naming it is read, so a ledger whose events are each named again late keeps each one's bits: K shares,
/// then N events each reaching all K, then sweepers naming them 63 at a time, and a late share for a key
/// naming the sweepers' tops, so the walk reads them all. What the sync's reach holds at most stays within
/// K x N bits, and a small cost per event read.
#[test]
fn a_reach_over_late_names_holds_at_most_a_bit_per_share_and_event() {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let k = env("REACH_FREE_K", 1_000);
    let n = env("REACH_FREE_N", 48_000);
    let mut g = Group::new();
    let b = g.seat("b");
    let q = g.share(b, 7031, true, &[]);
    let mut made = vec![q];
    for i in 0..k {
        made.push(g.share(q, 2_000_000 + i as u64, false, &[]));
    }
    let f = g.share(b, 7032, true, &[]);
    made.push(f);
    let last = made[made.len() - 2];
    let mut fill = Vec::new();
    for j in 0..n {
        let seen: Vec<Digest> = if j == 0 { vec![last] } else { Vec::new() };
        let e = g.add(f, "x.filler", int(j as i64), &seen);
        made.push(e);
        fill.push(e);
    }
    let mut level = fill;
    let mut sweepers = 0usize;
    while level.len() > 63 {
        let mut next = Vec::new();
        for chunk in level.chunks(63) {
            let w = g.add(b, "x.sweep", int(0), chunk);
            made.push(w);
            next.push(w);
            sweepers += 1;
        }
        level = next;
    }
    made.push(g.share(q, 3_000_000, false, &level));
    let state = client_state(&g, &made);
    let (_, bytes) = peak(|| every_choice(&state));
    let bits = (k * n) as f64 / 8.0;
    let per_event = 512.0 * made.len() as f64;
    eprintln!(
        "{k} shares, {n} events reaching them, {sweepers} sweepers ({} events): the sync's reach held {:.1} MB \
         at most; K x N bits is {:.1} MB, and 512 bytes an event {:.1} MB",
        made.len(),
        bytes as f64 / 1e6,
        bits / 1e6,
        per_event / 1e6
    );
    assert!(
        bytes as f64 <= bits + per_event,
        "the reach held {bytes} bytes, past K x N bits and 512 bytes an event"
    );
}
