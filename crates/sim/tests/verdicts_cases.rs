//! Verdicts, case by case, where the model can't follow: the bytes of a verdict, the `certified` term,
//! the `kernel` entry and genesis's list of versions; the `verdict` capability on each name a proposal
//! changes; a charter verdict's `at` as a reference; rule digests of an entry's real content; and a kernel
//! that holds what it can't judge.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Value, encode};
use kernel::genesis::seat_id;
use kernel::id::ENTRY;
use kernel::ledger::Why;
use kernel::{Body, Digest, Event, Genesis, Ledger, Manifest, Refused, Root, Rule, Verdict};
use sim::make::fields;
use sim::{Draft, Signer};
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

fn every() -> Value {
    list(vec![b(""), Value::Null])
}

/// An action over every commons and these names.
fn on(action: &str, from: &str, to: Option<&str>) -> Value {
    let end = to.map_or(Value::Null, b);
    list(vec![
        b(action),
        b(&format!("{action}\0")),
        Value::Null,
        b(from),
        end,
    ])
}

fn everything() -> Vec<Value> {
    vec![sim::cap(("", ""), ("", ""))]
}

fn count(n: i64) -> Value {
    list(vec![int(3), b("approve"), every(), int(n), int(0)])
}

fn certified(n: i64, rule: Value) -> Value {
    list(vec![int(8), every(), int(n), rule, int(0)])
}

fn seat_content(n: u64, caps: Vec<Value>) -> Vec<u8> {
    encode(&sim::share(&Signer::new(n).public(), caps, true, None))
}

/// Genesis entries: seats by name, each a root, a commons `main`, and these besides.
fn entries(seats: &[(&str, Vec<Value>)], more: Vec<(&str, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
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
    all.extend(more.into_iter().map(|(n, c)| (n.to_string(), c)));
    all.into_iter().collect()
}

/// A ledger built by hand: seats by name, each a root, each signing with its own key.
struct Group {
    ledger: Ledger,
    keys: BTreeMap<Digest, u64>,
    tips: BTreeMap<Digest, (i64, Digest)>,
    time: i64,
    /// Genesis's charter entries, for real roots.
    entries: Vec<(String, Vec<u8>)>,
}

impl Group {
    fn new(
        seats: &[(&str, Vec<Value>)],
        more: Vec<(&str, Vec<u8>)>,
        versions: Vec<Value>,
        implements: Option<&[u64]>,
    ) -> Self {
        let entries = entries(seats, more);
        let genesis = Genesis::read(&sim::genesis_listing(&entries, versions)).expect("adoptable");
        let ledger = match implements {
            Some(v) => Ledger::implementing(genesis, v),
            None => Ledger::new(genesis),
        };
        let id = ledger.genesis().id;
        let keys = seats
            .iter()
            .enumerate()
            .map(|(n, (name, _))| (seat_id(&id, name.as_bytes()), 100 + n as u64))
            .collect();
        Group {
            ledger,
            keys,
            tips: BTreeMap::new(),
            time: 0,
            entries,
        }
    }

    fn view(&self) -> kernel::View<'_> {
        let lines = self.ledger.lines();
        self.ledger.line(lines.last().unwrap()).unwrap()
    }

    fn seat(&self, name: &str) -> Digest {
        seat_id(&self.ledger.genesis().id, name.as_bytes())
    }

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
        self.tips.insert(under, (draft.seq, id));
        Ok(id)
    }

    fn add(&mut self, under: Digest, kind: &'static str, body: Value, seen: &[Digest]) -> Digest {
        self.sign(under, kind, body, seen).unwrap()
    }

    /// A proposal on main, from the empty manifest, setting names to small values.
    fn propose(&mut self, by: Digest, set: &[(&str, u8)], seen: &[Digest]) -> Digest {
        let rows = set
            .iter()
            .map(|(n, v)| list(vec![b(n), Value::Null, Digest::of(ENTRY, &[*v]).value()]))
            .collect();
        let body = fields([
            (0, b("main")),
            (1, Manifest::new().root(Root::Full).value()),
            (2, list(rows)),
        ]);
        self.add(by, "proposal", body, seen)
    }

    /// A proposal on the charter, setting one entry.
    fn amend(&mut self, by: Digest, name: &str, content: Vec<u8>, seen: &[Digest]) -> Digest {
        let row = list(vec![
            b(name),
            Value::Null,
            Digest::of(ENTRY, &content).value(),
        ]);
        let body = fields([
            (0, b("charter")),
            (1, Manifest::new().root(Root::Full).value()),
            (2, list(vec![row])),
            (3, list(vec![Value::Bytes(content)])),
        ]);
        self.add(by, "proposal", body, seen)
    }

    fn approve(&mut self, by: Digest, p: Digest, seen: &[Digest]) -> Digest {
        let body = fields([
            (0, b("approve")),
            (1, list(vec![int(0), p.value()])),
            (2, Digest::of("why", b"").value()),
        ]);
        self.add(by, "ruling", body, seen)
    }

    /// A charter block on genesis's text, after genesis or a checkpoint, carrying out a proposal that
    /// sets one entry, or a checkpoint.
    fn charter(
        &mut self,
        by: Digest,
        prev: Digest,
        carried: Option<(Digest, &str, Vec<u8>)>,
        seen: &[Digest],
    ) -> Result<Digest, Refused> {
        let genesis = self.ledger.genesis().id;
        let mut manifest = Manifest::new();
        for (name, content) in &self.entries {
            manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
        }
        let (change, proposal) = match &carried {
            Some((p, name, content)) => {
                let digest = Digest::of(ENTRY, content);
                manifest = manifest.with(name.as_bytes(), Some(digest));
                let row = list(vec![b(name), Value::Null, digest.value()]);
                (list(vec![row]), p.value())
            }
            None => (list(vec![]), Value::Null),
        };
        let mut pins = kernel::cbor::Map::new();
        for (name, _) in &self.entries {
            if let Some(commons) = name.strip_prefix("commons/") {
                pins.insert(b(commons), genesis.value());
            }
        }
        let body = fields([
            (0, prev.value()),
            (1, change),
            (2, manifest.root(Root::Full).value()),
            (3, proposal),
            (4, Value::Map(pins)),
        ]);
        self.sign(by, "charter", body, seen)
    }

    /// A report of a block at height 1 on main carrying out a proposal from the empty manifest.
    fn land(&mut self, by: Digest, p: Digest, set: &[(&str, u8)], seen: &[Digest]) -> Digest {
        self.land_on(by, "main", Some(p), set, seen)
    }

    /// A report of a block at height 1 on a commons, from the empty manifest.
    fn land_on(
        &mut self,
        by: Digest,
        commons: &str,
        p: Option<Digest>,
        set: &[(&str, u8)],
        seen: &[Digest],
    ) -> Digest {
        let genesis = self.ledger.genesis().id;
        let rows = set
            .iter()
            .map(|(n, v)| list(vec![b(n), Value::Null, Digest::of(ENTRY, &[*v]).value()]))
            .collect();
        let root = made(set).root(Root::Full);
        let body = fields([
            (0, b(commons)),
            (1, int(1)),
            (2, genesis.value()),
            (3, list(rows)),
            (4, root.value()),
            (5, Value::Null),
            (6, p.map_or(Value::Null, |p| p.value())),
        ]);
        self.add(by, "block", body, seen)
    }
}

