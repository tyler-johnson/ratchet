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

/// What a charter block reached stays closing at the level it had there, though the key that did it had
/// already branched: revoked later, honoring nothing, and cited by nobody who could have done the same.
#[test]
fn a_charter_block_holds_what_a_branched_key_did() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let key = g.share(a, 8, vec![]);
    // An orderer that holds only `order`, so that its block cites nothing the key did.
    let order = vec![cap(("order", "order\0"), ("", ""))];
    let body = share(&Signer::new(9).public(), order, false, None);
    let orderer = g.sign(a, "share", body, &[]).unwrap();
    g.keys.insert(orderer, 9);
    let (target, ..) = g.propose(bb, &[("policy/x", Some(vec![1]))]);
    let yes = g.approve(key, target);
    // The key branches after its approval: two events after it.
    let one = g.veto(key, target, &[]);
    g.tips.insert(key, (0, yes));
    let other = g.approve(key, target);
    assert_ne!(one, other);
    g.land(orderer, None, &[("main", genesis)], &[one, other])
        .unwrap();
    assert_eq!(
        [g.level(&yes), g.level(&one), g.level(&other)],
        [Level::Full, Level::Closing, Level::Closing]
    );
    let revoke = sim::unshare(&key, &[]);
    g.sign(a, "unshare", revoke, &[]).unwrap();
    assert_eq!(
        [g.level(&yes), g.level(&one), g.level(&other)],
        [Level::Closing; 3]
    );
}

/// A pin is the last pin, or a backed block with the last pin below it: never a block below the last.
#[test]
fn a_pin_never_goes_below_the_last() {
    let mut g = Group::new();
    let a = g.seat("a");
    let genesis = g.ledger.genesis().id;
    let mut manifest = Manifest::new();
    let mut prev = genesis;
    let mut blocks = Vec::new();
    for (height, name) in [(1, "t"), (2, "u")] {
        let change = Value::Array(vec![Value::Array(vec![
            b(name),
            Value::Null,
            Digest::of(ENTRY, &[1]).value(),
        ])]);
        manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, &[1])));
        let root = manifest.root(Root::Full);
        let body = fields([
            (0, b("main")),
            (1, Value::Int(height)),
            (2, prev.value()),
            (3, change),
            (4, root.value()),
            (5, Value::Null),
            (6, Value::Null),
        ]);
        g.sign(a, "block", body, &[]).unwrap();
        prev = Report {
            commons: b"main".to_vec(),
            height: height as u64,
            prev,
            change: vec![],
            root,
            outside: None,
            proposal: None,
        }
        .id();
        blocks.push(prev);
    }
    let top = g.land(a, None, &[("main", blocks[1])], &[]).unwrap();
    assert_eq!(
        g.ledger.line(&top).unwrap().chain(b"main").unwrap().0,
        vec![genesis, blocks[0], blocks[1]]
    );
    assert_eq!(
        g.land(a, None, &[("main", blocks[0])], &[]),
        Err(Refused::NotAnEvent(kernel::ledger::Why::Charter))
    );
    g.land(a, None, &[("main", blocks[1])], &[]).unwrap();
}

/// A773 (round 1 of kept checks, D3): an event reaches itself, so a charter block whose `prev` isn't the
/// last block of the line in the rest of its reach is on two lines with that block, and check 8 refuses it
/// `lines` before check 13 reads its place (formats §3). A fork whose reach holds no other block is an event.
#[test]
fn a_block_whose_prev_isnt_its_reachs_last_is_on_two_lines() {
    let mut g = Group::new();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let pins = [("main", genesis)];
    let b1 = g.land(a, None, &pins, &[]).unwrap();
    // From genesis again, with b1 in reach by a's own chain.
    g.charter = genesis;
    assert_eq!(
        g.land(a, None, &pins, &[]),
        Err(Refused::NotAnEvent(kernel::ledger::Why::Lines))
    );
    // From genesis again, with b1 in reach by `seen`.
    g.charter = genesis;
    assert_eq!(
        g.land(bb, None, &pins, &[b1]),
        Err(Refused::NotAnEvent(kernel::ledger::Why::Lines))
    );
    // From genesis, reaching no other block: a fork, and an event.
    g.charter = genesis;
    assert!(g.land(bb, None, &pins, &[]).is_ok());
}
