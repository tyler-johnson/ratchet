//! Measures the kernel on a busy generated world: `cargo run --release -p sim --bin cost [events]
//! [kernel version]`, under version 2 unless 1 is given.
//!
//! Eight seats each work through a session. Each round, a session proposes a change to `main` from its
//! head, two others pass its obligation with a narrowed slice, two seats approve, and an orderer reports
//! the block. Every fortieth round the charter changes. Prints the time to admit everything, then to
//! judge every proposal on the line, then to prove and check a decision at the last charter block, whole
//! and as a delta against the charter block before (`docs/proofs.md` §8, §9); run it under
//! `/usr/bin/time -l` for memory. Then each way of admitting with kept checks (formats §3), on that world and on
//! a world of notes alone; `cost [events] [version] notes` measures only the notes.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::disallowed_types,
    clippy::disallowed_methods
)]

use kernel::cbor::{Map, Value, encode};
use kernel::genesis::seat_id;
use kernel::id::{ENTRY, OBLIGATION};
use kernel::proof::{self, Checker, Outcome, Question};
use kernel::{
    Digest, Event, Genesis, Ledger, Manifest, PublicKey, Record, Report, Root, Secret, Verified,
};
use sim::make::fields;
use sim::{Draft, Signer, cap};
use std::collections::BTreeMap;
use std::time::Instant;