fn made(set: &[(&str, u8)]) -> Manifest {
    set.iter()
        .map(|(n, v)| (n.as_bytes().to_vec(), Digest::of(ENTRY, &[*v])))
        .collect()
}

fn verdict(p: Digest, at: Digest, rule: Option<Digest>, kernel: i64, result: i64) -> Value {
    fields([
        (0, p.value()),
        (1, at.value()),
        (2, rule.map_or(Value::Null, |r| r.value())),
        (3, int(kernel)),
        (4, int(result)),
    ])
}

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

// ---- bytes

#[test]
fn verdicts_read_strictly() {
    let p = Digest::of("proposal", b"");
    let at = Digest::of("block", b"");
    let good = verdict(p, at, Some(Digest::of("rule", b"")), 1, 0);
    let read_one = |body: Value| read("verdict", body).map(|e| e.body);
    let Some(Body::Verdict(v)) = read_one(good.clone()) else {
        panic!("a verdict reads");
    };
    assert_eq!(
        v,
        Verdict {
            proposal: p,
            at,
            rule: Some(Digest::of("rule", b"")),
            kernel: 1,
            open: true
        }
    );
    let Some(Body::Verdict(v)) = read_one(verdict(p, at, None, 0, 1)) else {
        panic!("no rule, version 0, closed");
    };
    assert!(!v.open && v.rule.is_none() && v.kernel == 0);
    let with = |key: i64, value: Option<Value>| {
        let Value::Map(mut map) = good.clone() else {
            panic!()
        };
        map.take(key);
        if let Some(value) = value {
            map.insert(Value::Int(key), value);
        }
        read_one(Value::Map(map))
    };
    for key in 0..5 {
        assert!(with(key, None).is_none(), "{key} is required");
    }
    assert!(with(5, Some(list(vec![]))).is_none(), "no other key");
    assert!(with(4, Some(int(2))).is_none(), "open or closed");
    assert!(with(3, Some(int(-1))).is_none(), "a version is a uint");
    assert!(with(3, Some(b("1"))).is_none());
    assert!(
        with(2, Some(int(5))).is_none(),
        "a rule is a digest or none"
    );
    assert!(with(1, Some(Value::Null)).is_none(), "at is a digest");
    assert!(with(0, Some(b("p"))).is_none());
    // A known kind is never a digest.
    let mut draft = Draft {
        ledger: Digest::of("ledger", b""),
        kind: "verdict",
        under: Digest::of("grant", b""),
        seq: 0,
        prev: None,
        seen: vec![],
        body: Value::Null,
        time: 0,
    };
    let as_digest = encode(&fields([
        (0, draft.ledger.value()),
        (1, Value::Text("verdict".into())),
        (2, draft.under.value()),
        (3, int(0)),
        (4, Value::Null),
        (5, list(vec![])),
        (6, list(vec![int(1), p.value()])),
    ]));
    assert!(Event::read(&as_digest).is_none());
    draft.kind = "x/verdict";
    assert!(Event::read(&draft.bytes()).is_some());
}

