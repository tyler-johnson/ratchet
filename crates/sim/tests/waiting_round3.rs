//! Round 3's attacks on draft 3, kept as tests of draft 4: `arrange`'s cost and the seats a block in the batch
//! makes (P320), a drain after an offer that admits what waits (P322), and arranged batches against in-order
//! admission. Scenarios A733, A734 and A736. A catch-up through the daemon's messages (A732) is in
//! `crates/cli/tests/serve.rs`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::type_complexity
)]

use kernel::cbor::{Map, Value, encode};
use kernel::genesis::seat_id;
use kernel::id::ENTRY;
use kernel::{Bounds, Digest, Genesis, Ledger, Manifest, Offered, Refused, Root, Unkept};
use sim::make::fields;
use sim::{Draft, Signer, cap, share};
use std::collections::{BTreeMap, BTreeSet};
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
        kind: "note",
        under,
        seq,
        prev,
        seen: vec![],
        body,
        time,
    }
}

/// `n` copies of one event under a grant nobody holds, each with another signature (so the daemon's
/// `has_event` takes each, and a precheck can't refuse any), and `m` events naming it in `seen`.
fn fan(l: &Ledger, n: usize, m: usize) -> Vec<Vec<u8>> {
    let x = draft(l, ghost(1), 0, None, Value::Int(0), 0);
    let mut out: Vec<Vec<u8>> = (0..n)
        .map(|k| x.wire(&Signer::new(2 * k as u64 + 2)))
        .collect();
    for j in 0..m {
        let mut d = draft(l, ghost(10 + j as u64), 0, None, Value::Int(j as i64), 0);
        d.seen = vec![x.id()];
        out.push(d.wire(&Signer::new(0)));
    }
    out
}

/// A733, round 3's F2: n copies of one id nobody holds and n events naming it. Draft 3's graph had n·n edges;
/// each id is now waited on once.
#[test]
fn arrange_costs_about_the_batch() {
    let (l, _, _) = bench();
    let mut times = Vec::new();
    for n in [1_000usize, 2_000, 4_000] {
        let batch = fan(&l, n, n);
        // Every item passes the daemon's precheck: it waits for a grant nobody holds.
        assert!(
            batch
                .iter()
                .all(|w| matches!(l.precheck(w), Err(Refused::Missing(_))))
        );
        let bytes: usize = batch.iter().map(Vec::len).sum();
        let refs: Vec<&[u8]> = batch.iter().map(Vec::as_slice).collect();
        let t = Instant::now();
        let order = kernel::arrange(&refs);
        let s = t.elapsed().as_secs_f64();
        assert_eq!(order.len(), 2 * n);
        eprintln!(
            "arrange: {n} copies + {n} namers, {bytes} bytes ({:.0} bytes an item): {s:.3}s",
            bytes as f64 / (2 * n) as f64
        );
        times.push(s);
    }
    // About linear: 4x the items, well under 16x the time; and fast.
    assert!(times[2] < times[0] * 8.0 + 0.05, "{times:?}");
    assert!(times[2] < 1.0, "{times:?}");
}

// ---------------------------------------------------------------------------------------------------------
// R3-2: a closed batch that `arrange` makes wait: a seat named in `seen`, made by a charter block in the batch.

