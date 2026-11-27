//! What is an event, what isn't, and what a grant covers.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{self, Map, Value, encode};
use kernel::ledger::{MAX_PATH, Why};
use kernel::{Body, Digest, Ending, Event, Genesis, Ledger, Level, Refused, Target};
use sim::make::fields;
use sim::{Draft, Signer, cap, share, unshare};

const SEAT: u64 = 100;

fn bytes(b: &[u8]) -> Value {
    Value::Bytes(b.to_vec())
}

fn all() -> Vec<Value> {
    vec![cap(("", ""), ("", ""))]
}

fn some_digest(n: u8) -> Digest {
    Digest::of("some", &[n])
}

struct Bench {
    ledger: Ledger,
    seat: Digest,
    time: i64,
}

impl Bench {
    /// Seat `a` holds these; seat `zz` holds everything, so that the charter can be adopted.
    fn new(caps: Vec<Value>, may_share: bool) -> Self {
        let seat = share(&Signer::new(SEAT).public(), caps, may_share, None);
        let keeper = share(&Signer::new(SEAT + 2).public(), all(), true, None);
        let genesis = Genesis::read(&sim::genesis(&[("a", seat), ("zz", keeper)])).unwrap();
        let seat = genesis.seats()[0].1;
        Bench {
            ledger: Ledger::new(genesis),
            seat,
            time: 0,
        }
    }

    fn open() -> Self {
        Self::new(all(), true)
    }

    fn draft(
        &mut self,
        under: Digest,
        prev: Option<Digest>,
        kind: &'static str,
        body: Value,
    ) -> Draft {
        self.time += 1;
        let seq = prev.map_or(0, |id| self.ledger.event(&id).unwrap().seq as i64 + 1);
        Draft {
            ledger: self.ledger.genesis().id,
            kind,
            under,
            seq,
            prev,
            seen: vec![],
            body,
            time: self.time,
        }
    }

    fn admit(&mut self, draft: &Draft, signer: u64) -> Result<Digest, Refused> {
        self.ledger.admit(&draft.wire(&Signer::new(signer)))
    }

    /// Admits and says the level, with everything held.
    fn add(
        &mut self,
        under: Digest,
        signer: u64,
        prev: Option<Digest>,
        kind: &'static str,
        body: Value,
    ) -> Digest {
        let draft = self.draft(under, prev, kind, body);
        self.admit(&draft, signer).unwrap()
    }

    fn level(&self, id: &Digest) -> Level {
        let lines = self.ledger.lines();
        assert_eq!(lines.len(), 1);
        self.ledger.line(&lines[0]).unwrap().level(id).unwrap()
    }

    fn share(
        &mut self,
        under: Digest,
        signer: u64,
        prev: Option<Digest>,
        to: u64,
        caps: Vec<Value>,
    ) -> Digest {
        let body = share(&Signer::new(to).public(), caps, true, None);
        self.add(under, signer, prev, "share", body)
    }
}

fn ruling(action: &str, commons: &str, from: &str, to: Option<&str>) -> Value {
    let to = to.map_or(Value::Null, |to| bytes(to.as_bytes()));
    let region = vec![
        Value::Int(1),
        bytes(commons.as_bytes()),
        bytes(from.as_bytes()),
        to,
    ];
    fields([
        (0, bytes(action.as_bytes())),
        (1, Value::Array(region)),
        (2, some_digest(1).value()),
    ])
}

fn proposal(names: &[&str]) -> Value {
    let change = |name: &&str| {
        Value::Array(vec![
            bytes(name.as_bytes()),
            Value::Null,
            some_digest(2).value(),
        ])
    };
    fields([
        (0, bytes(b"main")),
        (1, some_digest(3).value()),
        (2, Value::Array(names.iter().map(change).collect())),
    ])
}

fn note() -> Value {
    Value::Text("anything".into())
}

const NEVER: fn(Why) -> Result<Digest, Refused> = |why| Err(Refused::NotAnEvent(why));