#[test]
fn the_certified_term_reads_strictly() {
    let read_rule = |v: Value| Rule::read(v);
    let good = certified(2, list(vec![int(2)]));
    assert!(matches!(
        read_rule(good),
        Some(Rule::Certified { at_least: 2, .. })
    ));
    assert!(
        read_rule(list(vec![
            int(8),
            int(0),
            int(1),
            list(vec![int(2)]),
            int(4)
        ]))
        .is_some()
    );
    for bad in [
        list(vec![int(8), every(), int(0), list(vec![int(2)]), int(0)]),
        list(vec![int(8), every(), int(1), list(vec![int(2)])]),
        list(vec![int(8), every(), int(1), list(vec![int(2)]), int(8)]),
        list(vec![int(8), every(), int(1), int(2), int(0)]),
        list(vec![
            int(8),
            list(vec![b("b"), b("a")]),
            int(1),
            list(vec![int(2)]),
            int(0),
        ]),
        list(vec![int(9)]),
    ] {
        assert!(read_rule(bad).is_none());
    }
    // Each level of certified counts toward the depth of 8.
    let mut nest = list(vec![int(2)]);
    for _ in 0..7 {
        nest = certified(1, nest);
    }
    assert!(read_rule(nest.clone()).is_some());
    assert!(read_rule(certified(1, nest)).is_none());
    // The judged rule has none of them, and verdicts sponsor nobody.
    let rule = read_rule(certified(1, list(vec![int(0), list(vec![count(1)])]))).unwrap();
    assert!(rule.is_certified() && !rule.judged().is_certified());
    assert_eq!(rule.certified_terms().len(), 1);
}

#[test]
fn genesis_lists_the_versions_and_its_kernel_entry_names_one() {
    let seats = [("a", everything()), ("b", everything())];
    let with = |more: Vec<(&str, Vec<u8>)>, versions: Vec<Value>| {
        Genesis::read(&sim::genesis_listing(&entries(&seats, more), versions))
    };
    let g = with(vec![], vec![int(1), int(3)]).unwrap();
    assert_eq!(g.versions(), &[1, 3]);
    for bad in [
        vec![],
        vec![int(0)],
        vec![int(0), int(1)],
        vec![int(2), int(1)],
        vec![int(1), int(1)],
        vec![b("1")],
        vec![int(-1)],
    ] {
        assert!(with(vec![], bad).is_none());
    }
    let kernel = |v: Value| vec![("kernel", encode(&v))];
    assert!(with(kernel(int(3)), vec![int(1), int(3)]).is_some());
    assert!(
        with(kernel(int(2)), vec![int(1), int(3)]).is_none(),
        "a version the list lacks"
    );
    assert!(with(kernel(int(0)), vec![int(1)]).is_none());
    assert!(
        with(kernel(b("1")), vec![int(1)]).is_none(),
        "a version is a uint"
    );
}

// ---- admission

/// Every action but `verdict`, everywhere.
fn all_but_verdict() -> Vec<Value> {
    vec![
        sim::cap(("", "verdict"), ("", "")),
        sim::cap(("verdict\0", ""), ("", "")),
    ]
}

fn rule_main(rule: &Value) -> Vec<(&'static str, Vec<u8>)> {
    vec![("rule/main", encode(rule))]
}

