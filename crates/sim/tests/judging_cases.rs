//! Judging, case by case, where the model can't follow: real capabilities on regions, real tries and
//! views, real ids, and the bytes of every new kind.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Map, Value, encode};
use kernel::genesis::seat_id;
use kernel::id::{ENTRY, OBLIGATION};
use kernel::ledger::Why;
use kernel::{
    Digest, Event, Genesis, Ledger, Level, Manifest, Obligation, Refused, Root, Rule, State, Tri,
};
use sim::make::fields;
use sim::{Draft, Signer, cap};
use std::collections::BTreeMap;

fn b(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

fn int(n: i64) -> Value {
    Value::Int(n)
}

fn list(items: Vec<Value>) -> Value {
    Value::Array(items)
}

fn end(to: Option<&str>) -> Value {
    to.map_or(Value::Null, b)
}

fn every() -> Value {
    list(vec![b(""), Value::Null])
}

/// An action over every commons and these names.
fn on(action: &str, from: &str, to: Option<&str>) -> Value {
    let next = format!("{action}\0");
    cap((action, &next), (from, to.unwrap_or("")))
}

fn everything() -> Vec<Value> {
    vec![cap(("", ""), ("", ""))]
}

fn count(n: i64) -> Value {
    list(vec![int(3), b("approve"), every(), int(n), int(0)])
}

fn met_and(rule: Value) -> Value {
    list(vec![int(0), list(vec![list(vec![int(2)]), rule])])
}

/// An obligation on a region of a commons, of kind `test`, with more fields.
fn obligation(commons: &str, from: &str, to: Option<&str>, more: Vec<(i64, Value)>) -> Value {
    let mut parts = vec![
        (0, b(commons)),
        (1, b(from)),
        (2, end(to)),
        (3, list(vec![b("test")])),
    ];
    parts.extend(more);
    fields(parts)
}

fn id_of(definition: &Value) -> Digest {
    Digest::of(OBLIGATION, &encode(definition))
}

fn seat_content(n: u64, caps: Vec<Value>) -> Vec<u8> {
    encode(&sim::share(&Signer::new(n).public(), caps, true, None))
}

/// A ledger built by hand: seats by name, each a root, each signing with its own key.
struct Group {
    ledger: Ledger,
    keys: BTreeMap<Digest, u64>,
    tips: BTreeMap<Digest, (i64, Digest)>,
    time: i64,
}

fn genesis(seats: &[(&str, Vec<Value>)], entries: Vec<(&str, Vec<u8>)>) -> Option<Genesis> {
    let mut all: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (n, (name, caps)) in seats.iter().enumerate() {
        all.insert(
            format!("seat/{name}"),
            seat_content(100 + n as u64, caps.clone()),
        );
        all.insert(format!("root/{name}"), encode(&fields([])));
    }
    all.insert("commons/main".into(), encode(&fields([])));
    all.insert("rule/charter".into(), encode(&count(1)));
    // What is given replaces those.
    all.extend(entries.into_iter().map(|(n, c)| (n.to_string(), c)));
    let all: Vec<(String, Vec<u8>)> = all.into_iter().collect();
    Genesis::read(&sim::genesis_of(&all))
}

impl Group {
    fn new(seats: &[(&str, Vec<Value>)], entries: Vec<(&str, Vec<u8>)>) -> Self {
        let genesis = genesis(seats, entries).expect("adoptable");
        let mut keys = BTreeMap::new();
        for (n, (name, _)) in seats.iter().enumerate() {
            keys.insert(seat_id(&genesis.id, name.as_bytes()), 100 + n as u64);
        }
        Group {
            ledger: Ledger::new(genesis),
            keys,
            tips: BTreeMap::new(),
            time: 0,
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
        let draft = self.draft(under, kind, body, seen);
        let id = self
            .ledger
            .admit(&draft.wire(&Signer::new(self.keys[&under])))?;
        self.tips.insert(under, (draft.seq, id));
        Ok(id)
    }

    fn add(&mut self, under: Digest, kind: &'static str, body: Value, seen: &[Digest]) -> Digest {
        self.sign(under, kind, body, seen).unwrap()
    }

    fn share(&mut self, under: Digest, key: u64, caps: Vec<Value>) -> Digest {
        let body = sim::share(&Signer::new(key).public(), caps, false, None);
        let id = self.add(under, "share", body, &[]);
        self.keys.insert(id, key);
        id
    }

    /// A proposal on main, from the empty manifest, setting names to small values.
    fn propose(&mut self, by: Digest, set: &[(&str, u8)], obligations: Vec<Value>) -> Digest {
        let rows = set
            .iter()
            .map(|(n, v)| list(vec![b(n), Value::Null, Digest::of(ENTRY, &[*v]).value()]))
            .collect();
        let mut parts = vec![
            (0, b("main")),
            (1, Manifest::new().root(Root::Full).value()),
            (2, list(rows)),
        ];
        if !obligations.is_empty() {
            parts.push((4, list(obligations)));
        }
        self.add(by, "proposal", fields(parts), &[])
    }

    fn ruling(
        &mut self,
        by: Digest,
        action: &str,
        target: Vec<Value>,
        seen: &[Digest],
    ) -> Result<Digest, Refused> {
        let body = fields([
            (0, b(action)),
            (1, list(target)),
            (2, Digest::of("why", b"").value()),
        ]);
        self.sign(by, "ruling", body, seen)
    }

    fn view(&self) -> kernel::View<'_> {
        let lines = self.ledger.lines();
        assert_eq!(lines.len(), 1);
        self.ledger.line(&lines[0]).unwrap()
    }

    fn state(&self, p: &Digest, obligation: &Value) -> Option<State> {
        let judged = self.view().judge(p)?;
        judged.states.get(&id_of(obligation)).and_then(|s| s.state)
    }
}

/// The manifest a proposal from the empty one makes.
fn made(set: &[(&str, u8)]) -> Manifest {
    set.iter()
        .map(|(n, v)| (n.as_bytes().to_vec(), Digest::of(ENTRY, &[*v])))
        .collect()
}

/// A slice of the proposed version, with its real root.
fn slice(of: &Manifest, from: &str, to: Option<&str>, view: Root) -> Value {
    let range =
        kernel::scope::Range::new(from.as_bytes().to_vec(), to.map(|t| t.as_bytes().to_vec()))
            .unwrap();
    let root = of.restrict(&range).root(view);
    let v = if view == Root::Names { 1 } else { 0 };
    list(vec![Value::Null, b(from), end(to), int(v), root.value()])
}

fn evidence(
    obligation: &Value,
    result: i64,
    proposal: Digest,
    base: Digest,
    slices: Vec<Value>,
) -> Value {
    let at = fields([(0, proposal.value()), (1, base.value())]);
    fields([
        (0, id_of(obligation).value()),
        (1, int(result)),
        (2, b("test")),
        (3, at),
        (4, list(slices)),
    ])
}

// ---- bytes

fn read(kind: &'static str, body: Value) -> Option<Event> {
    let draft = Draft {
        ledger: Digest::of("ledger", b""),
        kind,
        under: Digest::of("grant", b""),
        seq: 0,
        prev: None,
        seen: vec![],
        body,
        time: 0,
    };
    Event::read(&draft.bytes())
}

#[test]
fn obligations_read_strictly() {
    let d = |more: Vec<(i64, Value)>| Obligation::read(obligation("main", "a", Some("m"), more));
    let read = d(vec![]).unwrap();
    assert_eq!(read.id, id_of(&obligation("main", "a", Some("m"), vec![])));
    assert_eq!(
        (read.at_least, read.standing, read.by.is_all()),
        (1, false, true)
    );
    let full = vec![
        (4, list(vec![b("s"), Value::Null])),
        (5, int(2)),
        (6, int(3)),
        (7, list(vec![b("side")])),
        (
            8,
            list(vec![
                list(vec![b("side"), b(""), Value::Null, int(1)]),
                list(vec![Value::Null, b("a"), b("b"), int(0)]),
            ]),
        ),
        (9, Value::Bool(true)),
        (10, Digest::of("q", b"").value()),
    ];
    let read = d(full).unwrap();
    assert!(read.standing && read.at_least == 2 && read.apart.sponsors() && read.floors.len() == 2);
    // Defaults are never written, so one definition has one id.
    for default in [
        (4, list(vec![b(""), Value::Null])),
        (5, int(1)),
        (6, int(0)),
        (9, Value::Bool(false)),
    ] {
        assert!(d(vec![default.clone()]).is_none(), "{default:?}");
    }
    assert!(d(vec![(5, int(0))]).is_none());
    assert!(d(vec![(6, int(8))]).is_none());
    assert!(
        d(vec![(7, list(vec![]))]).is_none(),
        "reads, if any, are some"
    );
    assert!(
        d(vec![(7, list(vec![b("z"), b("a")]))]).is_none(),
        "reads rise"
    );
    assert!(
        d(vec![(
            8,
            list(vec![list(vec![b("side"), b(""), Value::Null, int(0)])])
        )])
        .is_none(),
        "a floor of what isn't read"
    );
    assert!(
        d(vec![(
            8,
            list(vec![list(vec![Value::Null, b(""), Value::Null, int(2)])])
        )])
        .is_none(),
        "a view"
    );
    assert!(d(vec![(11, int(0))]).is_none(), "an unknown key");
    assert!(
        Obligation::read(obligation("main", "m", Some("a"), vec![])).is_none(),
        "an empty range"
    );
    let kinds = |k: Vec<Value>| {
        Obligation::read(fields([
            (0, b("main")),
            (1, b("")),
            (2, Value::Null),
            (3, list(k)),
        ]))
    };
    assert!(kinds(vec![]).is_none());
    assert!(kinds(vec![b("b"), b("a")]).is_none());
    assert!(kinds(vec![b("a"), b("a")]).is_none());
    assert!(kinds(vec![b("a"), b("b")]).is_some());
}

#[test]
fn rules_read_strictly() {
    let read = |v: Value| Rule::read(v);
    assert!(read(count(1)).is_some());
    assert!(read(count(0)).is_none(), "at least 1");
    let share = |num, den| {
        list(vec![
            int(4),
            b("approve"),
            every(),
            int(num),
            int(den),
            int(0),
        ])
    };
    assert!(read(share(2, 3)).is_some() && read(share(3, 3)).is_some());
    assert!(read(share(4, 3)).is_none() && read(share(0, 3)).is_none());
    for special in ["waive", "set-aside"] {
        assert!(read(list(vec![int(3), b(special), every(), int(1), int(0)])).is_none());
        assert!(read(list(vec![int(5), b("s"), b(special)])).is_none());
    }
    assert!(
        read(list(vec![int(0), list(vec![])])).is_none(),
        "all of nothing"
    );
    assert!(
        read(list(vec![int(6), b("veto"), int(0), int(0)])).is_some(),
        "the subjects"
    );
    assert!(read(list(vec![int(6), b("veto"), int(1), int(0)])).is_none());
    assert!(
        read(list(vec![int(6), b("veto"), every(), int(8)])).is_none(),
        "apart has three bits"
    );
    assert!(
        read(list(vec![int(7), b("b"), b("a"), list(vec![int(2)])])).is_none(),
        "an empty range"
    );
    assert!(
        read(list(vec![int(2), int(0)])).is_none(),
        "met takes nothing"
    );
    assert!(read(list(vec![int(8)])).is_none());
    // At most 8 deep, the outer term being 1.
    let nest = |depth: usize| {
        (1..depth).fold(list(vec![int(2)]), |r, _| list(vec![int(1), list(vec![r])]))
    };
    assert!(read(nest(8)).is_some());
    assert!(read(nest(9)).is_none());
}

#[test]
fn every_new_kind_reads_strictly() {
    let d = Digest::of("some", b"");
    let p = d.value();
    let ok = obligation("main", "", None, vec![]);
    // Obligations: one proposal or standing, never the charter.
    assert!(read("obligation", fields([(0, p.clone()), (1, ok.clone())])).is_some());
    assert!(
        read("obligation", fields([(0, Value::Null), (1, ok.clone())])).is_none(),
        "not standing"
    );
    let standing = obligation("main", "", None, vec![(9, Value::Bool(true))]);
    assert!(
        read(
            "obligation",
            fields([(0, Value::Null), (1, standing.clone())])
        )
        .is_some()
    );
    assert!(
        read("obligation", fields([(0, p.clone()), (1, standing)])).is_none(),
        "standing, and named"
    );
    let charter = obligation("charter", "", None, vec![]);
    assert!(
        read("obligation", fields([(0, p.clone()), (1, charter)])).is_none(),
        "nothing a key adds binds the charter"
    );
    // Vouches.
    assert!(read("vouch", fields([(0, p.clone())])).is_some());
    assert!(read("vouch", fields([(0, p.clone()), (1, int(0))])).is_none());
    assert!(read("vouch", fields([(0, b("seat"))])).is_none());
    // Rulings pair their action with their target.
    let ruling = |action: &str, target: Vec<Value>| {
        read(
            "ruling",
            fields([(0, b(action)), (1, list(target)), (2, p.clone())]),
        )
    };
    assert!(ruling("waive", vec![int(2), p.clone(), p.clone()]).is_some());
    assert!(ruling("waive", vec![int(0), p.clone()]).is_none());
    assert!(ruling("waive", vec![int(2), p.clone()]).is_none());
    assert!(ruling("set-aside", vec![int(3), p.clone()]).is_some());
    assert!(ruling("set-aside", vec![int(0), p.clone()]).is_none());
    assert!(ruling("approve", vec![int(0), p.clone()]).is_some());
    assert!(ruling("approve", vec![int(1), b("main"), b("a"), Value::Null]).is_some());
    assert!(ruling("approve", vec![int(2), p.clone(), p.clone()]).is_none());
    assert!(ruling("approve", vec![int(3), p.clone()]).is_none());
    // Proposals carry definitions that read, if any.
    let proposal = |more: Option<Value>| {
        let row = list(vec![b("a"), Value::Null, p.clone()]);
        let mut parts = vec![(0, b("main")), (1, p.clone()), (2, list(vec![row]))];
        parts.extend(more.map(|m| (4, m)));
        read("proposal", fields(parts))
    };
    assert!(proposal(Some(list(vec![ok.clone()]))).is_some());
    assert!(proposal(Some(list(vec![]))).is_none());
    assert!(
        proposal(Some(list(vec![obligation(
            "main",
            "",
            None,
            vec![(5, int(1))]
        )])))
        .is_none()
    );
    // Evidence.
    let slice = list(vec![Value::Null, b("a"), Value::Null, int(1), p.clone()]);
    let at = |parts: Vec<(i64, Value)>| fields(parts);
    let ev = |result: i64, at: Value, slices: Vec<Value>, more: Vec<(i64, Value)>| {
        let mut parts = vec![
            (0, p.clone()),
            (1, int(result)),
            (2, b("test")),
            (3, at),
            (4, list(slices)),
        ];
        parts.extend(more);
        read("evidence", fields(parts))
    };
    let on_p = || at(vec![(0, p.clone()), (1, p.clone())]);
    assert!(ev(0, on_p(), vec![slice.clone()], vec![]).is_some());
    assert!(
        ev(
            2,
            on_p(),
            vec![],
            vec![(5, Value::Bool(true)), (6, p.clone())]
        )
        .is_some()
    );
    assert!(ev(3, on_p(), vec![], vec![]).is_none(), "a result");
    assert!(
        ev(0, on_p(), vec![], vec![(5, Value::Bool(false))]).is_none(),
        "unpinned is only written true"
    );
    assert!(
        ev(
            0,
            at(vec![(0, p.clone()), (1, p.clone()), (3, b("main"))]),
            vec![],
            vec![]
        )
        .is_none(),
        "a commons with a proposal"
    );
    assert!(
        ev(
            0,
            at(vec![(0, Value::Null), (1, p.clone())]),
            vec![],
            vec![]
        )
        .is_none(),
        "no commons without one"
    );
    assert!(
        ev(
            0,
            at(vec![(0, Value::Null), (1, p.clone()), (3, b("main"))]),
            vec![],
            vec![]
        )
        .is_some()
    );
    let heads = |m: Map| {
        at(vec![
            (0, Value::Null),
            (1, p.clone()),
            (2, Value::Map(m)),
            (3, b("main")),
        ])
    };
    let mut own = Map::new();
    own.insert(b("main"), p.clone());
    assert!(
        ev(0, heads(own), vec![], vec![]).is_none(),
        "a head of its own commons"
    );
    assert!(
        ev(0, heads(Map::new()), vec![], vec![]).is_none(),
        "heads, if any, are some"
    );
    let mut side = Map::new();
    side.insert(b("side"), p.clone());
    assert!(ev(0, heads(side), vec![], vec![]).is_some());
    let bad_view = list(vec![Value::Null, b("a"), Value::Null, int(2), p.clone()]);
    let bad_range = list(vec![Value::Null, b("b"), b("a"), int(0), p.clone()]);
    assert!(ev(0, on_p(), vec![bad_view], vec![]).is_none());
    assert!(ev(0, on_p(), vec![bad_range], vec![]).is_none());
    // Known kinds are inline.
    let mut draft = Draft {
        ledger: d,
        kind: "evidence",
        under: d,
        seq: 0,
        prev: None,
        seen: vec![],
        body: Value::Null,
        time: 0,
    };
    let as_digest = encode(&fields([
        (0, d.value()),
        (1, Value::Text("evidence".into())),
        (2, d.value()),
        (3, int(0)),
        (4, Value::Null),
        (5, list(vec![])),
        (6, list(vec![int(1), d.value()])),
    ]));
    assert!(Event::read(&as_digest).is_none());
    draft.kind = "x/evidence";
    assert!(Event::read(&draft.bytes()).is_some());
}

#[test]
fn charter_entries_of_judging_read_strictly() {
    let all = || everything();
    let with = |name: &str, content: Value| {
        genesis(
            &[("a", all()), ("b", all())],
            vec![(name, encode(&content))],
        )
    };
    assert!(with("note", int(1)).is_some());
    assert!(with("root/a", int(1)).is_none(), "a root is {{}}");
    assert!(
        with("root/z", fields([])).is_none(),
        "a root names a live seat"
    );
    let lifted = |name: Vec<u8>| {
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        for (n, s) in [("a", 1), ("b", 2)] {
            entries.push((format!("seat/{n}"), seat_content(s, everything())));
            entries.push((format!("root/{n}"), encode(&fields([]))));
        }
        entries.push(("rule/charter".into(), encode(&count(1))));
        let mut charter = Map::new();
        for (n, c) in &entries {
            charter.insert(b(n), Value::Bytes(c.clone()));
        }
        charter.insert(Value::Bytes(name), Value::Bytes(encode(&fields([]))));
        Genesis::read(&encode(&fields([
            (0, int(1)),
            (1, int(1)),
            (2, list(vec![int(1)])),
            (3, Value::Map(charter)),
            (6, Value::Bytes(vec![9; 16])),
        ])))
    };
    let id = id_of(&obligation("main", "", None, vec![]));
    assert!(lifted([b"lifted/".as_slice(), id.as_bytes()].concat()).is_some());
    assert!(lifted(b"lifted/not an id".to_vec()).is_none());
    assert!(with("oblige/x", obligation("main", "", None, vec![])).is_some());
    assert!(
        with(
            "oblige/x",
            obligation("main", "", None, vec![(7, list(vec![b("nowhere")]))])
        )
        .is_none(),
        "reads only what exists"
    );
    assert!(
        with(
            "oblige/x",
            obligation("main", "", None, vec![(7, list(vec![b("charter")]))])
        )
        .is_some()
    );
    assert!(with("oblige/x", int(0)).is_none());
}

// ---- admission

#[test]
fn judging_events_name_the_right_kinds() {
    let mut g = Group::new(
        &[("a", everything()), ("b", everything())],
        vec![("rule/main", encode(&count(1)))],
    );
    let a = g.seat("a");
    let t = obligation("main", "", None, vec![]);
    let p = g.propose(a, &[("x", 1)], vec![t.clone()]);
    let base = g.ledger.genesis().id;
    let ev = g.add(a, "evidence", evidence(&t, 1, p, base, vec![]), &[]);
    let approve = g
        .ruling(a, "approve", vec![int(0), p.value()], &[])
        .unwrap();
    let target = |e: Result<Digest, Refused>| e.err();
    let wrong = Some(Refused::NotAnEvent(Why::Target));
    assert_eq!(
        target(g.ruling(a, "approve", vec![int(0), ev.value()], &[])),
        wrong,
        "approving evidence"
    );
    assert_eq!(
        target(g.ruling(a, "waive", vec![int(2), ev.value(), id_of(&t).value()], &[])),
        wrong,
        "waiving evidence"
    );
    let aside = g
        .ruling(a, "set-aside", vec![int(3), ev.value()], &[])
        .unwrap();
    g.ruling(a, "set-aside", vec![int(3), approve.value()], &[])
        .unwrap();
    assert_eq!(
        target(g.ruling(a, "set-aside", vec![int(3), aside.value()], &[])),
        wrong,
        "a set-aside of a set-aside"
    );
    let waiver = g
        .ruling(a, "waive", vec![int(2), p.value(), id_of(&t).value()], &[])
        .unwrap();
    assert_eq!(
        target(g.ruling(a, "set-aside", vec![int(3), waiver.value()], &[])),
        wrong,
        "a set-aside of a waiver"
    );
    assert_eq!(
        target(g.ruling(a, "set-aside", vec![int(3), p.value()], &[])),
        wrong,
        "a set-aside of a proposal"
    );
    let named = fields([(0, ev.value()), (1, obligation("main", "", None, vec![]))]);
    assert_eq!(
        target(g.sign(a, "obligation", named, &[])),
        wrong,
        "an obligation on evidence"
    );
    let session = g.share(a, 9, everything());
    assert_eq!(
        target(g.sign(a, "vouch", fields([(0, session.value())]), &[])),
        wrong,
        "a vouch for a share"
    );
    g.add(a, "vouch", fields([(0, g.seat("b").value())]), &[]);
    // Evidence whose version can't be made, or whose slices aren't its version's.
    let version = Some(Refused::NotAnEvent(Why::Version));
    let m = made(&[("x", 1)]);
    let right = slice(&m, "x", None, Root::Full);
    g.add(
        a,
        "evidence",
        evidence(&t, 0, p, base, vec![right.clone()]),
        &[],
    );
    let wrong_root = list(vec![
        Value::Null,
        b("x"),
        Value::Null,
        int(0),
        Digest::of("no", b"").value(),
    ]);
    assert_eq!(
        target(g.sign(
            a,
            "evidence",
            evidence(&t, 0, p, base, vec![wrong_root]),
            &[]
        )),
        version
    );
    let names = slice(&m, "x", None, Root::Names);
    assert_eq!(
        target(g.sign(
            a,
            "evidence",
            evidence(&t, 0, p, base, vec![names.clone()]),
            &[]
        )),
        None
    );
    let swapped = match names {
        Value::Array(mut v) => {
            v[3] = int(0);
            list(v)
        }
        _ => panic!(),
    };
    assert_eq!(
        target(g.sign(a, "evidence", evidence(&t, 0, p, base, vec![swapped]), &[])),
        version,
        "a names root as a full one"
    );
    assert_eq!(
        target(g.sign(a, "evidence", evidence(&t, 0, p, ev, vec![]), &[])),
        version,
        "a base that isn't a block"
    );
    let side = list(vec![
        b("side"),
        b(""),
        Value::Null,
        int(0),
        Manifest::new().root(Root::Full).value(),
    ]);
    assert_eq!(
        target(g.sign(a, "evidence", evidence(&t, 0, p, base, vec![side]), &[])),
        version,
        "a slice of a commons it doesn't name"
    );
    let own_head = {
        let mut heads = Map::new();
        heads.insert(b("main"), base.value());
        let at = fields([(0, p.value()), (1, base.value()), (2, Value::Map(heads))]);
        fields([
            (0, id_of(&t).value()),
            (1, int(0)),
            (2, b("test")),
            (3, at),
            (4, list(vec![])),
        ])
    };
    assert_eq!(
        target(g.sign(a, "evidence", own_head, &[])),
        version,
        "a head of the proposal's own commons"
    );
}

// ---- regions

/// A fail on an obligation over every name of main, and waivers by seats that hold `rule/waive` on less.
#[test]
fn a_waiver_needs_the_obligations_whole_region_in_one_capability() {
    let rest = || {
        vec![
            on("propose", "", None),
            cap(("rule/approve", "rule/approve\0"), ("", "")),
            on("evidence/test", "", None),
        ]
    };
    let narrow = [rest(), vec![on("rule/waive", "a", Some("m"))]].concat();
    let split = [
        rest(),
        vec![on("rule/waive", "", Some("m")), on("rule/waive", "m", None)],
    ]
    .concat();
    let t = obligation("main", "", None, vec![]);
    let small = obligation("main", "a", Some("f"), vec![]);
    let mut g = Group::new(
        &[("a", everything()), ("n", narrow), ("s", split)],
        vec![
            ("rule/main", encode(&met_and(count(1)))),
            ("oblige/t", encode(&t)),
            ("oblige/small", encode(&small)),
        ],
    );
    let a = g.seat("a");
    let p = g.propose(a, &[("b", 1)], vec![]);
    let base = g.ledger.genesis().id;
    g.add(a, "evidence", evidence(&t, 1, p, base, vec![]), &[]);
    g.add(a, "evidence", evidence(&small, 1, p, base, vec![]), &[]);
    g.ruling(a, "approve", vec![int(0), p.value()], &[])
        .unwrap();
    assert_eq!(g.state(&p, &t), Some(State::Refuted));
    let (n, s) = (g.seat("n"), g.seat("s"));
    let waive = |o: &Value| vec![int(2), p.value(), id_of(o).value()];
    g.ruling(n, "waive", waive(&t), &[p]).unwrap();
    g.ruling(s, "waive", waive(&t), &[p]).unwrap();
    assert_eq!(
        g.state(&p, &t),
        Some(State::Refuted),
        "neither holds the whole region in one capability"
    );
    g.ruling(n, "waive", waive(&small), &[p]).unwrap();
    assert_eq!(g.state(&p, &small), Some(State::Waived));
    assert!(!g.view().is_open(&p));
    g.ruling(a, "waive", waive(&t), &[p]).unwrap();
    let judged = g.view().judge(&p).unwrap();
    assert_eq!(judged.states[&id_of(&t)].state, Some(State::Waived));
    assert_eq!(
        judged.states[&id_of(&t)].mark.len(),
        1,
        "only the waiver that applies is marked"
    );
    assert!(judged.open && judged.bare == Tri::False);
}

#[test]
fn each_charter_obligation_needs_two_voices_that_may_waive_it() {
    let base = || {
        vec![
            on("order", "", None),
            on("propose", "", None),
            cap(("rule/approve", "rule/approve\0"), ("", "")),
        ]
    };
    let waive = |from: &str, to: &str| on("rule/waive", from, Some(to));
    let rules = obligation("charter", "rule/", Some("rule0"), vec![]);
    let seats = obligation("charter", "seat/", Some("seat0"), vec![]);
    let entries = || {
        vec![
            ("oblige/rules", encode(&rules)),
            ("oblige/seats", encode(&seats)),
        ]
    };
    // Two may waive each, though no two may waive both.
    let x = [
        base(),
        vec![waive("rule/", "rule0"), waive("seat/", "seat0")],
    ]
    .concat();
    let r = [base(), vec![waive("rule/", "rule0")]].concat();
    let s = [base(), vec![waive("seat/", "seat0")]].concat();
    assert!(
        genesis(
            &[("x", x.clone()), ("r", r.clone()), ("s", s.clone())],
            entries()
        )
        .is_some()
    );
    // Only one may waive the seats obligation.
    assert!(
        genesis(
            &[("x", x.clone()), ("r", r.clone()), ("q", r.clone())],
            entries()
        )
        .is_none()
    );
    // Two capabilities that meet don't make one.
    let halves = [
        base(),
        vec![waive("seat/", "seat/m"), waive("seat/m", "seat0")],
    ]
    .concat();
    assert!(
        genesis(
            &[("x", x.clone()), ("r", r.clone()), ("h", halves)],
            entries()
        )
        .is_none()
    );
    // Two who may waive but count for one, since only one is a root and it sponsored nobody.
    let mut all: Vec<(String, Vec<u8>)> = vec![
        ("seat/x".into(), seat_content(1, x.clone())),
        ("seat/s".into(), seat_content(2, s)),
        ("seat/r".into(), seat_content(3, r)),
        ("root/x".into(), encode(&fields([]))),
        ("root/r".into(), encode(&fields([]))),
        ("rule/charter".into(), encode(&count(1))),
        ("oblige/seats".into(), encode(&seats)),
    ];
    assert!(Genesis::read(&sim::genesis_of(&all)).is_none());
    all.push(("root/s".into(), encode(&fields([]))));
    assert!(Genesis::read(&sim::genesis_of(&all)).is_some());
}

/// The best case reads the rule: who it names, what they may do, and where a `none` binds.
#[test]
fn adoption_reads_the_rule() {
    let rule = |r: Value| {
        genesis(
            &[("a", everything()), ("b", everything())],
            vec![("rule/charter", encode(&r))],
        )
    };
    let by = |seat: &str| list(vec![int(5), b(seat), b("approve")]);
    assert!(rule(by("a")).is_some());
    assert!(rule(by("zz")).is_none(), "nobody at that name");
    let weak = vec![on("order", "", None), on("propose", "", None)];
    let named = genesis(
        &[("a", everything()), ("w", weak)],
        vec![("rule/charter", encode(&by("w")))],
    );
    assert!(named.is_none(), "it may not approve");
    let none = |inside: Value| list(vec![int(0), list(vec![count(1), inside])]);
    let forbid = list(vec![int(6), b("approve"), every(), int(0)]);
    let within =
        |from: &str, to: Option<&str>| list(vec![int(7), b(from), end(to), forbid.clone()]);
    assert!(
        rule(none(forbid.clone())).is_none(),
        "a none on the counted action"
    );
    assert!(
        rule(none(within("", None))).is_none(),
        "the same, inside a changes over every name"
    );
    assert!(
        rule(none(within("rule/", Some("rule0")))).is_some(),
        "inside one region only"
    );
    let nobody = list(vec![
        int(3),
        b("approve"),
        list(vec![b("s9"), Value::Null]),
        int(1),
        int(0),
    ]);
    assert!(rule(nobody).is_none(), "counting seats there are none of");
}

/// A revoked session's fail stays closing only if someone who could have made it cites it: a grant of
/// `evidence/test` on the obligation's region, as a definition in the citer's reach says.
#[test]
fn citing_evidence_needs_the_action_on_the_obligations_region() {
    let cited_by = |caps: Vec<Value>| {
        let t = obligation("main", "", None, vec![]);
        let mut g = Group::new(
            &[("a", everything()), ("c", caps)],
            vec![
                ("rule/main", encode(&met_and(count(1)))),
                ("oblige/t", encode(&t)),
            ],
        );
        let (a, c) = (g.seat("a"), g.seat("c"));
        let session = g.share(a, 9, everything());
        let p = g.propose(a, &[("x", 1)], vec![]);
        let base = g.ledger.genesis().id;
        let fail = g.add(session, "evidence", evidence(&t, 1, p, base, vec![]), &[p]);
        let note = fields([(0, Value::Text("seen".into()))]);
        g.add(c, "x/note", note, &[fail]);
        let revoke = fields([(0, session.value()), (1, Value::Map(Map::new()))]);
        g.add(a, "unshare", revoke, &[]);
        (g.view().level(&fail).unwrap(), g.state(&p, &t).unwrap())
    };
    let rest = || vec![on("propose", "", None)];
    assert_eq!(
        cited_by([rest(), vec![on("evidence/test", "", None)]].concat()),
        (Level::Closing, State::Refuted)
    );
    assert_eq!(
        cited_by([rest(), vec![on("evidence/test", "q", Some("r"))]].concat()),
        (Level::None, State::Unmet)
    );
    assert_eq!(
        cited_by([rest(), vec![on("evidence/review", "", None)]].concat()),
        (Level::None, State::Unmet)
    );
}

// ---- slices

/// Narrowed evidence carries as far as its slices: a names view ignores what entries hold, a full view
/// doesn't, and a prefix's range is a node of the trie.
#[test]
fn slices_carry_by_their_real_roots() {
    let t = obligation("main", "", None, vec![]);
    let mut g = Group::new(
        &[("a", everything()), ("b", everything())],
        vec![
            ("rule/main", encode(&met_and(count(1)))),
            ("oblige/t", encode(&t)),
        ],
    );
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let base = g.ledger.genesis().id;
    let first = [("dir/a", 1), ("dir/b", 1), ("other", 1)];
    let p = g.propose(a, &first, vec![]);
    let m = made(&first);
    let names = slice(&m, "dir/", Some("dir0"), Root::Names);
    let full = slice(&m, "dir/", Some("dir0"), Root::Full);
    // The prefix's root is a node of the whole trie: it is the same as that of the entries alone.
    let alone = made(&[("dir/a", 1), ("dir/b", 1)]);
    assert_eq!(slice(&alone, "", None, Root::Names), {
        let mut v = match slice(&m, "dir/", Some("dir0"), Root::Names) {
            Value::Array(v) => v,
            _ => panic!(),
        };
        v[1] = b("");
        v[2] = Value::Null;
        list(v)
    });
    g.add(bb, "evidence", evidence(&t, 0, p, base, vec![names]), &[p]);
    let held = |g: &mut Group, set: &[(&str, u8)]| {
        let q = g.propose(a, set, vec![]);
        g.state(&q, &t).unwrap()
    };
    assert_eq!(
        held(&mut g, &[("dir/a", 2), ("dir/b", 1), ("other", 2)]),
        State::Met,
        "names alone"
    );
    assert_eq!(
        held(&mut g, &[("dir/a", 1), ("dir/b", 1), ("dir/c", 1)]),
        State::Unmet,
        "a new name"
    );
    assert_eq!(
        held(&mut g, &[("dir/a", 1), ("dir0", 1), ("other", 1)]),
        State::Unmet,
        "dir/b went"
    );
    assert_eq!(
        held(&mut g, &[("dir/a", 1), ("dir/b", 1), ("dir0", 1)]),
        State::Met,
        "past the prefix"
    );
    // A full fail on the same version: the pass would carry to it, so the pass is silenced.
    g.add(bb, "evidence", evidence(&t, 1, p, base, vec![full]), &[p]);
    assert_eq!(
        held(&mut g, &[("dir/a", 2), ("dir/b", 1), ("other", 2)]),
        State::Unmet,
        "the fail went stale, and the pass is contradicted"
    );
    assert_eq!(
        held(&mut g, &[("dir/a", 1), ("dir/b", 1)]),
        State::Refuted,
        "the fail carries"
    );
    // Alone, a full fail goes stale once a value it read changes, and carries while none does.
    let mut g2 = Group::new(
        &[("a", everything()), ("b", everything())],
        vec![
            ("rule/main", encode(&met_and(count(1)))),
            ("oblige/t", encode(&t)),
        ],
    );
    let (a2, b2) = (g2.seat("a"), g2.seat("b"));
    let p2 = g2.propose(a2, &first, vec![]);
    g2.add(
        b2,
        "evidence",
        evidence(
            &t,
            1,
            p2,
            base,
            vec![slice(&m, "dir/", Some("dir0"), Root::Full)],
        ),
        &[p2],
    );
    let q = g2.propose(a2, &[("dir/a", 5), ("dir/b", 1)], vec![]);
    assert_eq!(g2.state(&q, &t), Some(State::Unmet));
    let r = g2.propose(a2, &[("dir/a", 1), ("dir/b", 1), ("other", 9)], vec![]);
    assert_eq!(g2.state(&r, &t), Some(State::Refuted));
}

// ---- ids

/// Two first reports of one block name the same proposal, and saw different evidence. It keeps the
/// judgment of the one whose id is lowest as bytes.
#[test]
fn a_landed_proposal_keeps_the_judgment_of_its_lowest_first_report() {
    let mut orders = [false; 2];
    for flip in 0..6 {
        let t = obligation("main", "", None, vec![]);
        let mut g = Group::new(
            &[
                ("a", everything()),
                ("b", everything()),
                ("c", everything()),
            ],
            vec![("rule/main", encode(&count(1))), ("oblige/t", encode(&t))],
        );
        let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
        g.time = flip * 1000;
        let p = g.propose(a, &[("x", 1)], vec![]);
        let base = g.ledger.genesis().id;
        let yes = g
            .ruling(a, "approve", vec![int(0), p.value()], &[])
            .unwrap();
        let pass = g.add(c, "evidence", evidence(&t, 0, p, base, vec![]), &[p]);
        let m = made(&[("x", 1)]);
        let report = fields([
            (0, b("main")),
            (1, int(1)),
            (2, base.value()),
            (
                3,
                list(vec![list(vec![
                    b("x"),
                    Value::Null,
                    Digest::of(ENTRY, &[1]).value(),
                ])]),
            ),
            (4, m.root(Root::Full).value()),
            (5, Value::Null),
            (6, p.value()),
        ]);
        let seen = g.add(a, "block", report.clone(), &[yes, pass]);
        let unseen = g.add(bb, "block", report, &[yes]);
        let view = g.view();
        let block = view.chain(b"main").unwrap().0[1];
        assert_eq!(view.status(&block), "matched");
        let states = |v: &kernel::View, judged: Option<kernel::Judgment>| {
            let _ = v;
            judged.unwrap().states[&id_of(&t)].state
        };
        let at = |r: &Digest| {
            let v = g.ledger.before(r).unwrap();
            states(&v, v.judge_landing(&p, 1))
        };
        assert_eq!(
            (at(&seen), at(&unseen)),
            (Some(State::Met), Some(State::Unmet))
        );
        orders[usize::from(seen < unseen)] = true;
        let lowest = seen.min(unseen);
        let judged = view.judge(&p).unwrap();
        assert!(!judged.open);
        assert_eq!(
            judged.states[&id_of(&t)].state,
            at(&lowest),
            "the lowest id, as bytes"
        );
    }
    assert_eq!(orders, [true, true], "both orders tried");
}

/// Evidence on main that reads the charter, judged by everything: the version judged holds the charter's
/// current manifest too, so it was made on it.
#[test]
fn the_version_judged_holds_the_charter_as_it_stands() {
    let reads = obligation("main", "", None, vec![(7, list(vec![b("charter")]))]);
    let mut g = Group::new(
        &[("a", everything()), ("b", everything())],
        vec![
            ("rule/main", encode(&met_and(count(1)))),
            ("oblige/r", encode(&reads)),
        ],
    );
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let base = g.ledger.genesis().id;
    let p = g.propose(a, &[("x", 1)], vec![]);
    let mut heads = Map::new();
    heads.insert(b("charter"), base.value());
    let at = fields([(0, p.value()), (1, base.value()), (2, Value::Map(heads))]);
    let pass = fields([
        (0, id_of(&reads).value()),
        (1, int(0)),
        (2, b("test")),
        (3, at),
        (4, list(vec![])),
    ]);
    g.add(bb, "evidence", pass, &[p]);
    assert_eq!(g.state(&p, &reads), Some(State::Met));
    // Without naming the charter's block, it can't be judged by what it read, and doesn't count.
    let q = g.propose(a, &[("y", 1)], vec![]);
    g.add(bb, "evidence", evidence(&reads, 0, q, base, vec![]), &[q]);
    assert_eq!(g.state(&q, &reads), Some(State::Unmet));
}

/// A slice of the proposed version and one of the base, over the same names: each is judged by its own
/// root.
#[test]
fn slices_of_the_proposed_version_and_of_the_base_are_apart() {
    let t = obligation("main", "", None, vec![]);
    let mut g = Group::new(
        &[("a", everything()), ("b", everything())],
        vec![
            ("rule/main", encode(&met_and(count(1)))),
            ("oblige/t", encode(&t)),
        ],
    );
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let base = g.ledger.genesis().id;
    let p = g.propose(a, &[("x", 1), ("z", 1)], vec![]);
    let proposed = slice(&made(&[("x", 1), ("z", 1)]), "x", Some("y"), Root::Full);
    let of_base = list(vec![
        b("main"),
        b("x"),
        b("y"),
        int(0),
        Manifest::new().root(Root::Full).value(),
    ]);
    g.add(
        bb,
        "evidence",
        evidence(&t, 0, p, base, vec![proposed, of_base]),
        &[p],
    );
    let q = g.propose(a, &[("w", 1), ("x", 1)], vec![]);
    assert_eq!(
        g.state(&q, &t),
        Some(State::Met),
        "x is the same, proposed and before"
    );
    let r = g.propose(a, &[("x", 2)], vec![]);
    assert_eq!(g.state(&r, &t), Some(State::Unmet));
}

/// Two slices of one range in the two views: each is compared in its own view.
#[test]
fn slices_of_one_range_in_two_views_are_apart() {
    let t = obligation("main", "", None, vec![]);
    let mut g = Group::new(
        &[("a", everything()), ("b", everything())],
        vec![
            ("rule/main", encode(&met_and(count(1)))),
            ("oblige/t", encode(&t)),
        ],
    );
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let base = g.ledger.genesis().id;
    let set = [("x", 1), ("xa", 1)];
    let p = g.propose(a, &set, vec![]);
    let m = made(&set);
    let both = vec![
        slice(&m, "x", Some("y"), Root::Full),
        slice(&m, "x", Some("y"), Root::Names),
    ];
    g.add(bb, "evidence", evidence(&t, 0, p, base, both), &[p]);
    let q = g.propose(a, &[("w", 1), ("x", 1), ("xa", 1)], vec![]);
    assert_eq!(g.state(&q, &t), Some(State::Met));
    let r = g.propose(a, &[("x", 1), ("xa", 2)], vec![]);
    assert_eq!(
        g.state(&r, &t),
        Some(State::Unmet),
        "the full slice changed"
    );
}

/// A decision opened by a set-aside is marked where it lands; once carried out it is closed, and its
/// states keep their marks but the decision has none.
#[test]
fn a_carried_out_decision_has_no_mark() {
    let t = obligation("main", "", None, vec![]);
    let mut g = Group::new(
        &[("a", everything()), ("b", everything())],
        vec![
            ("rule/main", encode(&met_and(count(1)))),
            ("oblige/t", encode(&t)),
        ],
    );
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let base = g.ledger.genesis().id;
    let p = g.propose(a, &[("x", 1)], vec![]);
    let fail = g.add(bb, "evidence", evidence(&t, 1, p, base, vec![]), &[p]);
    let aside = g
        .ruling(a, "set-aside", vec![int(3), fail.value()], &[fail])
        .unwrap();
    let yes = g
        .ruling(a, "approve", vec![int(0), p.value()], &[])
        .unwrap();
    let pass = g.add(bb, "evidence", evidence(&t, 0, p, base, vec![]), &[]);
    let judged = g.view().judge(&p).unwrap();
    assert!(judged.open && judged.bare == Tri::False && judged.mark.contains(&aside));
    let m = made(&[("x", 1)]);
    let report = fields([
        (0, b("main")),
        (1, int(1)),
        (2, base.value()),
        (
            3,
            list(vec![list(vec![
                b("x"),
                Value::Null,
                Digest::of(ENTRY, &[1]).value(),
            ])]),
        ),
        (4, m.root(Root::Full).value()),
        (5, Value::Null),
        (6, p.value()),
    ]);
    let landed = g.add(a, "block", report, &[yes, pass, aside]);
    let at = g
        .ledger
        .before(&landed)
        .unwrap()
        .judge_landing(&p, 1)
        .unwrap();
    assert!(at.open && at.mark.contains(&aside));
    let after = g.view().judge(&p).unwrap();
    assert!(!after.open && after.bare == Tri::False && after.mark.is_empty());
    assert!(after.states[&id_of(&t)].mark.contains(&aside));
}

/// The electorate of `share-of` is the voices in its range whose seats may rule so on what changes.
#[test]
fn the_electorate_is_those_in_range_who_may() {
    let share = |from: &str, to: &str, num: i64, den: i64| {
        list(vec![
            int(4),
            b("approve"),
            list(vec![b(from), b(to)]),
            int(num),
            int(den),
            int(0),
        ])
    };
    let mute = vec![on("order", "", None), on("propose", "", None)];
    let case = |rule: Value| {
        let mut g = Group::new(
            &[
                ("a", everything()),
                ("b", everything()),
                ("c", mute.clone()),
            ],
            vec![("rule/main", encode(&rule))],
        );
        let a = g.seat("a");
        let p = g.propose(a, &[("x", 1)], vec![]);
        g.ruling(a, "approve", vec![int(0), p.value()], &[])
            .unwrap();
        g.view().is_open(&p)
    };
    assert!(case(share("a", "b", 1, 1)), "b is out of range");
    assert!(!case(share("a", "c", 1, 1)), "b is in range and may");
    assert!(case(share("a", "d", 1, 2)), "c is in range and may not");
    assert!(!case(share("a", "d", 2, 3)));
}

/// Citing reads the definition wherever the citer's reach holds it: a proposal's own list, or an
/// obligation event; and the region is that definition's, not another's.
#[test]
fn citing_reads_the_definition_from_any_source() {
    let whole = obligation("main", "", None, vec![]);
    let narrow = obligation("main", "q", Some("r"), vec![]);
    let run = |caps: Vec<Value>, by_event: bool| {
        let mut g = Group::new(
            &[("a", everything()), ("c", caps)],
            vec![("rule/main", encode(&met_and(count(1))))],
        );
        let (a, c) = (g.seat("a"), g.seat("c"));
        let session = g.share(a, 9, everything());
        let listed = if by_event {
            vec![]
        } else {
            vec![narrow.clone(), whole.clone()]
        };
        let p = g.propose(a, &[("x", 1)], listed);
        let mut seen = vec![p];
        if by_event {
            let named = fields([(0, p.value()), (1, whole.clone())]);
            seen.push(g.add(a, "obligation", named, &[p]));
        }
        let base = g.ledger.genesis().id;
        let fail = g.add(
            session,
            "evidence",
            evidence(&whole, 1, p, base, vec![]),
            &seen,
        );
        g.add(c, "x/note", fields([(0, int(0))]), &[fail]);
        let revoke = fields([(0, session.value()), (1, Value::Map(Map::new()))]);
        g.add(a, "unshare", revoke, &[]);
        (g.view().level(&fail).unwrap(), g.state(&p, &whole).unwrap())
    };
    let able = vec![on("propose", "", None), on("evidence/test", "", None)];
    let small = vec![on("propose", "", None), on("evidence/test", "q", Some("r"))];
    for by_event in [false, true] {
        assert_eq!(
            run(able.clone(), by_event),
            (Level::Closing, State::Refuted)
        );
        assert_eq!(
            run(small.clone(), by_event),
            (Level::None, State::Unmet),
            "only the other's region"
        );
    }
}

/// A set-aside of evidence whose definition the citer's reach doesn't hold: a citer that holds
/// `rule/set-aside` everywhere could have done it, one that holds it on part of a commons couldn't.
#[test]
fn citing_a_set_aside_without_a_definition_needs_it_everywhere() {
    let unknown = obligation(
        "main",
        "",
        None,
        vec![(10, Digest::of("q", b"nowhere").value())],
    );
    let run = |caps: Vec<Value>| {
        let mut g = Group::new(
            &[("a", everything()), ("b", everything()), ("c", caps)],
            vec![("rule/main", encode(&count(1)))],
        );
        let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
        let session = g.share(a, 9, everything());
        let p = g.propose(a, &[("x", 1)], vec![]);
        let base = g.ledger.genesis().id;
        let pass = g.add(bb, "evidence", evidence(&unknown, 0, p, base, vec![]), &[p]);
        let aside = g
            .ruling(session, "set-aside", vec![int(3), pass.value()], &[pass])
            .unwrap();
        g.add(c, "x/note", fields([(0, int(0))]), &[aside]);
        let revoke = fields([(0, session.value()), (1, Value::Map(Map::new()))]);
        g.add(a, "unshare", revoke, &[]);
        g.view().level(&aside).unwrap()
    };
    let rest = || vec![on("propose", "", None)];
    assert_eq!(
        run([rest(), vec![on("rule/set-aside", "", None)]].concat()),
        Level::Closing
    );
    let part = vec![cap(("rule/set-aside", "rule/set-aside\0"), ("a", "b"))];
    assert_eq!(run([rest(), part].concat()), Level::None);
}

/// A landing is bound by standing obligations only from blocks below it. Another report of a block already
/// on the chain, naming another proposal for the same change, isn't bound by the standing obligation of the
/// proposal the block carried out: that block is at the landing's height, not below it.
#[test]
fn a_block_binds_no_standing_obligation_at_its_own_height() {
    let gate = obligation("main", "", None, vec![(9, Value::Bool(true))]);
    let mut g = Group::new(
        &[
            ("a", everything()),
            ("b", everything()),
            ("c", everything()),
        ],
        vec![("rule/main", encode(&list(vec![int(2)])))],
    );
    let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
    let genesis = g.ledger.genesis().id;
    let p = g.propose(a, &[("x", 1)], vec![gate.clone()]);
    let waived = g
        .ruling(
            bb,
            "waive",
            vec![int(2), p.value(), id_of(&gate).value()],
            &[p],
        )
        .unwrap();
    let report = |naming: Digest| {
        fields([
            (0, b("main")),
            (1, int(1)),
            (2, genesis.value()),
            (
                3,
                list(vec![list(vec![
                    b("x"),
                    Value::Null,
                    Digest::of(ENTRY, &[1]).value(),
                ])]),
            ),
            (4, made(&[("x", 1)]).root(Root::Full).value()),
            (5, Value::Null),
            (6, naming.value()),
        ])
    };
    let first = g.add(c, "block", report(p), &[waived]);
    let (block, matched, _) = g.ledger.report_of(&first).unwrap();
    assert!(matched);
    let q = g.propose(bb, &[("x", 1)], vec![]);
    let again = g.add(a, "block", report(q), &[first, q]);
    assert_eq!(
        g.ledger.report_of(&again),
        Some((block, true, false)),
        "judged at height 1, below which nothing binds"
    );
    let view = g.view();
    assert_eq!(view.status(&block), "matched");
    assert_eq!(
        view.judge(&q).unwrap().states[&id_of(&gate)].state,
        Some(State::Unmet),
        "above the block, it binds"
    );
}

/// Bare, the blocks below are read by their bare statuses (judging §4). Two blocks each carry out a proposal
/// listing one standing obligation only through a waiver of it: each is matched, and unmatched bare. A later
/// proposal in its region is bound by it only with rulings, and marked by the blocks below that carried it
/// in: at a landing at the second block's height only by the first's waiver, and here by both.
#[test]
fn an_obligation_carried_in_by_a_waiver_binds_one_way_only() {
    let gate = obligation("main", "", None, vec![(9, Value::Bool(true))]);
    let mut g = Group::new(
        &[
            ("a", everything()),
            ("b", everything()),
            ("c", everything()),
        ],
        vec![("rule/main", encode(&list(vec![int(2)])))],
    );
    let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
    let genesis = g.ledger.genesis().id;
    let row = |n: &str| list(vec![b(n), Value::Null, Digest::of(ENTRY, &[1]).value()]);
    let report = |height: i64, prev: Digest, name: &str, after: &[(&str, u8)], naming: Digest| {
        fields([
            (0, b("main")),
            (1, int(height)),
            (2, prev.value()),
            (3, list(vec![row(name)])),
            (4, made(after).root(Root::Full).value()),
            (5, Value::Null),
            (6, naming.value()),
        ])
    };
    let waive = |g: &mut Group, p: Digest| {
        g.ruling(
            bb,
            "waive",
            vec![int(2), p.value(), id_of(&gate).value()],
            &[p],
        )
        .unwrap()
    };
    let p1 = g.propose(a, &[("x", 1)], vec![gate.clone()]);
    let w1 = waive(&mut g, p1);
    let r1 = g.add(c, "block", report(1, genesis, "x", &[("x", 1)], p1), &[w1]);
    let (b1, ..) = g.ledger.report_of(&r1).unwrap();
    let p2 = g.propose(a, &[("y", 1)], vec![gate.clone()]);
    let w2 = waive(&mut g, p2);
    let after = [("x", 1), ("y", 1)];
    let r2 = g.add(c, "block", report(2, b1, "y", &after, p2), &[r1, w2]);
    let (b2, ..) = g.ledger.report_of(&r2).unwrap();
    let q = g.propose(bb, &[("z", 1)], vec![]);
    let view = g.view();
    assert_eq!(view.chain(b"main").unwrap().0, vec![genesis, b1, b2]);
    // The second block's decision reads the first, which carried the obligation in, so it names that
    // block's waiver too (A204).
    for (block, marks) in [(b1, vec![w1]), (b2, vec![w1, w2])] {
        assert_eq!(
            (view.status(&block), view.bare_status(&block)),
            ("matched", "unmatched")
        );
        assert_eq!(view.marks(&block), marks.into_iter().collect());
    }
    let at = view.judge_landing(&q, 2).unwrap();
    let one = &at.states[&id_of(&gate)];
    assert_eq!((one.state, one.bare), (Some(State::Unmet), None));
    assert_eq!(one.mark, [w1].into(), "only the block below the landing");
    assert_eq!(
        (at.open, at.bare, at.mark.clone()),
        (false, Tri::True, [w1].into())
    );
    let here = view.judge(&q).unwrap();
    assert_eq!(here.states[&id_of(&gate)].mark, [w1, w2].into());
    assert_eq!((here.open, here.bare), (false, Tri::known(true)));
}

/// An obligation that binds only with rulings, carried in by a block that landed through a waiver of it, is
/// marked by that block; a set-aside of one of two passes on it, which leaves it met, changes nothing, so it
/// isn't named (judging §4, A199).
#[test]
fn an_obligations_own_ruling_that_changes_nothing_is_not_its_mark() {
    let gate = obligation("main", "", None, vec![(9, Value::Bool(true))]);
    let mut g = Group::new(
        &[
            ("a", everything()),
            ("b", everything()),
            ("c", everything()),
        ],
        vec![("rule/main", encode(&list(vec![int(2)])))],
    );
    let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
    let genesis = g.ledger.genesis().id;
    let p1 = g.propose(a, &[("x", 1)], vec![gate.clone()]);
    let w1 = g
        .ruling(
            bb,
            "waive",
            vec![int(2), p1.value(), id_of(&gate).value()],
            &[p1],
        )
        .unwrap();
    let report = fields([
        (0, b("main")),
        (1, int(1)),
        (2, genesis.value()),
        (
            3,
            list(vec![list(vec![
                b("x"),
                Value::Null,
                Digest::of(ENTRY, &[1]).value(),
            ])]),
        ),
        (4, made(&[("x", 1)]).root(Root::Full).value()),
        (5, Value::Null),
        (6, p1.value()),
    ]);
    let r1 = g.add(c, "block", report, &[w1]);
    let q = g.propose(bb, &[("z", 1)], vec![]);
    let pass = |g: &mut Group, by| {
        g.add(
            by,
            "evidence",
            evidence(&gate, 0, q, genesis, vec![]),
            &[q, r1],
        )
    };
    let first = pass(&mut g, a);
    pass(&mut g, c);
    let aside = g
        .ruling(bb, "set-aside", vec![int(3), first.value()], &[first])
        .unwrap();
    let judged = g.view().judge(&q).unwrap();
    let one = &judged.states[&id_of(&gate)];
    assert_eq!((one.state, one.bare), (Some(State::Met), None));
    assert_eq!(
        one.mark,
        [w1].into(),
        "not {aside:?}, which changed nothing"
    );
}