#[test]
fn what_is_refused_for_good() {
    let mut b = Bench::open();
    let seat = b.seat;
    let good = b.draft(seat, None, "x", note());
    assert_eq!(b.admit(&good, SEAT + 1), NEVER(Why::Signature));
    assert_eq!(b.ledger.admit(b"junk"), NEVER(Why::Bytes));
    let wire = good.wire(&Signer::new(SEAT));
    assert_eq!(
        b.ledger.admit(&[wire.clone(), vec![0]].concat()),
        NEVER(Why::Bytes)
    );
    let mut other = good.clone();
    other.ledger = some_digest(9);
    assert_eq!(b.admit(&other, SEAT), NEVER(Why::Ledger));
    assert!(b.ledger.is_empty());
    // A bad signature seen first doesn't block a good one, and twice is the same as once.
    let id = b.admit(&good, SEAT).unwrap();
    assert_eq!(b.admit(&good, SEAT), Ok(id));
    assert_eq!(
        (b.ledger.len(), b.ledger.is_empty(), id),
        (1, false, good.id())
    );
    assert_eq!(b.admit(&good, SEAT + 1), NEVER(Why::Signature));
    let next = b.draft(seat, Some(id), "x", note());
    b.admit(&next, SEAT).unwrap();
    assert_eq!(b.ledger.len(), 2);
    // Under something that isn't a grant.
    let under_event = b.draft(id, None, "x", note());
    assert_eq!(b.admit(&under_event, SEAT), NEVER(Why::Grant));
}

#[test]
fn chains_have_no_gaps() {
    let mut b = Bench::open();
    let seat = b.seat;
    let first = b.add(seat, SEAT, None, "x", note());
    let second = b.add(seat, SEAT, Some(first), "x", note());
    let other = b.share(seat, SEAT, Some(second), 1, all());
    for (seq, prev, name) in [
        (1, None, "starts late"),
        (0, Some(first), "starts twice"),
        (1, Some(second), "repeats"),
        (3, Some(first), "skips"),
        (0, Some(seat), "follows a seat"),
        (1, Some(seat), "follows a seat"),
    ] {
        let mut draft = b.draft(seat, Some(first), "x", note());
        (draft.seq, draft.prev) = (seq, prev);
        assert_eq!(b.admit(&draft, SEAT), NEVER(Why::Chain), "{name}");
    }
    let mut draft = b.draft(other, Some(first), "x", note());
    assert_eq!(
        b.admit(&draft, 1),
        NEVER(Why::Chain),
        "another grant's chain"
    );
    (draft.seq, draft.prev) = (-1, None);
    assert_eq!(b.admit(&draft, 1), NEVER(Why::Bytes), "a negative place");
}

#[test]
fn nothing_is_admitted_before_what_it_refers_to() {
    let mut b = Bench::open();
    let seat = b.seat;
    let (p, s, h) = (some_digest(1), some_digest(2), some_digest(3));
    let granted = b.share(seat, SEAT, None, 1, all());
    let mut draft = b.draft(seat, Some(granted), "unshare", unshare(&granted, &[(h, s)]));
    draft.seen = vec![p];
    let mut missing = vec![p, s, h];
    missing.sort();
    assert_eq!(b.admit(&draft, SEAT), Err(Refused::Missing(missing)));
    let target = fields([
        (0, bytes(b"veto")),
        (1, Value::Array(vec![Value::Int(0), p.value()])),
        (2, s.value()),
    ]);
    let draft = b.draft(seat, Some(granted), "ruling", target);
    // A reason is content, not an event.
    assert_eq!(b.admit(&draft, SEAT), Err(Refused::Missing(vec![p])));
    let mut draft = b.draft(seat, Some(granted), "x", note());
    (draft.prev, draft.seq) = (Some(p), 1);
    assert_eq!(b.admit(&draft, SEAT), Err(Refused::Missing(vec![p])));
    let draft = b.draft(p, None, "x", note());
    assert_eq!(b.admit(&draft, SEAT), Err(Refused::Missing(vec![p])));
    assert!(b.ledger.reach(&[p]).is_none());
}