#[test]
fn a_verdict_needs_verdict_on_every_name_its_proposal_changes() {
    let mut partial = all_but_verdict();
    partial.push(on("verdict", "a", Some("a\0")));
    let rule = certified(1, count(1));
    let seats = [("a", everything()), ("b", everything()), ("j", partial)];
    let mut g = Group::new(&seats, rule_main(&rule), vec![int(1)], None);
    let (a, b_, j) = (g.seat("a"), g.seat("b"), g.seat("j"));
    let genesis = g.ledger.genesis().id;
    let digest = Some(Digest::of(ENTRY, &encode(&rule)));
    let p = g.propose(a, &[("a", 1), ("b", 2)], &[]);
    let yes = g.approve(a, p, &[p]);
    let partly = g.add(j, "verdict", verdict(p, genesis, digest, 1, 0), &[yes]);
    assert_eq!(
        g.ledger.truth(&partly),
        Some(Some(true)),
        "true, and a verdict"
    );
    assert!(!g.view().judge(&p).unwrap().open, "but not covered on b");
    let q = g.propose(a, &[("a", 3)], &[]);
    let yes_q = g.approve(a, q, &[q]);
    g.add(j, "verdict", verdict(q, genesis, digest, 1, 0), &[yes_q]);
    assert!(
        g.view().judge(&q).unwrap().open,
        "covered on every name q changes"
    );
    g.add(b_, "verdict", verdict(p, genesis, digest, 1, 0), &[yes]);
    assert!(g.view().judge(&p).unwrap().open);
}

#[test]
fn a_rule_digest_is_of_the_entrys_content() {
    let rule = certified(1, count(1));
    let seats = [("a", everything()), ("b", everything())];
    let mut g = Group::new(&seats, rule_main(&rule), vec![int(1)], None);
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let p = g.propose(a, &[("a", 1)], &[]);
    let content = Digest::of(ENTRY, &encode(&rule));
    let closed = g.add(
        b_,
        "verdict",
        verdict(p, genesis, Some(content), 1, 1),
        &[p],
    );
    assert_eq!(
        g.ledger.truth(&closed),
        Some(Some(true)),
        "closed before the approval"
    );
    let yes = g.approve(a, p, &[p]);
    for wrong in [
        Some(Digest::of(ENTRY, &encode(&count(1)))),
        Some(Digest::of("rule", &encode(&rule))),
        None,
    ] {
        let v = g.add(b_, "verdict", verdict(p, genesis, wrong, 1, 0), &[yes]);
        assert_eq!(g.ledger.truth(&v), Some(Some(false)));
    }
    let other = g.add(
        b_,
        "verdict",
        verdict(p, genesis, Some(content), 2, 0),
        &[yes],
    );
    assert_eq!(g.ledger.truth(&other), Some(Some(false)), "another version");
    assert!(!g.view().judge(&p).unwrap().open);
    let late = g.add(
        b_,
        "verdict",
        verdict(p, genesis, Some(content), 1, 1),
        &[yes],
    );
    assert_eq!(g.ledger.truth(&late), Some(Some(false)), "open by then");
    let v = g.add(
        b_,
        "verdict",
        verdict(p, genesis, Some(content), 1, 0),
        &[yes],
    );
    assert_eq!(g.ledger.truth(&v), Some(Some(true)));
    assert!(g.view().judge(&p).unwrap().open);
}

#[test]
fn a_charter_verdicts_at_is_a_reference_and_another_isnt() {
    let rule = certified(1, count(1));
    let seats = [("a", everything()), ("b", everything())];
    let mut g = Group::new(&seats, rule_main(&rule), vec![int(1)], None);
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let charter_rule = Some(Digest::of(ENTRY, &encode(&count(1))));
    let q = g.amend(a, "note", encode(&int(1)), &[]);
    let yes = g.approve(a, q, &[q]);
    let nowhere = Digest::of("nowhere", b"");
    let missing = g.sign(
        b_,
        "verdict",
        verdict(q, nowhere, charter_rule, 1, 0),
        &[yes],
    );
    assert_eq!(missing, Err(Refused::Missing(vec![nowhere])));
    let v = g.add(
        b_,
        "verdict",
        verdict(q, genesis, charter_rule, 1, 0),
        &[yes],
    );
    assert_eq!(
        g.ledger.truth(&v),
        Some(Some(true)),
        "genesis is the last change"
    );
    let on_proposal = g.add(b_, "verdict", verdict(q, q, charter_rule, 1, 0), &[yes]);
    assert_eq!(
        g.ledger.truth(&on_proposal),
        Some(Some(false)),
        "an event, but no charter block"
    );
    let p = g.propose(a, &[("a", 1)], &[]);
    let main_rule = Some(Digest::of(ENTRY, &encode(&rule)));
    let elsewhere = g.add(b_, "verdict", verdict(p, nowhere, main_rule, 1, 1), &[p]);
    assert_eq!(
        g.ledger.truth(&elsewhere),
        Some(Some(false)),
        "not on the chain"
    );
    let notp = g.sign(b_, "verdict", verdict(v, genesis, main_rule, 1, 1), &[v]);
    assert_eq!(
        notp,
        Err(Refused::NotAnEvent(Why::Target)),
        "0 is no proposal"
    );
}

