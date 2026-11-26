//! Charter blocks, ended seats, pinned ticks and reports, case by case.
#![allow(
    clippy::type_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Map, Value, encode};
use kernel::genesis::seat_id;
use kernel::id::ENTRY;
use kernel::{Digest, Genesis, Ledger, Level, Manifest, Refused, Report, Root};
use sim::make::fields;
use sim::{Draft, Signer, cap, share};
use std::collections::BTreeMap;

fn b(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

fn all() -> Vec<Value> {
    vec![cap(("", ""), ("", ""))]
}

fn seat(n: u64) -> Vec<u8> {
    encode(&share(&Signer::new(n).public(), all(), true, None))
}

/// Two seats, a and b, each with every power; one approval decides anything.
struct Group {
    ledger: Ledger,
    tips: BTreeMap<Digest, (i64, Digest)>,
    keys: BTreeMap<Digest, u64>,
    entries: BTreeMap<String, Vec<u8>>,
    charter: Digest,
    time: i64,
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
        }
    }

    fn seat(&self, name: &str) -> Digest {
        seat_id(&self.charter_made(name), name.as_bytes())
    }

    fn charter_made(&self, _: &str) -> Digest {
        self.ledger.genesis().id
    }

    /// Signs an event under a grant, after its last one, having seen these.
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
        let id = self
            .ledger
            .admit(&draft.wire(&Signer::new(self.keys[&under])))?;
        self.tips.insert(under, (seq, id));
        Ok(id)
    }

    fn share(&mut self, under: Digest, key: u64, endings: Vec<Value>) -> Digest {
        let mut parts = vec![
            (0, Signer::new(key).public().value()),
            (1, Value::Array(all())),
            (2, Value::Bool(true)),
        ];
        if !endings.is_empty() {
            parts.push((3, Value::Array(endings)));
        }
        let id = self.sign(under, "share", fields(parts), &[]).unwrap();
        self.keys.insert(id, key);
        id
    }

    fn digest(content: &[u8]) -> Value {
        Digest::of(ENTRY, content).value()
    }

    /// Proposes a charter change: names set to contents, or taken out.
    fn propose(
        &mut self,
        by: Digest,
        set: &[(&str, Option<Vec<u8>>)],
    ) -> (Digest, Value, Vec<Vec<u8>>) {
        let mut rows = Vec::new();
        let mut contents = Vec::new();
        let mut set: Vec<_> = set.to_vec();
        set.sort_by_key(|(n, _)| n.to_string());
        for (name, to) in &set {
            let from = self
                .entries
                .get(*name)
                .map_or(Value::Null, |c| Self::digest(c));
            let to_digest = to.as_ref().map_or(Value::Null, |c| Self::digest(c));
            rows.push(Value::Array(vec![b(name), from, to_digest]));
            contents.extend(to.clone());
        }
        let change = Value::Array(rows);
        let body = fields([
            (0, b("charter")),
            (1, Digest::of("base", b"").value()),
            (2, change.clone()),
            (
                3,
                Value::Array(contents.iter().cloned().map(Value::Bytes).collect()),
            ),
        ]);
        (
            self.sign(by, "proposal", body, &[]).unwrap(),
            change,
            contents,
        )
    }

    fn approve(&mut self, by: Digest, proposal: Digest) -> Digest {
        let body = fields([
            (0, b("approve")),
            (1, Value::Array(vec![Value::Int(0), proposal.value()])),
            (2, Digest::of("why", b"").value()),
        ]);
        self.sign(by, "ruling", body, &[proposal]).unwrap()
    }

    fn veto(&mut self, by: Digest, proposal: Digest, seen: &[Digest]) -> Digest {
        let body = fields([
            (0, b("veto")),
            (1, Value::Array(vec![Value::Int(0), proposal.value()])),
            (2, Digest::of("why", b"").value()),
        ]);
        self.sign(by, "ruling", body, &[&[proposal][..], seen].concat())
            .unwrap()
    }

    /// Lands a charter change, or a checkpoint if there is none, with pins at genesis.
    fn land(
        &mut self,
        by: Digest,
        change: Option<(Digest, Value, Vec<Vec<u8>>, &[(&str, Option<Vec<u8>>)])>,
        pins: &[(&str, Digest)],
        seen: &[Digest],
    ) -> Result<Digest, Refused> {
        let mut entries = self.entries.clone();
        let (proposal, rows) = match &change {
            Some((p, rows, _, set)) => {
                for (name, to) in set.iter() {
                    match to {
                        Some(c) => entries.insert(name.to_string(), c.clone()),
                        None => entries.remove(*name),
                    };
                }
                (p.value(), rows.clone())
            }
            None => (Value::Null, Value::Array(vec![])),
        };
        let root: Manifest = entries
            .iter()
            .map(|(n, c)| (n.as_bytes().to_vec(), Digest::of(ENTRY, c)))
            .collect();
        let mut pin = Map::new();
        for (commons, block) in pins {
            pin.insert(b(commons), block.value());
        }
        let body = fields([
            (0, self.charter.value()),
            (1, rows),
            (2, root.root(Root::Full).value()),
            (3, proposal),
            (4, Value::Map(pin)),
        ]);
        let mut seen = seen.to_vec();
        if let Some((p, ..)) = &change {
            seen.push(*p);
        }
        let id = self.sign(by, "charter", body, &seen)?;
        self.charter = id;
        self.entries = entries;
        Ok(id)
    }

    fn level(&self, id: &Digest) -> Level {
        self.ledger.line(&self.charter).unwrap().level(id).unwrap()
    }
}