/// Every way to get one field wrong.
#[test]
fn bodies_are_read_strictly() {
    let mut b = Bench::open();
    let seat = b.seat;
    let key = || Signer::new(1).public().value();
    let caps = || Value::Array(all());
    let d = || some_digest(1).value();
    let array = Value::Array;
    let int = Value::Int;
    let no = Value::Bool(false);
    let with = |n: i64, value: Value| {
        let base = [(0, key()), (1, caps()), (2, Value::Bool(true))];
        let mut entries: Vec<(i64, Value)> = base.into_iter().filter(|(k, _)| *k != n).collect();
        entries.push((n, value));
        fields(entries)
    };
    let ending = |parts: Vec<Value>| with(3, array(vec![array(parts)]));
    let bad_cap = |parts: Vec<Value>| with(1, array(vec![array(parts)]));
    let (from, to) = (|| bytes(b"b"), || bytes(b"c"));
    let null = || Value::Null;
    let tripled = |n: i64, value: Value| {
        let base = [
            (0, bytes(b"main")),
            (1, d()),
            (2, array(vec![array(vec![from(), null(), d()])])),
        ];
        let mut entries: Vec<(i64, Value)> = base.into_iter().filter(|(k, _)| *k != n).collect();
        entries.push((n, value));
        fields(entries)
    };
    let ruled = |n: i64, value: Value| {
        let region = array(vec![int(1), bytes(b"main"), from(), to()]);
        let base = [(0, bytes(b"veto")), (1, region), (2, d())];
        let mut entries: Vec<(i64, Value)> = base.into_iter().filter(|(k, _)| *k != n).collect();
        entries.push((n, value));
        fields(entries)
    };
    let mut honor = Map::new();
    honor.insert(int(1), d());
    let mut honored = Map::new();
    honored.insert(d(), int(1));
    for (n, (kind, body)) in [
        ("share", note()),
        ("share", fields([])),
        ("share", with(4, null())),
        ("share", with(0, null())),
        ("share", with(0, array(vec![int(1), bytes(&[0; 32])]))),
        ("share", with(0, array(vec![int(1), bytes(&[0; 31])]))),
        ("share", with(1, array(vec![]))),
        ("share", with(1, null())),
        ("share", with(2, int(1))),
        ("share", with(3, array(vec![]))),
        ("share", ending(vec![])),
        ("share", ending(vec![int(1), int(0)])),
        ("share", ending(vec![int(1), int(-1)])),
        ("share", ending(vec![int(1), int(1), int(1)])),
        ("share", ending(vec![int(2), int(1)])),
        ("share", ending(vec![int(0), bytes(b"main")])),
        ("share", ending(vec![int(0), bytes(b"main"), int(0)])),
        ("share", ending(vec![int(1), no.clone()])),
        ("share", bad_cap(vec![from(), to(), null(), from()])),
        ("share", bad_cap(vec![from(), to(), null(), from(), from()])),
        ("share", bad_cap(vec![to(), from(), null(), from(), to()])),
        ("share", bad_cap(vec![from(), from(), null(), from(), to()])),
        ("share", bad_cap(vec![null(), to(), null(), from(), to()])),
        ("share", bad_cap(vec![from(), to(), int(1), from(), to()])),
        (
            "share",
            bad_cap(vec![from(), to(), null(), from(), to(), to()]),
        ),
        ("unshare", fields([(0, d())])),
        ("unshare", fields([(0, d()), (1, array(vec![]))])),
        ("unshare", fields([(0, d()), (1, Value::Map(honor))])),
        ("unshare", fields([(0, d()), (1, Value::Map(honored))])),
        ("unshare", fields([(0, d()), (1, fields([])), (2, d())])),
        ("unshare", fields([(0, bytes(&[1; 32])), (1, fields([]))])),
        ("unshare", fields([(0, bytes(&[2; 33])), (1, fields([]))])),
        ("proposal", tripled(2, array(vec![]))),
        ("proposal", tripled(0, null())),
        ("proposal", tripled(1, null())),
        ("proposal", tripled(3, null())),
        (
            "proposal",
            tripled(2, array(vec![array(vec![from(), d(), d()])])),
        ),
        (
            "proposal",
            tripled(2, array(vec![array(vec![from(), null(), null()])])),
        ),
        ("proposal", proposal(&["b", "a"])),
        ("proposal", proposal(&["a", "a"])),
        ("ruling", ruled(0, note())),
        ("ruling", ruled(2, null())),
        ("ruling", ruled(3, null())),
        ("ruling", ruled(1, array(vec![]))),
        ("ruling", ruled(1, array(vec![int(2), d()]))),
        ("ruling", ruled(1, array(vec![int(0), d(), d()]))),
        (
            "ruling",
            ruled(1, array(vec![int(1), bytes(b"main"), to(), from()])),
        ),
        (
            "ruling",
            ruled(1, array(vec![int(1), bytes(b"main"), from(), to(), to()])),
        ),
        (
            "ruling",
            ruled(1, array(vec![int(1), bytes(b"main"), from()])),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let draft = b.draft(seat, None, kind, body);
        assert_eq!(b.admit(&draft, SEAT), NEVER(Why::Bytes), "{kind} {n}");
    }
    // The same shapes, right.
    for (kind, body) in [
        ("share", with(2, no)),
        ("share", ending(vec![int(0), bytes(b"main"), int(4)])),
        ("share", ending(vec![int(1), int(1)])),
        (
            "share",
            bad_cap(vec![from(), null(), bytes(b"main"), from(), to()]),
        ),
        ("proposal", proposal(&["a", "b"])),
        (
            "ruling",
            ruled(1, array(vec![int(1), bytes(b"main"), from(), null()])),
        ),
        ("anything", note()),
    ] {
        let draft = b.draft(seat, None, kind, body);
        b.admit(&draft, SEAT).unwrap();
    }
}

/// An event's own fields, changed one at a time in its bytes.
#[test]
fn envelopes_are_read_strictly() {
    let b = Bench::open();
    let d = |n| some_digest(n).value();
    let seen = |n: usize| {
        let mut all: Vec<Digest> = (0..n)
            .map(|i| Digest::of("seen", &i.to_be_bytes()))
            .collect();
        all.sort();
        Value::Array(all.iter().map(Digest::value).collect())
    };
    let inline = |v| Value::Array(vec![Value::Int(0), v]);
    let digest = |v| Value::Array(vec![Value::Int(1), v]);
    let text = |t: &str| Value::Text(t.into());
    let read = |changes: &[(i64, Option<Value>)]| {
        let mut map = Map::new();
        let mut entries = vec![
            (0, b.ledger.genesis().id.value()),
            (1, text("x")),
            (2, b.seat.value()),
            (3, Value::Int(0)),
            (4, Value::Null),
            (5, Value::Array(vec![])),
            (6, inline(note())),
            (7, Value::Int(0)),
        ];
        for (key, value) in changes {
            entries.retain(|(k, _)| k != key);
            entries.extend(value.clone().map(|v| (*key, v)));
        }
        for (key, value) in entries {
            map.insert(Value::Int(key), value);
        }
        Event::read(&encode(&Value::Map(map)))
    };
    assert!(read(&[]).is_some());
    assert!(read(&[(7, None)]).is_some(), "the time may be left out");
    for key in 0..7 {
        assert!(read(&[(key, None)]).is_none(), "{key} is required");
        assert!(read(&[(key, Some(Value::Bool(true)))]).is_none(), "{key}");
    }
    assert!(read(&[(7, Some(Value::Null))]).is_none());
    assert!(
        read(&[(8, Some(Value::Null))]).is_none(),
        "an unknown field"
    );
    assert!(read(&[(5, Some(seen(64)))]).is_some());
    assert!(read(&[(5, Some(seen(65)))]).is_none());
    let pair = |a: Value, b: Value| Some(Value::Array(vec![a, b]));
    let (low, high) = {
        let mut two = [some_digest(1), some_digest(2)];
        two.sort();
        (two[0].value(), two[1].value())
    };
    assert!(read(&[(5, pair(low.clone(), high.clone()))]).is_some());
    assert!(
        read(&[(5, pair(high, low.clone()))]).is_none(),
        "seen in order"
    );
    assert!(read(&[(5, pair(low.clone(), low))]).is_none(), "seen once");
    let unknown = read(&[(6, Some(digest(d(1))))]).unwrap();
    assert_eq!(unknown.body, Body::UnknownDigest(some_digest(1)));
    assert!(read(&[(6, Some(digest(note())))]).is_none());
    assert!(read(&[(6, Some(Value::Array(vec![Value::Int(2), d(1)])))]).is_none());
    for kind in ["share", "unshare", "proposal", "ruling"] {
        let by_digest = read(&[(1, Some(text(kind))), (6, Some(digest(d(1))))]);
        assert!(by_digest.is_none(), "{kind} must be inline");
    }
    // The limit is on the body as encoded: three bytes of length, then content.
    let long = |n: usize| read(&[(6, Some(inline(Value::Bytes(vec![0; n]))))]);
    assert!(long(64 * 1024 - 3).is_some());
    assert!(long(64 * 1024 - 2).is_none());
    // The wire.
    let body = vec![1, 2, 3];
    let wire = Event::seal(&body, &[7; 64]);
    assert_eq!(Event::open(&wire), Some((body.clone(), [7; 64])));
    let parts = |n: i64, sig: usize| {
        encode(&Value::Array(vec![
            Value::Int(n),
            bytes(&body),
            Value::Bytes(vec![7; sig]),
        ]))
    };
    assert!(Event::open(&parts(1, 64)).is_some());
    assert!(Event::open(&parts(2, 64)).is_none(), "another type");
    assert!(Event::open(&parts(1, 63)).is_none(), "a short signature");
}

#[test]
fn genesis_is_read_strictly() {
    let seat = || share(&Signer::new(1).public(), all(), true, None);
    let good = sim::genesis(&[("a", seat()), ("b", seat())]);
    let genesis = Genesis::read(&good).unwrap();
    assert_eq!(genesis.seats().len(), 2);
    let Value::Map(map) = cbor::decode(&good).unwrap() else {
        panic!()
    };
    let read = |key: i64, value: Option<Value>| {
        let mut map = map.clone();
        map.take(key);
        if let Some(value) = value {
            map.insert(Value::Int(key), value);
        }
        Genesis::read(&encode(&Value::Map(map)))
    };
    for key in [0, 1, 2, 3, 6] {
        assert!(read(key, None).is_none(), "{key} is required");
    }
    assert!(read(0, Some(Value::Int(2))).is_none(), "another protocol");
    assert!(read(1, Some(Value::Int(2))).is_none(), "another hash");
    assert!(read(2, Some(Value::Array(vec![]))).is_none(), "no kernel");
    assert!(read(4, Some(Value::Null)).is_none(), "a fork, for now");
    assert!(read(5, Some(Value::Null)).is_none());
    assert!(read(5, Some(some_digest(1).value())).is_some());
    assert!(read(7, Some(Value::Null)).is_none());
    assert!(read(6, Some(Value::Bytes(vec![1; 15]))).is_none());
    // A seat has no endings, and isn't a share in any other way either.
    let capped = share(&Signer::new(1).public(), all(), true, Some(4));
    assert!(Genesis::read(&sim::genesis(&[("a", capped)])).is_none());
    assert!(Genesis::read(&sim::genesis(&[("a", note())])).is_none());
    // Entries the kernel reads must read; nothing has ended yet; other names hold anything.
    let entry = |name: &str, content: Value| (name.to_string(), encode(&content));
    let only = |e: (String, Vec<u8>)| {
        let seat = share(&Signer::new(1).public(), all(), true, None);
        let mut entries = vec![
            entry("seat/a", seat),
            entry("root/a", sim::make::fields([])),
            entry("rule/charter", sim::approvals(1)),
        ];
        entries.retain(|(n, _)| *n != e.0);
        entries.push(e);
        Genesis::read(&sim::genesis_of(&entries))
    };
    assert!(only(entry("rule/main", Value::Int(0))).is_none());
    assert!(
        only(entry("rule/main", Value::Int(1))).is_none(),
        "a count is no rule"
    );
    assert!(only(entry("rule/main", sim::approvals(2))).is_some());
    assert!(
        only(entry("root/b", sim::make::fields([]))).is_none(),
        "a root names a seat"
    );
    assert!(
        only(entry("rule/charter", sim::approvals(2))).is_none(),
        "nothing could open"
    );
    assert!(only(entry("commons/main", Value::Int(0))).is_none());
    assert!(only(entry("commons/charter", sim::make::fields([]))).is_none());
    let ended = sim::make::fields([(0, some_digest(1).value()), (1, sim::make::fields([]))]);
    assert!(only(entry("ended/a", ended)).is_none());
    assert!(only(entry("policy/anything", Value::Int(0))).is_some());
}

#[test]
fn ids_depend_on_everything_signed() {
    let mut b = Bench::open();
    let seat = b.seat;
    let first = b.draft(seat, None, "x", note());
    let mut second = first.clone();
    second.time += 1;
    assert_ne!(first.id(), second.id());
    let text = first.id().to_string();
    assert_eq!((text.len(), &text[..2]), (66, "01"));
    assert_eq!(format!("{:?}", first.id()), text[2..12]);
    let other = Bench::new(vec![cap(("a", ""), ("", ""))], true);
    assert_ne!(other.ledger.genesis().id, b.ledger.genesis().id);
    assert_ne!(other.seat, seat, "a seat's id carries its ledger's");
}

#[test]
fn a_grant_covers_what_lies_inside_one_capability() {
    let caps = vec![
        cap(("propose", "proposf"), ("a", "f")),
        cap(("propose", "proposf"), ("f", "k")),
        cap(("rule/", "rule0"), ("a", "f")),
    ];
    let mut b = Bench::new(caps, true);
    let seat = b.seat;
    let mut last = None;
    for (kind, body, level) in [
        ("proposal", proposal(&["a"]), Level::Full),
        ("proposal", proposal(&["a", "e", "f", "j"]), Level::Full),
        ("proposal", proposal(&["a", "k"]), Level::None),
        ("proposal", proposal(&["A"]), Level::None),
        (
            "ruling",
            ruling("veto", "main", "a", Some("f")),
            Level::Full,
        ),
        (
            "ruling",
            ruling("veto", "other", "a", Some("f")),
            Level::Full,
        ),
        (
            "ruling",
            ruling("veto", "main", "a", Some("g")),
            Level::None,
        ),
        ("ruling", ruling("veto", "main", "a", None), Level::None),
        ("ruling", ruling("", "main", "b", Some("c")), Level::Full),
        ("anything", note(), Level::None),
    ] {
        let id = b.add(seat, SEAT, last, kind, body);
        assert_eq!(b.level(&id), level, "{id}");
        last = Some(id);
    }
    // Two capabilities that touch don't make one. A share across them is worth nothing, nor what's under it.
    for (from, to, level) in [
        ("a", "f", Level::Full),
        ("f", "k", Level::Full),
        ("e", "g", Level::None),
    ] {
        let caps = vec![cap(("propose", "proposf"), (from, to))];
        let id = b.share(seat, SEAT, last, 1, caps);
        assert_eq!(b.level(&id), level);
        let under = b.add(id, 1, None, "proposal", proposal(&[from]));
        assert_eq!(b.level(&under), level);
        last = Some(id);
    }
    let on_main = |from: &str| {
        let Value::Array(mut parts) = cap(("propose", "proposf"), (from, "f")) else {
            panic!()
        };
        parts[2] = bytes(b"main");
        vec![Value::Array(parts)]
    };
    let narrow = b.share(seat, SEAT, last, 2, on_main("a"));
    assert_eq!(b.level(&narrow), Level::Full, "every commons covers one");
    let wide = b.share(
        narrow,
        2,
        None,
        3,
        vec![cap(("propose", "proposf"), ("a", "f"))],
    );
    assert_eq!(b.level(&wide), Level::None, "one doesn't cover every");
    let same = b.share(narrow, 2, Some(wide), 4, on_main("b"));
    assert_eq!(b.level(&same), Level::Full);
    // Two capabilities, one of them outside.
    let mixed = vec![
        cap(("rule/", "rule0"), ("a", "b")),
        cap(("rule/", "rule0"), ("a", "z")),
    ];
    let mixed = b.share(seat, SEAT, Some(narrow), 5, mixed);
    assert_eq!(b.level(&mixed), Level::None);
    // One commons holds acts on that commons and on no other.
    let Value::Array(mut parts) = cap(("rule/", "rule0"), ("a", "f")) else {
        panic!()
    };
    parts[2] = bytes(b"main");
    let ruler = b.share(seat, SEAT, Some(mixed), 6, vec![Value::Array(parts)]);
    assert_eq!(b.level(&ruler), Level::Full);
    let here = b.add(
        ruler,
        6,
        None,
        "ruling",
        ruling("veto", "main", "a", Some("f")),
    );
    let there = b.add(
        ruler,
        6,
        Some(here),
        "ruling",
        ruling("veto", "other", "a", Some("f")),
    );
    assert_eq!(
        (b.level(&here), b.level(&there)),
        (Level::Full, Level::None)
    );
}

#[test]
fn a_ruling_on_a_proposal_needs_every_name_it_changes() {
    let mut b = Bench::open();
    let seat = b.seat;
    let on = |id: Digest| {
        let target = Value::Array(vec![Value::Int(0), id.value()]);
        fields([
            (0, bytes(b"veto")),
            (1, target),
            (2, some_digest(1).value()),
        ])
    };
    let one = b.add(seat, SEAT, None, "proposal", proposal(&["a"]));
    let two = b.add(seat, SEAT, Some(one), "proposal", proposal(&["a", "z"]));
    let grant = b.share(
        seat,
        SEAT,
        Some(two),
        1,
        vec![cap(("rule/veto", "rule/vetp"), ("a", "b"))],
    );
    let yes = b.add(grant, 1, None, "ruling", on(one));
    let no = b.add(grant, 1, Some(yes), "ruling", on(two));
    let on_a_ruling = b.draft(grant, Some(no), "ruling", on(yes));
    assert_eq!(
        b.admit(&on_a_ruling, 1),
        Err(Refused::NotAnEvent(Why::Target)),
        "not a proposal"
    );
    assert_eq!(b.level(&yes), Level::Full);
    assert_eq!(b.level(&no), Level::None);
    let Body::Ruling { target, .. } = &b.ledger.event(&yes).unwrap().body else {
        panic!()
    };
    assert_eq!(*target, Target::Event(one));
    // What a ruling is on is in its reach.
    assert_eq!(b.ledger.reach(&[yes]).unwrap().len(), 4);
    assert!(!b.ledger.reach(&[yes]).unwrap().is_empty());
    assert!(b.ledger.reach(&[]).unwrap().is_empty());
}

#[test]
fn shares_that_may_not_share() {
    let mut b = Bench::new(all(), false);
    let seat = b.seat;
    let id = b.share(seat, SEAT, None, 1, all());
    assert_eq!(b.level(&id), Level::None, "the seat may not");
    let mut b = Bench::open();
    let seat = b.seat;
    let body = share(&Signer::new(1).public(), all(), false, None);
    let grant = b.add(seat, SEAT, None, "share", body);
    let under = b.share(grant, 1, None, 2, all());
    assert_eq!(
        (b.level(&grant), b.level(&under)),
        (Level::Full, Level::None)
    );
    let used = b.add(grant, 1, Some(under), "proposal", proposal(&["a"]));
    assert_eq!(b.level(&used), Level::Full);
}

#[test]
fn caps_on_a_chain() {
    let mut b = Bench::open();
    let seat = b.seat;
    let body = share(&Signer::new(1).public(), all(), true, Some(2));
    let grant = b.add(seat, SEAT, None, "share", body);
    let mut last = None;
    for level in [Level::Full, Level::Full, Level::None, Level::None] {
        let id = b.add(grant, 1, last, "proposal", proposal(&["a"]));
        assert_eq!(b.level(&id), level);
        last = Some(id);
    }
    let body = share(&Signer::new(2).public(), all(), true, Some(9));
    let grant = b.add(seat, SEAT, Some(grant), "share", body);
    let under = b.share(grant, 2, None, 3, all());
    assert_eq!(b.level(&under), Level::None, "a capped share can't share");
    // Of several caps, the least. And an ending this kernel can't judge yet fails closed.
    let end = |parts: &[i64]| Value::Array(parts.iter().copied().map(Value::Int).collect());
    let with = |endings: Vec<Value>| {
        let key = Signer::new(4).public().value();
        let may = Value::Bool(true);
        fields([
            (0, key),
            (1, Value::Array(all())),
            (2, may),
            (3, Value::Array(endings)),
        ])
    };
    let least = b.add(
        seat,
        SEAT,
        Some(grant),
        "share",
        with(vec![end(&[1, 5]), end(&[1, 1])]),
    );
    let Body::Share(said) = &b.ledger.event(&least).unwrap().body else {
        panic!()
    };
    assert_eq!(
        said.endings,
        vec![Ending::MaxEvents(5), Ending::MaxEvents(1)]
    );
    assert_eq!(said.max_events(), Some(1));
    // An ending by block, before its block: the share stands.
    let tick = Value::Array(vec![Value::Int(0), bytes(b"main"), Value::Int(5)]);
    let timed = b.add(seat, SEAT, Some(least), "share", with(vec![tick]));
    let under = b.add(timed, 4, None, "proposal", proposal(&["a"]));
    assert_eq!(
        (b.level(&timed), b.level(&under)),
        (Level::Full, Level::Full)
    );
}

#[test]
fn paths_have_a_limit() {
    let mut b = Bench::open();
    let mut under = b.seat;
    let mut signer = SEAT;
    for depth in 1..=MAX_PATH + 3 {
        under = b.share(under, signer, None, depth as u64, all());
        signer = depth as u64;
        let expected = if depth <= MAX_PATH {
            Level::Full
        } else {
            Level::None
        };
        assert_eq!(b.level(&under), expected, "{depth} shares deep");
    }
}

#[test]
fn who_may_revoke() {
    let mut b = Bench::open();
    let seat = b.seat;
    let parent = b.share(seat, SEAT, None, 1, all());
    let sibling = b.share(seat, SEAT, Some(parent), 2, all());
    let child = b.share(parent, 1, None, 3, all());
    let grandchild = b.share(child, 3, None, 4, all());
    let unsound = b.share(child, 3, Some(grandchild), 6, vec![cap(("", ""), ("", ""))]);
    assert_eq!(b.level(&unsound), Level::Full);
    let own = b.add(child, 3, Some(unsound), "unshare", unshare(&child, &[]));
    let by_sibling = b.add(sibling, 2, None, "unshare", unshare(&child, &[]));
    let by_child = b.add(grandchild, 4, None, "unshare", unshare(&child, &[]));
    let of_a_seat = b.add(sibling, 2, Some(by_sibling), "unshare", unshare(&seat, &[]));
    for id in [own, by_sibling, by_child, of_a_seat] {
        assert_eq!(b.level(&id), Level::None);
    }
    assert_eq!(b.level(&grandchild), Level::Full, "still standing");
    // From two above, and it ends everything under it.
    let from_top = b.add(seat, SEAT, Some(sibling), "unshare", unshare(&child, &[]));
    assert_eq!(b.level(&from_top), Level::Full);
    assert_eq!(
        b.level(&child),
        Level::Full,
        "the share itself is its parent's act"
    );
    assert_eq!(b.level(&grandchild), Level::None);
    let parents = b.add(parent, 1, Some(child), "proposal", proposal(&["a"]));
    assert_eq!(b.level(&parents), Level::Full);
}

#[test]
fn levels_outside_a_reach_are_not_there() {
    let mut b = Bench::open();
    let seat = b.seat;
    let grant = b.share(seat, SEAT, None, 1, all());
    let early = b.add(grant, 1, None, "proposal", proposal(&["a"]));
    let revoke = b.add(
        seat,
        SEAT,
        Some(grant),
        "unshare",
        unshare(&grant, &[(grant, early)]),
    );
    let late = b.add(grant, 1, Some(early), "proposal", proposal(&["b"]));
    let before = b.ledger.reach(&[late]).unwrap();
    assert_eq!(before.level(&revoke), None);
    assert_eq!(before.level(&some_digest(1)), None);
    assert_eq!(
        before.level(&late),
        Some(Level::Full),
        "in its own reach it stands"
    );
    assert_eq!(b.level(&late), Level::None);
    assert_eq!(b.level(&early), Level::Full, "honored");
    assert_eq!(b.ledger.event(&some_digest(1)).map(|e| e.id), None);
}

#[test]
fn honor_is_for_the_chain_it_names() {
    let mut b = Bench::open();
    let seat = b.seat;
    let parent = b.share(seat, SEAT, None, 1, all());
    let child = b.share(parent, 1, None, 2, all());
    let other = b.share(parent, 1, Some(child), 3, all());
    let act = b.add(child, 2, None, "proposal", proposal(&["a"]));
    // Names the child's act, but for the other's chain.
    let draft = b.draft(
        seat,
        Some(parent),
        "unshare",
        unshare(&parent, &[(parent, other), (other, act)]),
    );
    assert_eq!(b.admit(&draft, SEAT), NEVER(Why::Honor));
    assert_eq!(b.level(&act), Level::Full);
}

#[test]
fn a_name_is_exactly_itself() {
    let mut b = Bench::new(vec![cap(("propose", "propose\0"), ("a", "a\0"))], true);
    let seat = b.seat;
    let one = b.add(seat, SEAT, None, "proposal", proposal(&["a"]));
    let next = b.add(seat, SEAT, Some(one), "proposal", proposal(&["a\0"]));
    assert_eq!((b.level(&one), b.level(&next)), (Level::Full, Level::None));
}