#[test]
fn a_charter_change_names_a_listed_version_and_moves_the_charter() {
    let seats = [("a", everything()), ("b", everything())];
    let mut g = Group::new(&seats, vec![], vec![int(1), int(2)], None);
    let a = g.seat("a");
    let genesis = g.ledger.genesis().id;
    let typo = g.amend(a, "kernel", encode(&int(3)), &[]);
    let yes = g.approve(a, typo, &[typo]);
    let refused = g.charter(a, genesis, Some((typo, "kernel", encode(&int(3)))), &[yes]);
    assert_eq!(refused, Err(Refused::NotAnEvent(Why::Charter)));
    let up = g.amend(a, "kernel", encode(&int(2)), &[]);
    let yes = g.approve(a, up, &[up]);
    let block = g
        .charter(a, genesis, Some((up, "kernel", encode(&int(2)))), &[yes])
        .unwrap();
    // A charter verdict now names that block and version 2.
    let q = g.amend(a, "note", encode(&int(1)), &[block]);
    let yes = g.approve(a, q, &[q]);
    let rule = Some(Digest::of(ENTRY, &encode(&count(1))));
    let old = g.add(a, "verdict", verdict(q, genesis, rule, 2, 0), &[yes]);
    let new = g.add(a, "verdict", verdict(q, block, rule, 1, 0), &[yes]);
    let right = g.add(a, "verdict", verdict(q, block, rule, 2, 0), &[yes]);
    assert_eq!(g.ledger.truth(&old), Some(Some(false)));
    assert_eq!(g.ledger.truth(&new), Some(Some(false)));
    assert_eq!(g.ledger.truth(&right), Some(Some(true)));
}

#[test]
fn a_kernel_that_lacks_the_version_holds_what_it_cannot_judge() {
    let seats = [("a", everything()), ("b", everything())];
    let kernel2 = vec![
        ("kernel", encode(&int(2))),
        ("rule/main", encode(&count(1))),
    ];
    let lacking = Group::new(&seats, kernel2.clone(), vec![int(1), int(2)], Some(&[1]));
    let full = Group::new(&seats, kernel2, vec![int(1), int(2)], None);
    for (mut g, implements) in [(lacking, false), (full, true)] {
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let checkpoint = g.charter(b_, genesis, None, &[]);
        let checkpoint = checkpoint.expect("a checkpoint needs no judgment");
        let q = g.amend(a, "note", encode(&int(1)), &[checkpoint]);
        let yes = g.approve(a, q, &[q]);
        let block = g.charter(a, checkpoint, Some((q, "note", encode(&int(1)))), &[yes]);
        assert_eq!(block.is_ok(), implements);
        if !implements {
            assert_eq!(block, Err(Refused::Held(2)), "held, never refused for good");
        }
        let p = g.propose(b_, &[("a", 1)], &[checkpoint]);
        let yes = g.approve(b_, p, &[p]);
        let rule = Some(Digest::of(ENTRY, &encode(&count(1))));
        let v = g.add(b_, "verdict", verdict(p, genesis, rule, 2, 0), &[yes]);
        let r = g.land(b_, p, &[("a", 1)], &[v]);
        let (block, matched, held) = g.ledger.report_of(&r).unwrap();
        let view = g.ledger.reach(&[r]).unwrap();
        if implements {
            assert_eq!(g.ledger.truth(&v), Some(Some(true)));
            assert!(matched && !held);
            assert_eq!(view.status(&block), "matched");
        } else {
            assert_eq!(g.ledger.truth(&v), Some(None), "unknown, never false");
            assert!(!matched && held);
            assert_eq!(view.status(&block), "held");
            assert!(
                view.judge(&p).unwrap().states.is_empty(),
                "no decision judged"
            );
        }
    }
}