fn ended(seat: Digest, honor: &[(Digest, Digest)]) -> Vec<u8> {
    let mut map = Map::new();
    for (g, e) in honor {
        map.insert(g.value(), e.value());
    }
    encode(&fields([(0, seat.value()), (1, Value::Map(map))]))
}

#[test]
fn ended_must_name_a_seat_that_has_ended_under_its_name() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let pins = [("main", genesis)];
    // Naming b, alive, under b's name.
    let set: &[(&str, Option<Vec<u8>>)] = &[("ended/b", Some(ended(bb, &[])))];
    let (p, rows, contents) = g.propose(a, set);
    g.approve(a, p);
    let before = g.charter;
    assert!(
        g.land(a, Some((p, rows, contents, set)), &pins, &[])
            .is_err()
    );
    g.charter = before;
    // Ending b, but naming the entry for a.
    let gone = Some(seat(3));
    let set: &[(&str, Option<Vec<u8>>)] =
        &[("ended/a", Some(ended(bb, &[]))), ("seat/b", gone.clone())];
    let (p, rows, contents) = g.propose(a, set);
    g.approve(a, p);
    assert!(
        g.land(a, Some((p, rows, contents, set)), &pins, &[])
            .is_err()
    );
    // Rightly.
    let set: &[(&str, Option<Vec<u8>>)] = &[("ended/b", Some(ended(bb, &[]))), ("seat/b", gone)];
    let (p, rows, contents) = g.propose(a, set);
    g.approve(a, p);
    g.land(a, Some((p, rows, contents, set)), &pins, &[])
        .unwrap();
}

#[test]
fn what_an_ended_entry_names_is_in_reach() {
    let mut g = Group::new();
    let a = g.seat("a");
    let unknown = Digest::of("event", b"nowhere");
    let set: &[(&str, Option<Vec<u8>>)] = &[("ended/b", Some(ended(g.seat("b"), &[(a, unknown)])))];
    let mut rows = Vec::new();
    let content = set[0].1.clone().unwrap();
    rows.push(Value::Array(vec![
        b("ended/b"),
        Value::Null,
        Group::digest(&content),
    ]));
    let body = fields([
        (0, b("charter")),
        (1, Digest::of("base", b"").value()),
        (2, Value::Array(rows)),
        (3, Value::Array(vec![Value::Bytes(content)])),
    ]);
    assert_eq!(
        g.sign(a, "proposal", body, &[]),
        Err(Refused::Missing(vec![unknown]))
    );
}

#[test]
fn a_charter_block_cites_what_it_ends() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let pins = [("main", genesis)];
    let session = g.share(bb, 7, vec![]);
    let (target, ..) = g.propose(a, &[("policy/x", Some(vec![1]))]);
    let veto = g.veto(session, target, &[]);
    // b's seat ends, honoring only its own first event: the session's veto isn't honored, but the
    // block that ends it reached it, so it still closes.
    // Its root goes with it: a root names a live seat.
    let set: &[(&str, Option<Vec<u8>>)] = &[
        ("seat/b", None),
        ("root/b", None),
        ("ended/b", Some(ended(bb, &[(bb, session)]))),
    ];
    let (p, rows, contents) = g.propose(a, set);
    g.approve(a, p);
    g.land(a, Some((p, rows, contents, set)), &pins, &[veto])
        .unwrap();
    assert_eq!(g.level(&veto), Level::Closing);
    assert!(!g.ledger.line(&g.charter).unwrap().is_open(&target));
    // Another charter block, made later, reaches it too; that alone wouldn't have cited it.
    let check = g.land(a, None, &pins, &[veto]).unwrap();
    assert_eq!(
        g.ledger.line(&check).unwrap().level(&veto),
        Some(Level::Closing)
    );
}