fn b(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

fn seat_entry(n: u64) -> Vec<u8> {
    encode(&share(
        &Signer::new(n).public(),
        vec![cap(("", ""), ("", ""))],
        true,
        None,
    ))
}

struct Group {
    ledger: Ledger,
    tips: BTreeMap<Digest, (i64, Digest)>,
    keys: BTreeMap<Digest, u64>,
    entries: BTreeMap<String, Vec<u8>>,
    charter: Digest,
    time: i64,
    wires: Vec<(Digest, Vec<u8>)>,
}

impl Group {
    fn new() -> Self {
        let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        entries.insert("seat/a".into(), seat_entry(1));
        entries.insert("seat/b".into(), seat_entry(2));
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

    fn draft(&mut self, under: Digest, kind: &'static str, body: Value, seen: &[Digest]) -> Draft {
        self.time += 1;
        let (seq, prev) = match self.tips.get(&under) {
            Some((seq, prev)) => (seq + 1, Some(*prev)),
            None => (0, None),
        };
        Draft {
            ledger: self.ledger.genesis().id,
            kind,
            under,
            seq,
            prev,
            seen: seen.to_vec(),
            body,
            time: self.time,
        }
    }

    fn sign(
        &mut self,
        under: Digest,
        kind: &'static str,
        body: Value,
        seen: &[Digest],
    ) -> Result<Digest, Refused> {
        let d = self.draft(under, kind, body, seen);
        let wire = d.wire(&Signer::new(self.keys[&under]));
        let id = self.ledger.admit(&wire)?;
        self.tips.insert(under, (d.seq, id));
        self.wires.push((id, wire));
        Ok(id)
    }

    fn digest(content: &[u8]) -> Value {
        Digest::of(ENTRY, content).value()
    }

    /// Proposes, approves and lands a charter change setting `name` to `content`. The block's id.
    fn add_seat(&mut self, by: Digest, name: &str, content: Vec<u8>) -> Digest {
        let rows = Value::Array(vec![Value::Array(vec![
            b(name),
            Value::Null,
            Self::digest(&content),
        ])]);
        let body = fields([
            (0, b("charter")),
            (1, Digest::of("base", b"").value()),
            (2, rows.clone()),
            (3, Value::Array(vec![Value::Bytes(content.clone())])),
        ]);
        let p = self.sign(by, "proposal", body, &[]).unwrap();
        let approve = fields([
            (0, b("approve")),
            (1, Value::Array(vec![Value::Int(0), p.value()])),
            (2, Digest::of("why", b"").value()),
        ]);
        self.sign(by, "ruling", approve, &[p]).unwrap();
        let mut entries = self.entries.clone();
        entries.insert(name.to_string(), content);
        let root: Manifest = entries
            .iter()
            .map(|(n, c)| (n.as_bytes().to_vec(), Digest::of(ENTRY, c)))
            .collect();
        let mut pin = Map::new();
        pin.insert(b("main"), self.ledger.genesis().id.value());
        let body = fields([
            (0, self.charter.value()),
            (1, rows),
            (2, root.root(Root::Full).value()),
            (3, p.value()),
            (4, Value::Map(pin)),
        ]);
        let id = self.sign(by, "charter", body, &[p]).unwrap();
        self.charter = id;
        self.entries = entries;
        id
    }
}

/// A734, round 3's F5 and D2: an event naming seat c, which a charter block in the batch makes, comes after
/// the block, and no event of the closed batch waits, even with the totals full.
#[test]
fn a_seat_made_in_the_batch_counts_as_its_block() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    // The block is made under the seat whose id sorts higher; E, under the lower, sorts first.
    let (lo, hi) = if a < bb { (a, bb) } else { (bb, a) };
    let block = g.add_seat(hi, "seat/c", seat_entry(3));
    let c = seat_id(&block, b"c");
    assert!(g.ledger.grant(&c).is_some(), "the block made seat c");
    // E names seat c in `seen`, and nothing that reaches the block: an event, on genesis's line.
    let e = g.sign(lo, "note", Value::Text("e".into()), &[c]).unwrap();
    // A node that has everything before the block gets [block, E], in that order: a batch that holds all it
    // names, given in an order in which each comes after what it needs.
    let mut fresh = Ledger::new(g.ledger.genesis().clone());
    let n = g.wires.len();
    for (_, w) in &g.wires[..n - 2] {
        fresh.admit(w).unwrap();
    }
    let batch: Vec<&[u8]> = vec![g.wires[n - 2].1.as_slice(), g.wires[n - 1].1.as_slice()];
    assert_eq!(g.wires[n - 2].0, block);
    assert_eq!(g.wires[n - 1].0, e);
    let order = kernel::arrange(&batch);
    assert_eq!(order, vec![0, 1], "the block first");
    let mut full = fresh.clone();
    full.set_bounds(Bounds {
        copies: 3,
        share: 2,
        events: 0,
        bytes: usize::MAX,
    });
    for i in &order {
        assert!(matches!(
            full.offer(batch[*i], b"peer", 0),
            Offered::Admitted(_)
        ));
    }
    assert!(full.event(&e).is_some());
}

// ---------------------------------------------------------------------------------------------------------
// R3-3: an item that needs a drain first: the merge offers everything, then drains once.

/// A736, round 3's F6: an item that needs a drain first, under a full account. Offering all and draining once
/// loses it; a drain after each offer that admits what some copy waits for, as the daemon's merge does, keeps it.
#[test]
fn a_drain_after_an_admission_keeps_what_needs_it() {
    let (l0, a, bseat) = bench();
    let cd = draft(&l0, a, 0, None, Value::Text("c".into()), 0);
    let dd = draft(&l0, a, 1, Some(cd.id()), Value::Text("d".into()), 1);
    let mut ed = draft(&l0, bseat, 0, None, Value::Text("e".into()), 2);
    ed.seen = vec![dd.id()];
    let (cw, dw, ew) = (
        cd.wire(&Signer::new(SEAT)),
        dd.wire(&Signer::new(SEAT)),
        ed.wire(&Signer::new(OTHER)),
    );
    // One account may hold one copy (an honest relayer's share full, as in a catch-up: 1,250 at the daemon's).
    let mut l = l0.clone();
    l.set_bounds(Bounds {
        copies: 3,
        share: 2,
        events: 2,
        bytes: usize::MAX,
    });
    // Merge 1: D came alone; it waits for C.
    assert_eq!(l.offer(&dw, b"relay", 0), Offered::Waiting(vec![cd.id()]));
    l.drain();
    // Merge 2: [C, E]. All E names is held once this merge's drain runs; the merge offers E before it.
    let batch: Vec<&[u8]> = vec![&cw, &ew];
    let mut answers = Vec::new();
    for i in kernel::arrange(&batch) {
        answers.push(l.offer(batch[i], b"relay", 1));
    }
    l.drain();
    assert!(
        answers
            .iter()
            .any(|o| matches!(o, Offered::Unkept(Unkept::Account, _)))
    );
    assert!(l.event(&dd.id()).is_some(), "D admitted by the drain");
    assert!(
        l.event(&ed.id()).is_none(),
        "E lost though everything it names is held after this merge"
    );
    // Draining after each admission that woke something keeps it.
    let mut m = l0.clone();
    m.set_bounds(Bounds {
        copies: 3,
        share: 2,
        events: 2,
        bytes: usize::MAX,
    });
    m.offer(&dw, b"relay", 0);
    m.drain();
    for i in kernel::arrange(&batch) {
        let o = m.offer(batch[i], b"relay", 1);
        if matches!(o, Offered::Admitted(_)) && m.drain_due() {
            m.drain();
        }
    }
    assert!(m.event(&ed.id()).is_some());
}

// ---------------------------------------------------------------------------------------------------------
// R3-5: admission unchanged: random worlds in arranged batches of random sizes, with no bound, against
// in-order admission.

/// Round 3's admission check: random worlds in arranged batches of random sizes, with no bound, against
/// in-order admission; and a whole world as one arranged batch under full totals.
#[test]
fn arranged_batches_admit_what_in_order_admission_does() {
    use sim::dump;
    use sim::{Rng, world};
    for seed in 5_000..5_060u64 {
        let w = world::generate(seed, 200);
        let made = dump::read(&w);
        let mut rng = Rng::new(seed);
        let mut reference = dump::ledger(&w, w.lacking.as_deref());
        let order = dump::topological(&made, &mut rng);
        dump::admit(&mut reference, &made, &order);
        let calls = dump::shuffled(&made, &mut rng);
        let mut l = dump::ledger(&w, w.lacking.as_deref());
        l.set_bounds(Bounds::NONE);
        let mut at = 0;
        while at < calls.len() {
            let k = 1 + rng.below(40);
            let part = &calls[at..(at + k).min(calls.len())];
            at += k;
            let batch: Vec<&[u8]> = part.iter().map(|i| made[*i].wire.as_slice()).collect();
            for i in kernel::arrange(&batch) {
                l.offer(batch[i], &[(i % 3) as u8], at as u64);
            }
            l.drain();
            let mut t = l.clone();
            for c in l.waiting() {
                let list: Vec<Digest> = c.list.iter().copied().collect();
                assert_eq!(t.admit(&c.wire), Err(Refused::Missing(list)), "seed {seed}");
            }
        }
        let ids = |l: &Ledger| -> BTreeSet<Digest> {
            made.iter()
                .filter_map(|m| m.event.as_ref().map(|e| e.id))
                .filter(|id| l.event(id).is_some())
                .collect()
        };
        assert_eq!(ids(&l), ids(&reference), "seed {seed}");
        // A whole world in one arranged batch: nothing waits that in-order admission admits.
        let mut one = dump::ledger(&w, w.lacking.as_deref());
        one.set_bounds(Bounds {
            copies: 4,
            share: 2,
            events: 2,
            bytes: usize::MAX,
        });
        let batch: Vec<&[u8]> = calls.iter().map(|i| made[*i].wire.as_slice()).collect();
        for i in kernel::arrange(&batch) {
            one.offer(batch[i], b"x", 0);
        }
        one.drain();
        let lost: Vec<Digest> = ids(&reference).difference(&ids(&one)).copied().collect();
        assert!(
            lost.is_empty(),
            "seed {seed}: one closed batch lost {} events",
            lost.len()
        );
    }
}