fn b(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

fn list(items: Vec<Value>) -> Value {
    Value::Array(items)
}

struct World {
    ledger: Ledger,
    keys: BTreeMap<Digest, u64>,
    tips: BTreeMap<Digest, (i64, Digest)>,
    wires: Vec<Vec<u8>>,
    time: i64,
}

impl World {
    fn sign(&mut self, under: Digest, kind: &'static str, body: Value, seen: &[Digest]) -> Digest {
        self.time += 1;
        let (seq, prev) = match self.tips.get(&under) {
            Some((seq, prev)) => (seq + 1, Some(*prev)),
            None => (0, None),
        };
        let mut seen: Vec<Digest> = seen.iter().copied().filter(|s| Some(*s) != prev).collect();
        seen.sort();
        seen.dedup();
        let draft = Draft {
            ledger: self.ledger.genesis().id,
            kind,
            under,
            seq,
            prev,
            seen,
            body,
            time: self.time,
        };
        let wire = draft.wire(&Signer::new(self.keys[&under]));
        let id = self.ledger.admit(&wire).unwrap();
        self.wires.push(wire);
        self.tips.insert(under, (seq, id));
        id
    }
}

fn main() {
    let target: usize = std::env::args()
        .nth(1)
        .map_or(20_000, |n| n.parse().unwrap());
    let version: i64 = std::env::args().nth(2).map_or(2, |n| n.parse().unwrap());
    let all = || vec![cap(("", ""), ("", ""))];
    let every = || list(vec![b(""), Value::Null]);
    let count = |n| {
        list(vec![
            Value::Int(3),
            b("approve"),
            every(),
            Value::Int(n),
            Value::Int(0),
        ])
    };
    let veto = list(vec![Value::Int(6), b("veto"), every(), Value::Int(0)]);
    let rule_main = list(vec![
        Value::Int(0),
        list(vec![list(vec![Value::Int(2)]), count(2), veto]),
    ]);
    let test = fields([
        (0, b("main")),
        (1, b("")),
        (2, Value::Null),
        (3, list(vec![b("test")])),
        (5, Value::Int(2)),
        (6, Value::Int(1)),
    ]);
    let test_id = Digest::of(OBLIGATION, &encode(&test));
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let seats = 8u64;
    for s in 0..seats {
        let content = sim::share(&Signer::new(100 + 2 * s).public(), all(), true, None);
        entries.push((format!("seat/s{s}"), encode(&content)));
        entries.push((format!("root/s{s}"), encode(&fields([]))));
    }
    entries.push(("commons/main".into(), encode(&fields([]))));
    entries.push(("rule/charter".into(), encode(&count(1))));
    entries.push(("rule/main".into(), encode(&rule_main)));
    entries.push(("oblige/test".into(), encode(&test)));
    entries.push(("kernel".into(), encode(&Value::Int(version))));
    let genesis_bytes = sim::genesis_listing(&entries, vec![Value::Int(1), Value::Int(2)]);
    let genesis = Genesis::read(&genesis_bytes).unwrap();
    let gid = genesis.id;
    if std::env::args().nth(3).as_deref() == Some("notes") {
        kept(
            "notes alone",
            &genesis_bytes,
            &notes(&genesis_bytes, target),
        );
        return;
    }
    let mut w = World {
        ledger: Ledger::new(genesis),
        keys: BTreeMap::new(),
        tips: BTreeMap::new(),
        wires: Vec::new(),
        time: 0,
    };
    let seat: Vec<Digest> = (0..seats)
        .map(|s| seat_id(&gid, format!("s{s}").as_bytes()))
        .collect();
    for (s, id) in seat.iter().enumerate() {
        w.keys.insert(*id, 100 + 2 * s as u64);
    }
    let mut session = Vec::new();
    for (s, id) in seat.clone().iter().enumerate() {
        let key = 1000 + 2 * s as u64;
        let body = sim::share(&Signer::new(key).public(), all(), false, None);
        let share = w.sign(*id, "share", body, &[]);
        w.keys.insert(share, key);
        session.push(share);
    }
    let start = Instant::now();
    let mut manifest = Manifest::new();
    let (mut head, mut height, mut base) = (gid, 0u64, gid);
    let mut charter = gid;
    let mut charters = vec![gid];
    let mut last: Vec<Digest> = Vec::new();
    let mut proposals = Vec::new();
    let mut round = 0usize;
    while w.wires.len() < target {
        let s = round % seats as usize;
        let name = format!("f{:03}", round % 400);
        let value = Digest::of(ENTRY, &round.to_be_bytes());
        let row = list(vec![
            b(&name),
            manifest
                .get(name.as_bytes())
                .map_or(Value::Null, |d| d.value()),
            value.value(),
        ]);
        let change = list(vec![row]);
        let body = fields([
            (0, b("main")),
            (1, manifest.root(Root::Full).value()),
            (2, change.clone()),
        ]);
        let p = w.sign(session[s], "proposal", body, &last);
        proposals.push(p);
        let proposed = manifest.with(name.as_bytes(), Some(value));
        let mut round_events = vec![p];
        for r in 1..=2 {
            let reviewer = session[(s + r) % seats as usize];
            let range = kernel::scope::Range::only(name.as_bytes());
            let root = proposed.restrict(&range).root(Root::Full);
            let next = format!("{name}\0");
            let slice = list(vec![
                Value::Null,
                b(&name),
                b(&next),
                Value::Int(0),
                root.value(),
            ]);
            let at = fields([(0, p.value()), (1, base.value())]);
            let ev = fields([
                (0, test_id.value()),
                (1, Value::Int(0)),
                (2, b("test")),
                (3, at),
                (4, list(vec![slice])),
            ]);
            round_events.push(w.sign(reviewer, "evidence", ev, &[p]));
        }
        for r in 3..=4 {
            let approver = seat[(s + r) % seats as usize];
            let body = fields([
                (0, b("approve")),
                (1, list(vec![Value::Int(0), p.value()])),
                (2, Digest::of("why", b"").value()),
            ]);
            round_events.push(w.sign(approver, "ruling", body, &[p]));
        }
        height += 1;
        let report = Report {
            commons: b"main".to_vec(),
            height,
            prev: head,
            change: Vec::new(),
            root: proposed.root(Root::Full),
            outside: None,
            proposal: None,
        };
        let body = fields([
            (0, b("main")),
            (1, Value::Int(height as i64)),
            (2, head.value()),
            (3, change),
            (4, proposed.root(Root::Full).value()),
            (5, Value::Null),
            (6, p.value()),
        ]);
        let landed = w.sign(seat[0], "block", body, &round_events);
        head = report.id();
        base = landed;
        manifest = proposed;
        last = vec![landed];
        round += 1;
        if round.is_multiple_of(40) {
            // A charter change: a note, approved, and its block, pinning main's head.
            let content = encode(&Value::Int(round as i64));
            let note = format!("note/{round}");
            let row = list(vec![
                b(&note),
                Value::Null,
                Digest::of(ENTRY, &content).value(),
            ]);
            let body = fields([
                (0, b("charter")),
                (1, Digest::of("base", b"").value()),
                (2, list(vec![row.clone()])),
                (3, list(vec![Value::Bytes(content.clone())])),
            ]);
            let q = w.sign(seat[1], "proposal", body, &last);
            let yes = fields([
                (0, b("approve")),
                (1, list(vec![Value::Int(0), q.value()])),
                (2, Digest::of("why", b"").value()),
            ]);
            let a = w.sign(seat[2], "ruling", yes, &[q]);
            entries.push((note, content));
            let text: Manifest = entries
                .iter()
                .map(|(n, c)| (n.as_bytes().to_vec(), Digest::of(ENTRY, c)))
                .collect();
            let mut pins = Map::new();
            pins.insert(b("main"), head.value());
            let block = fields([
                (0, charter.value()),
                (1, list(vec![row])),
                (2, text.root(Root::Full).value()),
                (3, q.value()),
                (4, Value::Map(pins)),
            ]);
            charter = w.sign(seat[0], "charter", block, &[a, landed]);
            charters.push(charter);
            last = vec![charter];
        }
    }
    let admitted = start.elapsed();
    let view = w.ledger.line(&charter).unwrap();
    let blocks = view.chain(b"main").unwrap().0;
    let chain = blocks.len() - 1;
    let matched = blocks
        .iter()
        .filter(|b| view.status(b) == "matched")
        .count();
    // Judgments made at pins: in a synced set, and with the blocks below read as final (O64).
    let synced: usize = blocks.iter().map(|b| view.rejudged(b).len()).sum();
    let finals: usize = blocks.iter().map(|b| view.finals(b).len()).sum();
    let start = Instant::now();
    let mut open = 0;
    let mut states = 0;
    for p in &proposals {
        let judged = view.judge(p).unwrap();
        open += usize::from(judged.open);
        states += judged.states.len();
    }
    let judged = start.elapsed();
    drop(view);
    // A proof of the decision on a proposal halfway, from the last charter block: its reach, whole.
    let question = Question::Decision(proposals[proposals.len() / 2]);
    let start = Instant::now();
    let whole = proof::prove(&w.ledger, &[charter], &question, &[]).unwrap();
    let proved = start.elapsed();
    let reach = w.ledger.reach_ids(&[charter]).unwrap().len();
    let mut checker = Checker::new(w.ledger.genesis().id, None, None, None);
    let start = Instant::now();
    let accepted = matches!(checker.check(&whole), Outcome::Accepted(_));
    let checked = start.elapsed();
    // The same as a delta against the charter block before, to a checker that holds that one's reach.
    let before = charters[charters.len().saturating_sub(2)];
    let mut follower = Checker::new(w.ledger.genesis().id, None, None, None);
    if before != gid {
        let first = proof::prove(&w.ledger, &[before], &Question::In(before), &[]).unwrap();
        assert!(matches!(follower.check(&first), Outcome::Accepted(_)));
    }
    let base: Vec<Digest> = [before].into_iter().filter(|b| *b != gid).collect();
    let delta = proof::prove(&w.ledger, &[charter], &question, &base).unwrap();
    let start = Instant::now();
    let delta_ok = matches!(follower.check(&delta), Outcome::Accepted(_));
    let delta_checked = start.elapsed();
    println!(
        "a proof at the last charter block: {reach} events, {} bytes, proved in {proved:.2?}, checked in {checked:.2?} ({}); as a delta, {} bytes, checked in {delta_checked:.2?} ({})",
        whole.len(),
        if accepted { "accepted" } else { "refused" },
        delta.len(),
        if delta_ok { "accepted" } else { "refused" },
    );
    // One ledger at a time, so the peak is one ledger's.
    let first = std::mem::replace(
        &mut w.ledger,
        Ledger::new(Genesis::read(&genesis_bytes).unwrap()),
    );
    drop(first);
    let wires = std::mem::take(&mut w.wires);
    let replayed = kept("the busy world", &genesis_bytes, &wires);
    println!(
        "version {version}: {} events, {} proposals, {chain} blocks landed ({matched} matched), {} charter blocks, {synced} judgments at pins in a synced set and {finals} with the blocks below as final: admitted in {admitted:.2?} as made, {replayed:.2?} replayed; judged every proposal ({states} obligation states, {open} open) in {judged:.2?}",
        wires.len(),
        proposals.len(),
        round / 40
    );
    drop(wires);
    let wires = notes(&genesis_bytes, target);
    kept("notes alone", &genesis_bytes, &wires);
}

/// A world of notes alone, as a team's working ledger mostly is: `n` events from the eight seats of a
/// genesis, each citing the last of another's, so what admitting costs is mostly checking signatures.
fn notes(genesis_bytes: &[u8], n: usize) -> Vec<Vec<u8>> {
    let seats = 8u64;
    let gid = Genesis::read(genesis_bytes).unwrap().id;
    let mut tips: Vec<Option<(i64, Digest)>> = vec![None; seats as usize];
    let mut wires = Vec::with_capacity(n);
    for i in 0..n {
        let s = i % seats as usize;
        let (seq, prev) = tips[s].map_or((0, None), |(q, p)| (q + 1, Some(p)));
        let seen: Vec<Digest> = tips[(s + 3) % seats as usize]
            .map(|(_, d)| d)
            .into_iter()
            .collect();
        let draft = Draft {
            ledger: gid,
            kind: "note",
            under: seat_id(&gid, format!("s{s}").as_bytes()),
            seq,
            prev,
            seen,
            body: Value::Text(format!("note {i}")),
            time: i as i64,
        };
        wires.push(draft.wire(&Signer::new(100 + 2 * s as u64)));
        tips[s] = Some((seq, draft.id()));
    }
    wires
}

/// Admits every wire as made, then again in each of the ways a caller may give the kernel a check of each
/// signature (formats §3, Kept checks), and prints the times: plainly; with records a first run kept;
/// with checks made on every core first; and the signatures alone. Each must give the same ledger, which
/// `crates/sim/tests/kept.rs` proves; here the count is compared. The plain time.
fn kept(label: &str, genesis_bytes: &[u8], wires: &[Vec<u8>]) -> std::time::Duration {
    let fresh = || Ledger::new(Genesis::read(genesis_bytes).unwrap());
    let start = Instant::now();
    let mut plain = fresh();
    for wire in wires {
        plain.admit(wire).unwrap();
    }
    let replayed = start.elapsed();
    let secret = Secret::new(&[9; 32]);
    let ids: Vec<Digest> = wires
        .iter()
        .map(|w| Digest::of(kernel::id::EVENT, &Event::open(w).unwrap().0))
        .collect();
    let start = Instant::now();
    let records: Vec<Record> = ids
        .iter()
        .map(|id| plain.record_of(id, &secret).unwrap())
        .collect();
    let recording = start.elapsed();
    let keys: Vec<PublicKey> = wires
        .iter()
        .map(|w| {
            let e = Event::read(&Event::open(w).unwrap().0).unwrap();
            plain.grant(&e.under).unwrap().key
        })
        .collect();
    let len = plain.len();
    drop(plain);
    let start = Instant::now();
    let mut with_records = fresh();
    for (wire, record) in wires.iter().zip(&records) {
        with_records
            .admit_verified(wire, &Verified::recorded(&secret, *record))
            .unwrap();
    }
    let recorded = start.elapsed();
    assert_eq!(with_records.len(), len);
    drop(with_records);
    let start = Instant::now();
    for (wire, key) in wires.iter().zip(&keys) {
        let (body, signature) = Event::open(wire).unwrap();
        assert!(key.verify(kernel::id::EVENT, &body, &signature));
    }
    let signatures = start.elapsed();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let start = Instant::now();
    let chunk = wires.len().div_ceil(threads).max(1);
    let checks: Vec<Verified> = std::thread::scope(|scope| {
        let handles: Vec<_> = wires
            .chunks(chunk)
            .zip(keys.chunks(chunk))
            .map(|(ws, ks)| {
                scope.spawn(move || {
                    ws.iter()
                        .zip(ks)
                        .map(|(w, k)| Verified::check(w, k).unwrap())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    let checked = start.elapsed();
    let mut apart = fresh();
    for (wire, check) in wires.iter().zip(&checks) {
        apart.admit_verified(wire, check).unwrap();
    }
    let checked_admitted = start.elapsed();
    assert_eq!(apart.len(), len);
    println!(
        "kept checks, {label}: {} events admitted plainly in {replayed:.2?}, of it {signatures:.2?} checking \
         signatures; with records a first run kept, {recorded:.2?} (records made in {recording:.2?}); with \
         checks made first on {threads} threads in {checked:.2?}, {checked_admitted:.2?} in all",
        wires.len(),
    );
    replayed
}