#[test]
fn a_report_is_matched_only_by_its_own_change() {
    let mut g = Group::new();
    let a = g.seat("a");
    let genesis = g.ledger.genesis().id;
    let change = |to: u8| {
        Value::Array(vec![Value::Array(vec![
            b("x"),
            Value::Null,
            Digest::of(ENTRY, &[to]).value(),
        ])])
    };
    let propose = |g: &mut Group, to| {
        let body = fields([
            (0, b("main")),
            (1, Manifest::new().root(Root::Full).value()),
            (2, change(to)),
        ]);
        g.sign(a, "proposal", body, &[]).unwrap()
    };
    let (one, two) = (propose(&mut g, 1), propose(&mut g, 2));
    g.approve(a, one);
    g.approve(a, two);
    let root = Manifest::new()
        .with(b"x", Some(Digest::of(ENTRY, &[1])))
        .root(Root::Full);
    let report = |naming: Digest| {
        fields([
            (0, b("main")),
            (1, Value::Int(1)),
            (2, genesis.value()),
            (3, change(1)),
            (4, root.value()),
            (5, Value::Null),
            (6, naming.value()),
        ])
    };
    let block = Report {
        commons: b"main".to_vec(),
        height: 1,
        prev: genesis,
        change: vec![],
        root,
        outside: None,
        proposal: None,
    }
    .id();
    let wrong = g.sign(a, "block", report(two), &[two]).unwrap();
    let view = g.ledger.line(&genesis).unwrap();
    assert_eq!(view.chain(b"main").unwrap().0, vec![genesis, block]);
    assert_eq!(view.status(&block), "unmatched");
    assert!(
        view.is_open(&one),
        "only a matched block carries a change out"
    );
    assert_eq!(view.level(&wrong), Some(Level::Full));
}

#[test]
fn a_pinned_tick_ends_for_good() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let clock = g.share(a, 8, vec![]);
    let expiring = g.share(
        bb,
        9,
        vec![Value::Array(vec![Value::Int(0), b("main"), Value::Int(1)])],
    );
    let tick = |g: &mut Group| {
        let change = Value::Array(vec![Value::Array(vec![
            b("t"),
            Value::Null,
            Digest::of(ENTRY, &[1]).value(),
        ])]);
        let root = Manifest::new()
            .with(b"t", Some(Digest::of(ENTRY, &[1])))
            .root(Root::Full);
        let body = fields([
            (0, b("main")),
            (1, Value::Int(1)),
            (2, genesis.value()),
            (3, change),
            (4, root.value()),
            (5, Value::Null),
            (6, Value::Null),
        ]);
        let report = g.sign(clock, "block", body, &[]).unwrap();
        let id = Report {
            commons: b"main".to_vec(),
            height: 1,
            prev: genesis,
            change: vec![],
            root,
            outside: None,
            proposal: None,
        }
        .id();
        (report, id)
    };
    let (report, block) = tick(&mut g);
    let pinned = g.land(a, None, &[("main", block)], &[report]).unwrap();
    // After the tick, the session proposes.
    let late = {
        let body = fields([
            (0, b("main")),
            (1, Digest::of("base", b"").value()),
            (
                2,
                Value::Array(vec![Value::Array(vec![
                    b("y"),
                    Value::Null,
                    Digest::of(ENTRY, &[2]).value(),
                ])]),
            ),
        ]);
        g.sign(expiring, "proposal", body, &[report]).unwrap()
    };
    assert_eq!(g.level(&late), Level::None);
    // The clock's share is revoked, honoring nothing: the tick still ends the session.
    let revoke = fields([(0, clock.value()), (1, Value::Map(Map::new()))]);
    let u = g.sign(a, "unshare", revoke, &[pinned]).unwrap();
    let view = g.ledger.reach(&[u, late]).unwrap();
    assert_eq!(view.level(&late), Some(Level::None));
    assert_eq!(view.chain(b"main").unwrap().0, vec![genesis, block]);
}