/// Adoption tries each live seat that may order the charter as the maker, counts only seats that may
/// sign verdicts on the name tried, and reads the `none` terms inside a `certified` term.
#[test]
fn adoption_reads_certified_terms() {
    let adopts = |seats: &[(&str, Vec<Value>)], rule: Value| {
        let all = entries(seats, vec![("rule/charter", encode(&rule))]);
        Genesis::read(&sim::genesis_of(&all)).is_some()
    };
    let two = [("a", everything()), ("b", everything())];
    let three = [
        ("a", everything()),
        ("b", everything()),
        ("c", everything()),
    ];
    assert!(adopts(&two, certified(1, count(1))));
    assert!(!adopts(&two, certified(2, count(1))), "the maker is apart");
    assert!(adopts(&three, certified(2, count(1))));
    // c never orders, so it is never the maker.
    let judge = |verdict: Value| {
        vec![
            sim::cap(("", "order"), ("", "")),
            sim::cap(("order\0", "verdict"), ("", "")),
            sim::cap(("verdict\0", ""), ("", "")),
            verdict,
        ]
    };
    let anywhere = [
        ("a", everything()),
        ("b", everything()),
        ("c", judge(on("verdict", "", None))),
    ];
    assert!(adopts(&anywhere, certified(2, count(1))));
    let partial = [
        ("a", everything()),
        ("b", everything()),
        ("c", judge(on("verdict", "x", Some("y")))),
    ];
    assert!(
        !adopts(&partial, certified(2, count(1))),
        "c may judge only names it can't change"
    );
    let barred = list(vec![int(6), b("approve"), every(), int(0)]);
    let nobody = certified(1, list(vec![int(0), list(vec![count(1), barred])]));
    assert!(!adopts(&two, nobody), "a none inside binds");
    // A certified term under `changes` still takes the maker out.
    let inside = list(vec![int(7), b(""), Value::Null, certified(2, count(1))]);
    assert!(!adopts(
        &two,
        list(vec![int(0), list(vec![count(1), inside.clone()])])
    ));
    assert!(adopts(
        &three,
        list(vec![int(0), list(vec![count(1), inside])])
    ));
}

/// Two first reports of one block, one made under a version this kernel lacks: the block is held where
/// the other is matched, and unmatched where it isn't.
#[test]
fn a_held_report_beside_one_that_can_be_judged() {
    let seats = [("a", everything()), ("b", everything())];
    for approved in [true, false] {
        let mut g = Group::new(
            &seats,
            vec![("rule/main", encode(&count(1)))],
            vec![int(1), int(2)],
            Some(&[1]),
        );
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let p = g.propose(a, &[("a", 1)], &[]);
        let yes = g.approve(b_, p, &[p]);
        let seen = if approved { vec![yes] } else { vec![p] };
        let early = g.land(a, p, &[("a", 1)], &seen);
        let q = g.amend(b_, "kernel", encode(&int(2)), &[yes]);
        let yes_q = g.approve(b_, q, &[q]);
        let c = g
            .charter(b_, genesis, Some((q, "kernel", encode(&int(2)))), &[yes_q])
            .unwrap();
        let late = g.land(b_, p, &[("a", 1)], &[c]);
        let (block, matched, held) = g.ledger.report_of(&early).unwrap();
        assert_eq!((matched, held), (approved, false));
        assert_eq!(g.ledger.report_of(&late).map(|r| r.2), Some(true));
        let status = g.ledger.reach(&[early, late]).unwrap().status(&block);
        assert_eq!(status, if approved { "held" } else { "unmatched" });
    }
}

/// A verdict refers to its proposal, which is in its reach whatever it cites.
#[test]
fn a_verdict_reaches_its_proposal() {
    let rule = certified(1, count(1));
    let seats = [("a", everything()), ("b", everything())];
    let mut g = Group::new(&seats, rule_main(&rule), vec![int(1)], None);
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let unknown = Digest::of("no proposal", b"");
    let digest = Some(Digest::of(ENTRY, &encode(&rule)));
    let missing = g.sign(b_, "verdict", verdict(unknown, genesis, digest, 1, 1), &[]);
    assert_eq!(missing, Err(Refused::Missing(vec![unknown])));
    let p = g.propose(a, &[("a", 1)], &[]);
    let v = g.add(b_, "verdict", verdict(p, genesis, digest, 1, 1), &[]);
    assert_eq!(g.ledger.truth(&v), Some(Some(true)));
    assert!(g.ledger.reach(&[v]).unwrap().judge(&p).is_some());
}

/// A143 by hand: another commons the evidence read, where the set the pin judges a report in has a rival
/// the pin didn't pin. The pin's chain there is taken only up to the highest block the set holds a report
/// of, here genesis, so the honest landing stays matched.
#[test]
fn the_pin_settles_another_commons_only_as_far_as_the_set_saw() {
    let seats = [
        ("a", everything()),
        ("b", everything()),
        ("c", everything()),
        ("d", everything()),
    ];
    let reads = fields([
        (0, b("main")),
        (1, b("")),
        (2, Value::Null),
        (3, list(vec![b("test")])),
        (7, list(vec![b("side")])),
    ]);
    let rule = certified(
        1,
        list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]),
    );
    let more = vec![
        ("commons/side", encode(&fields([]))),
        ("oblige/0", encode(&reads)),
        ("rule/main", encode(&rule)),
    ];
    let mut g = Group::new(&seats, more, vec![int(1)], None);
    let (a, b_, c, d) = (g.seat("a"), g.seat("b"), g.seat("c"), g.seat("d"));
    let genesis = g.ledger.genesis().id;
    let y1 = g.land_on(c, "side", None, &[("t", 1)], &[]);
    let z = g.land_on(d, "side", None, &[("u", 1)], &[]);
    let p = g.propose(a, &[("a", 1)], &[]);
    let yes = g.approve(a, p, &[p]);
    let mut heads = kernel::cbor::Map::new();
    heads.insert(b("side"), genesis.value());
    let at = fields([(0, p.value()), (1, genesis.value()), (2, Value::Map(heads))]);
    let id = Digest::of(kernel::id::OBLIGATION, &encode(&reads));
    let evidence = fields([
        (0, id.value()),
        (1, int(0)),
        (2, b("test")),
        (3, at),
        (4, list(vec![])),
    ]);
    let ev = g.add(b_, "evidence", evidence, &[yes]);
    let digest = Some(Digest::of(ENTRY, &encode(&rule)));
    let v = g.add(b_, "verdict", verdict(p, genesis, digest, 1, 0), &[ev]);
    assert_eq!(g.ledger.truth(&v), Some(Some(true)));
    let r = g.land(a, p, &[("a", 1)], &[v]);
    let (block, matched, _) = g.ledger.report_of(&r).unwrap();
    assert!(matched);
    // A change that holds the rival z, and neither the landing nor y1.
    let q = g.amend(b_, "note", encode(&int(1)), &[]);
    let yes_q = g.approve(b_, q, &[q]);
    let change = g
        .charter(b_, genesis, Some((q, "note", encode(&int(1)))), &[yes_q, z])
        .unwrap();
    // The pin, by one that holds everything, pins the landing on main and y1 on side.
    let mut manifest = Manifest::new();
    for (name, content) in &g.entries {
        manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
    }
    manifest = manifest.with(b"note", Some(Digest::of(ENTRY, &encode(&int(1)))));
    let side = g.ledger.report_of(&y1).unwrap().0;
    let mut pins = kernel::cbor::Map::new();
    pins.insert(b("main"), block.value());
    pins.insert(b("side"), side.value());
    let body = fields([
        (0, change.value()),
        (1, list(vec![])),
        (2, manifest.root(Root::Full).value()),
        (3, Value::Null),
        (4, Value::Map(pins)),
    ]);
    let pin = g.add(c, "charter", body, &[r, change]);
    let view = g.ledger.line(&pin).unwrap();
    let again = view.rejudged(&block);
    assert_eq!(again.len(), 1, "judged again: it left out a change");
    assert!(again[0].1.as_ref().is_some_and(|j| j.open));
    assert_eq!(view.status(&block), "matched");
}

/// Where the pin pins another commons below the head the synced set holds, the pin's chain is a prefix of
/// the set's own, and the set's own stands: evidence read on that head still counts at the pin.
#[test]
fn the_pin_settles_nothing_on_another_commons_whose_chain_the_set_extends() {
    let seats = [
        ("a", everything()),
        ("b", everything()),
        ("c", everything()),
        ("d", everything()),
    ];
    let reads = fields([
        (0, b("main")),
        (1, b("")),
        (2, Value::Null),
        (3, list(vec![b("test")])),
        (7, list(vec![b("side")])),
    ]);
    let rule = certified(
        1,
        list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]),
    );
    let more = vec![
        ("commons/side", encode(&fields([]))),
        ("oblige/0", encode(&reads)),
        ("rule/main", encode(&rule)),
    ];
    let mut g = Group::new(&seats, more, vec![int(1)], None);
    let (a, b_, c, d) = (g.seat("a"), g.seat("b"), g.seat("c"), g.seat("d"));
    let genesis = g.ledger.genesis().id;
    let y1 = g.land_on(c, "side", None, &[("t", 1)], &[]);
    let low = g.ledger.report_of(&y1).unwrap().0;
    // The side's second block, on the first.
    let two = made(&[("t", 1), ("t2", 1)]).root(Root::Full);
    let row = list(vec![b("t2"), Value::Null, Digest::of(ENTRY, &[1]).value()]);
    let body = fields([
        (0, b("side")),
        (1, int(2)),
        (2, low.value()),
        (3, list(vec![row])),
        (4, two.value()),
        (5, Value::Null),
        (6, Value::Null),
    ]);
    let y2 = g.add(c, "block", body, &[]);
    let high = g.ledger.report_of(&y2).unwrap().0;
    let p = g.propose(a, &[("a", 1)], &[y2]);
    let yes = g.approve(a, p, &[p]);
    // Evidence made with the side at its second block.
    let mut heads = kernel::cbor::Map::new();
    heads.insert(b("side"), y2.value());
    let at = fields([(0, p.value()), (1, genesis.value()), (2, Value::Map(heads))]);
    let id = Digest::of(kernel::id::OBLIGATION, &encode(&reads));
    let evidence = fields([
        (0, id.value()),
        (1, int(0)),
        (2, b("test")),
        (3, at),
        (4, list(vec![])),
    ]);
    let ev = g.add(b_, "evidence", evidence, &[yes]);
    let digest = Some(Digest::of(ENTRY, &encode(&rule)));
    let v = g.add(b_, "verdict", verdict(p, genesis, digest, 1, 0), &[ev]);
    assert_eq!(g.ledger.truth(&v), Some(Some(true)));
    let r = g.land(a, p, &[("a", 1)], &[v]);
    let (block, matched, _) = g.ledger.report_of(&r).unwrap();
    assert!(matched);
    // A change that holds the side's blocks, and not the landing.
    let q = g.amend(b_, "note", encode(&int(1)), &[]);
    let yes_q = g.approve(d, q, &[q]);
    let change = g
        .charter(
            b_,
            genesis,
            Some((q, "note", encode(&int(1)))),
            &[yes_q, y2],
        )
        .unwrap();
    // The pin pins the landing on main, and the side at its first block, below the head it holds.
    let mut manifest = Manifest::new();
    for (name, content) in &g.entries {
        manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
    }
    manifest = manifest.with(b"note", Some(Digest::of(ENTRY, &encode(&int(1)))));
    let mut pins = kernel::cbor::Map::new();
    pins.insert(b("main"), block.value());
    pins.insert(b("side"), low.value());
    let body = fields([
        (0, change.value()),
        (1, list(vec![])),
        (2, manifest.root(Root::Full).value()),
        (3, Value::Null),
        (4, Value::Map(pins)),
    ]);
    let pin = g.add(d, "charter", body, &[r, change]);
    let view = g.ledger.line(&pin).unwrap();
    assert_eq!(view.chain(b"side").unwrap().0, vec![genesis, low, high]);
    let again = view.rejudged(&block);
    assert_eq!(again.len(), 1, "judged again: it left out a change");
    assert!(again[0].1.as_ref().is_some_and(|j| j.open));
    assert_eq!(view.status(&block), "matched");
}

/// An act is permitted only to a grant whose every share is in the reach; and the queries of a view
/// answer only for proposals in it.
#[test]
fn an_act_needs_its_share_in_the_reach() {
    let seats = [("a", everything()), ("b", everything())];
    let mut g = Group::new(
        &seats,
        vec![("rule/main", encode(&count(1)))],
        vec![int(1)],
        None,
    );
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7;
    let share = g.add(
        a,
        "share",
        sim::share(&Signer::new(key).public(), everything(), false, None),
        &[],
    );
    g.keys.insert(share, key);
    let p = g.propose(b_, &[("a", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let q = g.propose(b_, &[("b", 1)], &[yes]);
    let without = g.ledger.reach(&[yes]).unwrap();
    assert!(without.permits(&p, &a) && !without.permits(&p, &share));
    assert!(g.ledger.reach(&[yes, share]).unwrap().permits(&p, &share));
    assert!(
        without.decided(&yes, None).is_none(),
        "a ruling is no proposal"
    );
    assert!(without.certified(&yes, None, None).is_none());
    assert!(without.decided(&q, None).is_none(), "not in the view");
    assert!(g.ledger.reach(&[q]).unwrap().decided(&q, None).is_some());
}
