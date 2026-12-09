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
use kernel::id::{ENTRY, OBLIGATION};
use kernel::ledger::Why;
use kernel::{Body, Digest, Event, Genesis, Ledger, Manifest, Refused, Root, Rule, Tri, Verdict};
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

/// A seat rotated by a charter change that landed only through a waiver of the charter's review continues
/// its voice with rulings, so its approval counts where the old seat's would. Bare that change isn't in
/// force, so the new seat doesn't exist and its approval counts for nothing (judging §4, A201).
#[test]
fn a_seat_rotated_only_through_a_waiver_is_its_voice_with_rulings_and_nothing_bare() {
    let review = fields([
        (0, b("charter")),
        (1, b("")),
        (2, Value::Null),
        (3, list(vec![b("test")])),
    ]);
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats = [
        ("a", everything()),
        ("b", everything()),
        ("c", everything()),
    ];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/review", encode(&review)),
        ("rule/main", encode(&count(2))),
    ];
    let mut g = Group::new(&seats, more, vec![int(1)], None);
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let p = g.propose(a, &[("x", 1)], &[]);
    // Rotate c: a new key under the same name.
    let old = g
        .entries
        .iter()
        .find(|(n, _)| n == "seat/c")
        .map(|(_, c)| c.clone())
        .unwrap();
    let new = seat_content(200, everything());
    let row = list(vec![
        b("seat/c"),
        Digest::of(ENTRY, &old).value(),
        Digest::of(ENTRY, &new).value(),
    ]);
    let body = fields([
        (0, b("charter")),
        (1, Manifest::new().root(Root::Full).value()),
        (2, list(vec![row.clone()])),
        (3, list(vec![Value::Bytes(new.clone())])),
    ]);
    let rotate = g.add(a, "proposal", body, &[]);
    let yes = g.approve(a, rotate, &[rotate]);
    let review_id = Digest::of(OBLIGATION, &encode(&review));
    let waive = fields([
        (0, b("waive")),
        (1, list(vec![int(2), rotate.value(), review_id.value()])),
        (2, Digest::of("why", b"").value()),
    ]);
    let waiver = g.add(bb, "ruling", waive, &[rotate]);
    let mut manifest = Manifest::new();
    for (name, content) in &g.entries {
        let content = if name == "seat/c" { &new } else { content };
        manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
    }
    let mut pins = kernel::cbor::Map::new();
    pins.insert(b("main"), genesis.value());
    let block_body = fields([
        (0, genesis.value()),
        (1, list(vec![row])),
        (2, manifest.root(Root::Full).value()),
        (3, rotate.value()),
        (4, Value::Map(pins)),
    ]);
    let block = g.add(a, "charter", block_body, &[yes, waiver]);
    let rotated = seat_id(&block, b"c");
    g.keys.insert(rotated, 200);
    g.approve(a, p, &[p]);
    g.approve(rotated, p, &[p, block]);
    let view = g.view();
    assert!(view.line_differs_bare());
    let judged = view.judge(&p).unwrap();
    assert_eq!((judged.open, judged.bare), (true, Tri::known(false)));
    assert!(judged.mark.contains(&waiver), "the line's marks");
    let approval = view.bare_level(&g.tips[&rotated].1);
    assert_eq!(approval, Some(Some(kernel::Level::None)));
}

/// A kernel version set only through a waiver of the charter's review is in force with rulings and not
/// bare. A kernel that implements only the first judges nothing with rulings there, and judges bare under
/// the version in force bare, the waiver marking the difference (verdicts §2, A206).
#[test]
fn a_version_set_only_through_a_waiver_is_judged_bare_by_a_kernel_lacking_it() {
    let review = fields([
        (0, b("charter")),
        (1, b("")),
        (2, Value::Null),
        (3, list(vec![b("test")])),
    ]);
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/review", encode(&review)),
        ("rule/main", encode(&count(1))),
    ];
    let mut g = Group::new(&seats, more, vec![int(1), int(2)], Some(&[1]));
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let up = g.amend(a, "kernel", encode(&int(2)), &[]);
    let yes = g.approve(a, up, &[up]);
    let review_id = Digest::of(OBLIGATION, &encode(&review));
    let waive = fields([
        (0, b("waive")),
        (1, list(vec![int(2), up.value(), review_id.value()])),
        (2, Digest::of("why", b"").value()),
    ]);
    let waiver = g.add(bb, "ruling", waive, &[up]);
    let block = g
        .charter(
            a,
            genesis,
            Some((up, "kernel", encode(&int(2)))),
            &[yes, waiver],
        )
        .unwrap();
    let p = g.propose(a, &[("x", 1)], &[block]);
    g.approve(a, p, &[p]);
    let judged = g.view().judge(&p).unwrap();
    assert_eq!((judged.open, judged.bare), (false, Tri::known(true)));
    assert!(judged.mark.contains(&waiver));
}

// ---- the bare charter line (judging §4, verdicts §2)

/// A charter's entries by name, to make proposals and blocks on it with real roots.
type Entries = BTreeMap<String, Vec<u8>>;

/// The charter's review, which a change needs met or waived.
fn review() -> Value {
    fields([
        (0, b("charter")),
        (1, b("")),
        (2, Value::Null),
        (3, list(vec![b("test")])),
    ])
}

/// Seats that may do anything, the charter's rule its review and one approval, and `rule/main`.
fn reviewed(names: &[&str], main: Value) -> Group {
    let seats: Vec<(&str, Vec<Value>)> = names.iter().map(|n| (*n, everything())).collect();
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/review", encode(&review())),
        ("rule/main", encode(&main)),
    ];
    Group::new(&seats, more, vec![int(1)], None)
}

impl Group {
    fn text(&self) -> Entries {
        self.entries.iter().cloned().collect()
    }

    /// The rows and contents that set entries of a text, each to new content or removed, by name.
    fn rows(text: &Entries, set: &[(&str, Option<Vec<u8>>)]) -> (Value, Value) {
        let digest = |c: &Vec<u8>| Digest::of(ENTRY, c).value();
        let rows = set.iter().map(|(name, to)| {
            let from = text.get(*name).map_or(Value::Null, digest);
            list(vec![b(name), from, to.as_ref().map_or(Value::Null, digest)])
        });
        let contents = set
            .iter()
            .filter_map(|(_, to)| to.clone().map(Value::Bytes));
        (list(rows.collect()), list(contents.collect()))
    }

    /// A proposal on the charter, changing entries of a text.
    fn change(
        &mut self,
        by: Digest,
        text: &Entries,
        set: &[(&str, Option<Vec<u8>>)],
        seen: &[Digest],
    ) -> Digest {
        let (rows, contents) = Self::rows(text, set);
        let body = fields([
            (0, b("charter")),
            (1, Manifest::new().root(Root::Full).value()),
            (2, rows),
            (3, contents),
        ]);
        self.add(by, "proposal", body, seen)
    }

    /// The charter block that carries a change out, after `prev`, whose text is `text`; and the text after
    /// it. Every commons stays pinned at genesis.
    fn carry(
        &mut self,
        by: Digest,
        prev: Digest,
        text: &Entries,
        p: Digest,
        set: &[(&str, Option<Vec<u8>>)],
        seen: &[Digest],
    ) -> (Digest, Entries) {
        let mut after = text.clone();
        for (name, to) in set {
            match to {
                Some(content) => after.insert(name.to_string(), content.clone()),
                None => after.remove(*name),
            };
        }
        let mut manifest = Manifest::new();
        for (name, content) in &after {
            manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
        }
        let genesis = self.ledger.genesis().id;
        let mut pins = kernel::cbor::Map::new();
        for name in after.keys() {
            if let Some(commons) = name.strip_prefix("commons/") {
                pins.insert(b(commons), genesis.value());
            }
        }
        let (rows, _) = Self::rows(text, set);
        let body = fields([
            (0, prev.value()),
            (1, rows),
            (2, manifest.root(Root::Full).value()),
            (3, p.value()),
            (4, Value::Map(pins)),
        ]);
        (self.add(by, "charter", body, seen), after)
    }

    /// A waiver of the review for a charter proposal.
    fn waive(&mut self, by: Digest, p: Digest) -> Digest {
        let id = Digest::of(OBLIGATION, &encode(&review()));
        let body = fields([
            (0, b("waive")),
            (1, list(vec![int(2), p.value(), id.value()])),
            (2, Digest::of("why", b"").value()),
        ]);
        self.add(by, "ruling", body, &[p])
    }

    /// A pass of the review for a charter proposal made on the charter block `base`, reading slices.
    fn pass(&mut self, by: Digest, p: Digest, base: Digest, slices: Vec<Value>) -> Digest {
        let id = Digest::of(OBLIGATION, &encode(&review()));
        let at = fields([(0, p.value()), (1, base.value())]);
        let body = fields([
            (0, id.value()),
            (1, int(0)),
            (2, b("test")),
            (3, at),
            (4, list(slices)),
        ]);
        self.add(by, "evidence", body, &[p])
    }
}

/// A change lowering `rule/main` that lands only through a waiver of the charter's review isn't in force
/// bare: a proposal under the lower rule is open, closed bare, marked by the waiver. Through a pass, it is
/// in force bare and nothing is marked (A198). A change built on the first doesn't apply bare, so it isn't in
/// force bare either, and the first waiver marks what it decides (A203). Blocks on that line are judged by
/// its rules: one landing a proposal with two approvals is matched bare only.
#[test]
fn a_rule_lowered_only_through_a_waiver_isnt_in_force_bare() {
    for through_pass in [false, true] {
        let mut g = reviewed(&["a", "b"], count(2));
        let (a, bb) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let text = g.text();
        let set = [("rule/main", Some(encode(&count(1))))];
        let p = g.change(a, &text, &set, &[]);
        let yes = g.approve(a, p, &[p]);
        let ruling = if through_pass {
            g.pass(bb, p, genesis, vec![])
        } else {
            g.waive(bb, p)
        };
        let (block, lowered) = g.carry(a, genesis, &text, p, &set, &[yes, ruling]);
        let q = g.propose(a, &[("x", 1)], &[block]);
        g.approve(a, q, &[q]);
        let view = g.view();
        let judged = view.judge(&q).unwrap();
        assert_eq!(view.line_differs_bare(), !through_pass);
        if through_pass {
            assert_eq!((judged.open, judged.bare), (true, Tri::known(true)));
            assert!(judged.mark.is_empty());
            continue;
        }
        assert_eq!((judged.open, judged.bare), (true, Tri::known(false)));
        assert!(judged.mark.contains(&ruling));
        // Built on it: the change no longer applies bare.
        let set = [("rule/main", Some(encode(&count(3))))];
        let p2 = g.change(a, &lowered, &set, &[block]);
        let yes2 = g.approve(a, p2, &[p2]);
        let pass = g.pass(bb, p2, block, vec![]);
        let (raised, _) = g.carry(a, block, &lowered, p2, &set, &[yes2, pass]);
        let r = g.propose(a, &[("y", 1)], &[raised]);
        g.approve(a, r, &[r]);
        g.approve(bb, r, &[r]);
        let judged = g.view().judge(&r).unwrap();
        assert_eq!(
            (judged.open, judged.bare),
            (false, Tri::True),
            "count 3, and 2 bare"
        );
        assert!(judged.mark.contains(&ruling));
        // Two approvals: unmatched under the rule of three, matched bare under that of two; a report
        // naming the proposal for another change is unmatched both ways.
        let both = g.propose(a, &[("z", 1)], &[raised]);
        let approvals = [g.approve(a, both, &[both]), g.approve(bb, both, &[both])];
        let seen = [approvals.as_slice(), &[raised]].concat();
        let landed = g.land(a, both, &[("z", 1)], &seen);
        let other = g.land(bb, both, &[("w", 1)], &seen);
        let view = g.view();
        let want = [
            (landed, ("unmatched", "matched")),
            (other, ("unmatched", "unmatched")),
        ];
        for (report, want) in want {
            let (block, ..) = g.ledger.report_of(&report).unwrap();
            assert_eq!((view.status(&block), view.bare_status(&block)), want);
        }
    }
}

/// After a change in force only through a waiver, a change removing a seat, its review passed by evidence
/// that reads only what both lines share, is in force bare: the seat is gone bare too, and its approval
/// afterwards counts for nothing either way (A202).
#[test]
fn a_removal_after_a_change_not_in_force_bare_is_in_force_bare() {
    let mut g = reviewed(&["a", "b", "c"], count(1));
    let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
    let genesis = g.ledger.genesis().id;
    let text = g.text();
    let note = [("note", Some(encode(&int(1))))];
    let p1 = g.change(a, &text, &note, &[]);
    let yes = g.approve(a, p1, &[p1]);
    let waiver = g.waive(bb, p1);
    let (first, noted) = g.carry(a, genesis, &text, p1, &note, &[yes, waiver]);
    let remove = [("root/c", None), ("seat/c", None)];
    let p2 = g.change(a, &noted, &remove, &[first]);
    let yes2 = g.approve(a, p2, &[p2]);
    // The proposed text, read over root/ and seat/ only: the same on both lines.
    let mut proposed = Manifest::new();
    for (name, content) in &noted {
        if name != "root/c" && name != "seat/c" {
            proposed = proposed.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
        }
    }
    let range = kernel::scope::Range::new(b"root/".to_vec(), Some(b"seat0".to_vec())).unwrap();
    let root = proposed.restrict(&range).root(Root::Full);
    let slice = list(vec![
        Value::Null,
        b("root/"),
        b("seat0"),
        int(0),
        root.value(),
    ]);
    let pass = g.pass(bb, p2, first, vec![slice]);
    let (removed, _) = g.carry(a, first, &noted, p2, &remove, &[yes2, pass]);
    let q = g.propose(a, &[("x", 1)], &[removed]);
    let late = g.approve(c, q, &[q, removed]);
    let view = g.view();
    assert!(view.line_differs_bare());
    assert_eq!(view.bare_level(&late), Some(Some(kernel::Level::None)));
    let judged = view.judge(&q).unwrap();
    assert_eq!((judged.open, judged.bare), (false, Tri::known(false)));
}

/// A seat set only through a waiver doesn't exist bare: its report of a block counts for nothing bare, so
/// the block it alone reports is matched, and unmatched bare. Its proposal stands bare where it was, open
/// (A204).
#[test]
fn a_block_reported_by_a_seat_set_only_through_a_waiver_isnt_one_bare() {
    let mut g = reviewed(&["a", "b"], count(1));
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let text = g.text();
    let content = seat_content(200, everything());
    let add = [("seat/d", Some(content))];
    let p1 = g.change(a, &text, &add, &[]);
    let yes = g.approve(a, p1, &[p1]);
    let waiver = g.waive(bb, p1);
    let (block, _) = g.carry(a, genesis, &text, p1, &add, &[yes, waiver]);
    let d = seat_id(&block, b"d");
    g.keys.insert(d, 200);
    let q = g.propose(a, &[("x", 1)], &[block]);
    let approval = g.approve(a, q, &[q]);
    let report = g.land(d, q, &[("x", 1)], &[approval, block]);
    let view = g.view();
    let (landed, ..) = g.ledger.report_of(&report).unwrap();
    assert_eq!(
        (view.status(&landed), view.bare_status(&landed)),
        ("matched", "unmatched")
    );
    let judged = view.judge(&q).unwrap();
    assert_eq!((judged.open, judged.bare), (false, Tri::known(true)));
    assert!(judged.mark.contains(&waiver));
}

/// A slice of the proposed version over a range of names, with the root those names have there.
fn slice_of(proposed: &Entries, from: &str, to: &str) -> Value {
    let mut manifest = Manifest::new();
    for (name, content) in proposed {
        manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
    }
    let range = kernel::scope::Range::new(from.as_bytes().to_vec(), Some(to.as_bytes().to_vec()));
    let root = manifest.restrict(&range.unwrap()).root(Root::Full);
    list(vec![Value::Null, b(from), b(to), int(0), root.value()])
}

/// The text a change makes.
fn after(text: &Entries, set: &[(&str, Option<Vec<u8>>)]) -> Entries {
    let mut out = text.clone();
    for (name, to) in set {
        match to {
            Some(content) => out.insert(name.to_string(), content.clone()),
            None => out.remove(*name),
        };
    }
    out
}

/// An `ended/` entry naming a seat that has ended only through a waiver is no entry bare: the change
/// setting it isn't in force bare, so the seat's later approval counts bare. Where the seat ended in force
/// bare, the change is in force bare too.
#[test]
fn an_ended_entry_needs_its_seat_ended_bare() {
    for through_pass in [false, true] {
        let mut g = reviewed(&["a", "b", "c"], count(1));
        let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
        let genesis = g.ledger.genesis().id;
        let text = g.text();
        let remove = [("root/c", None), ("seat/c", None)];
        let p1 = g.change(a, &text, &remove, &[]);
        let yes = g.approve(a, p1, &[p1]);
        let ruling = if through_pass {
            g.pass(bb, p1, genesis, vec![])
        } else {
            g.waive(bb, p1)
        };
        let (first, removed) = g.carry(a, genesis, &text, p1, &remove, &[yes, ruling]);
        let entry = encode(&fields([
            (0, c.value()),
            (1, Value::Map(kernel::cbor::Map::new())),
        ]));
        let name = [("ended/c", Some(entry))];
        let p2 = g.change(a, &removed, &name, &[first]);
        let yes2 = g.approve(a, p2, &[p2]);
        let slice = slice_of(&after(&removed, &name), "ended/", "ended0");
        let pass = g.pass(bb, p2, first, vec![slice]);
        let (named, _) = g.carry(a, first, &removed, p2, &name, &[yes2, pass]);
        let q = g.propose(a, &[("x", 1)], &[named]);
        g.approve(c, q, &[q, named]);
        let judged = g.view().judge(&q).unwrap();
        assert_eq!(
            (judged.open, judged.bare),
            (false, Tri::known(!through_pass))
        );
    }
}

/// A change whose charter could open only through a seat set by a change not in force bare isn't in force
/// bare: there the voices that could clear the charter's review are one. So the seat it removed is live
/// bare, and its later approval counts bare.
#[test]
fn a_change_whose_charter_could_open_only_with_rulings_isnt_in_force_bare() {
    let mut g = reviewed(&["a", "b"], count(1));
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let text = g.text();
    let add = [
        ("root/d", Some(encode(&fields([])))),
        ("seat/d", Some(seat_content(200, everything()))),
    ];
    let p1 = g.change(a, &text, &add, &[]);
    let yes = g.approve(a, p1, &[p1]);
    let waiver = g.waive(bb, p1);
    let (first, added) = g.carry(a, genesis, &text, p1, &add, &[yes, waiver]);
    let remove = [("root/b", None), ("seat/b", None)];
    let p2 = g.change(a, &added, &remove, &[first]);
    let yes2 = g.approve(a, p2, &[p2]);
    let slice = slice_of(&after(&added, &remove), "root/b", "root/c");
    let pass = g.pass(bb, p2, first, vec![slice]);
    let (removed, _) = g.carry(a, first, &added, p2, &remove, &[yes2, pass]);
    let q = g.propose(a, &[("x", 1)], &[removed]);
    g.approve(bb, q, &[q, removed]);
    let judged = g.view().judge(&q).unwrap();
    assert_eq!((judged.open, judged.bare), (false, Tri::known(true)));
    assert!(judged.mark.contains(&waiver));
}

/// A seat removed only through a waiver is live bare: its report of a block is valid bare and lands the
/// proposal bare, so that proposal is open, and closed bare as carried out, marked by the waiver.
#[test]
fn a_block_reported_by_a_seat_removed_only_through_a_waiver_lands_bare() {
    let mut g = reviewed(&["a", "b", "c"], count(1));
    let (a, bb, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
    let genesis = g.ledger.genesis().id;
    let text = g.text();
    let remove = [("root/c", None), ("seat/c", None)];
    let p1 = g.change(a, &text, &remove, &[]);
    let yes = g.approve(a, p1, &[p1]);
    let waiver = g.waive(bb, p1);
    let (block, _) = g.carry(a, genesis, &text, p1, &remove, &[yes, waiver]);
    let q = g.propose(a, &[("x", 1)], &[block]);
    let approval = g.approve(a, q, &[q]);
    let report = g.land(c, q, &[("x", 1)], &[approval, block]);
    assert!(
        g.ledger.report_of(&report).is_none(),
        "not valid with rulings"
    );
    let judged = g.view().judge(&q).unwrap();
    assert_eq!((judged.open, judged.bare), (true, Tri::known(false)));
    assert!(judged.mark.contains(&waiver));
}

// ---- kernel versions 1 and 2: rules carried forward (P250 to P278)

/// Entries a charter change sets, each to new content or removed, by name.
type Set<'s> = &'s [(&'s str, Option<Vec<u8>>)];

impl Group {
    /// A charter block after `prev` whose text is `text`, carrying out a change or a checkpoint, pinning
    /// main at `main` and every other commons at genesis; and the text after it.
    fn pinning(
        &mut self,
        by: Digest,
        prev: Digest,
        text: &Entries,
        carried: Option<(Digest, Set)>,
        main: Digest,
        seen: &[Digest],
    ) -> (Digest, Entries) {
        let set = carried.map_or(&[][..], |(_, set)| set);
        let mut after = text.clone();
        for (name, to) in set {
            match to {
                Some(content) => after.insert(name.to_string(), content.clone()),
                None => after.remove(*name),
            };
        }
        let mut manifest = Manifest::new();
        for (name, content) in &after {
            manifest = manifest.with(name.as_bytes(), Some(Digest::of(ENTRY, content)));
        }
        let genesis = self.ledger.genesis().id;
        let mut pins = kernel::cbor::Map::new();
        for name in after.keys() {
            if let Some(commons) = name.strip_prefix("commons/") {
                let at = if commons == "main" { main } else { genesis };
                pins.insert(b(commons), at.value());
            }
        }
        let (rows, _) = Self::rows(text, set);
        let proposal = carried.map_or(Value::Null, |(p, _)| p.value());
        let body = fields([
            (0, prev.value()),
            (1, rows),
            (2, manifest.root(Root::Full).value()),
            (3, proposal),
            (4, Value::Map(pins)),
        ]);
        (self.add(by, "charter", body, seen), after)
    }
}

/// Seats a and b, main under count 1, and genesis listing versions 1 and 2, `kernel` set to one of them
/// or absent.
fn versioned(kernel: Option<i64>) -> Group {
    let seats = [("a", everything()), ("b", everything())];
    let mut more = vec![("rule/main", encode(&count(1)))];
    if let Some(v) = kernel {
        more.push(("kernel", encode(&int(v))));
    }
    Group::new(&seats, more, vec![int(1), int(2)], None)
}

/// H2 (A600): main tightened from count 1 to 2, and an orderer who hadn't seen it lands a proposal with
/// one approval. Under version 1 it is matched for good once pinned, since only a `certified` rule is
/// judged again at a pin; under version 2 the pin judges the report again whatever the rule, as if it
/// had cited the tightening, and the block is unmatched (P250).
#[test]
fn a_tightened_rule_is_dodged_under_version_1_and_binds_under_version_2() {
    for (version, want) in [(1, "matched"), (2, "unmatched")] {
        let mut g = versioned(Some(version));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let text = g.text();
        let p = g.propose(a, &[("x", 1)], &[]);
        let yes = g.approve(a, p, &[p]);
        let tighten: &[(&str, Option<Vec<u8>>)] = &[("rule/main", Some(encode(&count(2))))];
        let q = g.change(a, &text, tighten, &[]);
        let ok = g.approve(a, q, &[q]);
        let (c, text) = g.carry(a, genesis, &text, q, tighten, &[ok]);
        let r = g.land(b_, p, &[("x", 1)], &[yes]);
        let (block, matched, _) = g.ledger.report_of(&r).unwrap();
        assert!(matched, "version {version}: matched in its own reach");
        let (pin, _) = g.pinning(a, c, &text, None, block, &[r, c]);
        let view = g.ledger.reach(&[pin]).unwrap();
        assert_eq!(view.status(&block), want, "version {version}");
    }
}

/// A decision holds every rule on its proposal's span under version 2 (P251): a proposal made under
/// count 2 with one approval stays closed once main is loosened to count 1. Under version 1 only the rule
/// in force where it is judged binds, and it opens.
#[test]
fn a_loosened_rule_frees_nothing_in_flight_under_version_2() {
    for (version, open) in [(1, true), (2, false)] {
        let seats = [("a", everything()), ("b", everything())];
        let more = vec![
            ("rule/main", encode(&count(2))),
            ("kernel", encode(&int(version))),
        ];
        let mut g = Group::new(&seats, more, vec![int(1), int(2)], None);
        let a = g.seat("a");
        let genesis = g.ledger.genesis().id;
        let text = g.text();
        let p = g.propose(a, &[("x", 1)], &[]);
        let yes = g.approve(a, p, &[p]);
        let loosen: &[(&str, Option<Vec<u8>>)] = &[("rule/main", Some(encode(&count(1))))];
        let q = g.change(a, &text, loosen, &[]);
        let ok = g.approve(a, q, &[q]);
        let (c, _) = g.carry(a, genesis, &text, q, loosen, &[ok]);
        let view = g.ledger.reach(&[yes, c]).unwrap();
        assert_eq!(view.is_open(&p), open, "version {version}");
    }
}

/// A ledger moves from version 1 to 2 by a charter block setting `kernel`, judged under 1 (A119). A pin
/// judges under the version in force before it (P277): after the upgrade, a report made under 1 that
/// left out the upgrade and a tightening is judged again in its synced set, under 2, and closes; a pin
/// that is itself the upgrade still pins under 1, so the same report stays matched there.
#[test]
fn a_pin_judges_under_the_version_in_force_before_it() {
    for upgrade_first in [true, false] {
        let mut g = versioned(None);
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let text = g.text();
        let p = g.propose(a, &[("x", 1)], &[]);
        let yes = g.approve(a, p, &[p]);
        let tighten: &[(&str, Option<Vec<u8>>)] = &[("rule/main", Some(encode(&count(2))))];
        let q = g.change(a, &text, tighten, &[]);
        let ok = g.approve(a, q, &[q]);
        let (c, text) = g.carry(a, genesis, &text, q, tighten, &[ok]);
        let r = g.land(b_, p, &[("x", 1)], &[yes]);
        let (block, matched, _) = g.ledger.report_of(&r).unwrap();
        assert!(matched);
        let upgrade: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(2))))];
        let up = g.change(a, &text, upgrade, &[c]);
        let ok = g.approve(a, up, &[up]);
        let (pin, want) = if upgrade_first {
            let (u, text) = g.carry(a, c, &text, up, upgrade, &[ok]);
            (g.pinning(a, u, &text, None, block, &[r, u]).0, "unmatched")
        } else {
            let carried = Some((up, upgrade));
            (
                g.pinning(a, c, &text, carried, block, &[r, ok]).0,
                "matched",
            )
        };
        let view = g.ledger.reach(&[pin]).unwrap();
        assert_eq!(view.status(&block), want, "upgrade first: {upgrade_first}");
    }
}

// ---- a share's obligations: kernel version 3 (judging §2, formats §4, P281 to P289 and P323)

/// T: a test over main's names `a` to `z`; standing, if asked, which a share can't list.
fn test_az(standing: bool) -> Value {
    let mut parts = vec![
        (0, b("main")),
        (1, b("a")),
        (2, b("z")),
        (3, list(vec![b("test")])),
    ];
    if standing {
        parts.push((9, Value::Bool(true)));
    }
    fields(parts)
}

/// U: a review over main's `b` alone.
fn review_b() -> Value {
    fields([
        (0, b("main")),
        (1, b("b")),
        (2, b("b\0")),
        (3, list(vec![b("review")])),
    ])
}

fn id_of(obligation: &Value) -> Digest {
    Digest::of(OBLIGATION, &encode(obligation))
}

impl Group {
    /// A share under a grant, to a fresh key, listing obligations, or none.
    fn share_listing(
        &mut self,
        under: Digest,
        key: u64,
        may_share: bool,
        obligations: Option<Vec<Value>>,
    ) -> Result<Digest, Refused> {
        let public = Signer::new(key).public();
        let body = match obligations {
            Some(list) => sim::share_obliging(&public, everything(), may_share, None, list),
            None => sim::share(&public, everything(), may_share, None),
        };
        let id = self.sign(under, "share", body, &[])?;
        self.keys.insert(id, key);
        Ok(id)
    }

    /// A pass toward an obligation on a proposal from the empty manifest.
    fn pass_toward(
        &mut self,
        by: Digest,
        obligation: &Value,
        p: Digest,
        seen: &[Digest],
    ) -> Digest {
        let genesis = self.ledger.genesis().id;
        let at = fields([(0, p.value()), (1, genesis.value())]);
        let body = fields([
            (0, id_of(obligation).value()),
            (1, int(0)),
            (2, b("test")),
            (3, at),
            (4, list(vec![])),
        ]);
        self.add(by, "evidence", body, seen)
    }
}

/// Seats a and b, main under all[met, count 1], genesis listing these versions with `kernel` set to one.
fn obliging(versions: &[i64], kernel: Option<i64>) -> Group {
    let seats = [("a", everything()), ("b", everything())];
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let mut more = vec![("rule/main", encode(&met_and_one))];
    if let Some(v) = kernel {
        more.push(("kernel", encode(&int(v))));
    }
    Group::new(
        &seats,
        more,
        versions.iter().map(|v| int(*v)).collect(),
        None,
    )
}

/// A753, A751: a share lists obligations only on a ledger whose genesis lists 3 or more, never a standing
/// one and never an empty list; a grant reads the obligations of every share on its path, rising by id,
/// each once.
#[test]
fn a_share_lists_obligations_only_where_genesis_lists_version_3() {
    let mut old = obliging(&[1, 2], None);
    let a = old.seat("a");
    let refused = old.share_listing(a, 900, true, Some(vec![test_az(false)]));
    assert_eq!(refused, Err(Refused::NotAnEvent(Why::Bytes)), "P289");
    assert!(old.share_listing(a, 901, true, None).is_ok());

    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    for bad in [vec![test_az(true)], vec![]] {
        let refused = g.share_listing(a, 902, true, Some(bad));
        assert_eq!(refused, Err(Refused::NotAnEvent(Why::Bytes)), "P284");
    }
    let top = g
        .share_listing(a, 903, true, Some(vec![test_az(false)]))
        .unwrap();
    let below = g
        .share_listing(top, 904, false, Some(vec![review_b(), test_az(false)]))
        .unwrap();
    let (t, u) = (id_of(&test_az(false)), id_of(&review_b()));
    let read = |id: &Digest| -> Vec<Digest> {
        let granted = g.ledger.grant(id).unwrap();
        granted.obligations.iter().map(|d| d.id).collect()
    };
    assert_eq!(read(&top), vec![t]);
    let mut both = vec![t, u];
    both.sort();
    assert_eq!(read(&below), both, "the path's, rising, each once");
    assert!(read(&a).is_empty(), "a seat lists none");
}

/// A750, A751, A756: under version 3 a proposal under a share is bound by its chain's obligations from
/// admission, each where it touches the change, and open once they are met; under 1 and 2 they bind
/// nothing.
#[test]
fn a_shares_obligations_bind_under_version_3_alone() {
    for version in [1, 2, 3] {
        let mut g = obliging(&[1, 2, 3], Some(version));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let top = g
            .share_listing(a, 910, true, Some(vec![test_az(false)]))
            .unwrap();
        let agent = g
            .share_listing(top, 911, false, Some(vec![review_b()]))
            .unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let yes = g.approve(b_, p, &[p]);
        let judged = g.ledger.reach(&[yes]).unwrap().judge(&p).unwrap();
        let (t, u) = (id_of(&test_az(false)), id_of(&review_b()));
        if version < 3 {
            assert!(judged.states.is_empty() && judged.open, "version {version}");
            continue;
        }
        assert!(judged.states.contains_key(&t), "the parent's list binds");
        assert!(!judged.states.contains_key(&u), "U's region misses c");
        assert!(!judged.open, "closed until T is met");
        let e = g.pass_toward(b_, &test_az(false), p, &[yes]);
        let judged = g.ledger.reach(&[e]).unwrap().judge(&p).unwrap();
        assert!(judged.open && judged.bare == Tri::known(true));
    }
}

/// A756: a proposal made while 2 is in force is bound once a charter block sets 3: the version is read
/// where it is judged.
#[test]
fn a_proposal_made_under_version_2_is_bound_where_judged_under_3() {
    let mut g = obliging(&[2, 3], None);
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let agent = g
        .share_listing(a, 920, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    assert!(
        g.ledger.reach(&[yes]).unwrap().judge(&p).unwrap().open,
        "under 2"
    );
    let up = g.amend(a, "kernel", encode(&int(3)), &[]);
    let ok = g.approve(a, up, &[up]);
    let block = g
        .charter(
            a,
            genesis,
            Some((up, "kernel", encode(&int(3)))),
            &[ok, yes],
        )
        .unwrap();
    let judged = g.ledger.reach(&[block]).unwrap().judge(&p).unwrap();
    assert!(!judged.open, "under 3: bound by T");
}

/// A757: version 3 set only through a waiver binds a share's obligations with rulings alone; T's state
/// differs, and its mark names the waiver.
#[test]
fn version_3_set_through_a_waiver_binds_a_shares_obligations_with_rulings_alone() {
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/review", encode(&review())),
        ("rule/main", encode(&met_and_one)),
    ];
    let mut g = Group::new(&seats, more, vec![int(2), int(3)], None);
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let up = g.amend(a, "kernel", encode(&int(3)), &[]);
    let yes = g.approve(a, up, &[up]);
    let waive = fields([
        (0, b("waive")),
        (1, list(vec![int(2), up.value(), id_of(&review()).value()])),
        (2, Digest::of("why", b"").value()),
    ]);
    let waiver = g.add(bb, "ruling", waive, &[up]);
    let block = g
        .charter(
            a,
            genesis,
            Some((up, "kernel", encode(&int(3)))),
            &[yes, waiver],
        )
        .unwrap();
    let agent = g
        .share_listing(a, 930, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[block]);
    let ok = g.approve(bb, p, &[p]);
    let judged = g.ledger.reach(&[ok]).unwrap().judge(&p).unwrap();
    // Under 3, T binds and is unmet: closed. Bare, under 2, nothing binds: open. The waiver marks it.
    assert!(judged.states.contains_key(&id_of(&test_az(false))));
    assert_eq!((judged.open, judged.bare), (false, Tri::known(true)));
    assert!(judged.mark.contains(&waiver));
}

/// A769, P323: genesis lists 4, which no text defines; this kernel judges under 1 to 3 and holds what
/// needs a judgment under 4, never refusing it for good.
#[test]
fn this_kernel_holds_under_a_version_past_3() {
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("kernel", encode(&int(4))),
        ("rule/main", encode(&count(1))),
    ];
    let mut g = Group::new(&seats, more, vec![int(1), int(2), int(3), int(4)], None);
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let checkpoint = g.charter(b_, genesis, None, &[]);
    let checkpoint = checkpoint.expect("a checkpoint needs no judgment");
    let q = g.amend(a, "note", encode(&int(1)), &[checkpoint]);
    let yes = g.approve(a, q, &[q]);
    let block = g.charter(a, checkpoint, Some((q, "note", encode(&int(1)))), &[yes]);
    assert_eq!(block, Err(Refused::Held(4)));
    let p = g.propose(b_, &[("a", 1)], &[checkpoint]);
    let ok = g.approve(b_, p, &[p]);
    let r = g.land(b_, p, &[("a", 1)], &[ok]);
    let (block, matched, held) = g.ledger.report_of(&r).unwrap();
    assert!(!matched && held);
    let view = g.ledger.reach(&[r]).unwrap();
    assert_eq!(view.status(&block), "held");
    assert!(view.judge(&p).unwrap().states.is_empty());
}

/// A777, D2 of K1's first round: a block landed under 3, whose first pin comes after a charter block that
/// set 4 and reached its report. The pin is made under 4, which this kernel lacks: it makes the judgments
/// it can, each under its own set's version, and they all open, so the block is held at that pin, not
/// matched as version 2's pins would have it, and the proposal, landed by a held block, is judged nowhere
/// (verdicts §2, P323, P350). Without the version set, matched.
#[test]
fn a_first_pin_under_a_version_this_kernel_lacks_holds_its_blocks() {
    for lacking in [true, false] {
        let mut g = obliging(&[1, 2, 3, 4], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let agent = g
            .share_listing(a, 1100, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let yes = g.approve(b_, p, &[p]);
        let e = g.pass_toward(b_, &test_az(false), p, &[yes]);
        let r = g.land(b_, p, &[("c", 1)], &[e]);
        let (block, matched, held) = g.ledger.report_of(&r).unwrap();
        assert!(matched && !held, "landed under 3, T met");
        let text = g.text();
        let set: &[(&str, Option<Vec<u8>>)] = if lacking {
            &[("kernel", Some(encode(&int(4))))]
        } else {
            &[("note", Some(encode(&int(1))))]
        };
        let q = g.change(a, &text, set, &[]);
        let ok = g.approve(a, q, &[q]);
        let (c1, after) = g.carry(a, genesis, &text, q, set, &[ok, r]);
        let (pin, _) = g.pinning(a, c1, &after, None, block, &[c1]);
        let view = g.ledger.reach(&[pin]).unwrap();
        if lacking {
            assert_eq!(view.status(&block), "held", "the pin judges under 4");
            assert!(view.judge(&p).unwrap().states.is_empty(), "judged nowhere");
        } else {
            assert_eq!(view.status(&block), "matched");
            assert!(!view.judge(&p).unwrap().states.is_empty());
        }
    }
}

/// A778, A5 of K1's first round: a charter block moving `kernel` from 3 down to 2 frees a proposal in flight
/// of its share's obligations. The version is read where each judgment is made and never carried (P276,
/// P288), so under 2 the share's list binds nothing; the block that moves down is itself judged under 3
/// (P351).
#[test]
fn moving_the_version_down_from_3_frees_a_shares_obligations_in_flight() {
    let mut g = obliging(&[2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let agent = g
        .share_listing(a, 1110, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let before = g.ledger.reach(&[yes]).unwrap().judge(&p).unwrap();
    assert!(!before.open, "under 3: bound by T");
    let text = g.text();
    let set: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(2))))];
    let down = g.change(a, &text, set, &[]);
    let ok = g.approve(a, down, &[down]);
    let (block, _) = g.carry(a, genesis, &text, down, set, &[ok, yes]);
    let after = g.ledger.reach(&[block]).unwrap().judge(&p).unwrap();
    assert!(
        after.open && after.states.is_empty(),
        "under 2: T binds nothing"
    );
}

/// A780, D1 of K1's first round: a proposal its block carried out is closed where it stands, since it has
/// been carried out, and keeps the states its landing was made with, its share's obligation among them
/// (judging §7, P267, P352).
#[test]
fn a_landed_proposal_where_it_stands_is_closed_with_its_landings_states() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let agent = g
        .share_listing(a, 1120, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let e = g.pass_toward(b_, &test_az(false), p, &[yes]);
    let landing = g.ledger.reach(&[e]).unwrap().judge(&p).unwrap();
    assert!(landing.open);
    let r = g.land(b_, p, &[("c", 1)], &[e]);
    let stands = g.ledger.reach(&[r]).unwrap().judge(&p).unwrap();
    assert!(
        !stands.open && stands.bare == Tri::known(false),
        "carried out"
    );
    assert_eq!(
        stands.states, landing.states,
        "the landing's states, as made"
    );
}

/// A781, B3 of K1's first round: an `obligation` event binds at level closing or full (judging §2). Its
/// grant's revocation that doesn't honor it, where no charter block reached it and nothing in the reach
/// cites it, drops it to none, so it binds nothing; one that honors it keeps it. A share's list, on the proposal from
/// admission, is never dropped so (promise 3 as P353 restates it).
#[test]
fn a_revocation_drops_an_obligation_event_nothing_anchored() {
    for honor in [false, true] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let obliger = g.share_listing(a, 1130, false, None).unwrap();
        let p = g.propose(b_, &[("c", 1)], &[]);
        let yes = g.approve(a, p, &[p]);
        let body = fields([(0, p.value()), (1, test_az(false))]);
        let o = g.add(obliger, "obligation", body, &[p]);
        let bound = g.ledger.reach(&[o, yes]).unwrap().judge(&p).unwrap();
        assert!(!bound.open, "bound by T");
        // Honoring it needs the revocation to reach it; one that doesn't, from a reach without it, can't.
        let (honored, seen) = if honor {
            (vec![(obliger, o)], vec![o, yes])
        } else {
            (vec![], vec![yes])
        };
        let revoke = g.add(a, "unshare", sim::unshare(&obliger, &honored), &seen);
        let judged = g.ledger.reach(&[revoke, o]).unwrap().judge(&p).unwrap();
        assert_eq!(judged.open, !honor, "honor {honor}");
        assert_eq!(judged.states.contains_key(&id_of(&test_az(false))), honor);
    }
}

/// A755, with `met` in `rule/charter` as its row says: the agent's charter proposal in T's region, where its
/// share lists T on the charter, is bound by T, so a charter block carrying it out while T is unmet isn't
/// admitted (P285).
#[test]
fn a_charter_block_carrying_a_proposal_bound_by_its_shares_obligation_waits_for_it() {
    let charter_review = fields([
        (0, b("charter")),
        (1, b("a")),
        (2, b("z")),
        (3, list(vec![b("review")])),
    ]);
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("rule/main", encode(&met_and_one)),
        ("kernel", encode(&int(3))),
    ];
    let mut g = Group::new(&seats, more, vec![int(1), int(2), int(3)], None);
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let agent = g
        .share_listing(a, 1140, false, Some(vec![charter_review.clone()]))
        .unwrap();
    let q = g.amend(agent, "note", encode(&int(1)), &[agent]);
    let yes = g.approve(bb, q, &[q]);
    let judged = g.ledger.reach(&[yes]).unwrap().judge(&q).unwrap();
    assert!(judged.states.contains_key(&id_of(&charter_review)) && !judged.open);
    let block = g.charter(a, genesis, Some((q, "note", encode(&int(1)))), &[yes]);
    assert!(
        block.is_err(),
        "a charter proposal closed by T can't be carried out"
    );
}

/// A share's definition whose question isn't a digest of a hash this kernel knows doesn't read (formats §2,
/// §8): the share is `bytes`, as `vectors/check.py` reads it too (A6 of K1's first round).
#[test]
fn a_shares_definition_with_a_question_of_an_unknown_hash_doesnt_read() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    for (first, reads) in [(2u8, false), (1u8, true)] {
        let mut q = vec![first];
        q.extend([0u8; 32]);
        let d = fields([
            (0, b("main")),
            (1, b("a")),
            (2, b("z")),
            (3, list(vec![b("test")])),
            (10, Value::Bytes(q)),
        ]);
        let r = g.share_listing(a, 1150 + u64::from(first), false, Some(vec![d]));
        assert_eq!(r.is_ok(), reads, "first byte {first}");
        if !reads {
            assert_eq!(r, Err(Refused::NotAnEvent(Why::Bytes)));
        }
    }
}

/// A779, D3 of K1's first round: a version this kernel lacks, in force only through a waiver, so with rulings
/// and not bare. With rulings the kernel judges nothing; bare it judges under the version in force bare, 3, so
/// the share's T binds there and is unmet: the decision is closed both ways, and only the bare side has been
/// judged (verdicts §2, A206, P355).
#[test]
fn a_version_lacking_with_rulings_only_leaves_the_bare_side_judged() {
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/review", encode(&review())),
        ("rule/main", encode(&met_and_one)),
    ];
    let mut g = Group::new(&seats, more, vec![int(3), int(4)], None);
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let up = g.amend(a, "kernel", encode(&int(4)), &[]);
    let yes = g.approve(a, up, &[up]);
    let waive = fields([
        (0, b("waive")),
        (1, list(vec![int(2), up.value(), id_of(&review()).value()])),
        (2, Digest::of("why", b"").value()),
    ]);
    let waiver = g.add(bb, "ruling", waive, &[up]);
    let block = g
        .charter(
            a,
            genesis,
            Some((up, "kernel", encode(&int(4)))),
            &[yes, waiver],
        )
        .unwrap();
    let agent = g
        .share_listing(a, 1160, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[block]);
    let ok = g.approve(bb, p, &[p]);
    let judged = g.ledger.reach(&[ok]).unwrap().judge(&p).unwrap();
    assert_eq!((judged.open, judged.bare), (false, Tri::known(false)));
    let t = &judged.states[&id_of(&test_az(false))];
    assert_eq!(t.state, None, "with rulings, under 4: no judgment");
    assert_eq!(t.bare, Some(kernel::State::Unmet), "bare, under 3: T binds");
    assert!(t.mark.contains(&waiver));
}

/// A store in memory, for the client's `State::load` alone.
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

/// The client's state of a group's ledger, loaded from these events.
fn client_state(g: &Group, versions: &[i64], made: &[Digest]) -> client::state::State {
    let mut blobs = BTreeMap::new();
    let mut listing = BTreeMap::new();
    let versions = versions.iter().map(|v| int(*v)).collect();
    blobs.insert("g".to_string(), sim::genesis_listing(&g.entries, versions));
    listing.insert(client::store::GENESIS.to_string(), "g".to_string());
    for id in made {
        let k = client::hex::digest(id);
        blobs.insert(k.clone(), g.ledger.wire(id).unwrap().to_vec());
        listing.insert(client::store::event_path(id), k);
    }
    client::state::State::load(&Mem { blobs, listing }, None).unwrap()
}

/// A `ratchet.name` event's body: a name and about line for an obligation (P324).
fn naming(ob: &Digest, name: &str, wrote: &Digest) -> Value {
    let mut m = kernel::cbor::Map::new();
    let text = |s: &str| Value::Text(s.into());
    m.insert(text("obligation"), text(&client::hex::digest(ob)));
    m.insert(text("for"), text(&client::hex::digest(wrote)));
    m.insert(text("name"), text(name));
    m.insert(text("about"), text(&format!("{name}'s line")));
    Value::Map(m)
}

/// D11 of K1's first round: a name counts only from a grant whose definition binds the proposal (P324,
/// P359). Under version 2 a share's list binds nothing, so its maker's name doesn't count, and the one
/// from the grant whose `obligation` event bound it does; under 3 the share's maker counts first.
#[test]
fn a_name_counts_from_the_share_maker_only_where_the_shares_list_binds() {
    for (version, wanted) in [(2, "beta"), (3, "alpha")] {
        let mut g = obliging(&[1, 2, 3], Some(version));
        let (a, other) = (g.seat("a"), g.seat("b"));
        let t = id_of(&test_az(false));
        let agent = g
            .share_listing(a, 1170, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let alpha = g.add(a, "ratchet.name", naming(&t, "alpha", &agent), &[]);
        let bind = fields([(0, p.value()), (1, test_az(false))]);
        let o = g.add(other, "obligation", bind, &[p]);
        let beta = g.add(other, "ratchet.name", naming(&t, "beta", &o), &[]);
        let state = client_state(&g, &[1, 2, 3], &[agent, p, alpha, o, beta]);
        let named = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(named.as_deref(), Some(wanted), "under {version}");
    }
}

/// A3 of K1's first round: one proposal's summary, which every hook snapshot makes for every proposal,
/// reads its path's list once, not once per obligation judged. Four shares of 500 definitions each took
/// 3.2 s in one summary, the square of the list; now it costs about the list (P358).
#[test]
fn a_summary_reads_its_paths_list_once() {
    let (depth, per) = (4, 500);
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, other) = (g.seat("a"), g.seat("b"));
    let mut under = a;
    let mut made = vec![];
    let mut n = 0u64;
    for level in 0..depth {
        let defs: Vec<Value> = (0..per)
            .map(|_| {
                n += 1;
                let kinds = list(vec![b(&format!("k{n:05}"))]);
                fields([(0, b("main")), (1, b("a")), (2, b("z")), (3, kinds)])
            })
            .collect();
        under = g
            .share_listing(under, 3000 + level as u64, level + 1 < depth, Some(defs))
            .unwrap();
        made.push(under);
    }
    let p = g.propose(under, &[("c", 1)], &[]);
    let yes = g.approve(other, p, &[p]);
    made.extend([p, yes]);
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let t = std::time::Instant::now();
    let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
    let took = t.elapsed();
    assert_eq!(s.obligations.len(), depth * per);
    // Generous against a slow machine: the square took seconds, the list takes milliseconds.
    assert!(
        took < std::time::Duration::from_secs(1),
        "one summary in {took:?}"
    );
}

// ---- kernel version 3, draft 3: round 2 of K1 (P363 to P374, A800 to A809)

/// Genesis listing 3 and 4 with 3 in force, a charter review every charter change needs, and main under
/// all[met, count 1]: the ledger A779 and A800 use, where a waiver of the review puts 4 in force with
/// rulings only.
fn lacking_with_rulings_only() -> Group {
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/review", encode(&review())),
        ("rule/main", encode(&met_and_one)),
        ("kernel", encode(&int(3))),
    ];
    Group::new(&seats, more, vec![int(3), int(4)], None)
}

/// A800, A1 of K1's second round: 4 in force with rulings only (through a waiver), 3 bare. The agent's
/// proposal lands in a report made after that: held with rulings, its own reach under 4, and matched bare,
/// under 3. Where it stands, its decision has no state with rulings and each bare state, the landing's bare
/// T, met; closed both ways (P355, P363). Before landing, the same (A779). The kernel judged none either
/// way once one side was held.
#[test]
fn a_landed_proposal_held_with_rulings_only_keeps_its_bare_states() {
    let mut g = lacking_with_rulings_only();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let text = g.text();
    let set4: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(4))))];
    let up = g.change(a, &text, set4, &[]);
    let ok = g.approve(a, up, &[up]);
    let waiver = g.waive(bb, up);
    let (c4, _) = g.carry(a, genesis, &text, up, set4, &[ok, waiver]);
    let agent = g
        .share_listing(a, 2140, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[c4]);
    let yes = g.approve(bb, p, &[p]);
    let e = g.pass_toward(bb, &test_az(false), p, &[yes]);
    let t = id_of(&test_az(false));
    let before = g.ledger.reach(&[e]).unwrap().judge(&p).unwrap();
    assert_eq!(
        before.states.get(&t).map(|s| (s.state, s.bare)),
        Some((None, Some(kernel::State::Met)))
    );
    let r = g.land(bb, p, &[("c", 1)], &[e]);
    let (block, _, _) = g.ledger.report_of(&r).unwrap();
    let view = g.ledger.reach(&[r]).unwrap();
    assert_eq!(
        (view.status(&block), view.bare_status(&block)),
        ("held", "matched")
    );
    let j = view.judge(&p).unwrap();
    assert_eq!(
        (j.open, j.bare),
        (false, Tri::known(false)),
        "carried out bare"
    );
    assert_eq!(
        j.states.get(&t).map(|s| (s.state, s.bare)),
        Some((None, Some(kernel::State::Met))),
        "no state with rulings, each bare state"
    );
}

/// A800 through a first pin (P350 with P355): the block lands matched under 3 both ways; a charter block
/// that sets 4 through a waiver, and reaches the report, comes before the block's first pin. With rulings
/// the pin is made under 4, so the block is held; bare under 3, matched. The landed proposal keeps its
/// bare states (P363); and the bare status reads the bare version before the pin, never the one with
/// rulings.
#[test]
fn a_first_pin_under_a_version_lacking_with_rulings_only_holds_one_way() {
    let mut g = lacking_with_rulings_only();
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let agent = g
        .share_listing(a, 2110, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[]);
    let yes = g.approve(bb, p, &[p]);
    let e = g.pass_toward(bb, &test_az(false), p, &[yes]);
    let r = g.land(bb, p, &[("c", 1)], &[e]);
    let (block, matched, _) = g.ledger.report_of(&r).unwrap();
    assert!(matched);
    let text = g.text();
    let set4: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(4))))];
    let up = g.change(a, &text, set4, &[]);
    let ok = g.approve(a, up, &[up]);
    let waiver = g.waive(bb, up);
    let (c4, after) = g.carry(a, genesis, &text, up, set4, &[ok, waiver, r]);
    let (pin, _) = g.pinning(a, c4, &after, None, block, &[c4]);
    let view = g.ledger.reach(&[pin]).unwrap();
    assert_eq!(
        (view.status(&block), view.bare_status(&block)),
        ("held", "matched")
    );
    let j = view.judge(&p).unwrap();
    assert!(!j.open);
    assert_eq!(
        j.states
            .get(&id_of(&test_az(false)))
            .map(|s| (s.state, s.bare)),
        Some((None, Some(kernel::State::Met)))
    );
}

/// P350, a pin only closes: a report under 3 that left out a tightening (count 2) made under 3, then a
/// charter block that reached the report and set 4, then the block's first pin, under 4. The judgment the
/// pin can make is in the set synced to the tightening, under 3, and closes: unmatched. With the block that
/// sets 4 also leaving the report out, that judgment is under 4, which this kernel lacks: held.
#[test]
fn a_lacking_pin_closes_what_it_can() {
    for set4_reaches in [true, false] {
        let mut g = obliging(&[1, 2, 3, 4], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let agent = g
            .share_listing(a, 2100, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let yes = g.approve(b_, p, &[p]);
        let e = g.pass_toward(b_, &test_az(false), p, &[yes]);
        let r = g.land(b_, p, &[("c", 1)], &[e]);
        let (block, matched, _) = g.ledger.report_of(&r).unwrap();
        assert!(matched);
        let text = g.text();
        let two = list(vec![int(0), list(vec![list(vec![int(2)]), count(2)])]);
        let tighten: &[(&str, Option<Vec<u8>>)] = &[("rule/main", Some(encode(&two)))];
        let q1 = g.change(a, &text, tighten, &[]);
        let ok1 = g.approve(a, q1, &[q1]);
        let (c1, text1) = g.carry(a, genesis, &text, q1, tighten, &[ok1]);
        let set4: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(4))))];
        let q2 = g.change(a, &text1, set4, &[c1]);
        let ok2 = g.approve(a, q2, &[q2]);
        let seen: Vec<Digest> = if set4_reaches {
            vec![ok2, r]
        } else {
            vec![ok2]
        };
        let (c2, text2) = g.carry(a, c1, &text1, q2, set4, &seen);
        let (pin, _) = g.pinning(a, c2, &text2, None, block, &[c2, r]);
        let view = g.ledger.reach(&[pin]).unwrap();
        let want = if set4_reaches { "unmatched" } else { "held" };
        assert_eq!(
            view.status(&block),
            want,
            "set 4 reaches the report: {set4_reaches}"
        );
    }
}

/// P277 with P350: a first pin that itself carries out the change to 4 is made under 3, the version before
/// it, so it matches the block as 3's pins do; only a pin after it is under 4. A kernel that read the
/// version at the pin, not before it, would hold here.
#[test]
fn a_pin_that_sets_4_pins_under_3() {
    let mut g = obliging(&[1, 2, 3, 4], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let agent = g
        .share_listing(a, 2300, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let e = g.pass_toward(b_, &test_az(false), p, &[yes]);
    let r = g.land(b_, p, &[("c", 1)], &[e]);
    let (block, _, _) = g.ledger.report_of(&r).unwrap();
    let text = g.text();
    let set4: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(4))))];
    let q = g.change(a, &text, set4, &[]);
    let ok = g.approve(a, q, &[q]);
    let (pin, _) = g.pinning(a, genesis, &text, Some((q, set4)), block, &[ok, r]);
    let view = g.ledger.reach(&[pin]).unwrap();
    assert_eq!(
        (view.status(&block), view.bare_status(&block)),
        ("matched", "matched")
    );
}

/// Proofs §6 as P350 amends it: a status that is unmatched or uncertified at a first pin under 4 needs
/// nothing of 4, so this build proves it and its checker accepts it. An uncertified block: a report naming
/// no proposal. An unmatched one: a report its own reach finds closed (no approval). A matched one needs
/// the version before the pin: this build's checker, lacking 4, holds a proof a full one accepts.
#[test]
fn a_status_proof_at_a_lacking_pin_needs_4_only_where_matched() {
    use kernel::proof::{Checker, Outcome, Question};
    for (named, approved) in [(false, false), (true, false), (true, true)] {
        let mut g = obliging(&[1, 2, 3, 4], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let mut made = vec![];
        let r = if named {
            let p = g.propose(a, &[("c", 1)], &[]);
            let mut seen = vec![p];
            if approved {
                seen.push(g.approve(b_, p, &[p]));
            }
            made.extend(seen.iter().copied());
            g.land_on(b_, "main", Some(p), &[("c", 1)], &seen)
        } else {
            g.land_on(b_, "main", None, &[("c", 1)], &[])
        };
        let (block, _, _) = g.ledger.report_of(&r).unwrap();
        let text = g.text();
        let set4: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(4))))];
        let q = g.change(a, &text, set4, &[]);
        let ok = g.approve(a, q, &[q]);
        let (c4, after) = g.carry(a, genesis, &text, q, set4, &[ok, r]);
        let (pin, _) = g.pinning(a, c4, &after, None, block, &[c4]);
        made.extend([r, q, ok, c4, pin]);
        let st = g.ledger.reach(&[pin]).unwrap().status(&block);
        let want = match (named, approved) {
            (false, _) => "uncertified",
            (true, false) => "unmatched",
            (true, true) => "held",
        };
        assert_eq!(st, want);
        let question = Question::Status {
            commons: b"main".to_vec(),
            block,
        };
        // Made by a ledger judging every version under 3's rules, as a model does.
        let mut full = Ledger::judging_every_as(g.ledger.genesis().clone(), None, 3);
        for id in &made {
            full.admit(g.ledger.wire(id).unwrap()).unwrap();
        }
        let proof = kernel::proof::prove(&full, &[pin], &question, &[]).unwrap();
        let mine = Checker::new(genesis, None, None, None).check(&proof);
        let model = Checker::new(genesis, None, None, None)
            .judging_every_as(3)
            .check(&proof);
        assert!(matches!(model, Outcome::Accepted(_)), "{want}: {model:?}");
        if approved {
            assert!(matches!(mine, Outcome::Held(4)), "{mine:?}");
        } else {
            assert!(matches!(mine, Outcome::Accepted(_)), "{want}: {mine:?}");
            let own = kernel::proof::prove(&g.ledger, &[pin], &question, &[]);
            assert!(own.is_ok(), "this build proves {want}");
        }
    }
}

/// A801, A6 of K1's second round: a status a pin under a version this kernel lacks leaves unknown stays
/// unknown, never held (P350: "one they leave unknown is unknown"). Seat d is set only through a waiver, so
/// its report of bq is valid with rulings and not bare; a pass toward T made on bq is unknown bare, since
/// bq isn't one bare (judging §4), and bears on the version judged. The agent's proposal lands in b on
/// genesis: T unmet with rulings, so b is unmatched; T unknown bare, so b is unknown bare. A charter block
/// sets 4 both ways, then b's first pin: bare, it is made under 4, which this kernel lacks, and b stays
/// unknown bare.
#[test]
fn an_unknown_status_at_a_lacking_pin_stays_unknown() {
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats_only = fields([
        (0, b("charter")),
        (1, b("seat/")),
        (2, b("seat0")),
        (3, list(vec![b("test")])),
    ]);
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/seats", encode(&seats_only)),
        ("rule/main", encode(&met_and_one)),
        ("commons/web", encode(&fields([]))),
        ("kernel", encode(&int(3))),
    ];
    let mut g = Group::new(&seats, more, vec![int(1), int(2), int(3), int(4)], None);
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let text = g.text();
    let add_d: &[(&str, Option<Vec<u8>>)] = &[("seat/d", Some(seat_content(200, everything())))];
    let p0 = g.change(a, &text, add_d, &[]);
    let yes0 = g.approve(a, p0, &[p0]);
    let waive = fields([
        (0, b("waive")),
        (
            1,
            list(vec![int(2), p0.value(), id_of(&seats_only).value()]),
        ),
        (2, Digest::of("why", b"").value()),
    ]);
    let waiver = g.add(bb, "ruling", waive, &[p0]);
    let (c0, text0) = g.carry(a, genesis, &text, p0, add_d, &[yes0, waiver]);
    let d = seat_id(&c0, b"d");
    g.keys.insert(d, 200);
    let rq = g.land_on(d, "web", None, &[("x", 1)], &[c0]);
    assert!(g.ledger.report_of(&rq).is_some(), "valid with rulings");
    let agent = g
        .share_listing(a, 2600, false, Some(vec![test_az(false)]))
        .unwrap();
    let p = g.propose(agent, &[("c", 1)], &[c0]);
    let yes = g.approve(bb, p, &[p]);
    let mut web = kernel::cbor::Map::new();
    web.insert(b("web"), rq.value());
    let at = fields([(0, p.value()), (1, genesis.value()), (2, Value::Map(web))]);
    let pass = fields([
        (0, id_of(&test_az(false)).value()),
        (1, int(0)),
        (2, b("test")),
        (3, at),
        (4, list(vec![])),
    ]);
    let e = g.add(bb, "evidence", pass, &[yes, rq]);
    let r = g.land(bb, p, &[("c", 1)], &[e]);
    let (block, _, _) = g.ledger.report_of(&r).unwrap();
    let set4: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(4))))];
    let q4 = g.change(a, &text0, set4, &[c0]);
    let ok4 = g.approve(a, q4, &[q4]);
    let (c4, text4) = g.carry(a, c0, &text0, q4, set4, &[ok4, r]);
    let before = g.ledger.reach(&[c4]).unwrap();
    assert_eq!(
        before.bare_status(&block),
        "unknown",
        "unknown bare before the pin"
    );
    let (pin, _) = g.pinning(a, c4, &text4, None, block, &[c4]);
    let view = g.ledger.reach(&[pin]).unwrap();
    assert_eq!(
        view.bare_status(&block),
        "unknown",
        "a pin under 4 leaves it unknown"
    );
}

/// A802, A6 of K1's second round: a status proof's bare pass reads the version before the block's first
/// pin bare, never the one with rulings (proofs §6). 1 is set through a waiver, so before the pin it is in
/// force with rulings and 2 bare. The pass that meets the charter's T on the proposal is set aside, so its
/// report is closed with rulings, unmatched, and needs no version before the pin there; bare it is open,
/// matched, and needs the bare one, 2. A checker implementing 2 and 3 accepts the proof; one reading 1 bare
/// would hold it.
#[test]
fn a_status_proofs_bare_pass_reads_the_version_before_the_pin_bare() {
    use kernel::proof::{Checker, Outcome, Question};
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let seats = [("a", everything()), ("b", everything())];
    let more = vec![
        ("rule/charter", encode(&met_and_one)),
        ("oblige/review", encode(&review())),
        ("oblige/t", encode(&test_az(false))),
        ("rule/main", encode(&met_and_one)),
        ("kernel", encode(&int(2))),
    ];
    let mut g = Group::new(&seats, more, vec![int(1), int(2), int(3)], None);
    let (a, bb) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let p = g.propose(a, &[("c", 1)], &[]);
    let yes = g.approve(bb, p, &[p]);
    let e = g.pass_toward(bb, &test_az(false), p, &[yes]);
    let aside = fields([
        (0, b("set-aside")),
        (1, list(vec![int(3), e.value()])),
        (2, Digest::of("why", b"").value()),
    ]);
    let aside = g.add(a, "ruling", aside, &[e]);
    let r = g.land(bb, p, &[("c", 1)], &[aside]);
    let (block, _, _) = g.ledger.report_of(&r).unwrap();
    let text = g.text();
    let set1: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(1))))];
    let down = g.change(a, &text, set1, &[]);
    let ok = g.approve(a, down, &[down]);
    let waiver = g.waive(bb, down);
    let (c1, after) = g.carry(a, genesis, &text, down, set1, &[ok, waiver]);
    let (pin, _) = g.pinning(a, c1, &after, None, block, &[c1, r]);
    let view = g.ledger.reach(&[pin]).unwrap();
    assert_eq!(
        (view.status(&block), view.bare_status(&block)),
        ("unmatched", "matched")
    );
    let question = Question::Status {
        commons: b"main".to_vec(),
        block,
    };
    let proof = kernel::proof::prove(&g.ledger, &[pin], &question, &[]).unwrap();
    let full = Checker::new(genesis, None, None, None).check(&proof);
    assert!(matches!(full, Outcome::Accepted(_)), "{full:?}");
    let lacking_1 = Checker::new(genesis, Some(&[2, 3]), None, None).check(&proof);
    assert!(matches!(lacking_1, Outcome::Accepted(_)), "{lacking_1:?}");
}

/// A803, B3 of K1's second round: an `obligation` event is an act like any other, so an event that reaches
/// it cites it as blocks §4 says, from a grant that could have made it, holding `oblige` over its region,
/// before seeing the cut. Seat b's approval reaches the event and not the revocation, so the revocation that
/// doesn't honor it leaves it closing and T binds. An approval from a share holding no `oblige` cites
/// nothing: T binds nothing (P353, P371).
#[test]
fn an_event_reaching_an_obligation_event_cites_it_where_it_could_have_made_it() {
    for could in [true, false] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let obliger = g.share_listing(a, 2700, false, None).unwrap();
        let approver = if could {
            b_
        } else {
            let caps = vec![on("rule/approve", "", None)];
            let public = Signer::new(2701).public();
            let id = g.add(b_, "share", sim::share(&public, caps, false, None), &[]);
            g.keys.insert(id, 2701);
            id
        };
        let p = g.propose(a, &[("c", 1)], &[]);
        let body = fields([(0, p.value()), (1, test_az(false))]);
        let o = g.add(obliger, "obligation", body, &[p]);
        let yes = g.approve(approver, p, &[o]);
        let revoke = g.add(a, "unshare", sim::unshare(&obliger, &[]), &[p]);
        let view = g.ledger.reach(&[revoke, yes]).unwrap();
        let t = id_of(&test_az(false));
        let judged = view.judge(&p).unwrap();
        assert_eq!(judged.states.contains_key(&t), could, "cited: {could}");
        assert_eq!(judged.open, !could);
    }
}

/// Seat a makes a share listing T and seat b proposes outside it; then the share's proposal. D2 of K1's
/// second round: a name counts only for the event it was given for, from that event's signer (P364).
/// Seat a's name for its `obligation` event on b's proposal doesn't name T on its share's proposal, and its
/// name for the share does; of one event's names, the first.
#[test]
fn a_name_counts_only_for_the_event_it_was_given_for() {
    for for_share in [false, true] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, other) = (g.seat("a"), g.seat("b"));
        let t = id_of(&test_az(false));
        let agent = g
            .share_listing(a, 2600, false, Some(vec![test_az(false)]))
            .unwrap();
        let elsewhere = g.propose(other, &[("d", 1)], &[]);
        let bind = fields([(0, elsewhere.value()), (1, test_az(false))]);
        let o = g.add(a, "obligation", bind, &[elsewhere]);
        let p = g.propose(agent, &[("c", 1)], &[]);
        let mut made = vec![agent, elsewhere, o, p];
        made.push(g.add(a, "ratchet.name", naming(&t, "elsewhere", &o), &[o]));
        if for_share {
            made.push(g.add(a, "ratchet.name", naming(&t, "frozen", &agent), &[agent]));
            made.push(g.add(a, "ratchet.name", naming(&t, "later", &agent), &[agent]));
        }
        let state = client_state(&g, &[1, 2, 3], &made);
        let named = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(named.as_deref(), for_share.then_some("frozen"));
        let there = state.name_of(&elsewhere, &t).map(|(n, _)| n);
        assert_eq!(there.as_deref(), Some("elsewhere"), "its own event's name");
    }
}

/// D3 of K1's second round: two `obligation` events add T to one proposal, and only the second's signer
/// names it. Every event that added T counts, in admission order, so the second's name does (P366).
#[test]
fn a_second_obligation_events_name_counts_where_the_first_gave_none() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, other) = (g.seat("a"), g.seat("b"));
    let t = id_of(&test_az(false));
    let p = g.propose(a, &[("c", 1)], &[]);
    let bind = fields([(0, p.value()), (1, test_az(false))]);
    let first = g.add(a, "obligation", bind.clone(), &[p]);
    let second = g.add(other, "obligation", bind, &[p, first]);
    let named = g.add(
        other,
        "ratchet.name",
        naming(&t, "second", &second),
        &[second],
    );
    let state = client_state(&g, &[1, 2, 3], &[p, first, second, named]);
    assert_eq!(
        state.name_of(&p, &t).map(|(n, _)| n).as_deref(),
        Some("second")
    );
    let added: Vec<Digest> = state.added_on(&p).iter().map(|a| a.event).collect();
    assert_eq!(added, vec![first], "bound already, by the first");
}

/// Two shares on one path list T, each maker naming it: seat a's share for `alpha`, and the share below,
/// made by a's agent, for `gamma`. The share nearest the seat counts first, so `alpha`; where a named
/// nothing, `gamma`. An `obligation` event's signer (`beta`) counts only after every share's maker (P359;
/// the mutant `names_far_first` of K1's second round).
#[test]
fn the_share_nearest_the_seat_names_first() {
    for a_names in [true, false] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, other) = (g.seat("a"), g.seat("b"));
        let t = id_of(&test_az(false));
        let top = g
            .share_listing(a, 2400, true, Some(vec![test_az(false)]))
            .unwrap();
        let below = g
            .share_listing(top, 2401, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(below, &[("c", 1)], &[]);
        let mut made = vec![top, below, p];
        made.push(g.add(top, "ratchet.name", naming(&t, "gamma", &below), &[below]));
        if a_names {
            made.push(g.add(a, "ratchet.name", naming(&t, "alpha", &top), &[top]));
        }
        let bind = fields([(0, p.value()), (1, test_az(false))]);
        let o = g.add(other, "obligation", bind, &[p]);
        let beta = g.add(other, "ratchet.name", naming(&t, "beta", &o), &[o]);
        made.extend([o, beta]);
        let state = client_state(&g, &[1, 2, 3], &made);
        let named = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(
            named.as_deref(),
            Some(if a_names { "alpha" } else { "gamma" })
        );
    }
}

/// A5 of K1's second round: a grant's `obligation` event, dropped by a revocation that doesn't honor it,
/// binds nothing (A781). The client reads it so too: it isn't bound already, so a new binding signs, and
/// its signer's name doesn't count (P366).
#[test]
fn a_dropped_obligation_event_binds_nothing_in_the_client() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let t = id_of(&test_az(false));
    let obliger = g.share_listing(a, 2500, false, None).unwrap();
    let p = g.propose(b_, &[("c", 1)], &[]);
    let yes = g.approve(a, p, &[p]);
    let body = fields([(0, p.value()), (1, test_az(false))]);
    let o = g.add(obliger, "obligation", body, &[p]);
    let named = g.add(obliger, "ratchet.name", naming(&t, "dropped", &o), &[o]);
    let revoke = g.add(a, "unshare", sim::unshare(&obliger, &[]), &[yes]);
    let judged = g
        .ledger
        .reach(&[revoke, o, named])
        .unwrap()
        .judge(&p)
        .unwrap();
    assert!(
        !judged.states.contains_key(&t) && judged.open,
        "the kernel: T binds nothing"
    );
    let state = client_state(&g, &[1, 2, 3], &[obliger, p, yes, o, named, revoke]);
    assert!(
        state.added_on(&p).is_empty(),
        "not bound already: a new binding signs"
    );
    assert!(!state.obligations_on(&p).iter().any(|o| o.id == t));
    assert_eq!(state.name_of(&p, &t), None);
}

/// A3 of K1's second round: a landed proposal's check keeps the name its states were shown with. It
/// landed under 3, where the share's list binds and its maker's name `alpha` counts first; then a charter
/// block moves the version down to 2. The landing's states still hold T (P352), and the share's list
/// bound where they were made, so `alpha` still counts (P365).
#[test]
fn a_landed_proposals_names_are_read_where_its_states_were_made() {
    for with_event in [true, false] {
        let mut g = obliging(&[2, 3], Some(3));
        let (a, other) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let t = id_of(&test_az(false));
        let agent = g
            .share_listing(a, 2130, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let alpha = g.add(a, "ratchet.name", naming(&t, "alpha", &agent), &[agent]);
        let mut made = vec![agent, p, alpha];
        if with_event {
            let bind = fields([(0, p.value()), (1, test_az(false))]);
            let o = g.add(other, "obligation", bind, &[p]);
            let beta = g.add(other, "ratchet.name", naming(&t, "beta", &o), &[o]);
            made.extend([o, beta]);
        }
        let yes = g.approve(other, p, &made);
        let e = g.pass_toward(other, &test_az(false), p, &[yes]);
        let r = g.land(other, p, &[("c", 1)], &[e]);
        made.extend([yes, e, r]);
        let before = client_state(&g, &[2, 3], &made)
            .name_of(&p, &t)
            .map(|(n, _)| n);
        let text = g.text();
        let set: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(2))))];
        let q = g.change(a, &text, set, &[]);
        let ok = g.approve(a, q, &[q]);
        let (c, _) = g.carry(a, genesis, &text, q, set, &[ok, r]);
        made.extend([q, ok, c]);
        let view = g.ledger.reach(&[c]).unwrap();
        assert!(
            view.judge(&p).unwrap().states.contains_key(&t),
            "the landing's states keep T"
        );
        let state = client_state(&g, &[2, 3], &made);
        assert_eq!(state.kernel_version().unwrap(), 2);
        let after = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(before.as_deref(), Some("alpha"));
        assert_eq!(after.as_deref(), Some("alpha"), "with event {with_event}");
        let view = state.view().unwrap();
        assert!(state.shares_bind_on(&view, &p) && !state.shares_bind());
    }
}

/// A2 of K1's second round: one summary of a proposal under 16 shares each listing 2,800 definitions,
/// about what a share's 64 KiB holds, the path's limit, with evidence toward 2,800 of them. The summary
/// looked each state up in the path's list, and scanned the evidence once per state: 3.5 s for one
/// summary, against the kernel's judgment in a fraction of that. Read once and indexed by obligation, it
/// costs about the list (P358).
#[test]
fn a_summary_at_the_paths_limit_costs_about_its_list() {
    let (depth, per, evs) = (16, 2800, 2800);
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, other) = (g.seat("a"), g.seat("b"));
    let mut under = a;
    let mut made = vec![];
    let mut n = 0u64;
    let mut defs_all = vec![];
    for level in 0..depth {
        let defs: Vec<Value> = (0..per)
            .map(|_| {
                n += 1;
                let kinds = list(vec![b(&format!("{n:x}"))]);
                fields([(0, b("main")), (1, b("a")), (2, b("z")), (3, kinds)])
            })
            .collect();
        defs_all.extend(defs.iter().cloned());
        under = g
            .share_listing(under, 4000 + level as u64, level + 1 < depth, Some(defs))
            .unwrap();
        made.push(under);
    }
    let p = g.propose(under, &[("c", 1)], &[]);
    let yes = g.approve(other, p, &[p]);
    made.extend([p, yes]);
    let genesis = g.ledger.genesis().id;
    for (i, d) in defs_all.iter().enumerate().take(evs) {
        let kind = b(&format!("{:x}", i + 1));
        let at = fields([(0, p.value()), (1, genesis.value())]);
        let body = fields([
            (0, id_of(d).value()),
            (1, int(0)),
            (2, kind),
            (3, at),
            (4, list(vec![])),
        ]);
        made.push(g.add(other, "evidence", body, &[p]));
    }
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    let t = std::time::Instant::now();
    let j = view.judge(&p).unwrap();
    let judged = t.elapsed();
    assert_eq!(j.states.len(), depth * per);
    let chain = state.chain(&view, "main").unwrap();
    let t = std::time::Instant::now();
    let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
    let took = t.elapsed();
    eprintln!("one summary in {took:?}, the kernel's judgment in {judged:?}");
    assert_eq!(s.obligations.len(), depth * per);
    assert_eq!(
        s.obligations
            .iter()
            .filter(|o| !o.evidence.is_empty())
            .count(),
        evs
    );
    // Generous against a slow machine: the product took seconds; the list, about the kernel's judgment.
    assert!(
        took < judged * 4 + std::time::Duration::from_millis(500),
        "one summary in {took:?}, the kernel's judgment in {judged:?}"
    );
}

/// A share's list binds a proposal only where its region touches the change (P285), so its maker's name
/// counts only there (P359): the agent's change to `zz`, outside T's `a` to `z`, leaves T unnamed, and a
/// change to `c` is named `alpha` (round 2's mutant `names_no_touch`).
#[test]
fn a_share_makers_name_counts_only_where_its_list_touches_the_change() {
    for (name, wanted) in [("zz", None), ("c", Some("alpha"))] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let t = id_of(&test_az(false));
        let agent = g
            .share_listing(a, 2700, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(agent, &[(name, 1)], &[]);
        let alpha = g.add(a, "ratchet.name", naming(&t, "alpha", &agent), &[agent]);
        let state = client_state(&g, &[1, 2, 3], &[agent, p, alpha]);
        let named = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(named.as_deref(), wanted, "a change to {name}");
    }
}

// ---- K1's third round: one key under several shares, landing names, and names off the change

/// A key holder that only knows its public half: enough for `Me::find`.
struct PublicOnly(kernel::PublicKey);

impl client::keys::KeyHolder for PublicOnly {
    fn name(&self) -> &str {
        "agent"
    }
    fn public(&self) -> client::Result<kernel::PublicKey> {
        Ok(self.0)
    }
    fn sign_event(&self, _: &[u8]) -> client::Result<kernel::Signature> {
        unimplemented!()
    }
    fn sign_for(&self, _: &str, _: &[u8]) -> client::Result<kernel::Signature> {
        unimplemented!()
    }
    fn held(&self) -> String {
        "nowhere".into()
    }
}

impl Group {
    /// A share to a given key, ending after `max` events, listing obligations or none: what `intent ready`
    /// signs for an agent's key.
    fn share_to(
        &mut self,
        under: Digest,
        key: u64,
        max: i64,
        obligations: Option<Vec<Value>>,
    ) -> Digest {
        let public = Signer::new(key).public();
        let body = match obligations {
            Some(list) => sim::share_obliging(&public, everything(), false, Some(max), list),
            None => sim::share(&public, everything(), false, Some(max)),
        };
        let id = self.sign(under, "share", body, &[]).unwrap();
        self.keys.insert(id, key);
        id
    }
}

/// A831, A832 (R3-1 of K1's third round): one agent key, two shares, one listing T and one listing none.
/// The kernel carries only the list of the share a proposal is signed under, so a proposal under the share
/// without T opens on one approval. The client used to sign under the newest full share with events left:
/// the one without T where it was newer, and, where the newer share listing T had run out, the older one
/// without it. It now signs under neither: never beside an older share with events left that lists a check
/// the newest doesn't, and never falling back from a newest share that has run out (P399).
#[test]
fn one_key_under_two_shares_never_signs_under_the_one_without_its_checks() {
    for older_unlisted in [false, true] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 3100;
        let (checked, free) = if older_unlisted {
            let free = g.share_to(a, key, 20, None);
            let checked = g.share_to(a, key, 1, Some(vec![test_az(false)]));
            (checked, free)
        } else {
            let checked = g.share_to(a, key, 20, Some(vec![test_az(false)]));
            let free = g.share_to(a, key, 20, None);
            (checked, free)
        };
        let mut made = vec![checked, free];
        if older_unlisted {
            // The agent's one proposal under the share listing T, bound by it: that share is used up.
            let first = g.propose(checked, &[("c", 1)], &[]);
            let j = g.ledger.reach(&[first]).unwrap().judge(&first).unwrap();
            assert!(j.states.contains_key(&id_of(&test_az(false))));
            made.push(first);
        }
        let state = client_state(&g, &[1, 2, 3], &made);
        let public = Signer::new(key).public();
        let found = client::sign::Me::find(&state, Box::new(PublicOnly(public)));
        let err = match found {
            Ok(me) => panic!(
                "older unlisted {older_unlisted}: the client signs under {}, the share without T is {}",
                client::hex::digest(&me.grant),
                client::hex::digest(&free)
            ),
            Err(e) => e.0,
        };
        let why = if older_unlisted {
            "has no events left"
        } else {
            "carrying check(s)"
        };
        assert!(err.contains(why) && err.contains("P399"), "{err}");
        // Why: the kernel opens a proposal under the share without T on one approval, bound by nothing.
        let p = g.propose(free, &[("d", 1)], &[]);
        let yes = g.approve(b_, p, &[p]);
        let j = g.ledger.reach(&[yes]).unwrap().judge(&p).unwrap();
        assert!(j.open && j.states.is_empty(), "open, bound by nothing");
    }
}

/// A834 (R3-2 of K1's third round): two first reports of one block, the lower naming Q, a member's
/// proposal of the same change, the higher naming the agent's P. The kernel lands P at the lowest first
/// report naming it; the client took the block's lowest report, which names Q, and found P not landed, so
/// after the version moved down to 2 it read the share maker's name of T at the head and lost it, though
/// P's landing states keep T. It now reads the kernel's landing (P400, P365).
#[test]
fn a_landing_is_read_at_the_lowest_first_report_naming_the_proposal() {
    let mut done = false;
    for salt in 0..24 {
        let mut g = obliging(&[2, 3], Some(3));
        let (a, other) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let t = id_of(&test_az(false));
        g.time += salt;
        let agent = g
            .share_listing(a, 3200, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let alpha = g.add(a, "ratchet.name", naming(&t, "alpha", &agent), &[agent]);
        let q = g.propose(other, &[("c", 1)], &[]);
        let yes_p = g.approve(other, p, &[p, alpha]);
        let e = g.pass_toward(other, &test_az(false), p, &[yes_p]);
        let yes_q = g.approve(a, q, &[q]);
        let r_q = g.land(a, q, &[("c", 1)], &[yes_q]);
        let r_p = g.land(other, p, &[("c", 1)], &[e]);
        if r_q >= r_p {
            continue;
        }
        let (block, _, _) = g.ledger.report_of(&r_p).unwrap();
        assert_eq!(g.ledger.report_of(&r_q).unwrap().0, block, "one block");
        if g.ledger.reach(&[r_p, r_q]).unwrap().status(&block) != "matched" {
            continue;
        }
        let made = vec![agent, p, alpha, q, yes_p, e, yes_q, r_q, r_p];
        let state = client_state(&g, &[2, 3], &made);
        let view = state.view().unwrap();
        let chain = state.chain(&view, "main").unwrap();
        assert_eq!(
            state.landing(&view, &chain, &p).map(|b| b.id),
            Some(block),
            "P landed in the block, as the kernel lands it"
        );
        assert_eq!(state.landing(&view, &chain, &q).map(|b| b.id), Some(block));
        let before = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(before.as_deref(), Some("alpha"));
        let text = g.text();
        let set: &[(&str, Option<Vec<u8>>)] = &[("kernel", Some(encode(&int(2))))];
        let down = g.change(a, &text, set, &[]);
        let ok = g.approve(a, down, &[down]);
        let (c, _) = g.carry(a, genesis, &text, down, set, &[ok, r_p, r_q]);
        let states = g.ledger.reach(&[c]).unwrap().judge(&p).unwrap().states;
        assert!(states.contains_key(&t), "the landing's states keep T");
        let mut all = made.clone();
        all.extend([down, ok, c]);
        let state = client_state(&g, &[2, 3], &all);
        let after = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(
            after.as_deref(),
            Some("alpha"),
            "P365: read where the states were made"
        );
        done = true;
        break;
    }
    assert!(done, "no salt put Q's report lowest");
}

/// A835 (R3-2b of K1's third round): the block's lowest valid report names no proposal, but its first pin,
/// under 3, doesn't reach it, so its only first report is the agent's, naming P; a charter block then moves
/// the version to 4, which this kernel lacks. P landed at its own report, under 3, so its share's list
/// binds where its states were made, and its maker's name of T stands. The client, reading the block's
/// lowest report, found no landing and read the head's version, 4, under which a list binds nothing (P400).
#[test]
fn a_landing_beside_a_lower_report_naming_nothing_keeps_its_version_past_a_lacking_one() {
    let mut done = false;
    for salt in 0..24 {
        let mut g = obliging(&[3, 4], Some(3));
        let (a, other) = (g.seat("a"), g.seat("b"));
        let genesis = g.ledger.genesis().id;
        let t = id_of(&test_az(false));
        g.time += salt;
        let agent = g
            .share_listing(a, 3300, false, Some(vec![test_az(false)]))
            .unwrap();
        let orderer = g.share_listing(a, 3301, false, None).unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let alpha = g.add(a, "ratchet.name", naming(&t, "alpha", &agent), &[agent]);
        let yes_p = g.approve(other, p, &[p, alpha]);
        let e = g.pass_toward(other, &test_az(false), p, &[yes_p]);
        let r_p = g.land(other, p, &[("c", 1)], &[e]);
        // Another key's report of the same block, naming nothing, that the pin below doesn't reach.
        let rx = g.land_on(orderer, "main", None, &[("c", 1)], &[]);
        if rx >= r_p {
            continue;
        }
        let (block, _, _) = g.ledger.report_of(&r_p).unwrap();
        assert_eq!(g.ledger.report_of(&rx).unwrap().0, block, "one block");
        let text = g.text();
        let (pin, text) = g.pinning(a, genesis, &text, None, block, &[r_p]);
        assert_eq!(g.ledger.reach(&[pin]).unwrap().status(&block), "matched");
        let set: Set = &[("kernel", Some(encode(&int(4))))];
        let up = g.change(a, &text, set, &[pin]);
        let ok = g.approve(a, up, &[up]);
        let (c, _) = g.pinning(a, pin, &text, Some((up, set)), block, &[ok, rx]);
        let all = vec![agent, orderer, p, alpha, yes_p, e, r_p, rx, pin, up, ok, c];
        let state = client_state(&g, &[3, 4], &all);
        let view = state.view().unwrap();
        assert_eq!(view.status(&block), "matched");
        assert_eq!(
            state.kernel_version_in(&view).unwrap(),
            4,
            "4 in force at the head"
        );
        assert!(
            !state.shares_bind_in(&view),
            "a share's list binds nothing at the head"
        );
        assert!(
            state.shares_bind_on(&view, &p),
            "P's list binds where its states were made, at its own report, under 3"
        );
        let named = state.name_of(&p, &t).map(|(n, _)| n);
        assert_eq!(named.as_deref(), Some("alpha"));
        done = true;
        break;
    }
    assert!(done, "no salt put the report naming nothing lowest");
}

/// A836: an `obligation` event binds a proposal only where its definition's region touches the change
/// (judging §2, P285), so one whose region misses it binds nothing and gets no name, as a share's list
/// doesn't; one that touches it is named (P366, P401).
#[test]
fn an_obligation_event_off_the_change_gives_no_name() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, other) = (g.seat("a"), g.seat("b"));
    let off = fields([
        (0, b("main")),
        (1, b("x")),
        (2, b("y")),
        (3, list(vec![b("test")])),
    ]);
    let (t, x) = (id_of(&test_az(false)), id_of(&off));
    let p = g.propose(other, &[("c", 1)], &[]);
    let mut made = vec![p];
    for (def, name) in [(test_az(false), "tango"), (off, "xray")] {
        let id = id_of(&def);
        let o = g.add(a, "obligation", fields([(0, p.value()), (1, def)]), &[p]);
        let n = g.add(a, "ratchet.name", naming(&id, name, &o), &[o]);
        made.extend([o, n]);
    }
    let states = g.view().judge(&p).unwrap().states;
    assert!(
        states.contains_key(&t) && !states.contains_key(&x),
        "X binds nothing"
    );
    let state = client_state(&g, &[1, 2, 3], &made);
    let names = state.names_on(&p);
    assert_eq!(names.get(&t).map(|(n, _)| n.as_str()), Some("tango"));
    assert!(
        !names.contains_key(&x),
        "no name for what binds nothing: {:?}",
        names.get(&x)
    );
}

/// A838 (R3-4 of K1's third round): check 1 reads a share's 4 against this ledger's genesis, before check 2
/// compares its `ledger`: a share listing T made on a ledger whose genesis lists 3 is `bytes` on one whose
/// genesis lists only 1 and 2, not `ledger`; on another ledger listing 3 it is `ledger` (formats §3, P403).
#[test]
fn a_share_listing_obligations_is_bytes_before_ledger_where_genesis_lists_no_3() {
    let mut v3 = obliging(&[1, 2, 3], Some(3));
    let a = v3.seat("a");
    let listing = v3
        .share_listing(a, 3400, false, Some(vec![test_az(false)]))
        .unwrap();
    let bare = v3.share_listing(a, 3401, false, None).unwrap();
    let wire = |id: &Digest| v3.ledger.wire(id).unwrap().to_vec();
    let mut old = obliging(&[1, 2], None);
    let mut other = obliging(&[2, 3], Some(3));
    assert_ne!(other.ledger.genesis().id, v3.ledger.genesis().id);
    assert_eq!(
        old.ledger.admit(&wire(&listing)),
        Err(Refused::NotAnEvent(Why::Bytes)),
        "check 1, before the ledger id"
    );
    assert_eq!(
        old.ledger.admit(&wire(&bare)),
        Err(Refused::NotAnEvent(Why::Ledger))
    );
    assert_eq!(
        other.ledger.admit(&wire(&listing)),
        Err(Refused::NotAnEvent(Why::Ledger))
    );
}

// ---- K1's fourth round: what a key's shares carry, which is newest, and which are live (P409 to P414)

impl Group {
    /// A share to a given key, as `share_to`, naming what its signer has seen, as a client's share names
    /// the frontier it holds, and ending after `max` events or never.
    fn share_seeing(
        &mut self,
        under: Digest,
        key: u64,
        max: Option<i64>,
        obligations: Option<Vec<Value>>,
        seen: &[Digest],
    ) -> Digest {
        let public = Signer::new(key).public();
        let body = match obligations {
            Some(list) => sim::share_obliging(&public, everything(), false, max, list),
            None => sim::share(&public, everything(), false, max),
        };
        let id = self.sign(under, "share", body, seen).unwrap();
        self.keys.insert(id, key);
        id
    }

    /// A revocation of a share by a grant above it, honoring nothing under it.
    fn revoke(&mut self, by: Digest, share: Digest, seen: &[Digest]) -> Digest {
        self.add(by, "unshare", sim::unshare(&share, &[]), seen)
    }
}

/// The share the client signs a key's work under, or why it signs none.
fn signs_under(g: &Group, made: &[Digest], key: u64) -> Result<Digest, String> {
    let state = client_state(g, &[1, 2, 3], made);
    client::sign::Me::find(&state, Box::new(PublicOnly(Signer::new(key).public())))
        .map(|me| me.grant)
        .map_err(|e| e.0)
}

/// R4-1 of K1's fourth round (A839): key K holds sub-share A under PA, which lists T, so A's path carries
/// T though A lists nothing of its own, and a newer share B from a seat, listing nothing. The client
/// compared own lists, signed K's work under B, the newest, and the proposal opened with no T. It now
/// compares what each share's path carries: B carries no T, which A, with events left, does. Where B was
/// made after holding A, naming it, B is newest and the client signs under neither, saying which is in the
/// way (P409, P412); where B names nothing of A's, both are newest, and it signs under A, which carries
/// every check B does, so the work is bound by T (P418). B is from A's own seat, a; from seat b, B named or
/// not, the key is split by seat, and where it speaks for a it signs under A, bound by T (P437, P439).
#[test]
fn a_newer_share_cant_shed_what_an_older_sub_shares_parent_lists() {
    for saw in [true, false] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 4100;
        let pa = g
            .share_listing(a, 4101, true, Some(vec![test_az(false)]))
            .unwrap();
        let sa = g.share_to(pa, key, 20, None);
        let under_a = g.propose(sa, &[("c", 1)], &[]);
        let seen = if saw { vec![under_a] } else { vec![] };
        let sb = g.share_seeing(b_, key, Some(20), None, &seen);
        let made = [pa, sa, under_a, sb];
        let split = signs_under(&g, &made, key);
        assert!(
            split
                .as_ref()
                .is_err_and(|e| e.contains("are under seats a and b")),
            "B from seat b, naming A: {saw}: {split:?}"
        );
        assert_eq!(signs_under_as(&g, &made, key, Some("a")), Ok(sa));
    }
    for saw in [true, false] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let t = id_of(&test_az(false));
        let key = 4100;
        // PA: a share to another key that may share, with no end, listing T.
        let pa = g
            .share_listing(a, 4101, true, Some(vec![test_az(false)]))
            .unwrap();
        // A: PA's holder shares on to K, listing nothing of its own; its path carries T.
        let sa = g.share_to(pa, key, 20, None);
        assert!(
            g.ledger
                .grant(&sa)
                .unwrap()
                .obligations
                .iter()
                .any(|o| o.id == t),
            "A's grant path carries T"
        );
        let under_a = g.propose(sa, &[("c", 1)], &[]);
        let j = g.ledger.reach(&[under_a]).unwrap().judge(&under_a).unwrap();
        assert!(j.states.contains_key(&t), "work under A is bound by T");
        // B: a seat's share to K, newer, listing nothing, made after holding A's work or not.
        let seen = if saw { vec![under_a] } else { vec![] };
        let sb = g.share_seeing(a, key, Some(20), None, &seen);
        let state = client_state(&g, &[1, 2, 3], &[pa, sa, under_a, sb]);
        let view = state.view().unwrap();
        let shares = state.key_shares(&view, &Signer::new(key).public());
        let ids: Vec<Digest> = shares.iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![sa, sb], "oldest first, by admission");
        assert!(shares[0].carries.contains(&t) && shares[1].carries.is_empty());
        let found = client::sign::Me::find(&state, Box::new(PublicOnly(Signer::new(key).public())));
        match found {
            Ok(me) => {
                // The kernel: the next proposal, under the share the client picked, must be bound by T.
                let p = g.propose(me.grant, &[("d", 1)], &[]);
                let yes = g.approve(b_, p, &[p]);
                let j = g.ledger.reach(&[yes]).unwrap().judge(&p).unwrap();
                if !saw && me.grant == sa && j.states.contains_key(&t) {
                    continue;
                }
                panic!(
                    "P399: a key's shares can't shed one another's checks, but the client signed K's work \
                 under {}, where it is open {} with {} state(s)",
                    client::hex::short(&me.grant),
                    j.open,
                    j.states.len()
                );
            }
            Err(e) => {
                let short = |d: &Digest| client::hex::short(d);
                assert!(
                    e.0.contains(&format!("holds share(s) {}", short(&sa)))
                        && e.0.contains(&format!("carrying check(s) {}", short(&t)))
                        && e.0.contains(&format!("newest live share, {}", short(&sb)))
                        && e.0.contains("P412")
                        && saw,
                    "{}",
                    e.0
                );
            }
        }
    }
}

/// R4-1b of K1's fourth round (A840): K's newest share B is a sub-share whose path carries T by its parent,
/// listing nothing of its own; an older seat share A lists T. B carries every check A does, so the client
/// signs under B. Comparing own lists, it refused to sign at all (P409).
#[test]
fn a_newest_sub_share_carrying_t_by_its_parent_is_signed_under() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let t = id_of(&test_az(false));
    let key = 4200;
    let older = g.share_to(a, key, 20, Some(vec![test_az(false)]));
    let pa = g
        .share_listing(a, 4201, true, Some(vec![test_az(false)]))
        .unwrap();
    let sb = g.share_to(pa, key, 20, None);
    assert!(
        g.ledger
            .grant(&sb)
            .unwrap()
            .obligations
            .iter()
            .any(|o| o.id == t),
        "B's path carries T"
    );
    assert_eq!(signs_under(&g, &[older, pa, sb], key), Ok(sb));
}

/// R4-2 of K1's fourth round (A841, A842): "newest" was the latest claimed time, which the signer chooses
/// and the kernel never reads, so a share claimed far ahead was a key's newest for good. (a) A share for
/// K claimed far ahead, listing none, then P357's remedy listing T, claimed behind it: the remedy names
/// what its signer held, so it is admitted after, and the client signs under it, and under a later share
/// too. (b) A holder of `may_share` makes K a one-event share claimed far ahead; K signs its one event
/// under it; a member's new share, made once the member holds that event, as a client's share names the
/// frontier it holds, is newer, and K signs under it. Both were refused for good (P410).
#[test]
fn a_share_claimed_far_ahead_is_newest_only_until_a_share_made_after_it() {
    // (a)
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let key = 4300;
    g.time = 10_000_000;
    let old = g.share_to(a, key, 20, None);
    g.time = 1_000;
    let remedy = g.share_to(a, key, 20, Some(vec![test_az(false)]));
    assert_eq!(signs_under(&g, &[old, remedy], key), Ok(remedy));
    let again = g.share_to(a, key, 20, Some(vec![test_az(false)]));
    let a_again = signs_under(&g, &[old, remedy, again], key);
    // (b)
    let mut h = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (h.seat("a"), h.seat("b"));
    let key = 4310;
    let own = h.share_to(a, key, 20, Some(vec![test_az(false)]));
    h.time = i64::MAX / 4;
    let far = h.share_to(b_, key, 1, Some(vec![test_az(false)]));
    h.time = 2_000;
    // Neither names the other, and both carry T, but they differ in their endings and whose voice they are:
    // neither, whatever either claims (P418, P425).
    let split = signs_under(&h, &[own, far], key).unwrap_err();
    assert!(
        split.contains(
            "carry the same checks but differ in their `max-events` endings and the seat"
        ) && split.contains("P425"),
        "both are K's newest: {split}"
    );
    let used = h.propose(far, &[("c", 1)], &[]);
    // The member's share, signed holding K's event: it names it, as the client's frontier does.
    let fresh = h.share_seeing(a, key, Some(20), Some(vec![test_az(false)]), &[used]);
    let b_found = signs_under(&h, &[own, far, used, fresh], key);
    assert!(
        a_again == Ok(again) && b_found == Ok(fresh),
        "a member's newer share should let K sign again: (a) {a_again:?} (b) {b_found:?}"
    );
}

/// A841 (clock skew, R4-2's (a) across two members): member b, whose clock runs far ahead, makes K's share
/// listing none; member a, whose clock is behind, then makes K a share listing T. Where a didn't hold b's,
/// neither names the other, where claimed time once made b's newest and refused K (A855, P418); and where a
/// did, a's names b's, which made a's the newest. Now a share supersedes only its own seat's shares by
/// naming them, so either way each is its seat's newest and K is split by seat, whatever either claims
/// (P437, P439), and so it stays beside a share a makes after holding both. Where K speaks for a, it signs
/// under a's newest, whatever the clocks, the one after the other where a made two; where it speaks for b,
/// under b's (P410, P412, P439).
#[test]
fn a_share_made_after_another_is_newer_whatever_their_clocks_claim() {
    let base = || {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        g.time = 50_000_000;
        let ahead = g.share_to(b_, 4320, 20, None);
        g.time = 1_000;
        (g, a, ahead)
    };
    let split = |r: Result<Digest, String>| {
        r.is_err_and(|e| {
            e.contains("the seat whose voice they are") && e.contains("`ratchet key seat")
        })
    };
    let (mut g, a, ahead) = base();
    let behind = g.share_seeing(a, 4320, Some(20), Some(vec![test_az(false)]), &[ahead]);
    assert!(
        split(signs_under(&g, &[ahead, behind], 4320)),
        "a's names b's: split"
    );
    assert_eq!(
        signs_under_as(&g, &[ahead, behind], 4320, Some("a")),
        Ok(behind)
    );
    assert_eq!(
        signs_under_as(&g, &[ahead, behind], 4320, Some("b")),
        Ok(ahead)
    );
    let (mut g, a, ahead) = base();
    let blind = g.share_seeing(a, 4320, Some(20), Some(vec![test_az(false)]), &[]);
    assert!(
        split(signs_under(&g, &[ahead, blind], 4320)),
        "beside: split"
    );
    let after = g.share_seeing(a, 4320, Some(20), Some(vec![test_az(false)]), &[ahead]);
    assert!(
        split(signs_under(&g, &[ahead, blind, after], 4320)),
        "after both: split"
    );
    assert_eq!(
        signs_under_as(&g, &[ahead, blind, after], 4320, Some("a")),
        Ok(after)
    );
}

/// A842 (griefing, R4-2's (b)): a holder of `may_share` makes K a one-event share claimed far ahead, and K
/// signs its one event under it. By claimed time it was K's newest, run out, and the client signed under
/// nothing for K, never falling back to K's own share, which has events left. Neither names the other, so
/// both are K's newest, and K signs under its own, the one with events left: claimed far ahead or not, the
/// far share stops nothing (A855, P418). So does a member's new share made without holding the far one,
/// and one made once the member holds them, which is K's newest (P410, P412).
#[test]
fn a_far_claimed_one_event_share_is_undone_by_a_members_share_made_after_it() {
    let mut h = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (h.seat("a"), h.seat("b"));
    let key = 4330;
    let own = h.share_to(a, key, 20, Some(vec![test_az(false)]));
    h.time = i64::MAX / 4;
    let far = h.share_to(b_, key, 1, None);
    h.time = 2_000;
    let used = h.propose(far, &[("c", 1)], &[]);
    assert_eq!(signs_under(&h, &[own, far, used], key), Ok(own));
    let blind = h.share_seeing(a, key, Some(20), Some(vec![test_az(false)]), &[]);
    assert_eq!(signs_under(&h, &[own, far, used, blind], key), Ok(blind));
    let synced = h.share_seeing(a, key, Some(20), Some(vec![test_az(false)]), &[used]);
    assert_eq!(
        signs_under(&h, &[own, far, used, blind, synced], key),
        Ok(synced)
    );
}

/// A843 (I3 of K1's fourth round): a cut share is neither signed under nor in the way. K's newest share,
/// revoked by its maker, is passed over and K signs under its older one; so is one whose block ending a
/// report at that height has passed, under which nothing more counts. Before, the client chose the cut
/// share, under which nothing it signed counted (P411).
#[test]
fn a_cut_or_ended_newest_share_is_passed_over() {
    let t = test_az(false);
    // Revoked.
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let key = 4340;
    let older = g.share_to(a, key, 20, Some(vec![t.clone()]));
    let newest = g.share_to(a, key, 20, Some(vec![t.clone()]));
    assert_eq!(signs_under(&g, &[older, newest], key), Ok(newest));
    let cut = g.revoke(a, newest, &[newest]);
    assert!(!g.view().live(&newest) && g.view().live(&older));
    assert_eq!(signs_under(&g, &[older, newest, cut], key), Ok(older));
    // Ended at a block: K's newest share ends at main's height 1, and a report at 1 passes it.
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let older = g.share_to(a, key, 20, Some(vec![t.clone()]));
    let public = Signer::new(key).public();
    let Value::Map(mut body) = sim::share_obliging(&public, everything(), false, None, vec![t])
    else {
        unreachable!("a share's body is a map")
    };
    assert!(body.insert(
        Value::Int(3),
        list(vec![list(vec![int(0), b("main"), int(1)])])
    ));
    let ending = g.sign(a, "share", Value::Map(body), &[]).unwrap();
    g.keys.insert(ending, key);
    assert_eq!(signs_under(&g, &[older, ending], key), Ok(ending));
    let report = g.land_on(a, "main", None, &[("c", 1)], &[ending]);
    assert!(!g.view().live(&ending), "ended");
    assert_eq!(signs_under(&g, &[older, ending, report], key), Ok(older));
    let late = g.propose(ending, &[("d", 1)], &[]);
    assert_ne!(
        g.view().level(&late),
        Some(kernel::Level::Full),
        "nothing signed under it counts"
    );
}

/// A844: each remedy the refusal names works. K holds T's share with events left and a newer share
/// carrying no T, made by another tool, so the client signs under neither. A member's new share carrying
/// T is K's newest and is signed under; or revoking T's share, the one in the way, leaves the newer one to
/// sign under; or revoking the newer one and giving its intent a key of its own leaves K under T's share
/// and the other key under its own (P412).
#[test]
fn each_remedy_for_a_key_whose_shares_shed_works() {
    let base = || {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let checked = g.share_to(a, 4350, 20, Some(vec![test_az(false)]));
        let free = g.share_to(a, 4350, 20, None);
        (g, a, checked, free)
    };
    let (g, _, checked, free) = base();
    let err = signs_under(&g, &[checked, free], 4350).unwrap_err();
    let short = |d: &Digest| client::hex::short(d);
    assert!(
        err.contains(&format!("holds share(s) {}", short(&checked)))
            && err.contains(&format!(
                "revokes {}, leaving {} to sign under",
                short(&checked),
                short(&free)
            ))
            && err.contains(&format!(
                "or revokes {} and gives its intent a key of its own",
                short(&free)
            ))
            && err.contains("carrying every check"),
        "{err}"
    );
    // A new share carrying T.
    let (mut g, a, checked, free) = base();
    let carrying = g.share_seeing(a, 4350, Some(20), Some(vec![test_az(false)]), &[free]);
    assert_eq!(
        signs_under(&g, &[checked, free, carrying], 4350),
        Ok(carrying)
    );
    // Revoking the share in the way.
    let (mut g, a, checked, free) = base();
    let cut = g.revoke(a, checked, &[free]);
    assert_eq!(signs_under(&g, &[checked, free, cut], 4350), Ok(free));
    // Revoking the newer one, and a key of its own for its intent.
    let (mut g, a, checked, free) = base();
    let cut = g.revoke(a, free, &[free]);
    let own = g.share_seeing(a, 4351, Some(20), None, &[cut]);
    let made = [checked, free, cut, own];
    assert_eq!(signs_under(&g, &made, 4350), Ok(checked));
    assert_eq!(signs_under(&g, &made, 4351), Ok(own));
}

/// A845 (the draft step, R4-1's other half): a share for K drafted by a seat listing nothing would carry
/// nothing, beside K's sub-share whose path carries T: it is refused, as the client's draft step reads
/// what each carries. Drafted carrying T it isn't; nor once the share in the way is revoked (P413).
#[test]
fn a_share_draft_is_read_against_what_the_keys_shares_carry() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let t = id_of(&test_az(false));
    let key = 4360;
    let pa = g
        .share_listing(a, 4361, true, Some(vec![test_az(false)]))
        .unwrap();
    let sa = g.share_to(pa, key, 20, None);
    let state = client_state(&g, &[1, 2, 3], &[pa, sa]);
    let view = state.view().unwrap();
    let public = Signer::new(key).public();
    // The draft's path: the signer's, a seat's carrying nothing, and the draft's own list.
    let bare = state.carries(&a);
    assert!(bare.is_empty());
    let beside = state.beside(&view, &public, &bare, &state.seat_named("a").unwrap());
    let blocks: Vec<(Digest, Vec<Digest>)> = beside
        .blocks
        .iter()
        .map(|(s, m)| (s.id, m.iter().copied().collect()))
        .collect();
    assert_eq!(
        blocks,
        vec![(sa, vec![t])],
        "A, with events left, carries T"
    );
    let with_t: std::collections::BTreeSet<Digest> = [t].into_iter().collect();
    assert!(
        state
            .beside(&view, &public, &with_t, &state.seat_named("a").unwrap())
            .blocks
            .is_empty()
    );
    let cut = g.revoke(pa, sa, &[sa]);
    let state = client_state(&g, &[1, 2, 3], &[pa, sa, cut]);
    let view = state.view().unwrap();
    assert!(
        state
            .beside(&view, &public, &bare, &state.seat_named("a").unwrap())
            .blocks
            .is_empty(),
        "A is cut"
    );
}

/// A846 (I2 of K1's fourth round): K's share for one intent, carrying T, has run out; a share for another
/// intent carrying none is drafted. Nothing is in the way, so it is signed, but the draft step says the
/// newest share ran out carrying T, which K's work from now on carries none of; and the summary of a
/// proposal under the new share names the old one as the share before it, run out, carrying T, which the
/// flow says on a member's sync (P413, P414).
#[test]
fn a_share_after_one_run_out_says_what_the_keys_work_no_longer_carries() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let t = id_of(&test_az(false));
    let key = 4370;
    let first = g.share_to(a, key, 1, Some(vec![test_az(false)]));
    let done = g.propose(first, &[("c", 1)], &[]);
    let state = client_state(&g, &[1, 2, 3], &[first, done]);
    let view = state.view().unwrap();
    let public = Signer::new(key).public();
    let beside = state.beside(
        &view,
        &public,
        &Default::default(),
        &state.seat_named("a").unwrap(),
    );
    assert!(beside.blocks.is_empty() && beside.stays.is_empty());
    let [(ran, missing)] = <[_; 1]>::try_from(beside.gone).expect("the newest ran out carrying T");
    assert!(ran.live, "run out, not cut");
    assert_eq!(
        (ran.id, missing.into_iter().collect::<Vec<_>>()),
        (first, vec![t])
    );
    assert!(
        !state.key_choice(&view, &public).stuck(),
        "run out alone is done, not stuck"
    );
    let next = g.share_seeing(a, key, Some(20), None, &[done]);
    let p = g.propose(next, &[("d", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let state = client_state(&g, &[1, 2, 3], &[first, done, next, p, yes]);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
    let others: Vec<(Digest, bool, bool, Vec<Digest>)> = s
        .key_shares
        .iter()
        .map(|o| (o.id, o.left, o.newer, o.sheds.iter().copied().collect()))
        .collect();
    assert_eq!(others, vec![(first, false, false, vec![t])]);
}

/// A847 (I4 of K1's fourth round): a key is stuck where the client signs nothing for it though one of its
/// live shares has events left: its newest has run out beside an older one with events left, or another
/// with events left carries a check the newest doesn't. One whose shares have all run out isn't (P414).
#[test]
fn a_key_is_stuck_only_where_a_live_share_has_events_left() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let key = 4380;
    let public = Signer::new(key).public();
    let older = g.share_to(a, key, 20, None);
    let newest = g.share_to(a, key, 1, Some(vec![test_az(false)]));
    let used = g.propose(newest, &[("c", 1)], &[]);
    let state = client_state(&g, &[1, 2, 3], &[older, newest, used]);
    let view = state.view().unwrap();
    let choice = state.key_choice(&view, &public);
    assert!(choice.stuck());
    let said = choice.refusal("agent key K").unwrap();
    assert!(
        said.starts_with("agent key K holds no seat")
            && said.contains(&client::hex::short(&older))
            && said.contains("stay unused"),
        "{said}"
    );
    assert_eq!(state.share_keys(), vec![public]);
    // Every share run out: done.
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let only = g.share_to(a, key, 1, None);
    let used = g.propose(only, &[("c", 1)], &[]);
    let state = client_state(&g, &[1, 2, 3], &[only, used]);
    let view = state.view().unwrap();
    assert!(!state.key_choice(&view, &public).stuck());
}

// ---- K1's fourth round: where `prove` anchors a landed decision (P416)

impl Group {
    /// A report of a block at height 1 on main, from the empty manifest, carrying out a proposal, with the
    /// revision an outside system calls it, which is part of the block's id.
    fn land_named(
        &mut self,
        by: Digest,
        p: Digest,
        set: &[(&str, u8)],
        seen: &[Digest],
        outside: &str,
    ) -> Digest {
        let genesis = self.ledger.genesis().id;
        let rows = set
            .iter()
            .map(|(n, v)| list(vec![b(n), Value::Null, Digest::of(ENTRY, &[*v]).value()]))
            .collect();
        let root = made(set).root(Root::Full);
        let body = fields([
            (0, b("main")),
            (1, int(1)),
            (2, genesis.value()),
            (3, list(rows)),
            (4, root.value()),
            (5, Value::Bytes(outside.as_bytes().to_vec())),
            (6, p.value()),
        ]);
        self.add(by, "block", body, seen)
    }
}

/// A834's world, with or without Q's report having seen P and its evidence: an agent's P and a member's Q of
/// the same change, one block, Q's report the lower and P's a higher first report, matched. The events, P,
/// P's report, Q's report and the block, or none where no salt puts Q's report lowest.
fn landed_beside_q(q_saw_p: bool) -> Option<(Group, Vec<Digest>, Digest, Digest, Digest, Digest)> {
    for salt in 0..48 {
        let mut g = obliging(&[2, 3], Some(3));
        let (a, other) = (g.seat("a"), g.seat("b"));
        g.time += salt;
        let agent = g
            .share_listing(a, 3200, false, Some(vec![test_az(false)]))
            .unwrap();
        let p = g.propose(agent, &[("c", 1)], &[]);
        let q = g.propose(other, &[("c", 1)], &[]);
        let yes_p = g.approve(other, p, &[p]);
        let e = g.pass_toward(other, &test_az(false), p, &[yes_p]);
        let (yes_q, r_q) = if q_saw_p {
            let yes_q = g.approve(a, q, &[q, e]);
            (
                yes_q,
                g.land_named(a, q, &[("c", 1)], &[yes_q, e], "rev-c1"),
            )
        } else {
            let yes_q = g.approve(a, q, &[q]);
            (yes_q, g.land_named(a, q, &[("c", 1)], &[yes_q], "rev-c1"))
        };
        let r_p = g.land_named(other, p, &[("c", 1)], &[e], "rev-c1");
        if r_q >= r_p {
            continue;
        }
        let (block, _, _) = g.ledger.report_of(&r_p).unwrap();
        assert_eq!(g.ledger.report_of(&r_q).unwrap().0, block, "one block");
        if g.ledger.reach(&[r_p, r_q]).unwrap().status(&block) != "matched" {
            continue;
        }
        let made = vec![agent, p, q, yes_p, e, yes_q, r_q, r_p];
        return Some((g, made, p, r_p, r_q, block));
    }
    None
}

/// R4-3 of K1's fourth round (A848): in A834's world, with no charter block pinning the block, `ratchet
/// prove` anchored P's landed decision at the block's lowest report, which names Q and doesn't reach P, so
/// no proof could be made. It now anchors at the kernel's landing, P's own report (P416).
#[test]
fn prove_anchors_a_landed_decision_at_its_landing_report() {
    use kernel::proof::{self, Question};
    let (g, made, p, r_p, r_q, _) = landed_beside_q(false).expect("no salt put Q's report lowest");
    let state = client_state(&g, &[2, 3], &made);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let b = state.landing(&view, &chain, &p).expect("P landed (P400)");
    assert_eq!(b.event, r_q, "the block's lowest report names Q");
    let anchor = state.landed_anchor(&view, &chain, &p);
    assert_eq!(
        anchor,
        Some(r_p),
        "the kernel's landing, {:?}",
        view.landed(&p)
    );
    let made = proof::prove(&g.ledger, &[r_p], &Question::Decision(p), &[]);
    assert!(made.is_ok(), "`ratchet prove` of a landed P: {made:?}");
}

/// R4-3b of K1's fourth round (A848): as R4-3, but Q's report has seen P and its evidence, so the old anchor
/// reached P, and the proof answered P's decision as Q's report reads it, standing and closed, where the
/// head reads it landed and open. From P's landing report the proof answers as the head does (P416).
#[test]
fn prove_from_the_landing_answers_a_landed_decision_as_the_head_does() {
    use kernel::proof::{self, Question};
    let (g, made, p, r_p, r_q, _) = landed_beside_q(true).expect("no salt put Q's report lowest");
    let state = client_state(&g, &[2, 3], &made);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let anchor = state.landed_anchor(&view, &chain, &p).expect("P landed");
    assert_eq!(anchor, r_p);
    let head = proof::answer(&view, &Question::Decision(p)).unwrap();
    let at = proof::answer(&g.ledger.reach(&[anchor]).unwrap(), &Question::Decision(p)).unwrap();
    let at_q = proof::answer(&g.ledger.reach(&[r_q]).unwrap(), &Question::Decision(p)).unwrap();
    assert_ne!(at_q.said, head.said, "Q's report reads P otherwise");
    assert!(proof::prove(&g.ledger, &[anchor], &Question::Decision(p), &[]).is_ok());
    assert_eq!(
        at.said, head.said,
        "`ratchet prove` proves P's decision as the head reads it"
    );
}

/// A860 (P416, "at or above", P422): in A834's world, a report puts a block above P's, and a charter block
/// pins main at that block, not at P's. A pin fixes its block and every block below, so the first pin at or
/// above P's landing block is where `ratchet prove` anchors P's landed decision: a proof is made from it,
/// and answers as the head does, as one from P's landing report does.
#[test]
fn prove_anchors_a_landed_decision_at_a_pin_above_its_block() {
    use kernel::proof::{self, Question};
    let (mut g, events, p, r_p, _, block) =
        landed_beside_q(false).expect("no salt put Q's report lowest");
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let text = g.text();
    // Main's second block, on P's, a report naming no proposal.
    let two = made(&[("c", 1), ("d", 1)]).root(Root::Full);
    let row = list(vec![b("d"), Value::Null, Digest::of(ENTRY, &[1]).value()]);
    let body = fields([
        (0, b("main")),
        (1, int(2)),
        (2, block.value()),
        (3, list(vec![row])),
        (4, two.value()),
        (5, Value::Null),
        (6, Value::Null),
    ]);
    let r_next = g.add(b_, "block", body, &[r_p]);
    let above = g.ledger.report_of(&r_next).expect("a block above P's").0;
    assert_ne!(above, block);
    let state = client_state(&g, &[2, 3], &[events.clone(), vec![r_next]].concat());
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    assert_eq!(
        state.landed_anchor(&view, &chain, &p),
        Some(r_p),
        "no pin yet: the landing report"
    );
    let (pin, _) = g.pinning(a, genesis, &text, None, above, &[r_next]);
    let state = client_state(&g, &[2, 3], &[events, vec![r_next, pin]].concat());
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let anchor = state.landed_anchor(&view, &chain, &p);
    assert_eq!(anchor, Some(pin), "the first pin at or above P's block");
    let head = proof::answer(&view, &Question::Decision(p)).unwrap();
    let at = proof::answer(&g.ledger.reach(&[pin]).unwrap(), &Question::Decision(p)).unwrap();
    assert!(proof::prove(&g.ledger, &[pin], &Question::Decision(p), &[]).is_ok());
    assert_eq!(at.said, head.said, "proved as the head reads it");
}

/// A848: the summary's landed revision is read off P's landing report, not the block's lowest report, which
/// names Q. A block's id covers the revision an outside system calls it, so every report of one block names
/// the same one: the value shown is the same either way, and is read where the landing is (P416).
#[test]
fn a_summarys_landed_revision_is_its_landing_reports() {
    let (g, made, p, r_p, r_q, block) =
        landed_beside_q(false).expect("no salt put Q's report lowest");
    let state = client_state(&g, &[2, 3], &made);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let (info, report, revision) = state.landed(&view, &chain, &p).expect("P landed");
    assert_eq!((info.id, info.event, report), (block, r_q, r_p));
    assert_eq!(revision.as_deref(), Some("rev-c1"));
    let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
    assert_eq!(s.landed, Some((block, Some("rev-c1".to_string()))));
    assert_eq!(s.json()["landed"]["revision"], "rev-c1");
}

/// A849 (B5 of K1's fourth round): "the signer's grant may share" is the kernel's test, not the flag alone.
/// A share whose may-share flag is set but which ends after some events may not share further (formats §4):
/// a share it makes isn't covered, and the grant it makes isn't sound. The client read the flag alone, so
/// its share draft step let such a signer draft a share that would cover nothing; it now reads the kernel's
/// test, and so refuses it as it refuses a seat that may not share (P415).
#[test]
fn a_share_ending_after_some_events_may_not_share_whatever_its_flag() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let flagged = |key: u64, max: Option<i64>| {
        sim::share(&Signer::new(key).public(), everything(), true, max)
    };
    let ending = g.sign(a, "share", flagged(4400, Some(5)), &[]).unwrap();
    g.keys.insert(ending, 4400);
    let open = g.sign(a, "share", flagged(4401, None), &[]).unwrap();
    g.keys.insert(open, 4401);
    // The kernel: what the ending share makes covers nothing; what the open one makes is sound.
    let below = g.share_listing(ending, 4402, false, None).unwrap();
    let fine = g.share_listing(open, 4403, false, None).unwrap();
    assert!(!g.ledger.grant(&below).unwrap().sound);
    assert!(g.ledger.grant(&fine).unwrap().sound);
    assert!(!g.ledger.may_make_shares(&ending) && g.ledger.may_make_shares(&open));
    let state = client_state(&g, &[1, 2, 3], &[ending, open, below, fine]);
    let me = |key: u64| {
        client::sign::Me::find(&state, Box::new(PublicOnly(Signer::new(key).public()))).unwrap()
    };
    let (e, o) = (me(4400), me(4401));
    assert_eq!((e.grant, o.grant), (ending, open));
    assert!(!e.may_share, "its flag is set, but it ends after 5 events");
    assert!(o.may_share);
}

// ---- K1's fifth round: the order of a key's shares, the 64 cap, a stuck key's remedy, and an ended share

/// A member's key, signing through the real client (`client::sign::Signer`), so what it names is what the
/// client names, through the 64 cap as the client keeps it.
struct SimKey(u64);

impl client::keys::KeyHolder for SimKey {
    fn name(&self) -> &str {
        "member"
    }
    fn public(&self) -> client::Result<kernel::PublicKey> {
        Ok(Signer::new(self.0).public())
    }
    fn sign_event(&self, body: &[u8]) -> client::Result<kernel::Signature> {
        Ok(Signer::new(self.0).sign(body))
    }
    fn sign_for(&self, _: &str, _: &[u8]) -> client::Result<kernel::Signature> {
        unimplemented!()
    }
    fn held(&self) -> String {
        "here".into()
    }
}

/// Seat `seat_key`'s client, holding `made`, signs one event of `kind` with `body`, naming what the client
/// names; the event is admitted to the group's ledger. Its id, and what it named.
fn client_signs(
    g: &mut Group,
    made: &[Digest],
    seat: Digest,
    seat_key: u64,
    kind: &str,
    body: Value,
) -> Result<(Digest, Vec<Digest>), String> {
    let state = client_state(g, &[1, 2, 3], made);
    let me = client::sign::Me::find(&state, Box::new(SimKey(seat_key))).unwrap();
    assert_eq!(me.grant, seat);
    let mut signer = client::sign::Signer::new(&state, &me).unwrap();
    let id = signer.sign(kind, body, &[]).map_err(|e| e.0)?;
    let wire = signer.made[0].1.clone();
    drop(signer);
    let admitted = g.ledger.admit(&wire).unwrap();
    assert_eq!(admitted, id);
    let e = g.ledger.event(&id).unwrap().clone();
    g.tips.insert(seat, (e.seq as i64, id));
    Ok((id, e.seen.clone()))
}

/// A850 (R5-1 of K1's fifth round, ported): the client named at most 64 frontier events, keeping the highest
/// claimed. A griefer holding seat b floods the frontier with 128 tips (shares to throwaway keys, each
/// signing a proposal), then makes K a share G listing nothing, claimed far behind, as b's last event.
/// Member a's remedy H, signed by the real client after a sync, dropped G from what it named, so H wasn't
/// after G, and K stayed stuck through two remedies; draft 5 named every live share of the key through the
/// cap, so each remedy named G and was K's newest. G, from another seat, splits K whatever either claims
/// (P437), and now no share of a's supersedes it by naming it, so a's remedies leave K split, whatever they
/// name, until b revokes G; where K speaks for a, it signs under each of a's remedies, the newest of a's,
/// and G never takes it (P418, P419, P437, P439).
#[test]
fn a_remedy_made_after_a_sync_names_a_far_behind_share_past_64_tips() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 5100;
    let t = test_az(false);
    let s1 = g.share_to(a, key, 20, Some(vec![t.clone()]));
    let mut made = vec![s1];
    for i in 0..128u64 {
        let s = g.share_to(b_, 6000 + i, 5, None);
        let p = g.propose(s, &[("x", 1)], &[]);
        made.extend([s, p]);
    }
    g.time = -10_000_000_000;
    let griefer = g.share_seeing(b_, key, None, None, &[]);
    g.time = 100_000;
    made.push(griefer);
    let before = signs_under(&g, &made, key);
    let body = || {
        sim::share_obliging(
            &Signer::new(key).public(),
            everything(),
            false,
            Some(20),
            vec![test_az(false)],
        )
    };
    let mut outcomes = Vec::new();
    for attempt in 1..=3 {
        let (h, seen) = client_signs(&mut g, &made, a, 100, "share", body()).unwrap();
        made.push(h);
        let found = signs_under(&g, &made, key);
        let speaks = signs_under_as(&g, &made, key, Some("a"));
        eprintln!(
            "remedy {attempt}: names {} event(s), G among them: {}; K signs under it: {}, speaking for a: {}",
            seen.len(),
            seen.contains(&griefer),
            found == Ok(h),
            speaks == Ok(h)
        );
        outcomes.push((
            found.is_err_and(|e| e.contains("`ratchet key seat")),
            speaks == Ok(h),
        ));
    }
    let before = before.unwrap_err();
    assert!(
        before.contains("the seat whose voice they are")
            && before.contains(&client::hex::short(&s1)),
        "G beside s1 under another seat splits K: {before}"
    );
    assert_eq!(
        outcomes,
        vec![(true, true); 3],
        "each remedy leaves K split, unless it speaks for a, and then K signs under it"
    );
    made.push(g.revoke(b_, griefer, &[]));
    assert!(signs_under(&g, &made, key).is_ok(), "b revokes G");
}

/// A851 (R5-3 of K1's fifth round, ported): two shares of K, neither naming the other: a's H listing T,
/// and the griefer b's G listing nothing, claimed behind an event it names, so a load's passes put it after
/// H and the client took G as K's newest and refused K. Claimed time, which the signer chooses, no longer
/// decides: whichever is claimed first, K is split the same way, naming H and G, as they are under two
/// seats (P418, P437).
#[test]
fn a_concurrent_share_claimed_behind_never_wins_the_tie() {
    for (h_at, g_at) in [(1_999_999, 9), (9, 1_999_999)] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 5200;
        let s0 = g.share_to(a, key, 20, Some(vec![test_az(false)]));
        g.time = 999_999;
        let x = g.propose(a, &[("c", 1)], &[]);
        g.time = h_at;
        let h = g.share_seeing(a, key, Some(20), Some(vec![test_az(false)]), &[]);
        g.time = g_at;
        let grief = g.share_seeing(b_, key, Some(20), None, &[x]);
        let found = signs_under(&g, &[s0, x, h, grief], key);
        let short = client::hex::short;
        assert!(
            found
                .as_ref()
                .is_err_and(|e| e.contains("the seat whose voice they are")
                    && e.contains(&format!(
                        "newest live shares, {}, {}",
                        short(&h.min(grief)),
                        short(&h.max(grief))
                    ))),
            "H claimed {h_at}, G claimed {g_at}: {found:?}"
        );
    }
}

/// A855: K's newest shares are those no other of K's live shares names. Of several, none naming another,
/// the client signs under the one with events left carrying every check the others carry: under one seat, a's
/// share listing T beside one listing T and R through a's `may_share` share, made apart, is passed over for
/// it, and under two, a's and b's, K is split by seat (P437); of two carrying the same, made by two
/// members, neither, since the one signed under decides whose voice the work is (P425); beside a share that
/// has run out carrying less, the one with events left; beside one run out carrying R, which it lacks,
/// neither, refused as run out (P425); and where every one has run out, it is the lower id that has, and
/// nothing is signed. Where none carries the others' checks, a's listing T and b's listing R, it signs under
/// none, naming each and what it lacks (P418).
#[test]
fn of_several_newest_shares_the_one_carrying_every_other_check_is_signed_under() {
    let (t, r) = (test_az(false), review_b());
    let world = |a_list: Vec<Value>, b_list: Vec<Value>, a_max: i64, b_max: i64| {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 5500;
        let sa = g.share_to(a, key, a_max, Some(a_list));
        let sb = g.share_to(b_, key, b_max, Some(b_list));
        let mut made = vec![sa, sb];
        for (share, max) in [(sa, a_max), (sb, b_max)] {
            if max == 1 {
                made.push(g.propose(share, &[("c", 1)], &[]));
            }
        }
        let found = signs_under(&g, &made, key);
        (found, sa, sb)
    };
    let (found, sa, sb) = world(vec![t.clone()], vec![t.clone(), r.clone()], 20, 20);
    let err = found.unwrap_err();
    assert!(
        err.contains("differ in the seat whose voice they are")
            && err.contains(&format!("{} lacks", client::hex::short(&sa)))
            && !err.contains(&format!("{} lacks", client::hex::short(&sb))),
        "b's carries every check a's does, under another seat: split (P437): {err}"
    );
    // Under one seat, a's own and through a's `may_share` share M, the one carrying every check (P418).
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let m = g.share_listing(a, 5501, true, None).unwrap();
    let sa = g.share_to(a, 5500, 20, Some(vec![t.clone()]));
    let sm = g.share_seeing(m, 5500, Some(20), Some(vec![t.clone(), r.clone()]), &[]);
    assert_eq!(
        signs_under(&g, &[m, sa, sm], 5500),
        Ok(sm),
        "M's carries every check a's does"
    );
    // The same checks, made by two members: whichever is signed under decides whose voice the work is, so
    // neither (P425).
    let (found, _, _) = world(vec![t.clone()], vec![t.clone()], 20, 20);
    let err = found.unwrap_err();
    assert!(
        err.contains("differ in the seat whose voice they are"),
        "{err}"
    );
    // a's has run out carrying R, which b's, with events left, doesn't: run out, never b's (P425).
    let (found, sa, _) = world(vec![t.clone(), r.clone()], vec![t.clone()], 1, 20);
    let err = found.unwrap_err();
    assert!(
        err.contains(&format!(
            "newest live share, {}, has no events left",
            client::hex::short(&sa)
        )),
        "{err}"
    );
    let (found, _, sb) = world(vec![t.clone()], vec![t.clone(), r.clone()], 1, 20);
    assert_eq!(
        found,
        Ok(sb),
        "a's has run out carrying less: b's, with events left"
    );
    let (found, sa, sb) = world(vec![t.clone()], vec![t.clone()], 1, 1);
    let err = found.unwrap_err();
    let low = client::hex::short(&sa.min(sb));
    assert!(
        err.contains(&format!("newest live share, {low}, has no events left")),
        "{err}"
    );
    let (found, sa, sb) = world(vec![t.clone()], vec![r.clone()], 20, 20);
    let err = found.unwrap_err();
    let short = |d: &Digest| client::hex::short(d);
    assert!(
        err.contains("are under seats a and b")
            && err.contains(&format!("{} lacks {}", short(&sa), short(&id_of(&r))))
            && err.contains(&format!("{} lacks {}", short(&sb), short(&id_of(&t))))
            && err.contains("P418"),
        "{err}"
    );
}

/// A856: claimed time, which each signer chooses, never decides which share K signs under. The same three
/// shares, a's listing T, b's listing T and R, made apart from a's, and a's second listing T, after its
/// first, are signed at claimed times from far behind to far ahead in every order; K is refused each time,
/// for b's and a's second, under two seats (P437), where it signed under b's. With b's listing R alone, K is
/// refused each time, for the same two shares (P418).
#[test]
fn no_claimed_time_chooses_a_keys_share() {
    let (t, r) = (test_az(false), review_b());
    let times = [-10_000_000_000, 0, 7, 1_000_000_000_000, i64::MAX / 4];
    let mut seen = std::collections::BTreeSet::new();
    for (n, at) in [
        [0, 1, 2],
        [2, 1, 0],
        [1, 2, 0],
        [4, 0, 3],
        [0, 4, 4],
        [3, 3, 3],
    ]
    .iter()
    .enumerate()
    {
        for b_list in [vec![t.clone(), r.clone()], vec![r.clone()]] {
            let mut g = obliging(&[1, 2, 3], Some(3));
            let (a, b_) = (g.seat("a"), g.seat("b"));
            let key = 5600;
            g.time = times[at[0]];
            let first = g.share_to(a, key, 20, Some(vec![t.clone()]));
            g.time = times[at[1]];
            let other = g.share_to(b_, key, 20, Some(b_list.clone()));
            g.time = times[at[2]];
            let second = g.share_to(a, key, 20, Some(vec![t.clone()]));
            let found = signs_under(&g, &[first, other, second], key);
            let role = match &found {
                Ok(d) if *d == other => "b's".to_string(),
                Ok(d) => format!("another, {}", client::hex::short(d)),
                Err(e) => {
                    let names_both = e.contains(&client::hex::short(&other))
                        && e.contains(&client::hex::short(&second))
                        && !e.contains(&client::hex::short(&first));
                    format!("refused, naming b's and a's second: {names_both}")
                }
            };
            seen.insert((b_list.len(), role.clone()));
            eprintln!("schedule {n}, b lists {}: {role}", b_list.len());
        }
    }
    let want: std::collections::BTreeSet<(usize, String)> = [
        (2, "refused, naming b's and a's second: true".to_string()),
        (1, "refused, naming b's and a's second: true".to_string()),
    ]
    .into_iter()
    .collect();
    assert_eq!(seen, want);
}

/// A857 (the 64 cap, P419): a share the client signs names every live share of its key under its seat, kept
/// through `seen`'s cap. A griefer floods 128 tips and makes K a share G listing R, claimed far behind,
/// beside K's share listing T, so K is refused. A member's share listing both, signed after a sync, named G
/// and freed K, where before it kept the 64 highest claimed and dropped G; now a share supersedes only its
/// own seat's by naming them, so K stays split by seat, and where K speaks for a it signs under a's new
/// share (P439). Where K's live shares under the signer's seat alone are more than 64, the newest of them
/// are named, which name the rest; where the newest alone are more than 64, the share isn't signed, and the
/// refusal says why.
#[test]
fn a_share_names_its_keys_live_shares_through_the_cap() {
    let (t, r) = (test_az(false), review_b());
    let both = |key: u64| {
        sim::share_obliging(
            &Signer::new(key).public(),
            everything(),
            false,
            Some(20),
            vec![test_az(false), review_b()],
        )
    };
    // The flood, and G listing R.
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 5700;
    let s1 = g.share_to(a, key, 20, Some(vec![t.clone()]));
    let mut made = vec![s1];
    for i in 0..128u64 {
        let s = g.share_to(b_, 8000 + i, 5, None);
        let p = g.propose(s, &[("x", 1)], &[]);
        made.extend([s, p]);
    }
    g.time = -10_000_000_000;
    let griefer = g.share_seeing(b_, key, None, Some(vec![r.clone()]), &[]);
    g.time = 100_000;
    made.push(griefer);
    assert!(
        signs_under(&g, &made, key).is_err(),
        "K is refused beside G"
    );
    let (h, seen) = client_signs(&mut g, &made, a, 100, "share", both(key)).unwrap();
    made.push(h);
    // G is another seat's, which a's share supersedes by naming nothing, so it needn't name it (P439).
    assert!(
        seen.len() == 64 && !seen.contains(&griefer),
        "{} named",
        seen.len()
    );
    assert!(
        signs_under(&g, &made, key).is_err(),
        "G, under b, still splits K"
    );
    assert_eq!(signs_under_as(&g, &made, key, Some("a")), Ok(h));
    // Seventy live shares of K on the chain of a's sub-share M: past the cap, the newest is named, and names
    // the rest.
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let key = 5710;
    let m = g.share_listing(a, 5711, true, None).unwrap();
    let mut chain: Vec<Digest> = vec![m];
    chain.extend((0..70).map(|_| g.share_to(m, key, 20, Some(vec![t.clone()]))));
    let last = *chain.last().unwrap();
    let (h, seen) = client_signs(&mut g, &chain, a, 100, "share", both(key)).unwrap();
    assert!(
        seen.contains(&last) && seen.len() <= 64,
        "{} named",
        seen.len()
    );
    let mut made = chain.clone();
    made.push(h);
    assert_eq!(signs_under(&g, &made, key), Ok(h));
    // Sixty-five live shares of K under seat b, none naming another, each under its own parent: b's share is
    // refused, and a's, which supersedes none of them, is signed.
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 5720;
    let mut made = Vec::new();
    for i in 0..65u64 {
        let parent = g.share_listing(b_, 9000 + i, true, None).unwrap();
        let s = g.share_to(parent, key, 20, None);
        made.extend([parent, s]);
    }
    let _ = a;
    assert!(seat_a_signs(&g, &made, "share", both(key)).is_ok());
    let err = client_signs(&mut g, &made, b_, 101, "share", both(key)).unwrap_err();
    assert!(
        err.contains("65 live shares made beside one another") && err.contains("P419"),
        "{err}"
    );
}

/// A852 (R5-2 of K1's fifth round, ported): members a and b make K ready for two intents at once, each
/// with checks, neither having seen the other's share. K is refused: neither newest share carries the
/// other's checks. Readying either again was refused (P413), and the refusal's first remedy, a share
/// carrying both, is one no command of this client makes; revoking was another tool's. The refusal then
/// named `ratchet unshare` first; under two seats, it now names the key's seat setting first, then each
/// seat revoking its own with `ratchet unshare`, a share of one seat superseding none of the other's
/// (P439). Once b revokes its share, K signs under a's, and readying a's intent again isn't refused (P420).
#[test]
fn two_intents_readied_at_once_are_freed_by_revoking_one() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 5300;
    let (t1, t2) = (test_az(false), review_b());
    let s1 = g.share_to(a, key, 20, Some(vec![t1.clone()]));
    let s2 = g.share_to(b_, key, 20, Some(vec![t2.clone()]));
    let err = signs_under(&g, &[s1, s2], key).unwrap_err();
    // The remedies named: the seat setting, then the seats revoking theirs.
    let first = err
        .split_once("`ratchet key seat")
        .map(|(_, r)| r.to_string())
        .unwrap_or_default();
    let cut = g.revoke(b_, s2, &[s2]);
    let made = [s1, s2, cut];
    let freed = signs_under(&g, &made, key);
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    let public = Signer::new(key).public();
    let again: std::collections::BTreeSet<Digest> = [id_of(&t1)].into_iter().collect();
    let blocks = state
        .beside(&view, &public, &again, &state.seat_named("a").unwrap())
        .blocks
        .len();
    assert!(
        first.contains("ratchet unshare") && freed == Ok(s1) && blocks == 0,
        "the refusal names `ratchet unshare` first: {err}\nafter b revokes its share: {freed:?}, {blocks} in the way"
    );
}

/// A858 (P420): the client's `unshare` is refused exactly where the kernel would admit one and end nothing:
/// by a grant not above the share (another seat, the share itself, a share below), and of an event that
/// isn't a share. Where it is signed, by the seat that made the share or a share between, the kernel cuts
/// the share and everything below it, and the work signed under it before stands, honored, while what is
/// signed under it after counts for nothing.
#[test]
fn the_clients_unshare_is_refused_exactly_where_the_kernel_would_end_nothing() {
    let world = || {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let parent = g.share_listing(a, 5810, true, None).unwrap();
        let share = g.share_to(parent, 5800, 20, Some(vec![test_az(false)]));
        let work = g.propose(share, &[("c", 1)], &[]);
        let other = g.propose(a, &[("d", 1)], &[]);
        (g, parent, share, work, other)
    };
    let (g, parent, share, _, other) = world();
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let cases = [
        ("the seat that made its parent", a, share, true),
        ("its parent", parent, share, true),
        ("the seat, of the parent", a, parent, true),
        ("another seat", b_, share, false),
        ("the share itself", share, share, false),
        ("a share below, of its parent", share, parent, false),
        ("the seat, of a proposal", a, other, false),
    ];
    for (what, by, target, allowed) in cases {
        let (mut g, parent, share, work, other) = world();
        let made = vec![parent, share, work, other];
        let state = client_state(&g, &[1, 2, 3], &made);
        let answer = state.unshare(&by, &target);
        assert_eq!(
            answer.is_ok(),
            allowed,
            "{what}: {:?}",
            answer.as_ref().err()
        );
        let body = match answer {
            Ok((body, chains)) => {
                assert!(chains >= 1, "{what}: it honors the chains under the share");
                body
            }
            Err(e) => {
                assert!(e.0.contains("end nothing"), "{what}: {}", e.0);
                sim::unshare(&target, &[])
            }
        };
        let live_before: Vec<bool> = [parent, share].iter().map(|s| g.view().live(s)).collect();
        let cut = g.add(by, "unshare", body, &[target]);
        let view = g.view();
        let live_after: Vec<bool> = [parent, share].iter().map(|s| view.live(s)).collect();
        if allowed {
            assert!(!view.live(&target) && !view.live(&share), "{what}: cut");
            assert_eq!(
                view.level(&work),
                Some(kernel::Level::Full),
                "{what}: the work before stands"
            );
            drop(view);
            let late = g.propose(share, &[("e", 1)], &[cut]);
            assert_ne!(
                g.view().level(&late),
                Some(kernel::Level::Full),
                "{what}: nothing after counts"
            );
        } else {
            assert_eq!(live_before, live_after, "{what}: the kernel ended nothing");
        }
    }
}

/// A853 (R5-4 of K1's fifth round, ported): K's newest share, for one intent carrying T, ends at main's
/// height 1 (another tool's `at_blocks` ending), and a report passes it. A share for another intent listing
/// nothing is made, and the agent proposes under it. The share before it, ended carrying T, was in no note:
/// only one that ran out was. A summary's `key_shares` now names it, so a member's sync says the proposal is
/// bound to none of T (P421).
#[test]
fn a_newest_share_ended_at_a_block_is_named_beside_the_next_ones_proposal() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 5400;
    let t = test_az(false);
    let public = Signer::new(key).public();
    let Value::Map(mut body) =
        sim::share_obliging(&public, everything(), false, None, vec![t.clone()])
    else {
        unreachable!("a share's body is a map")
    };
    assert!(body.insert(
        Value::Int(3),
        list(vec![list(vec![int(0), b("main"), int(1)])])
    ));
    let ending = g.sign(a, "share", Value::Map(body), &[]).unwrap();
    g.keys.insert(ending, key);
    let work = g.propose(ending, &[("c", 1)], &[]);
    let report = g.land_on(a, "main", None, &[("c", 1)], &[work]);
    assert!(!g.view().live(&ending), "ended");
    let next = g.share_seeing(a, key, Some(20), None, &[report]);
    let p = g.propose(next, &[("d", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let state = client_state(&g, &[1, 2, 3], &[ending, work, report, next, p, yes]);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
    let others: Vec<(Digest, Vec<Digest>)> = s
        .key_shares
        .iter()
        .map(|o| (o.id, o.sheds.iter().copied().collect()))
        .collect();
    assert_eq!(
        others,
        vec![(ending, vec![id_of(&t)])],
        "the ended share before it"
    );
}

/// A859 (P421): K's newest share, for one intent carrying T, is revoked by the seat that made it, by the
/// client's `unshare`, after one proposal. A share for another intent carrying nothing is drafted: the draft
/// step names the cut share as the newest, cut carrying T, as it names one run out. A proposal under the new
/// share has the cut one in its summary's `key_shares`, not live, carrying T; and an older cut share, which
/// the cut one names, is in neither.
#[test]
fn a_newest_share_revoked_is_named_beside_the_next_share_as_one_run_out_is() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let t = id_of(&test_az(false));
    let key = 5900;
    let public = Signer::new(key).public();
    let old = g.share_to(a, key, 20, Some(vec![test_az(false)]));
    let old_cut = g.revoke(a, old, &[old]);
    let first = g.share_seeing(a, key, Some(20), Some(vec![test_az(false)]), &[old_cut]);
    let work = g.propose(first, &[("c", 1)], &[]);
    let made = vec![old, old_cut, first, work];
    let state = client_state(&g, &[1, 2, 3], &made);
    let (body, chains) = state.unshare(&a, &first).unwrap();
    assert_eq!(chains, 1, "the chain under the share");
    let cut = g.add(a, "unshare", body, &[first, work]);
    assert!(!g.view().live(&first), "cut");
    let made = [made, vec![cut]].concat();
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    let beside = state.beside(
        &view,
        &public,
        &Default::default(),
        &state.seat_named("a").unwrap(),
    );
    assert!(beside.blocks.is_empty() && beside.stays.is_empty());
    let [(gone, missing)] = <[_; 1]>::try_from(beside.gone).expect("the newest was cut carrying T");
    assert_eq!(
        (gone.id, gone.live, missing.into_iter().collect::<Vec<_>>()),
        (first, false, vec![t])
    );
    assert!(
        !state.key_choice(&view, &public).stuck(),
        "no live share: done, not stuck"
    );
    let next = g.share_seeing(a, key, Some(20), None, &[cut]);
    let p = g.propose(next, &[("d", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let state = client_state(&g, &[1, 2, 3], &[made, vec![next, p, yes]].concat());
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
    let others: Vec<(Digest, bool, bool, Vec<Digest>)> = s
        .key_shares
        .iter()
        .map(|o| (o.id, o.live, o.newer, o.sheds.iter().copied().collect()))
        .collect();
    assert_eq!(
        others,
        vec![(first, false, false, vec![t])],
        "the cut share before it, and not the older one"
    );
    let json = s.json();
    assert_eq!(json["key_shares"][0]["live"], false);
    assert_eq!(json["key_shares"][0]["beside"], false);
}

impl Group {
    /// A report of a block on main at a height, on `prev`, making these changes, each a name, from and to,
    /// so giving the manifest `after`, naming a proposal or none.
    #[allow(clippy::too_many_arguments)]
    fn report_on(
        &mut self,
        by: Digest,
        height: i64,
        prev: Digest,
        rows: &[(&str, Option<u8>, Option<u8>)],
        after: &[(&str, u8)],
        p: Option<Digest>,
        seen: &[Digest],
    ) -> Digest {
        let d = |v: Option<u8>| v.map_or(Value::Null, |v| Digest::of(ENTRY, &[v]).value());
        let rows = rows
            .iter()
            .map(|(n, f, t)| list(vec![b(n), d(*f), d(*t)]))
            .collect();
        let body = fields([
            (0, b("main")),
            (1, int(height)),
            (2, prev.value()),
            (3, list(rows)),
            (4, made(after).root(Root::Full).value()),
            (5, Value::Null),
            (6, p.map_or(Value::Null, |p| p.value())),
        ]);
        self.add(by, "block", body, seen)
    }
}

/// P and Q make one change, c, each approved; Q's report lands it at main's block 1, under version 2 where
/// `lacks` (the kernel implementing only 1). A report naming no proposal takes c out at block 2, and one
/// naming P makes P's change again at block 3. The events, P, Q's report and the three blocks.
fn carried_by_q_then_named(lacks: bool) -> (Group, Vec<Digest>, Digest, [Digest; 3], Digest) {
    let seats = [("a", everything()), ("b", everything())];
    let mut g = Group::new(
        &seats,
        vec![("rule/main", encode(&count(1)))],
        vec![int(1), int(2)],
        lacks.then_some(&[1][..]),
    );
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let genesis = g.ledger.genesis().id;
    let p = g.propose(a, &[("c", 1)], &[]);
    let q = g.propose(b_, &[("c", 1)], &[]);
    let yes_p = g.approve(b_, p, &[p]);
    let yes_q = g.approve(a, q, &[q]);
    let mut made = vec![p, q, yes_p, yes_q];
    let mut seen_q = vec![yes_q];
    if lacks {
        let two = g.amend(b_, "kernel", encode(&int(2)), &[yes_q, yes_p]);
        let yes_two = g.approve(a, two, &[two]);
        let c = g
            .charter(
                b_,
                genesis,
                Some((two, "kernel", encode(&int(2)))),
                &[yes_two],
            )
            .unwrap();
        made.extend([two, yes_two, c]);
        seen_q.push(c);
    }
    let r_q = g.land(a, q, &[("c", 1)], &seen_q);
    let one = g.ledger.report_of(&r_q).unwrap().0;
    let r2 = g.report_on(b_, 2, one, &[("c", Some(1), None)], &[], None, &[r_q]);
    let two = g.ledger.report_of(&r2).unwrap().0;
    let r3 = g.report_on(
        a,
        3,
        two,
        &[("c", None, Some(1))],
        &[("c", 1)],
        Some(p),
        &[r2, yes_p],
    );
    let three = g.ledger.report_of(&r3).unwrap().0;
    made.extend([r_q, r2, r3]);
    (g, made, p, [one, two, three], r3)
}

/// A861, B14 of K1's fifth round (P422): a proposal is carried out once (judging §7): Q's matched block makes P's
/// change, which P hadn't seen reported, so P's decision is closed from there, though no report names it.
/// A later report naming P, at a block where P's change applies again, is then unmatched, so the landing
/// walk passes over it, and P has no landing: the kernel's `View::landed` and the client's agree.
#[test]
fn a_proposal_carried_out_by_anothers_block_has_no_later_landing() {
    let (g, made, p, [one, _, three], r3) = carried_by_q_then_named(false);
    let view = g.ledger.reach(&[r3]).unwrap();
    assert_eq!(view.status(&one), "matched", "Q's block carries c out");
    assert!(!view.judge(&p).unwrap().open, "P is carried out, so closed");
    assert_eq!(g.ledger.report_of(&r3).map(|r| r.1), Some(false));
    assert_eq!(view.status(&three), "unmatched", "the report naming P");
    assert_eq!(view.landed(&p), None, "no landing");
    let state = client_state(&g, &[1, 2], &made);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    assert!(
        state.landed(&view, &chain, &p).is_none(),
        "the client's, P400"
    );
}

/// A862, B11 of K1's fifth round (P422): as B14's world, with Q's report made under version 2, which this kernel
/// lacks. Q's block, below, is held, and doesn't name P; the judgment of P at the report naming it above
/// reads it as held (P405), so that report is held, its block is held, and the landing walk stops there with
/// none: P judges none, never a landing at the block above.
#[test]
fn a_report_above_a_held_block_is_held_and_the_walk_stops_with_none() {
    let (g, _, p, [one, _, three], r3) = carried_by_q_then_named(true);
    let view = g.ledger.reach(&[r3]).unwrap();
    assert_eq!(view.status(&one), "held", "Q's block, below");
    assert_eq!(g.ledger.report_of(&r3).map(|r| r.2), Some(true), "held");
    assert_eq!(view.status(&three), "held", "the block naming P");
    assert_eq!(view.landed(&p), None, "the walk stops there with none");
    let j = view.judge(&p).unwrap();
    assert!(!j.open && j.states.is_empty(), "judges none");
}

// ---- K1's sixth round: what the kernel would refuse, reach read once, ties, and what a share names

/// Seat a's client (key 100) signs `kind` with `body`, holding `made`, through the real client: its id and
/// wire, or the client's refusal. Nothing is admitted.
fn a_signs(
    g: &Group,
    made: &[Digest],
    kind: &str,
    body: Value,
    also: &[Digest],
) -> Result<(Digest, Vec<u8>), String> {
    let state = client_state(g, &[1, 2, 3], made);
    let me = client::sign::Me::find(&state, Box::new(SimKey(100))).map_err(|e| e.0)?;
    let mut signer = client::sign::Signer::new(&state, &me).map_err(|e| e.0)?;
    let id = signer.sign(kind, body, also).map_err(|e| e.0)?;
    Ok((id, signer.made[0].1.clone()))
}

/// R6-1's world: a misused `may_share` share G under seat a (another tool's), whose holder made `n`
/// sub-shares to throwaway keys, each signing one proposal. G, and the sub-shares and proposals made.
fn misused_share(g: &mut Group, n: u64) -> (Digest, Vec<Digest>, Vec<Digest>) {
    let a = g.seat("a");
    let griefer = g.share_listing(a, 7000, true, None).unwrap();
    let (mut subs, mut work) = (Vec::new(), Vec::new());
    for i in 0..n {
        let s = g.share_listing(griefer, 70_000 + i, false, None).unwrap();
        let p = g.propose(s, &[("x", 1)], &[]);
        subs.push(s);
        work.push(p);
    }
    (griefer, subs, work)
}

/// A863 (R6-1 of K1's sixth round, ported): `ratchet unshare` honors the last event of every chain under the
/// share and every share below it, in one body, and a body is at most 64 KiB (formats §3). With 100 chains
/// it is 7 KiB, and the kernel admits it and cuts G. With 1,001 it is 70 KiB: the client built and signed
/// it, the kernel can't read it, and nothing was cut. Now the client refuses it, naming `--honor own`
/// (P420, P423).
#[test]
fn an_unshare_with_many_chains_below_is_admitted_or_refused_by_the_client() {
    let mut outcomes = Vec::new();
    for n in [100u64, 1000] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let (griefer, subs, work) = misused_share(&mut g, n);
        let made: Vec<Digest> = [vec![griefer], subs, work].concat();
        let state = client_state(&g, &[1, 2, 3], &made);
        let built = state.unshare(&a, &griefer).map_err(|e| e.0);
        drop(state);
        let outcome = match built {
            Err(e) => format!("refused by the client: {e}"),
            Ok((body, chains)) => {
                let size = kernel::cbor::encode(&body).len();
                match a_signs(&g, &made, "unshare", body, &[griefer]) {
                    Err(e) => format!("refused by the client: {e}"),
                    Ok((_, wire)) => match g.ledger.clone().admit(&wire) {
                        Ok(_) => format!("admitted, {chains} chains, {size} bytes"),
                        Err(r) => format!(
                            "signed, {chains} chains, {size} bytes; the kernel refuses it: {r:?}"
                        ),
                    },
                }
            }
        };
        eprintln!(
            "{n} sub-shares: {}",
            outcome.chars().take(200).collect::<String>()
        );
        outcomes.push(outcome);
    }
    assert!(
        outcomes[0].starts_with("admitted, 101 chains"),
        "{}",
        outcomes[0]
    );
    assert!(
        outcomes[1].starts_with("refused by the client")
            && outcomes[1].contains("--honor own")
            && outcomes[1].contains("P423"),
        "P420: the client signs only what the kernel reads: {}",
        outcomes[1]
    );
}

/// A863 (P423): where honoring every chain won't fit, the member honors less. `--honor own` honors G's own
/// chain alone, one entry whatever is below it: the kernel admits it and cuts G, the sub-shares G signed
/// stand as events, none live, and every proposal signed under them is dropped. `--honor none` honors
/// nothing, and drops G's own events too. Each is refused where the kernel would end nothing, as the default
/// is.
#[test]
fn honoring_a_shares_own_chain_cuts_it_whatever_is_below() {
    use client::state::Honor;
    for honor in [Honor::Own, Honor::None] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let (griefer, subs, work) = misused_share(&mut g, 1000);
        let made: Vec<Digest> = [vec![griefer], subs.clone(), work.clone()].concat();
        let state = client_state(&g, &[1, 2, 3], &made);
        let refused = state.unshare_honoring(&b_, &griefer, honor).unwrap_err().0;
        assert!(refused.contains("isn't above share"), "{refused}");
        let (body, chains) = state.unshare_honoring(&a, &griefer, honor).unwrap();
        assert_eq!(chains, usize::from(honor == Honor::Own), "{honor:?}");
        drop(state);
        let (_, wire) = a_signs(&g, &made, "unshare", body, &[griefer]).unwrap();
        let cut = g.ledger.admit(&wire).unwrap();
        let view = g.view();
        assert!(!view.live(&griefer), "{honor:?}: G is cut");
        assert!(
            subs.iter().all(|s| !view.live(s)),
            "{honor:?}: no sub-share is live"
        );
        assert!(
            subs.iter()
                .all(|s| (view.level(s) == Some(kernel::Level::Full)) == (honor == Honor::Own)),
            "{honor:?}: the sub-shares G signed stand only where its own chain is honored"
        );
        assert!(
            work.iter()
                .all(|p| view.level(p) != Some(kernel::Level::Full)),
            "{honor:?}: every proposal under a sub-share is dropped"
        );
        assert_eq!(view.level(&cut), Some(kernel::Level::Full));
    }
}

/// The least of `n` timings of `f`, in seconds: what it costs, with the machine's noise left out.
fn least_of(n: usize, mut f: impl FnMut()) -> f64 {
    (0..n)
        .map(|_| {
            let t = std::time::Instant::now();
            f();
            t.elapsed().as_secs_f64()
        })
        .fold(f64::INFINITY, f64::min)
}

/// A866 (R6-2 of K1's sixth round, ported): a summary's `key_shares` walked back over what each event names
/// two or three times for each other share of the proposal's key, each walk down to that share, so one
/// summary cost the key's shares times the ledger's length: 1.15 s for 300 shares over 10,500 events, where
/// draft 5's cost what reading the key's shares does, 4 ms. Reach is now read once per summary for all of
/// the key's shares (`State::reach`): a summary costs at most ten times reading the key's shares and one pass
/// over the ledger, as the frontier every signing reads is, on ledgers of 10 to 300 shares over 10,000 events,
/// where draft 6's cost 10 to 160 times that (P418, P421).
#[test]
fn a_summarys_key_shares_cost_about_what_reading_the_keys_shares_does() {
    let mut worst = 0f64;
    for (shares, filler) in [(10usize, 1000usize), (100, 100), (300, 33)] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let key = 7500;
        let mut made = Vec::new();
        let mut proposals = Vec::new();
        for i in 0..shares {
            let s = g.share_to(a, key, 20, None);
            made.push(s);
            let p = g.propose(s, &[("k", (i % 200) as u8)], &[]);
            made.push(p);
            proposals.push(p);
            for j in 0..filler {
                made.push(g.propose(a, &[("f", (j % 200) as u8)], &[]));
            }
        }
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let chain = state.chain(&view, "main").unwrap();
        let public = Signer::new(key).public();
        let read = least_of(5, || {
            state.key_shares(&view, &public);
        });
        let pass = least_of(5, || {
            state.frontier();
        });
        let base = read + pass;
        let last = proposals.last().unwrap();
        let one = least_of(3, || {
            client::summary::Summary::of(&state, &view, &chain, "main", last).unwrap();
        });
        let choice = least_of(3, || {
            state.key_choice(&view, &public);
        });
        eprintln!(
            "{} events, {shares} shares of the key: key_shares {read:.4}s; one pass {pass:.4}s; key_choice \
             {choice:.4}s; summary of the last proposal {one:.4}s, {:.1} times the read and a pass",
            made.len(),
            one / base.max(1e-6)
        );
        worst = worst.max(one / base.max(1e-6)).max(choice / base.max(1e-6));
    }
    assert!(
        worst <= 10.0,
        "a summary costs {worst:.0} times reading the key's shares and one pass over the ledger"
    );
}

/// A866 (R6-2's forced case): whoever may make shares for a key makes it many shares, and the key proposes
/// once under each; a hook fire summarizes every proposal. Draft 6 took 8.97 s for every summary of 400
/// shares over 800 events, growing about as the shares cubed; each summary now costs about one read of the
/// key's shares, as draft 5's did, so every summary costs at most ten times that many reads.
#[test]
fn every_summary_of_many_shares_for_one_key_costs_about_as_many_reads() {
    let mut worst = 0f64;
    for shares in [100usize, 200, 400] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let key = 7550;
        let mut made = Vec::new();
        let mut proposals = Vec::new();
        for i in 0..shares {
            let s = g.share_to(a, key, 20, None);
            let p = g.propose(s, &[("k", (i % 200) as u8)], &[]);
            made.extend([s, p]);
            proposals.push(p);
        }
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let chain = state.chain(&view, "main").unwrap();
        let public = Signer::new(key).public();
        let read = least_of(5, || {
            state.key_shares(&view, &public);
        });
        let all = least_of(2, || {
            for p in &proposals {
                client::summary::Summary::of(&state, &view, &chain, "main", p).unwrap();
            }
        });
        let ratio = all / (read * shares as f64).max(1e-6);
        eprintln!(
            "{shares} shares, {} events: every proposal's summary {all:.3}s; one read {read:.5}s; {ratio:.1} \
             times as many reads",
            made.len()
        );
        worst = worst.max(ratio);
    }
    assert!(
        worst <= 10.0,
        "every summary costs {worst:.0} times as many reads of the key's shares"
    );
}

/// A867 (R6-3 of K1's sixth round, as an assertion): one key, a's share A listing T with one event, and b's
/// share B listing nothing. While A has its event, the key is split by seat, whether B is beside A or A names
/// B, a share superseding only its own seat's by naming them (P437, P439). Once A has used it, the client
/// signed under B where B was made beside A, carrying no T with nothing said, and refused as run out only
/// where A named B. Now it refuses as run out, naming A, whatever the naming order, and a member's sync says
/// the key is stuck: B has events left (P399, P412, P425).
#[test]
fn a_run_out_newest_share_carrying_more_is_never_passed_over_for_one_beside_it() {
    let t = test_az(false);
    for b_beside in [true, false] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 7600;
        let (sa, sb) = if b_beside {
            let sa = g.share_to(a, key, 1, Some(vec![t.clone()]));
            let sb = g.share_to(b_, key, 20, None);
            (sa, sb)
        } else {
            let sb = g.share_to(b_, key, 20, None);
            let sa = g.share_seeing(a, key, Some(1), Some(vec![t.clone()]), &[sb]);
            (sa, sb)
        };
        let first = signs_under(&g, &[sa, sb], key);
        // Under two seats: split, whichever carries more and whichever names which (P437, P439).
        assert!(
            first
                .as_ref()
                .is_err_and(|e| e.contains("the seat whose voice they are")),
            "{first:?}"
        );
        let work = g.propose(sa, &[("c", 1)], &[]);
        let made = [sa, sb, work];
        let after = signs_under(&g, &made, key);
        let err = after.unwrap_err();
        assert!(
            err.contains(&format!(
                "newest live share, {}, has no events left",
                client::hex::short(&sa)
            )) && err.contains(&format!("share(s) {} stay unused", client::hex::short(&sb))),
            "B beside A: {b_beside}: {err}"
        );
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        assert!(
            state.key_choice(&view, &Signer::new(key).public()).stuck(),
            "stuck, so a member's sync says so"
        );
    }
}

/// An `intent`-like record a share's maker signs naming it, as `ratchet-flow`'s intent does.
fn intent_for(issue: &str, share: &Digest) -> Value {
    let mut m = kernel::cbor::Map::new();
    let text = |s: &str| Value::Text(s.into());
    m.insert(text("issue"), text(issue));
    m.insert(text("share"), text(&client::hex::digest(share)));
    Value::Map(m)
}

/// A868 (R6-4 of K1's sixth round, as an assertion): two newest shares carrying the same checks (none),
/// made beside one another, one narrowed to `approve` alone. The client took the lower id whatever either
/// may do, so where the narrow one was lower the key couldn't propose, `stuck()` was false and sync said
/// nothing, and a griefer grinds its share's id to be the lower. Now it refuses as split, naming what
/// differs, and the key is stuck. Shares that are the same in every respect, made under one seat through
/// two of its shares, still go to the lower id; once their makers' intents differ, they split too
/// (P418, P425).
#[test]
fn newest_shares_carrying_the_same_checks_split_where_they_differ_in_anything_else() {
    for salt in 1..=4i64 {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 7700;
        let public = Signer::new(key).public();
        let narrow = g.add(
            a,
            "share",
            sim::share(
                &public,
                vec![sim::cap(("approve", "approve\0"), ("", ""))],
                false,
                Some(20 + salt),
            ),
            &[],
        );
        g.keys.insert(narrow, key);
        let wide = g.share_to(b_, key, 20, None);
        let made = [narrow, wide];
        let err = signs_under(&g, &made, key).unwrap_err();
        assert!(
            err.contains("carry the same checks but differ in their capabilities, their `max-events` endings and the seat whose voice they are")
                && err.contains(&client::hex::short(&narrow.min(wide)))
                && err.contains(&client::hex::short(&narrow.max(wide)))
                && err.contains("P425"),
            "{err}"
        );
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        assert!(state.key_choice(&view, &public).stuck(), "stuck");
    }
    // The same share in every respect, under one seat through two of its shares: the lower id.
    let world = |issues: Option<(&str, &str)>| {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let key = 7710;
        let p1 = g.share_listing(a, 7711, true, None).unwrap();
        let p2 = g.share_listing(a, 7712, true, None).unwrap();
        let s1 = g.share_to(p1, key, 20, None);
        let s2 = g.share_to(p2, key, 20, None);
        let mut made = vec![p1, p2, s1, s2];
        if let Some((one, two)) = issues {
            made.push(g.add(p1, "intent", intent_for(one, &s1), &[s1]));
            made.push(g.add(p2, "intent", intent_for(two, &s2), &[s2]));
        }
        (signs_under(&g, &made, key), s1.min(s2))
    };
    let (found, low) = world(None);
    assert_eq!(found, Ok(low), "interchangeable: the lower id");
    let (found, low) = world(Some(("ENG-9", "ENG-9")));
    assert_eq!(
        found,
        Ok(low),
        "the same intent, each naming its own share: the lower id"
    );
    let (found, _) = world(Some(("ENG-9", "ENG-10")));
    let err = found.unwrap_err();
    assert!(
        err.contains("differ in what their makers recorded naming them, as an intent"),
        "{err}"
    );
}

/// D18's world: seat b floods 128 tips, then makes K a share C listing T and revokes it, both claimed at
/// `at`; member a's client signs K a share N listing nothing, after a sync; the agent proposes under N. N,
/// C, the proposal and what N named.
fn cut_behind_a_flood(at: i64) -> (Group, Vec<Digest>, [Digest; 3], Vec<Digest>) {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7950;
    let mut made = Vec::new();
    for i in 0..128u64 {
        let s = g.share_to(b_, 7960 + i, 5, None);
        let p = g.propose(s, &[("x", 1)], &[]);
        made.extend([s, p]);
    }
    g.time = at;
    let c = g.share_to(b_, key, 20, Some(vec![test_az(false)]));
    let cut = g.revoke(b_, c, &[c]);
    g.time = 100_000;
    made.extend([c, cut]);
    let body = sim::share(&Signer::new(key).public(), everything(), false, Some(20));
    let (n, seen) = client_signs(&mut g, &made, a, 100, "share", body).unwrap();
    g.keys.insert(n, key);
    let p = g.propose(n, &[("d", 1)], &[]);
    made.extend([n, p]);
    (g, made, [n, c, p], seen)
}

/// A869 (D18 of K1's sixth round's blind build): a share named the key's live shares through `seen`'s cap and
/// the rest of the frontier by claimed time, so a cut newest share and its `unshare`, claimed far behind a
/// flood of 128 tips, fell out of a member's new share N. Then N didn't name the cut share: the summary of
/// N's proposal left it out, so a member's sync said nothing of the checks it carried, and every later draft
/// noted it again; claimed ahead of the flood, both were right, so claimed time decided P421's note. Now a
/// share also names the key's newest shares that were cut, so both worlds give the same: N names C, the
/// summary lists C, cut, carrying T, and a later draft notes nothing gone (P419, P421, P426).
#[test]
fn what_a_share_leaves_behind_is_the_same_whatever_a_cut_one_claims() {
    let t = id_of(&test_az(false));
    let mut answers = Vec::new();
    for at in [-10_000_000_000i64, 10_000_000_000] {
        let (g, made, [n, c, p], seen) = cut_behind_a_flood(at);
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let chain = state.chain(&view, "main").unwrap();
        let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
        let listed: Vec<(Digest, bool, Vec<Digest>)> = s
            .key_shares
            .iter()
            .map(|o| (o.id, o.live, o.sheds.iter().copied().collect()))
            .collect();
        let public = Signer::new(7950).public();
        let later = state.beside(
            &view,
            &public,
            &Default::default(),
            &state.seat_named("a").unwrap(),
        );
        let gone = later.gone.first().map(|(s, _)| s.id);
        eprintln!(
            "C claimed {at}: N names {} events, C among them: {}; the summary lists {:?}; a later draft notes {:?}",
            seen.len(),
            seen.contains(&c),
            listed
                .iter()
                .map(|(d, l, _)| (client::hex::short(d), *l))
                .collect::<Vec<_>>(),
            gone.map(|d| client::hex::short(&d))
        );
        assert!(seen.len() <= 64 && seen.contains(&c), "N names C: {at}");
        assert!(state.names_back(&n, &c), "N is after C: {at}");
        answers.push((listed == vec![(c, false, vec![t])], gone.is_none()));
    }
    assert_eq!(
        answers,
        vec![(true, true); 2],
        "claimed behind and ahead, the summary lists C and no later draft notes it again"
    );
}

/// A870 (R6-5 of K1's sixth round, as an assertion): key M holds P, a `may_share` share under a (another
/// tool's), and P made T for an agent's key; M also holds Q, a's newer share naming P. The client signs M's
/// work under Q, its newest, which isn't above T, so M's `unshare` of T was refused, though the kernel cuts T
/// for one by P. Now the client finds each of M's live grants above T, P alone here, and signs under it: the
/// kernel admits it and cuts T. A grant of M's that is cut is passed over, and with none above, it refuses
/// (P420, P427).
#[test]
fn a_share_between_whose_key_holds_a_newer_share_revokes_under_the_one_above() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let m = 7800;
    let p = g.share_listing(a, m, true, None).unwrap();
    let target = g.share_to(p, 7801, 20, None);
    let work = g.propose(target, &[("c", 1)], &[]);
    let public = Signer::new(m).public();
    let q = g.add(
        a,
        "share",
        sim::share(&public, everything(), true, None),
        &[p],
    );
    g.keys.insert(q, m);
    let made = [p, target, work, q];
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    let me = client::sign::Me::find(&state, Box::new(SimKey(m))).unwrap();
    assert_eq!(me.grant, q, "M signs other work under Q, its newest");
    assert!(state.unshare(&q, &target).is_err(), "Q isn't above T");
    assert_eq!(
        state.grants_above(&view, &public, &target).unwrap(),
        vec![p],
        "P is"
    );
    let by_p = client::sign::Me::under(&state, Box::new(SimKey(m)), p).unwrap();
    let (body, _) = state.unshare(&by_p.grant, &target).unwrap();
    let mut signer = client::sign::Signer::new(&state, &by_p).unwrap();
    signer.sign("unshare", body, &[target]).unwrap();
    let wire = signer.made[0].1.clone();
    drop(signer);
    drop(view);
    drop(state);
    let cut = g.ledger.admit(&wire).unwrap();
    assert_eq!(g.ledger.event(&cut).unwrap().under, p, "signed under P");
    assert!(!g.view().live(&target), "the kernel cuts T");
    // With P revoked by a, M holds no live grant above T, and none is offered.
    let p_cut = g.revoke(a, p, &[p]);
    let state = client_state(&g, &[1, 2, 3], &[p, target, work, q, cut, p_cut]);
    let view = state.view().unwrap();
    assert!(
        state
            .grants_above(&view, &public, &target)
            .unwrap()
            .is_empty(),
        "a cut grant is passed over"
    );
}

/// A871 (D19 and B18 of K1's sixth round's blind build): P421 read the newest share a new one leaves behind
/// as one, and the client noted only the first, by the order of a load. Of two newest made beside each other,
/// a's listing T and b's listing R, each run out after its one event, and then b's also cut, a new share
/// listing neither notes each, by id, saying which ran out and which was cut; the one both cut and run out
/// is said to be cut (B19; P421, P428).
#[test]
fn a_new_share_notes_each_newest_share_it_leaves_behind() {
    let (t, r) = (test_az(false), review_b());
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 8100;
    let sa = g.share_to(a, key, 1, Some(vec![t.clone()]));
    let sb = g.share_to(b_, key, 1, Some(vec![r.clone()]));
    let pa = g.propose(sa, &[("c", 1)], &[]);
    let pb = g.propose(sb, &[("d", 1)], &[]);
    let public = Signer::new(key).public();
    let gone = |g: &Group, made: &[Digest]| {
        let state = client_state(g, &[1, 2, 3], made);
        let view = state.view().unwrap();
        state
            .beside(
                &view,
                &public,
                &Default::default(),
                &state.seat_named("a").unwrap(),
            )
            .gone
            .into_iter()
            .map(|(s, m)| (s.id, s.live, m.into_iter().collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    };
    let mut want = vec![(sa, true, vec![id_of(&t)]), (sb, true, vec![id_of(&r)])];
    want.sort();
    assert_eq!(
        gone(&g, &[sa, sb, pa, pb]),
        want,
        "both ran out: each is noted"
    );
    let cut = g.revoke(b_, sb, &[pb]);
    for w in &mut want {
        if w.0 == sb {
            w.1 = false;
        }
    }
    assert_eq!(
        gone(&g, &[sa, sb, pa, pb, cut]),
        want,
        "b's, run out and cut, is said to be cut"
    );
}

// ---- K1's seventh round: cut shares never block a share (R7-1, D22)

/// Seat a's client (key 100) signs `kind` with `body`, holding `made`, through the real client: the event's
/// id, or the client's refusal. Nothing is admitted to the group's ledger.
fn seat_a_signs(g: &Group, made: &[Digest], kind: &str, body: Value) -> Result<Digest, String> {
    let state = client_state(g, &[1, 2, 3], made);
    let me = client::sign::Me::find(&state, Box::new(SimKey(100))).map_err(|e| e.0)?;
    let mut signer = client::sign::Signer::new(&state, &me).map_err(|e| e.0)?;
    signer.sign(kind, body, &[]).map_err(|e| e.0)
}

/// R7-1's world: a griefer's `may_share` share Q under seat a makes `n` sub-makers P_i on its chain, and each
/// P_i makes the victim's key a share T_i naming the victim's live share L, as a client would, and nothing of
/// the other T's, so T_1..T_n are made beside one another, each after L. T_i ends after `max(i)` events.
/// The group, every event made, L, Q and the T's.
fn griefed(n: u64, max: impl Fn(u64) -> i64) -> (Group, Vec<Digest>, Digest, Digest, Vec<Digest>) {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let victim = 7700;
    let l = g.share_to(a, victim, 20, None);
    let q = g.share_listing(a, 7000, true, None).unwrap();
    let mut made = vec![l, q];
    let mut makers = Vec::new();
    for i in 0..n {
        let p = g.share_listing(q, 71_000 + i, true, None).unwrap();
        makers.push(p);
        made.push(p);
    }
    let mut tips = Vec::new();
    for (i, p) in makers.iter().enumerate() {
        let t = g.share_seeing(*p, victim, Some(max(i as u64)), None, &[l]);
        tips.push(t);
        made.push(t);
    }
    (g, made, l, q, tips)
}

/// A share for R7-1's victim key listing nothing.
fn victims_share() -> Value {
    sim::share(&Signer::new(7700).public(), everything(), false, Some(20))
}

/// A872 (R7-1 of K1's seventh round, and D22 of its blind build, ported): a share the client signs named the
/// key's newest cut shares and counted them toward the refusal for more than 64 newest. A cut never drops
/// the share event, so once a key held more than 64 newest made beside one another, revoking them, the
/// remedy the refusal named, moved each from live to cut and left the count where it was: no share for the
/// key was ever signed again. Now only the live newest count, and cut ones are named as room allows. For 64
/// and 65 tips, each remedy a member has: revoking every tip; the griefer cutting its own; cutting Q with
/// `--honor all`, `own` or `none`. Each frees the key (P419, P426, P429).
#[test]
fn revoking_newest_shares_past_64_frees_the_key() {
    use client::state::Honor;
    let mut rows = Vec::new();
    for (n, remedy) in [
        (64u64, "revoke every tip"),
        (65, "revoke every tip"),
        (65, "griefer cuts its own tips"),
        (65, "cut Q, --honor all"),
        (65, "cut Q, --honor own"),
        (65, "cut Q, --honor none"),
    ] {
        let (mut g, mut made, _, q, tips) = griefed(n, |_| 20);
        let a = g.seat("a");
        match remedy {
            "revoke every tip" => {
                for t in &tips {
                    made.push(g.revoke(a, *t, &[]));
                }
            }
            "griefer cuts its own tips" => {
                for t in &tips {
                    made.push(g.revoke(q, *t, &[]));
                }
            }
            _ => {
                let honor = match remedy {
                    "cut Q, --honor all" => Honor::All,
                    "cut Q, --honor own" => Honor::Own,
                    _ => Honor::None,
                };
                let state = client_state(&g, &[1, 2, 3], &made);
                let (body, _) = state.unshare_honoring(&a, &q, honor).unwrap();
                drop(state);
                made.push(g.add(a, "unshare", body, &[]));
            }
        }
        let after = seat_a_signs(&g, &made, "share", victims_share());
        eprintln!(
            "{n} tips, {remedy}: a's new share is {}",
            match &after {
                Ok(id) => format!("signed {}", client::hex::short(id)),
                Err(e) => format!("refused: {}", e.chars().take(300).collect::<String>()),
            }
        );
        rows.push(after.is_ok());
    }
    assert_eq!(
        rows,
        vec![true; 6],
        "after a remedy, a member's new share for the key is signed"
    );
}

/// A872 (R7-1, the refusal's own remedy): 65 newest live shares, refused, and the refusal says how many to
/// revoke, 1, as a plan, naming which (P442); a member revokes one, then two, and the share is signed each
/// time, the cut ones never counted.
#[test]
fn revoking_as_many_newest_shares_as_the_refusal_says_frees_the_key() {
    let (mut g, mut made, _, _, tips) = griefed(65, |_| 20);
    let a = g.seat("a");
    let mut said = Vec::new();
    for k in 0..=2usize {
        if k > 0 {
            made.push(g.revoke(a, tips[k - 1], &[]));
        }
        let r = seat_a_signs(&g, &made, "share", victims_share());
        eprintln!(
            "{k} revoked: {}",
            match &r {
                Ok(id) => format!("signed {}", client::hex::short(id)),
                Err(e) => format!("refused: {e}"),
            }
        );
        if k == 0 {
            let err = r.clone().unwrap_err();
            assert!(
                err.contains("holds 65 live shares made beside one another")
                    && err.contains("revokes 1 of them first")
                    && err.contains("1 of the newest:")
                    && !err.contains("cut one"),
                "{err}"
            );
        }
        said.push(r.is_ok());
    }
    assert_eq!(
        said,
        vec![false, true, true],
        "revoking one of 65 frees the key"
    );
}

/// A873 (D22's second form, from K1's seventh-round compare): a key split among 65 newest live shares, here
/// by their endings. The split refusal named making the key a new share, which names them all, but a share
/// can name only 64, so that share was refused too. Now the refusal names it only once it could be signed:
/// a member first revokes one, as the plan the refusal names says (P442), and then a new share is signed and
/// is the key's newest (P412, P419, P429).
#[test]
fn a_split_past_64_newest_names_a_new_share_only_once_one_could_be_signed() {
    let (mut g, mut made, _, _, tips) = griefed(65, |i| 20 + (i % 2) as i64);
    let a = g.seat("a");
    let victim = 7700;
    let err = signs_under(&g, &made, victim).unwrap_err();
    assert!(
        err.contains("differ in their `max-events` endings")
            && err.contains("revokes 1 of them first")
            && !err.contains(
                "or makes the key a new share, which names them and so is then its newest"
            ),
        "{err}"
    );
    assert!(
        seat_a_signs(&g, &made, "share", victims_share()).is_err(),
        "a new share beside 65 newest is refused"
    );
    made.push(g.revoke(a, tips[0], &[]));
    let (n, _) = client_signs(&mut g, &made, a, 100, "share", victims_share()).unwrap();
    made.push(n);
    assert_eq!(
        signs_under(&g, &made, victim),
        Ok(n),
        "the new share is the key's newest"
    );
}

// ---- K1's eighth round: the refusal's count frees the key (R8-3)

/// R8-3 of K1's eighth round (ported): P429 said a member revoking as many newest shares as the refusal
/// names frees the key. A griefer's `may_share` share Q under seat a makes 65 sub-makers P_i; each makes the
/// victim's key U_i naming L, then T_i after it on P_i's chain, so the newest are T_0 to T_64 and only T_i
/// names U_i. The refusal said to revoke at least 1, but revoking T_0 brings up U_0, and 65 stay newest; it
/// took three. Now the count is a plan, tried as P435 tries remedies: revoking a newest share and the older
/// ones only it names, which would come up, the cheapest first. It names 2, T_i and U_i, and revoking those
/// two frees the key, where revoking T_i alone doesn't (P429, P442).
#[test]
fn revoking_the_shares_the_refusal_names_frees_the_key_where_tips_name_older_ones() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let victim = 7700;
    let l = g.share_to(a, victim, 20, None);
    let q = g.share_listing(a, 7000, true, None).unwrap();
    let mut made = vec![l, q];
    let mut makers = Vec::new();
    for i in 0..65u64 {
        let p = g.share_listing(q, 71_000 + i, true, None).unwrap();
        makers.push(p);
        made.push(p);
    }
    let (mut us, mut ts) = (Vec::new(), Vec::new());
    for p in &makers {
        let u = g.share_seeing(*p, victim, Some(20), None, &[l]);
        let t = g.share_seeing(*p, victim, Some(20), None, &[]);
        us.push(u);
        ts.push(t);
        made.push(u);
        made.push(t);
    }
    let err = seat_a_signs(&g, &made, "share", victims_share()).unwrap_err();
    eprintln!("refused: {err}");
    let short = client::hex::short;
    let named = (0..65).find(|&i| err.contains(&short(&ts[i])));
    assert!(
        err.contains("revokes 2 of them first") && err.contains("1 of the newest"),
        "{err}"
    );
    let i = named.unwrap_or_else(|| panic!("the plan names a newest share: {err}"));
    assert!(
        err.contains(&short(&us[i])),
        "and the older one only it names: {err}"
    );
    let mut one = made.clone();
    one.push(g.revoke(a, ts[i], &[]));
    let alone = seat_a_signs(&g, &one, "share", victims_share());
    one.push(g.revoke(a, us[i], &[]));
    let both = seat_a_signs(&g, &one, "share", victims_share());
    eprintln!(
        "T_i revoked: {}; T_i and U_i: {}",
        alone.is_ok(),
        both.is_ok()
    );
    assert!(alone.is_err(), "revoking T_i alone brings up U_i");
    assert!(
        both.is_ok(),
        "revoking the two the refusal names frees the key"
    );
}

// ---- K1's seventh round: past the key's shares, `seen` is filled from the frontier (SEENFILL)

/// Seats a, b and c, main under all[met, count 1], genesis listing 1 to 3 with 3 in force.
fn obliging3() -> Group {
    let seats = [
        ("a", everything()),
        ("b", everything()),
        ("c", everything()),
    ];
    let met_and_one = list(vec![int(0), list(vec![list(vec![int(2)]), count(1)])]);
    let more = vec![
        ("rule/main", encode(&met_and_one)),
        ("kernel", encode(&int(3))),
    ];
    Group::new(&seats, more, vec![int(1), int(2), int(3)], None)
}

/// A874 (SEENFILL of K1's seventh-round compare, its seenfill probe): a key's 65 shares, each after the one
/// before on one chain, claimed far ahead; seat a signs three notes, claimed far behind; a client signs the
/// key a share. Past 64, the key's shares named are the newest, L64, which names the rest; the client then
/// filled `seen` from everything it held to name, the key's older shares among them, by claimed time, so it
/// named L01 to L63 and dropped the frontier's tip N2. Now the rest is the frontier's, as P419 says: it names
/// L64 and N2, and the older shares only in the room left (P419, P430, P443). The shares were seat b's and the
/// client seat c's; a share names only its own seat's (P439), so they are now made by b's sub-share M and
/// signed for by b's client.
#[test]
fn past_64_of_a_keys_shares_a_share_names_the_frontier_after_the_newest() {
    let mut g = obliging3();
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7300;
    let m = g.share_listing(b_, 7301, true, None).unwrap();
    let mut made = vec![m];
    g.time = 1_000_000;
    let mut ls = Vec::new();
    for _ in 0..65 {
        let l = g.share_to(m, key, 5, None);
        ls.push(l);
        made.push(l);
    }
    g.time = 0;
    let mut notes = Vec::new();
    for i in 0..3 {
        let n = g.add(a, "x.note", int(i), &[]);
        notes.push(n);
        made.push(n);
    }
    let body = sim::share(&Signer::new(key).public(), everything(), false, Some(20));
    let (_, seen) = client_signs(&mut g, &made, b_, 101, "share", body).unwrap();
    let older = seen.iter().filter(|d| ls[..64].contains(d)).count();
    eprintln!(
        "b's share names {} event(s): L64 {}, N2 {}, {older} older share(s) of the key",
        seen.len(),
        seen.contains(&ls[64]),
        seen.contains(&notes[2])
    );
    assert!(
        seen.contains(&ls[64]) && seen.contains(&notes[2]) && seen.len() <= 64,
        "the newest of the key's shares, then the frontier: {} named",
        seen.len()
    );
}

// ---- K1's seventh round: a record of a share is an intent whose body names it (R7-2)

/// A875 (R7-2 of K1's seventh round, ported, and the compare's r72-prev probe): two newest shares of one key,
/// the same in every respect, S from seat a and T from a's sub-share P. A record naming a share was any
/// event of a kind the kernel doesn't know that the maker signed with the share among its references, and
/// `prev` is one: so a's next event after S, an unrelated note or a `ratchet.name`, split the key on "what
/// their makers recorded naming them". Now a record is an `intent` (`ratchet-flow`'s kind) whose body's
/// `share` names the share: the note and the name split nothing, and an intent naming S does, whether or not
/// it references S (P425, P431).
#[test]
fn only_an_intent_naming_a_share_in_its_body_records_it() {
    let world = |extra: &str| {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let key = 7900;
        let p = g.share_listing(a, 7001, true, None).unwrap();
        let s = g.share_to(a, key, 20, None);
        let t = g.share_to(p, key, 20, None);
        let mut made = vec![p, s, t];
        match extra {
            "note" => made.push(g.add(a, "x.revision", fields([(0, b("unrelated"))]), &[])),
            "name" => {
                let ob = id_of(&test_az(false));
                made.push(g.add(a, "ratchet.name", naming(&ob, "alpha", &s), &[]));
            }
            "intent" => made.push(g.add(a, "intent", intent_for("ENG-9", &s), &[])),
            "intent, later" => {
                // A proposal next, a kind the kernel knows, so the intent after it references no share.
                made.push(g.propose(a, &[("c", 1)], &[]));
                made.push(g.add(a, "intent", intent_for("ENG-9", &s), &[]));
            }
            _ => {}
        }
        (signs_under(&g, &made, key), s.min(t))
    };
    for extra in ["nothing", "note", "name"] {
        let (found, low) = world(extra);
        assert_eq!(found, Ok(low), "{extra} after S: the lower id");
    }
    for extra in ["intent", "intent, later"] {
        let (found, _) = world(extra);
        let err = found.unwrap_err();
        assert!(
            err.contains("differ in what their makers recorded naming them, as an intent"),
            "{extra}: {err}"
        );
    }
}

// ---- K1's seventh round: reach costs what the shares name (R7-3)

// ---- K1's eighth round: one reach for a sync (R8-1), none per tip (R8-2)

/// A876 (R7-3 of K1's seventh round, ported as ratios), and R8-1 of its eighth round: A876's world as the
/// client signs it: a griefer's
/// `may_share` share Q makes 200 keys each a share early, then each a second late, between which a CI key
/// gets 50 shares from member a, each naming the one before, among 20,000 events of filler. A876's late
/// shares named nothing but their chain; a share the client signs names the frontier, so each key's late
/// share reached the whole ledger above its early one, and a sync, reading each key's shares and their
/// reach one key at a time, cost 316 passes over the ledger. Now a sync reads every key's shares and what
/// they name in one shared pass (`State::key_choices`): at most 20 passes, and the CI key's reach alone a
/// quarter of one (P424, P432, P440).
#[test]
fn a_syncs_choice_over_every_key_costs_about_one_pass() {
    let (keys, filler, rounds) = (200u64, 20_000usize, 50usize);
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let ci = 7950;
    let q = g.share_listing(a, 7001, true, None).unwrap();
    let mut made = vec![q];
    for k in 0..keys {
        made.push(g.share_to(q, 90_000 + k, 20, None));
    }
    let mut shares: Vec<Digest> = Vec::new();
    for r in 0..rounds {
        let before: Vec<Digest> = shares.last().copied().into_iter().collect();
        let s = g.share_seeing(a, ci, Some(20), None, &before);
        shares.push(s);
        made.push(s);
        for i in 0..10 {
            made.push(g.propose(s, &[("ci", ((r * 10 + i) % 250) as u8)], &[]));
        }
        for j in 0..filler / rounds {
            made.push(g.add(b_, "x.filler", int(j as i64), &[]));
        }
    }
    // Each late share as the client signs it: the first by the client itself, the rest naming what it named.
    let body = sim::share(&Signer::new(90_000).public(), everything(), false, Some(20));
    let (first, seen) = client_signs(&mut g, &made, q, 7001, "share", body).unwrap();
    g.keys.insert(first, 90_000);
    made.push(first);
    assert!(
        seen.len() > 1,
        "the client's late share names the frontier: {}",
        seen.len()
    );
    for k in 1..keys {
        made.push(g.share_seeing(q, 90_000 + k, Some(20), None, &seen));
    }
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    let ci_ids: Vec<Digest> = state
        .key_shares_ever(&view, &Signer::new(ci).public())
        .iter()
        .map(|s| s.id)
        .collect();
    let pass = least_of(5, || {
        state.frontier();
    });
    let mut stuck = 0;
    let sync = least_of(2, || {
        stuck = every_choice(&state, &view)
            .iter()
            .filter(|c| c.stuck())
            .count();
    });
    let one = least_of(5, || {
        state.reach(&ci_ids);
    });
    eprintln!(
        "{} events, {} share keys: one pass {pass:.4}s; every key's choice {sync:.3}s, {:.1} passes, {stuck} \
         stuck; the CI key's reach over {} shares {one:.5}s, {:.2} of a pass",
        made.len(),
        state.share_keys().len(),
        sync / pass.max(1e-9),
        ci_ids.len(),
        one / pass.max(1e-9)
    );
    assert!(
        sync <= 20.0 * pass && one <= 0.25 * pass,
        "a sync's choice over every key costs {:.0} passes, the CI key's reach {:.2}",
        sync / pass.max(1e-9),
        one / pass.max(1e-9)
    );
}

/// A small xorshift, so the random ledgers are the same on every run.
struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % (n.max(1) as u64)) as usize
    }
}

/// R8-2 of K1's eighth round (ported as a ratio): a split refusal tries each revoking remedy (P435), and each
/// try read a fresh reach of the shares it would leave, the key's old share L among them, which every
/// griefer's share names, so each spanned the ledger: with 256 tips a key's choice cost 272 reaches, with
/// 1,500 1,029. Now each try is read off the one reach the choice made, a share being newest where no
/// share left under its seat names it: with 256 and 1,500 tips, a key's choice costs at most 10 reaches
/// (P435, P441).
#[test]
fn a_split_keys_choice_costs_about_one_reach_however_many_tips() {
    let filler = 10_000usize;
    for n in [256u64, 1500] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let victim = 7700;
        let l = g.share_to(a, victim, 20, None);
        let q = g.share_listing(b_, 7000, true, None).unwrap();
        let mut made = vec![l, q];
        for j in 0..filler {
            made.push(g.add(b_, "x.filler", int(j as i64), &[]));
        }
        let tip = *made.last().unwrap();
        let h = g.share_seeing(a, victim, Some(20), None, &[]);
        made.push(h);
        let mut makers = Vec::new();
        for i in 0..n {
            let p = g.share_listing(q, 71_000 + i, true, None).unwrap();
            makers.push(p);
            made.push(p);
        }
        for p in &makers {
            made.push(g.share_seeing(*p, victim, Some(20), None, &[l, tip]));
        }
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let public = Signer::new(victim).public();
        let ids: Vec<Digest> = state
            .key_shares(&view, &public)
            .iter()
            .map(|s| s.id)
            .collect();
        let one = least_of(3, || {
            state.reach(&ids);
        });
        let took = least_of(2, || {
            state.key_choice(&view, &public);
        });
        let choice = state.key_choice(&view, &public);
        eprintln!(
            "{n} tips, {} events: one reach {one:.4}s; key_choice {took:.4}s, {:.1} reaches; stuck {}",
            made.len(),
            took / one.max(1e-9),
            choice.stuck()
        );
        assert!(choice.stuck());
        assert!(
            took <= 10.0 * one,
            "{n} tips: a key's choice costs {:.0} reaches",
            took / one.max(1e-9)
        );
    }
}

/// A876 (R7-3's walk, against a plain one; the round's differential test, ported): on random ledgers with
/// random claimed times, a key's shares from several makers, sub-shares, cuts and filler naming random
/// earlier events, every pair's `names` and the newest of random subsets agree with a depth-first walk over
/// `Event::refs` (P418, P424).
#[test]
fn reach_agrees_with_a_plain_walk_on_random_ledgers() {
    let mut rng = Xorshift(0x9e37_79b9_7f4a_7c15);
    let key = 7800;
    let public = Signer::new(key).public();
    let (mut pairs, mut subsets) = (0usize, 0usize);
    for world in 0..60usize {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let seats = [g.seat("a"), g.seat("b")];
        let mut made: Vec<Digest> = Vec::new();
        let mut makers: Vec<Digest> = seats.to_vec();
        let mut shares: Vec<Digest> = Vec::new();
        for step in 0..20 + rng.below(60) {
            g.time = rng.below(500) as i64 - 250;
            let mut seen: Vec<Digest> = Vec::new();
            for _ in 0..rng.below(4) {
                if !made.is_empty() {
                    seen.push(made[rng.below(made.len())]);
                }
            }
            let by = makers[rng.below(makers.len())];
            match rng.below(6) {
                0 | 1 => {
                    let body = sim::share(&public, everything(), false, Some(20));
                    if let Ok(s) = g.sign(by, "share", body, &seen) {
                        g.keys.insert(s, key);
                        shares.push(s);
                        made.push(s);
                    }
                }
                2 => {
                    let k = 80_000 + (world * 1000 + step) as u64;
                    if let Ok(m) = g.share_listing(by, k, true, None) {
                        makers.push(m);
                        made.push(m);
                    }
                }
                3 if !shares.is_empty() => {
                    let s = shares[rng.below(shares.len())];
                    if let Ok(u) = g.sign(seats[0], "unshare", sim::unshare(&s, &[]), &seen) {
                        made.push(u);
                    }
                }
                _ => {
                    if let Ok(e) = g.sign(by, "x.filler", int(step as i64), &seen) {
                        made.push(e);
                    }
                }
            }
        }
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let ever = state.key_shares_ever(&view, &public);
        let all: Vec<Digest> = shares
            .iter()
            .copied()
            .filter(|d| state.admitted_at(d).is_some())
            .collect();
        let walk = |from: &Digest, to: &Digest| -> bool {
            let mut stack: Vec<Digest> = state
                .event(from)
                .map(|l| l.event.refs().into_iter().collect())
                .unwrap_or_default();
            let mut seen = std::collections::BTreeSet::new();
            while let Some(d) = stack.pop() {
                if d == *to {
                    return true;
                }
                if seen.insert(d)
                    && let Some(l) = state.event(&d)
                {
                    stack.extend(l.event.refs());
                }
            }
            false
        };
        let reach = state.reach(&all);
        for x in &all {
            for y in &all {
                assert_eq!(
                    reach.names(x, y),
                    x != y && walk(x, y),
                    "world {world}: names({}, {})",
                    client::hex::short(x),
                    client::hex::short(y)
                );
                pairs += 1;
            }
        }
        for _ in 0..8 {
            let sub: Vec<client::state::KeyShare> =
                ever.iter().filter(|_| rng.below(2) == 0).cloned().collect();
            let got: Vec<Digest> = state.newest(&sub).iter().map(|s| s.id).collect();
            // Newest under its seat: no share of the same seat names it (P439).
            let want: Vec<Digest> = sub
                .iter()
                .filter(|s| {
                    !sub.iter()
                        .any(|o| o.id != s.id && o.seat == s.seat && walk(&o.id, &s.id))
                })
                .map(|s| s.id)
                .collect();
            assert_eq!(got, want, "world {world}: newest of a subset");
            subsets += 1;
        }
    }
    eprintln!("reach agreed with a plain walk: 60 worlds, {pairs} pairs, {subsets} subsets");
}

// ---- K1's seventh round: a share's capabilities are a set (CAPSORDER)

/// A877 (CAPSORDER of K1's seventh-round compare, its caps-order and caps-repeat probes): two newest shares of
/// one key under one seat, X through a's `may_share` share M and Y from a, the same checks and endings. The
/// client compared their capabilities as ordered lists, so `propose` then `refine` against `refine` then
/// `propose` split the key, though the kernel keeps neither order nor repeats. Now they are compared as sets:
/// the same set in another order, or with a repeat, signs under the lower id, and another set still splits
/// (P425, P433).
#[test]
fn a_shares_capabilities_are_compared_as_a_set() {
    let propose = || sim::cap(("propose", "propose\0"), ("", ""));
    let refine = || sim::cap(("refine", "refine\0"), ("", ""));
    let world = |x: Vec<Value>, y: Vec<Value>| {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let a = g.seat("a");
        let key = 7720;
        let public = Signer::new(key).public();
        let m = g.share_listing(a, 7721, true, None).unwrap();
        let xs = g.add(m, "share", sim::share(&public, x, false, Some(20)), &[]);
        g.keys.insert(xs, key);
        let ys = g.add(a, "share", sim::share(&public, y, false, Some(20)), &[]);
        g.keys.insert(ys, key);
        (signs_under(&g, &[m, xs, ys], key), xs.min(ys))
    };
    let (found, low) = world(vec![propose(), refine()], vec![refine(), propose()]);
    assert_eq!(found, Ok(low), "another order: the lower id");
    let (found, low) = world(vec![propose()], vec![propose(), propose()]);
    assert_eq!(found, Ok(low), "a repeat: the lower id");
    let (found, _) = world(vec![propose()], vec![refine()]);
    let err = found.unwrap_err();
    assert!(err.contains("differ in their capabilities"), "{err}");
}

// ---- K1's seventh round: each split refusal names only what frees the key (REMEDY3)

/// V: CI's check over main's `a` to `e`.
fn ci_ae() -> Value {
    fields([
        (0, b("main")),
        (1, b("a")),
        (2, b("e")),
        (3, list(vec![b("ci")])),
    ])
}

/// Seat a's three `may_share` shares, each to a key of its own: makers of a key's shares under one seat.
fn three_makers(g: &mut Group) -> [Digest; 3] {
    let a = g.seat("a");
    [7741u64, 7742, 7743].map(|k| g.share_listing(a, k, true, None).unwrap())
}

/// A879 (REMEDY3 of K1's seventh-round compare, its split3-revoke-one and split4-revoke-one probes): three
/// newest shares of one key, made beside one another: listing T, U and V, a split at P425's step 3; and each
/// listing T, a split in what else differs. Both refusals named "revokes one and gives its intent a key of
/// its own", which with three leaves two newest, still split. Now they name revoking all but one, and a new
/// share carrying every check the key's live shares with events left carry, and each named remedy frees the
/// key: revoking one doesn't, revoking two does, and a new share does. Where an older share named only by
/// one tip would come up beside another kept alone, the refusal names keeping that tip alone; and where
/// revoking a newest share in the way of older ones would leave them split, it no longer names that (P412,
/// P418, P435). The shares were one from each of seats a, b and c; a share now supersedes only its own seat's
/// by naming them (P439), so each world is made under seat a, by three of its shares. Under three seats the
/// refusal names the key's seat setting and the seats revoking all but one, each its own, and no new share,
/// which frees nothing there: a's new share leaves the key split, and the setting frees it.
#[test]
fn each_split_refusal_names_only_remedies_that_free_the_key() {
    let key = 7740;
    let public = Signer::new(key).public();
    for lists in [
        [vec![test_az(false)], vec![review_b()], vec![ci_ae()]],
        [
            vec![test_az(false)],
            vec![test_az(false)],
            vec![test_az(false)],
        ],
    ] {
        let world = || {
            let mut g = obliging3();
            let makers = three_makers(&mut g);
            let mut made = makers.to_vec();
            let tips: Vec<Digest> = makers
                .iter()
                .zip(&lists)
                .enumerate()
                .map(|(i, (m, l))| {
                    g.share_seeing(*m, key, Some(5 + i as i64), Some(l.clone()), &[])
                })
                .collect();
            made.extend(&tips);
            (g, made, tips)
        };
        let (g, made, _) = world();
        let err = signs_under(&g, &made, key).unwrap_err();
        assert!(
            err.contains("revokes all but one of them with `ratchet unshare`, keeping any one")
                && err.contains("carrying every check its live shares with events left carry")
                && !err.contains("revokes one and gives"),
            "{err}"
        );
        let (mut g, mut made, tips) = world();
        let a = g.seat("a");
        made.push(g.revoke(a, tips[0], &[]));
        assert!(
            signs_under(&g, &made, key).is_err(),
            "revoking one of three leaves a split"
        );
        made.push(g.revoke(a, tips[1], &[]));
        assert_eq!(
            signs_under(&g, &made, key),
            Ok(tips[2]),
            "revoking all but one"
        );
        let (mut g, made, _) = world();
        let a = g.seat("a");
        let mut all: Vec<Value> = lists.iter().flatten().cloned().collect();
        all.dedup();
        let body = sim::share_obliging(&public, everything(), false, Some(20), all);
        let (n, _) = client_signs(&mut g, &made, a, 100, "share", body).unwrap();
        let mut made = made.clone();
        made.push(n);
        assert_eq!(
            signs_under(&g, &made, key),
            Ok(n),
            "a new share carrying them all"
        );
    }
    // Under three seats: the seat setting, and the seats revoking all but one; a new share frees nothing.
    let world = || {
        let mut g = obliging3();
        let seats = [g.seat("a"), g.seat("b"), g.seat("c")];
        let tips: Vec<Digest> = seats
            .iter()
            .zip([test_az(false), review_b(), ci_ae()])
            .map(|(s, l)| g.share_to(*s, key, 5, Some(vec![l])))
            .collect();
        (g, seats, tips)
    };
    let (mut g, seats, tips) = world();
    let err = signs_under(&g, &tips, key).unwrap_err();
    assert!(
        err.contains("are under seats a, b and c")
            && err.contains("`ratchet key seat <seat>`")
            && err.contains("the seats revoke all but one of them, each its own with `ratchet unshare`, keeping any one")
            && !err.contains("makes the key a new share"),
        "{err}"
    );
    let body = sim::share_obliging(
        &public,
        everything(),
        false,
        Some(20),
        vec![test_az(false), review_b(), ci_ae()],
    );
    let (n, _) = client_signs(&mut g, &tips, seats[0], 100, "share", body).unwrap();
    let mut made = tips.clone();
    made.push(n);
    assert!(
        signs_under(&g, &made, key).is_err(),
        "a's new share leaves it split"
    );
    assert_eq!(signs_under_as(&g, &made, key, Some("a")), Ok(n));
    assert_eq!(signs_under_as(&g, &made, key, Some("c")), Ok(tips[2]));
    let (mut g, seats, tips) = world();
    let mut made = tips.clone();
    made.push(g.revoke(seats[0], tips[0], &[]));
    made.push(g.revoke(seats[1], tips[1], &[]));
    assert_eq!(
        signs_under(&g, &made, key),
        Ok(tips[2]),
        "the seats revoke all but one"
    );
    // An older share O listing R, named only by B, listing R too, beside A listing T: kept alone, A would be
    // beside O, so the refusal names keeping B, and only that frees the key.
    let world = || {
        let mut g = obliging3();
        let [ma, mb, mc] = three_makers(&mut g);
        let o = g.share_seeing(mc, key, Some(5), Some(vec![review_b()]), &[]);
        let bs = g.share_seeing(mb, key, Some(5), Some(vec![review_b()]), &[o]);
        let at = g.share_seeing(ma, key, Some(5), Some(vec![test_az(false)]), &[]);
        (g, vec![ma, mb, mc, o, bs, at])
    };
    let (g, made) = world();
    let err = signs_under(&g, &made, key).unwrap_err();
    assert!(
        err.contains(&format!(
            "revokes all but one of them with `ratchet unshare`, keeping {}, which",
            client::hex::short(&made[4])
        )),
        "{err}"
    );
    let (mut g, mut made) = world();
    let a = g.seat("a");
    let (bs, at) = (made[4], made[5]);
    made.push(g.revoke(a, bs, &[]));
    assert!(
        signs_under(&g, &made, key).is_err(),
        "keeping A leaves O beside it"
    );
    let (mut g, mut made) = world();
    let a = g.seat("a");
    made.push(g.revoke(a, at, &[]));
    assert_eq!(signs_under(&g, &made, key), Ok(bs), "keeping B");
    // A newest share N listing nothing names S1 listing T and S2 listing R, made beside each other: revoking
    // N leaves them split, so the refusal no longer names it; revoking S1 and S2 frees the key.
    let world = || {
        let mut g = obliging3();
        let [ma, mb, mc] = three_makers(&mut g);
        let s1 = g.share_seeing(mb, key, Some(5), Some(vec![test_az(false)]), &[]);
        let s2 = g.share_seeing(mc, key, Some(5), Some(vec![review_b()]), &[]);
        let n = g.share_seeing(ma, key, Some(5), None, &[s1, s2]);
        (g, vec![ma, mb, mc, s1, s2, n])
    };
    let (g, made) = world();
    let err = signs_under(&g, &made, key).unwrap_err();
    let n = client::hex::short(&made[5]);
    assert!(
        err.contains(&format!("leaving {n} to sign under"))
            && !err.contains(&format!("or revokes {n}")),
        "{err}"
    );
    let (mut g, mut made) = world();
    let a = g.seat("a");
    let (s1, s2, n) = (made[3], made[4], made[5]);
    made.push(g.revoke(a, n, &[]));
    assert!(
        signs_under(&g, &made, key).is_err(),
        "revoking N leaves S1 and S2 split"
    );
    let (mut g, mut made) = world();
    let a = g.seat("a");
    made.push(g.revoke(a, s1, &[]));
    made.push(g.revoke(a, s2, &[]));
    assert_eq!(
        signs_under(&g, &made, key),
        Ok(n),
        "revoking those in the way"
    );
}

// ---- K1's seventh round: a draft notes every older share it leaves live (STAYS)

/// A880 (STAYS of K1's seventh-round compare): a share draft notes each older live share of its key with
/// events left that stays live beside it, carrying no check the draft won't. It noted only one carrying
/// strictly fewer checks, so P399's own case, an intent made ready again with the same checks, was noted
/// nothing. Now one carrying the same checks is noted too, and one carrying fewer still is (P399, P413, P436).
#[test]
fn a_share_draft_notes_each_older_share_it_leaves_live() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let a = g.seat("a");
    let key = 7780;
    let t = test_az(false);
    let same = g.share_to(a, key, 20, Some(vec![t.clone()]));
    let state = client_state(&g, &[1, 2, 3], &[same]);
    let view = state.view().unwrap();
    let carries: std::collections::BTreeSet<Digest> = [id_of(&t)].into_iter().collect();
    let beside = state.beside(
        &view,
        &Signer::new(key).public(),
        &carries,
        &state.seat_named("a").unwrap(),
    );
    let stays: Vec<Digest> = beside.stays.iter().map(|s| s.id).collect();
    assert!(beside.blocks.is_empty(), "nothing in the way");
    assert_eq!(
        stays,
        vec![same],
        "the same checks: it stays live, and is noted"
    );
    let wider: std::collections::BTreeSet<Digest> =
        [id_of(&t), id_of(&review_b())].into_iter().collect();
    let beside = state.beside(
        &view,
        &Signer::new(key).public(),
        &wider,
        &state.seat_named("a").unwrap(),
    );
    let stays: Vec<Digest> = beside.stays.iter().map(|s| s.id).collect();
    assert_eq!(stays, vec![same], "fewer checks: noted, as before");
}

// ---- K1's seventh round: newest shares under different seats split (D24's capture)

/// A881 (D24 of K1's seventh-round blind build, its grief-capture probe): member a's seat makes a key H
/// listing T; b's `may_share` share M, held by another key, makes it G listing T and U, beside H, naming
/// nothing of it. The client signed under G, the one carrying every check H does, so the key spoke for seat
/// b, and a, not above G, couldn't revoke it. Newest shares under different seats now differ in the seat
/// whose voice they are, as P425's step 4 reads it, whatever they carry, so the key is split and stuck. a's
/// new share carrying T and U, which names both, freed it; a share now supersedes only its own seat's by
/// naming them (P439), so the key stays split until b revokes G, and the key signs under H, or the key
/// speaks for a, and it signs under a's newest, H or a's new share (P418, P425, P437, P439).
#[test]
fn a_share_beside_from_another_seat_never_takes_the_key() {
    let key = 7760;
    let public = Signer::new(key).public();
    let (t, u) = (test_az(false), review_b());
    let world = || {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let h = g.share_to(a, key, 5, Some(vec![t.clone()]));
        let m = g.share_listing(b_, 7761, true, None).unwrap();
        let gg = g.share_seeing(m, key, Some(3), Some(vec![t.clone(), u.clone()]), &[]);
        (g, a, b_, h, gg, vec![h, m, gg])
    };
    let (g, _, _, h, gg, made) = world();
    let err = signs_under(&g, &made, key).unwrap_err();
    assert!(
        err.contains("the seat whose voice they are")
            && err.contains(&client::hex::short(&h))
            && err.contains(&client::hex::short(&gg)),
        "{err}"
    );
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    assert!(
        state.key_choice(&view, &public).stuck(),
        "stuck, so a member's sync says so"
    );
    drop(view);
    drop(state);
    let (mut g, a, _, _, _, made) = world();
    let body = sim::share_obliging(
        &public,
        everything(),
        false,
        Some(20),
        vec![t.clone(), u.clone()],
    );
    assert_eq!(
        signs_under_as(&g, &made, key, Some("a")),
        Ok(made[0]),
        "speaking for a: H"
    );
    let (n, _) = client_signs(&mut g, &made, a, 100, "share", body).unwrap();
    let mut after = made.clone();
    after.push(n);
    assert!(
        signs_under(&g, &after, key).is_err_and(|e| e.contains("`ratchet key seat")),
        "a's new share leaves the key split"
    );
    assert_eq!(
        signs_under_as(&g, &after, key, Some("a")),
        Ok(n),
        "speaking for a"
    );
    let (mut g, _, b_, h, gg, mut made) = world();
    made.push(g.revoke(b_, gg, &[]));
    assert_eq!(signs_under(&g, &made, key), Ok(h), "b revokes G");
}

// ---- K1's eighth round: the frontier before the key's older shares, always (R8-4)

/// R8-4 of K1's eighth round (ported): SEENFILL was fixed only past 64 of a key's shares. At 64 or fewer,
/// where they and the frontier are together past 64, every share of the key was kept, each named already
/// through the newest, and the frontier's tips dropped. Seat b's sub-share M makes the key 65, 64 or 60
/// shares on M's chain, claimed far ahead; eight of a's sub-makers each sign a note, claimed far behind; b's
/// client signs the key a share. In every case it names the newest, then the frontier, all eight tips, and
/// the older shares only as room is left (P419, P430, P443).
#[test]
fn a_share_names_the_frontier_before_its_keys_older_shares_at_any_count() {
    let mut out = Vec::new();
    for n in [65usize, 64, 60] {
        let mut g = obliging3();
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 7300;
        let mut made = Vec::new();
        let m = g.share_listing(b_, 7301, true, None).unwrap();
        made.push(m);
        g.time = 1_000_000;
        let mut ls = Vec::new();
        for _ in 0..n {
            let l = g.share_to(m, key, 5, None);
            ls.push(l);
            made.push(l);
        }
        g.time = 0;
        let mut notes = Vec::new();
        for j in 0..8u64 {
            let p = g.share_listing(a, 72_000 + j, true, None).unwrap();
            made.push(p);
            let note = g.propose(p, &[("n", j as u8)], &[]);
            notes.push(note);
            made.push(note);
        }
        let body = sim::share(&Signer::new(key).public(), everything(), false, Some(20));
        let (_, seen) = client_signs(&mut g, &made, b_, 101, "share", body).unwrap();
        let older = seen.iter().filter(|d| ls[..n - 1].contains(d)).count();
        let tips = notes.iter().filter(|d| seen.contains(d)).count();
        eprintln!(
            "{n} shares: b's share names {} event(s): the newest {}, {older} older share(s), {tips} of the 8 \
             frontier tips",
            seen.len(),
            seen.contains(&ls[n - 1])
        );
        assert!(seen.contains(&ls[n - 1]), "{n}: the newest");
        out.push((n, tips));
    }
    assert_eq!(out, vec![(65, 8), (64, 8), (60, 8)]);
}

// ---- K1's eighth round: a key speaks for the seat it was set up for (O127, P439)

/// O127, and R8's capture (K1's eighth round, ported): seat a makes a key H listing T. Seat b's own client,
/// holding H, signs the key a share G listing T, as `intent ready` would, naming H. G was the key's newest,
/// so the key's work was b's voice, nothing said so, and a, not above G, couldn't revoke it. Now a share
/// under another seat never supersedes a key's share by naming it (P439): with no seat set, H and G are each
/// their seat's newest, so the key is split, its refusal naming the seat setting, and stuck, so a member's
/// sync says so; where the key speaks for a, the client signs under H and never under G; and only where it
/// speaks for b, by b's setting on the machine that runs it, under G.
#[test]
fn another_seats_share_naming_a_keys_share_never_takes_it() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7600;
    let public = Signer::new(key).public();
    let t = test_az(false);
    let h = g.share_to(a, key, 20, Some(vec![t.clone()]));
    let mut made = vec![h];
    assert_eq!(signs_under(&g, &made, key), Ok(h));
    let body = sim::share_obliging(&public, everything(), false, Some(20), vec![t.clone()]);
    let (gb, seen) = client_signs(&mut g, &made, b_, 101, "share", body).unwrap();
    g.keys.insert(gb, key);
    made.push(gb);
    assert!(
        seen.contains(&h),
        "b's client share names H: the naming form"
    );
    let unset = signs_under(&g, &made, key);
    eprintln!("no seat set: {unset:?}");
    let err = unset.unwrap_err();
    let short = client::hex::short;
    assert!(
        err.contains("`ratchet key seat")
            && err.contains(&short(&h))
            && err.contains(&short(&gb))
            && err.contains("P439"),
        "split by seat, naming the seat setting: {err}"
    );
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    assert!(
        state.key_choice(&view, &public).stuck(),
        "stuck, so a member's sync says so"
    );
    assert!(state.unshare(&a, &gb).is_err(), "a still can't revoke G");
    drop(view);
    drop(state);
    assert_eq!(
        signs_under_as(&g, &made, key, Some("a")),
        Ok(h),
        "the key speaks for a"
    );
    assert_eq!(
        signs_under_as(&g, &made, key, Some("b")),
        Ok(gb),
        "the key speaks for b"
    );
}

/// R8's grief loop (K1's eighth round, ported): seat b keeps a's key split, one share beside per round,
/// against a's remedy, a new share from a's client naming them all; then, with a `may_share` share under b,
/// 65 sub-makers' shares beside a's last, which a's client couldn't name in one share and a couldn't revoke,
/// so only b could free the key. Now (P439), where the key speaks for a, every share of b's is passed over:
/// it signs under a's newest each round and past the 65. With no seat set, each of b's shares splits it, and
/// a's new share no longer frees it, naming another seat's share superseding nothing; but the refusal names
/// the seat setting, which frees it, and past the 65 a's new share is still signed, naming only a's seat's
/// shares: the key is b's neither to take nor to stop.
#[test]
fn a_griefer_under_another_seat_neither_takes_nor_locks_a_key() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7600;
    let public = Signer::new(key).public();
    let h = g.share_to(a, key, 20, None);
    let mut made = vec![h];
    let mut newest = h;
    let mut rows = Vec::new();
    for round in 0..5 {
        let gs = g.share_seeing(b_, key, Some(20), None, &[]);
        made.push(gs);
        let unset = signs_under(&g, &made, key);
        let set = signs_under_as(&g, &made, key, Some("a"));
        let body = sim::share(&public, everything(), false, Some(20));
        let (r, _) = client_signs(&mut g, &made, a, 100, "share", body).unwrap();
        g.keys.insert(r, key);
        made.push(r);
        let after_unset = signs_under(&g, &made, key);
        let after_set = signs_under_as(&g, &made, key, Some("a"));
        eprintln!(
            "round {round}: unset {}; set {:?}; after a's new share: unset {}, set {:?}",
            unset
                .as_ref()
                .err()
                .map(|e| e.chars().take(120).collect::<String>())
                .unwrap_or_default(),
            set,
            after_unset
                .as_ref()
                .err()
                .map(|e| e.chars().take(80).collect::<String>())
                .unwrap_or_default(),
            after_set
        );
        rows.push((
            unset.is_err_and(|e| e.contains("`ratchet key seat")),
            set == Ok(newest),
            after_unset.is_err_and(|e| e.contains("`ratchet key seat")),
            after_set == Ok(r),
        ));
        newest = r;
    }
    assert_eq!(rows, vec![(true, true, true, true); 5]);
    let qb = g.share_listing(b_, 7002, true, None).unwrap();
    made.push(qb);
    let mut makers = Vec::new();
    for i in 0..65u64 {
        let p = g.share_listing(qb, 72_000 + i, true, None).unwrap();
        makers.push(p);
        made.push(p);
    }
    let mut tips = Vec::new();
    for p in &makers {
        let t = g.share_seeing(*p, key, Some(20), None, &[]);
        tips.push(t);
        made.push(t);
    }
    let unset = signs_under(&g, &made, key);
    let set = signs_under_as(&g, &made, key, Some("a"));
    let remedy = seat_a_signs(
        &g,
        &made,
        "share",
        sim::share(&public, everything(), false, Some(20)),
    );
    let state = client_state(&g, &[1, 2, 3], &made);
    let revoke = state.unshare(&a, &tips[0]).map(|_| ());
    drop(state);
    eprintln!(
        "65 shares under b (131 events): unset {}; set {set:?}; a's new share {remedy:?}",
        unset
            .as_ref()
            .err()
            .map(|e| e.chars().take(160).collect::<String>())
            .unwrap_or_default()
    );
    assert!(
        unset.is_err_and(|e| e.contains("`ratchet key seat")),
        "split, naming the setting"
    );
    assert_eq!(
        set,
        Ok(newest),
        "where the key speaks for a, b's 65 are passed over"
    );
    assert!(
        remedy.is_ok(),
        "a's new share names only a's seat's shares, so it is signed"
    );
    assert!(revoke.is_err(), "a still can't revoke b's");
}

/// P439: a key's seat setting set, unset, and naming a seat it holds no share from. Seat a's share H listing
/// T, and b's share G carrying T and U made beside it. Unset, the key is split by seat; set to a, the client
/// signs under H; set to b, under G. Set to c, a seat of the ledger the key holds no share from, it signs
/// under none, saying so and naming the seats it holds shares from; set to a name that is no seat here, it
/// signs under none, saying that.
#[test]
fn a_keys_seat_setting_chooses_among_its_seats_shares_alone() {
    let mut g = obliging3();
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7610;
    let public = Signer::new(key).public();
    let (t, u) = (test_az(false), review_b());
    let h = g.share_to(a, key, 20, Some(vec![t.clone()]));
    let gg = g.share_to(b_, key, 20, Some(vec![t.clone(), u.clone()]));
    let made = vec![h, gg];
    let unset = signs_under_as(&g, &made, key, None);
    eprintln!("unset: {unset:?}");
    assert!(unset.is_err_and(|e| e.contains("the seat whose voice they are")));
    assert_eq!(signs_under_as(&g, &made, key, Some("a")), Ok(h));
    assert_eq!(signs_under_as(&g, &made, key, Some("b")), Ok(gg));
    let none = signs_under_as(&g, &made, key, Some("c"));
    eprintln!("set to c: {none:?}");
    let none = none.unwrap_err();
    assert!(
        none.contains("speaks for seat `c`")
            && none.contains("no live share from it")
            && none.contains("a, b"),
        "{none}"
    );
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    assert!(
        !choice_as(&state, &view, &public, Some("c")).stuck(),
        "no share from c: nothing is stuck, there is nothing to sign under"
    );
    drop(view);
    drop(state);
    let stray = signs_under_as(&g, &made, key, Some("nobody")).unwrap_err();
    assert!(stray.contains("`nobody`, which is no seat here"), "{stray}");
}

// ---- K1's eighth round: helpers

/// The share the client signs a key's work under where the key speaks for the seat named (its seat
/// setting, P439), or for none, or why it signs none.
fn signs_under_as(
    g: &Group,
    made: &[Digest],
    key: u64,
    seat: Option<&str>,
) -> Result<Digest, String> {
    let state = client_state(g, &[1, 2, 3], made);
    let holder = Box::new(PublicOnly(Signer::new(key).public()));
    client::sign::Me::find_as(&state, holder, seat)
        .map(|me| me.grant)
        .map_err(|e| e.0)
}

/// What a sync reads of every share key: the choice for each, read together (P440).
fn every_choice(
    state: &client::state::State,
    view: &kernel::View,
) -> Vec<client::state::KeyChoice> {
    let keys: Vec<(kernel::PublicKey, Option<Digest>)> =
        state.share_keys().into_iter().map(|k| (k, None)).collect();
    state.key_choices(view, &keys)
}

/// A key's choice where it speaks for the seat named, or for none.
fn choice_as(
    state: &client::state::State,
    view: &kernel::View,
    key: &kernel::PublicKey,
    seat: Option<&str>,
) -> client::state::KeyChoice {
    let seat = seat.map(|n| state.seat_named(n).unwrap());
    state.key_choice_as(view, key, seat.as_ref())
}

/// A test's count of something, by name.
fn bump(c: &mut BTreeMap<&'static str, usize>, k: &'static str) {
    *c.entry(k).or_insert(0) += 1;
}

/// A number from the environment, or this default.
fn env_or(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// A copy of a group, to sign more on without touching it.
fn fork(g: &Group) -> Group {
    Group {
        ledger: g.ledger.clone(),
        keys: g.keys.clone(),
        tips: g.tips.clone(),
        time: g.time,
        entries: g.entries.clone(),
    }
}

/// A share body for a key with these obligations, or none.
fn share_body(key: u64, max: Option<i64>, obl: &Option<Vec<Value>>, may_share: bool) -> Value {
    let public = Signer::new(key).public();
    match obl {
        Some(list) => sim::share_obliging(&public, everything(), may_share, max, list.clone()),
        None => sim::share(&public, everything(), may_share, max),
    }
}

/// Every event `from` reaches over `Event::refs`, by a plain depth-first walk with no floor.
fn plain_walk(state: &client::state::State, from: &Digest) -> std::collections::BTreeSet<Digest> {
    let mut stack: Vec<Digest> = state
        .event(from)
        .map(|l| l.event.refs().into_iter().collect())
        .unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(d) = stack.pop() {
        if seen.insert(d)
            && let Some(l) = state.event(&d)
        {
            stack.extend(l.event.refs());
        }
    }
    seen
}

/// A random world of K1's ninth round: seats a, b and c, sub-makers with `may_share` under them, three
/// victim keys with shares from any maker (raw or signed by a seat's real client), naming random earlier
/// events, at random claimed times, with budgets, events signed under them, revocations of shares and of
/// sub-makers, and filler.
struct SeatWorld {
    g: Group,
    made: Vec<Digest>,
    victims: Vec<u64>,
}

fn seat_world(seed: u64, steps: usize) -> SeatWorld {
    let mut rng = Xorshift(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    for _ in 0..4 {
        rng.next();
    }
    let mut g = obliging3();
    let seats = [g.seat("a"), g.seat("b"), g.seat("c")];
    let seat_keys = [100u64, 101, 102];
    let pool = [test_az(false), review_b()];
    let victims: Vec<u64> = vec![8_100, 8_101, 8_102];
    let mut made: Vec<Digest> = Vec::new();
    let mut makers: Vec<(Digest, usize)> = seats.iter().enumerate().map(|(i, s)| (*s, i)).collect();
    let mut subs: Vec<(Digest, usize)> = Vec::new();
    let mut vshares: Vec<(Digest, usize)> = Vec::new();
    let mut n_sub = 0u64;
    for step in 0..steps {
        if rng.below(4) == 0 {
            g.time = rng.below(4000) as i64 - 2000;
        }
        let mut seen: Vec<Digest> = Vec::new();
        for _ in 0..rng.below(4) {
            if !made.is_empty() {
                seen.push(made[rng.below(made.len())]);
            }
        }
        seen.sort();
        seen.dedup();
        let obl = match rng.below(4) {
            0 => None,
            1 => Some(vec![pool[0].clone()]),
            2 => Some(vec![pool[1].clone()]),
            _ => Some(pool.to_vec()),
        };
        let max = match rng.below(3) {
            0 => None,
            n => Some(n as i64 + rng.below(2) as i64),
        };
        match rng.below(12) {
            0..=3 => {
                let (by, seat) = makers[rng.below(makers.len())];
                let key = victims[rng.below(victims.len())];
                if let Ok(s) = g.sign(by, "share", share_body(key, max, &obl, false), &seen) {
                    g.keys.insert(s, key);
                    made.push(s);
                    vshares.push((s, seat));
                }
            }
            4 if n_sub < 6 => {
                let (by, seat) = makers[rng.below(makers.len())];
                let sub_obl = if rng.below(3) == 0 { obl } else { None };
                let k = 70_000 + n_sub;
                n_sub += 1;
                if let Ok(m) = g.sign(by, "share", share_body(k, None, &sub_obl, true), &seen) {
                    g.keys.insert(m, k);
                    made.push(m);
                    makers.push((m, seat));
                    subs.push((m, seat));
                }
            }
            5 | 6 => {
                let i = rng.below(3);
                let key = victims[rng.below(victims.len())];
                if let Ok((s, _)) = client_signs(
                    &mut g,
                    &made,
                    seats[i],
                    seat_keys[i],
                    "share",
                    share_body(key, max, &obl, false),
                ) {
                    g.keys.insert(s, key);
                    made.push(s);
                    vshares.push((s, i));
                }
            }
            7 if !vshares.is_empty() => {
                let (s, _) = vshares[rng.below(vshares.len())];
                if let Ok(e) = g.sign(s, "x.filler", int(step as i64), &seen) {
                    made.push(e);
                }
            }
            8 if !vshares.is_empty() && rng.below(2) == 0 => {
                let (s, seat) = vshares[rng.below(vshares.len())];
                if let Ok(u) = g.sign(seats[seat], "unshare", sim::unshare(&s, &[]), &seen) {
                    made.push(u);
                }
            }
            9 if !subs.is_empty() && rng.below(3) == 0 => {
                let (m, seat) = subs[rng.below(subs.len())];
                if let Ok(u) = g.sign(seats[seat], "unshare", sim::unshare(&m, &[]), &seen) {
                    made.push(u);
                }
            }
            _ => {
                let (by, _) = makers[rng.below(makers.len())];
                if let Ok(e) = g.sign(by, "x.filler", int(step as i64), &seen) {
                    made.push(e);
                }
            }
        }
    }
    SeatWorld { g, made, victims }
}

/// What the client would do were these shares revoked, each by its seat: the key's choice.
fn after_revoking(
    w: &SeatWorld,
    revoke: &[(Digest, Digest)],
    key: &kernel::PublicKey,
    setting: Option<Digest>,
) -> client::state::KeyChoice {
    let mut g = fork(&w.g);
    let mut made = w.made.clone();
    for (share, seat) in revoke {
        if let Ok(u) = g.sign(*seat, "unshare", sim::unshare(share, &[]), &[]) {
            made.push(u);
        }
    }
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    state.key_choice_as(&view, key, setting.as_ref())
}

/// R9-7 of K1's ninth round, with its differential ported (P435, P439, P440, P441, P451): on random ledgers
/// with three seats, sub-makers, three victim keys and sub-makers' own keys, (1) `shares_ever_of` of every key
/// at once is each key's alone; (2) `key_choices` of every key at once, under each seat setting and a random
/// mix, is each key's `key_choice_as` alone; (3) one reach over every key's live shares names exactly what a
/// plain walk does, across keys too; (4) each key's newest by seat is the plain walk's; (5) each split
/// refusal's `keep` is exactly the tips that, the other tips revoked by their seats, leave the key signed, and
/// the refusal names the share the client then signs under: the tip kept, or, where revoking the rest brings
/// up an older share only they named, that share, "the client then signs under" it; each `alone` of a sheds
/// refusal is what revoking the newest does, and revoking the shares in the way always leaves the newest
/// signed (D37); and (6) a new share from the seat, carrying every check its live shares with events left
/// carry, frees every one-seat refusal (P418, P444). Draft 9 said "keeping K, which is then its newest to sign
/// under" where the client then signed under an older share O: 11 of 2,165 keep tries in 200 worlds, 6 of them in the first 120.
#[test]
fn choices_agree_with_a_plain_walk_and_with_revoking_for_real() {
    let worlds = env_or("SEAT_WORLDS", 120);
    let first = env_or("SEAT_SEED", 1) as u64;
    let pool: BTreeMap<Digest, Value> = [test_az(false), review_b()]
        .into_iter()
        .map(|v| (id_of(&v), v))
        .collect();
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut bad: Vec<String> = Vec::new();
    for world in 0..worlds as u64 {
        let seed = first + world;
        let w = seat_world(seed, 60 + (seed as usize * 7) % 140);
        let state = client_state(&w.g, &[1, 2, 3], &w.made);
        let view = state.view().unwrap();
        let seats = [w.g.seat("a"), w.g.seat("b"), w.g.seat("c")];
        let keys = state.share_keys();
        bump(&mut counts, "worlds");
        // (1)
        let ever = state.shares_ever_of(&view, &keys);
        for (k, b) in keys.iter().zip(&ever) {
            if format!("{:?}", state.key_shares_ever(&view, k)) != format!("{b:?}") {
                bad.push(format!("seed {seed}: shares_ever_of differs for a key"));
            }
        }
        // (2)
        let mut settings: Vec<Vec<Option<Digest>>> =
            [None, Some(seats[0]), Some(seats[1]), Some(seats[2])]
                .iter()
                .map(|s| vec![*s; keys.len()])
                .collect();
        let mut mix = Xorshift(seed | 1);
        settings.push(
            (0..keys.len())
                .map(|_| match mix.below(4) {
                    0 => None,
                    n => Some(seats[n - 1]),
                })
                .collect(),
        );
        for set in &settings {
            let ks: Vec<(kernel::PublicKey, Option<Digest>)> =
                keys.iter().copied().zip(set.iter().copied()).collect();
            let all = state.key_choices(&view, &ks);
            for ((k, s), c) in ks.iter().zip(&all) {
                bump(&mut counts, "choices compared");
                let one = state.key_choice_as(&view, k, s.as_ref());
                if format!("{one:?}") != format!("{c:?}") {
                    bad.push(format!(
                        "seed {seed}: key_choices differs from key_choice_as"
                    ));
                }
            }
        }
        // (3), (4)
        let live: Vec<Vec<client::state::KeyShare>> = ever
            .iter()
            .map(|e| e.iter().filter(|s| s.live).cloned().collect())
            .collect();
        let ids: Vec<Digest> = live.iter().flatten().map(|s| s.id).collect();
        let reach = state.reach(&ids);
        let plain: BTreeMap<Digest, std::collections::BTreeSet<Digest>> =
            ids.iter().map(|d| (*d, plain_walk(&state, d))).collect();
        for x in &ids {
            for y in &ids {
                bump(&mut counts, "pairs");
                if reach.names(x, y) != (x != y && plain[x].contains(y)) {
                    bad.push(format!(
                        "seed {seed}: names({}, {}) differs",
                        client::hex::short(x),
                        client::hex::short(y)
                    ));
                }
            }
        }
        for shares in &live {
            let got: Vec<Digest> = reach.newest_by_seat(shares).iter().map(|s| s.id).collect();
            let want: Vec<Digest> = shares
                .iter()
                .filter(|s| {
                    !shares
                        .iter()
                        .any(|t| t.id != s.id && t.seat == s.seat && plain[&t.id].contains(&s.id))
                })
                .map(|s| s.id)
                .collect();
            if got != want {
                bad.push(format!("seed {seed}: newest_by_seat differs"));
            }
        }
        // (5), (6): the victim keys, under each setting.
        for key in &w.victims {
            let public = Signer::new(*key).public();
            for setting in [None, Some(seats[0]), Some(seats[1]), Some(seats[2])] {
                let choice = state.key_choice_as(&view, &public, setting.as_ref());
                let mine: Vec<client::state::KeyShare> = state
                    .key_shares(&view, &public)
                    .into_iter()
                    .filter(|s| setting.is_none_or(|x| s.seat == x))
                    .collect();
                let union: std::collections::BTreeSet<Digest> = mine
                    .iter()
                    .filter(|s| s.left())
                    .flat_map(|s| s.carries.iter().copied())
                    .collect();
                let mut remedy_seat: Option<Digest> = None;
                match &choice {
                    client::state::KeyChoice::Split {
                        tips,
                        keep,
                        seats: sn,
                        ..
                    } => {
                        bump(&mut counts, "splits");
                        if sn.is_empty() {
                            remedy_seat = tips.first().map(|(s, _)| s.seat);
                        }
                        let said = choice.refusal("the key").unwrap_or_default();
                        for (k, _) in tips {
                            let others: Vec<(Digest, Digest)> = tips
                                .iter()
                                .filter(|(t, _)| t.id != k.id)
                                .map(|(t, _)| (t.id, t.seat))
                                .collect();
                            let after = after_revoking(&w, &others, &public, setting);
                            bump(&mut counts, "keep tries");
                            let signed = match &after {
                                client::state::KeyChoice::Signs(s) => Some(s.id),
                                _ => None,
                            };
                            if keep.contains(&k.id) != signed.is_some() {
                                bad.push(format!(
                                    "seed {seed}: keep {} is {} but revoking the rest {}",
                                    client::hex::short(&k.id),
                                    keep.contains(&k.id),
                                    if signed.is_some() {
                                        "signs"
                                    } else {
                                        "doesn't sign"
                                    }
                                ));
                            }
                            if let Some(o) = signed
                                && o != k.id
                            {
                                bump(&mut counts, "kept tip signs under an older share");
                                let named = said.contains(&format!(
                                    "the client then signs under {}",
                                    client::hex::short(&o)
                                ));
                                if !named {
                                    let at = said.find("keeping").unwrap_or(0);
                                    bad.push(format!(
                                        "seed {seed}: keeping {} signs under {}, which the refusal doesn't name: \
                                         ...{}",
                                        client::hex::short(&k.id),
                                        client::hex::short(&o),
                                        said.get(at..).unwrap_or("").chars().take(300).collect::<String>()
                                    ));
                                }
                            }
                        }
                    }
                    client::state::KeyChoice::Sheds {
                        newest,
                        beside,
                        alone,
                    } => {
                        bump(&mut counts, "sheds");
                        remedy_seat = Some(newest.seat);
                        let after =
                            after_revoking(&w, &[(newest.id, newest.seat)], &public, setting);
                        if matches!(after, client::state::KeyChoice::Signs(_)) != *alone {
                            bad.push(format!(
                                "seed {seed}: sheds alone {alone} differs from revoking"
                            ));
                        }
                        let way: Vec<(Digest, Digest)> =
                            beside.iter().map(|(s, _)| (s.id, s.seat)).collect();
                        let after = after_revoking(&w, &way, &public, setting);
                        if !matches!(&after, client::state::KeyChoice::Signs(s) if s.id == newest.id)
                        {
                            bad.push(format!(
                                "seed {seed}: revoking the shares in the way leaves {after:?} (D37)"
                            ));
                        }
                    }
                    client::state::KeyChoice::RunOut {
                        newest,
                        left,
                        seats: sn,
                        ..
                    } => {
                        bump(&mut counts, "run out");
                        if sn.is_empty() && !left.is_empty() {
                            remedy_seat = Some(newest.seat);
                        }
                    }
                    _ => {}
                }
                // (6) a new share from the seat carrying every check, signed by its real client.
                if let Some(seat) = remedy_seat
                    && setting.is_none_or(|x| x == seat)
                {
                    let list: Vec<Value> =
                        union.iter().filter_map(|d| pool.get(d).cloned()).collect();
                    if list.len() != union.len() {
                        continue;
                    }
                    let obl = if list.is_empty() { None } else { Some(list) };
                    let mut g = fork(&w.g);
                    let mut made = w.made.clone();
                    let sk = g.keys[&seat];
                    match client_signs(
                        &mut g,
                        &made,
                        seat,
                        sk,
                        "share",
                        share_body(*key, Some(5), &obl, false),
                    ) {
                        Ok((n, _)) => {
                            g.keys.insert(n, *key);
                            made.push(n);
                            let st = client_state(&g, &[1, 2, 3], &made);
                            let v = st.view().unwrap();
                            let after = st.key_choice_as(&v, &public, setting.as_ref());
                            bump(&mut counts, "new-share remedies");
                            // Unset, another seat's live shares with events left still split it (P439).
                            let other_left = setting.is_none()
                                && st
                                    .key_shares(&v, &public)
                                    .iter()
                                    .any(|s| s.seat != seat && s.left());
                            if !matches!(&after, client::state::KeyChoice::Signs(s) if s.id == n) {
                                if other_left {
                                    bump(&mut counts, "new share leaves it split by seat (P439)");
                                } else {
                                    bad.push(format!("seed {seed}: a new share carrying every check leaves {after:?}"));
                                }
                            }
                        }
                        Err(e) => {
                            bad.push(format!("seed {seed}: the remedy share was refused: {e}"))
                        }
                    }
                }
            }
        }
    }
    eprintln!("{counts:?}");
    for b in bad.iter().take(30) {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} disagreements", bad.len());
}

/// R9-9's wide world under seat a (P442, P451): a griefer's `may_share` share Q under a makes `tips`
/// sub-makers P_i; each P_i makes the key `older(i)` shares on its chain, then a tip T_i after them, so T_i
/// names them; some tips also name an older share of another P, so that older share is named by two; some
/// shares are named by fresh makers' shares beside, each only by one tip. A few P's are revoked by Q, cutting
/// their shares. Seat b adds three shares beside.
fn wide_world(
    seed: u64,
    tips: usize,
    older: impl Fn(&mut Xorshift) -> usize,
    beside: usize,
) -> (Group, Vec<Digest>) {
    let mut rng = Xorshift(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1);
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7900;
    let l = g.share_to(a, key, 20, None);
    let q = g.share_listing(a, 7001, true, None).unwrap();
    let mut made = vec![l, q];
    let mut olders: Vec<Digest> = Vec::new();
    let mut n = 0u64;
    for i in 0..tips {
        let p = g.share_listing(q, 74_000 + i as u64, true, None).unwrap();
        made.push(p);
        for _ in 0..older(&mut rng) {
            let u = g.share_seeing(p, key, Some(20), None, &[l]);
            made.push(u);
            olders.push(u);
        }
        let mut seen: Vec<Digest> = Vec::new();
        if !olders.is_empty() && rng.below(4) == 0 {
            seen.push(olders[rng.below(olders.len())]);
        }
        for _ in 0..beside {
            let m = g.share_listing(q, 76_000 + n, true, None).unwrap();
            n += 1;
            let u = g.share_seeing(m, key, Some(20), None, &[l]);
            made.extend([m, u]);
            seen.push(u);
        }
        seen.sort();
        seen.dedup();
        let t = g.share_seeing(p, key, Some(20), None, &seen);
        made.push(t);
        if rng.below(20) == 0 {
            made.push(g.revoke(q, p, &[]));
        }
    }
    for _ in 0..3 {
        made.push(g.share_seeing(b_, key, Some(20), None, &[]));
    }
    (g, made)
}

/// The plan for key 7900's shares under seat a, and how many newest they are.
fn plan_at(g: &Group, made: &[Digest]) -> (client::state::Room, usize) {
    let state = client_state(g, &[1, 2, 3], made);
    let view = state.view().unwrap();
    let a = g.seat("a");
    let live: Vec<client::state::KeyShare> = state
        .key_shares(&view, &Signer::new(7900).public())
        .into_iter()
        .filter(|s| s.seat == a)
        .collect();
    let ids: Vec<Digest> = live.iter().map(|s| s.id).collect();
    let reach = state.reach(&ids);
    (reach.room(&live), reach.newest_by_seat(&live).len())
}

/// R9-9 of K1's ninth round, ported (P442, P451): past 16 ids, the plan a refusal named listed 16 and "N
/// more", so a member revoking what it was told and asking again freed the key in two rounds, and the cut
/// could split a tip from the older shares only it names (world 10's newest rose from 66 to 70 on the way).
/// Now the refusal names every id of the plan, the first 16 in the sentence and the rest on lines of their
/// own; on random wide worlds, revoking exactly the shares of the key the refusal names frees the key in one
/// pass, and they are the plan.
#[test]
fn revoking_exactly_what_a_wide_refusal_names_frees_the_key_in_one_pass() {
    let worlds = env_or("WIDE_WORLDS", 12);
    let mut bad = Vec::new();
    let mut long = 0usize;
    for w in 0..worlds as u64 {
        let (tips, beside, deep) = match w % 4 {
            0 => (65 + (w as usize % 7), 0, 3),
            1 => (66, 0, 12),
            2 => (66, 10, 0),
            _ => (70 + (w as usize % 5), 2, 4),
        };
        let (g, made) = wide_world(w + 1, tips, |r| r.below(deep + 1), beside);
        let (room, wide) = plan_at(&g, &made);
        if wide <= 64 {
            continue;
        }
        if room.revoke.len() > 16 {
            long += 1;
        }
        let refused =
            match seat_a_signs(&g, &made, "share", share_body(7900, Some(20), &None, false)) {
                Ok(_) => {
                    bad.push(format!("world {w}: {wide} newest, and a share was signed"));
                    continue;
                }
                Err(e) => e,
            };
        // The key's shares whose ids the refusal names: exactly what is revoked.
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let named: Vec<Digest> = state
            .key_shares(&view, &Signer::new(7900).public())
            .into_iter()
            .map(|s| s.id)
            .filter(|id| refused.contains(&client::hex::short(id)))
            .collect();
        let plan: std::collections::BTreeSet<Digest> = room.revoke.iter().copied().collect();
        let got: std::collections::BTreeSet<Digest> = named.iter().copied().collect();
        if got != plan {
            bad.push(format!(
                "world {w}: the refusal names {} of the plan's {} ids, and {} others",
                got.intersection(&plan).count(),
                plan.len(),
                got.difference(&plan).count()
            ));
        }
        let mut g2 = fork(&g);
        let mut made2 = made.clone();
        let a = g.seat("a");
        for id in &named {
            made2.push(g2.revoke(a, *id, &[]));
        }
        let freed = seat_a_signs(
            &g2,
            &made2,
            "share",
            share_body(7900, Some(20), &None, false),
        );
        eprintln!(
            "world {w}: {wide} newest; the plan {} ids ({} newest); the refusal names {}; revoking them: {}",
            room.revoke.len(),
            room.newest,
            named.len(),
            if freed.is_ok() { "signed" } else { "refused" }
        );
        if let Err(e) = freed {
            bad.push(format!(
                "world {w}: revoking what the refusal names leaves it refused: {}",
                e.chars().take(200).collect::<String>()
            ));
        }
    }
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(long > 0, "some plan is past 16 ids");
    assert!(bad.is_empty(), "{} disagreements", bad.len());
}

/// R9-6 of K1's ninth round (P418, P444's D35, P451), and D40 of the round's blind build: a run-out refusal under several seats named "makes the
/// key a new share carrying every check" first, before the seat setting, where with two seats only b's new
/// share frees the key, handing it to b, and with three neither a's nor b's does. Seat a's H lists T and ends
/// after 1 event, which it signed; seat b's G lists nothing, with events left; with three seats, c's K too.
/// Unset, the refusal names the seat setting first and a new share only once the setting is set; with the
/// setting at each seat, a new share from that seat carrying T, signed by its real client, is what the key
/// signs under, so what the refusal says once the setting is set is true.
#[test]
fn a_run_out_refusal_under_several_seats_names_the_setting_first() {
    let t = test_az(false);
    for three in [false, true] {
        let mut g = obliging3();
        let (a, b_, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
        let key = 7930;
        let h = g.share_to(a, key, 1, Some(vec![t.clone()]));
        let used = g.propose(h, &[("c", 1)], &[]);
        let gb = g.share_to(b_, key, 20, None);
        let mut made = vec![h, used, gb];
        if three {
            made.push(g.share_to(c, key, 20, None));
        }
        let err = signs_under(&g, &made, key).unwrap_err();
        eprintln!("{} seats, unset: {err}", if three { 3 } else { 2 });
        let setting = err.find("`ratchet key seat").unwrap_or(usize::MAX);
        let new_share = err.find("new share").unwrap_or(usize::MAX);
        assert!(setting < usize::MAX, "names the seat setting: {err}");
        assert!(
            setting < new_share,
            "the setting comes before any new share: {err}"
        );
        assert!(
            !err.contains("A member makes the key a new share"),
            "names no new share with the setting unset: {err}"
        );
        let seats: &[(&str, Digest, u64)] = if three {
            &[("a", a, 100), ("b", b_, 101), ("c", c, 102)]
        } else {
            &[("a", a, 100), ("b", b_, 101)]
        };
        for (name, seat, sk) in seats {
            let mut g2 = fork(&g);
            let mut made2 = made.clone();
            let body = share_body(key, Some(20), &Some(vec![t.clone()]), false);
            let (n, _) = client_signs(&mut g2, &made2, *seat, *sk, "share", body).unwrap();
            g2.keys.insert(n, key);
            made2.push(n);
            assert_eq!(
                signs_under_as(&g2, &made2, key, Some(name)),
                Ok(n),
                "set to {name}, the key signs under {name}'s new share"
            );
        }
    }
}

/// R9-10 (a) of K1's ninth round, ported (P414, P421, P439, P452): the summary's other shares of a
/// proposal's key read every seat's, and called a share under another seat that names the proposal's share
/// "newer", shedding its checks, where under P439 such a share never supersedes it. Seat a's share H (no
/// check) for the key; seat b's G names H and lists T. The key speaks for a, so it signs under H; the
/// summary of its proposal shows G as no newer share, from another seat, beside nothing, so the flow's note
/// never says the proposal is bound to none of G's checks. Seat a's own newer share N, naming H and listing
/// T, is newer, shedding T, as before.
#[test]
fn a_summary_reads_a_keys_other_shares_per_seat() {
    let mut g = obliging(&[1, 2, 3], Some(3));
    let (a, b_) = (g.seat("a"), g.seat("b"));
    let key = 7920;
    let t = test_az(false);
    let h = g.share_to(a, key, 20, None);
    let gb = g.share_seeing(b_, key, Some(20), Some(vec![t.clone()]), &[h]);
    let made = vec![h, gb];
    assert_eq!(
        signs_under_as(&g, &made, key, Some("a")),
        Ok(h),
        "the key speaks for a"
    );
    let p = g.propose(h, &[("c", 1)], &[]);
    let yes = g.approve(b_, p, &[p]);
    let others = |g: &Group, made: &[Digest]| -> Vec<(Digest, bool, bool, usize)> {
        let state = client_state(g, &[1, 2, 3], made);
        let view = state.view().unwrap();
        let chain = state.chain(&view, "main").unwrap();
        let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
        s.key_shares
            .iter()
            .map(|o| (o.id, o.newer, o.beside, o.sheds.len()))
            .collect()
    };
    let shown = others(&g, &[h, gb, p, yes]);
    eprintln!(
        "the summary's other shares: {shown:?}; G is {}",
        client::hex::short(&gb)
    );
    assert!(
        shown
            .iter()
            .all(|(id, newer, beside, _)| *id != gb || (!newer && !beside)),
        "G, from seat b, is never newer than H nor beside it: {shown:?}"
    );
    let n = g.share_seeing(a, key, Some(20), Some(vec![t]), &[h]);
    let shown = others(&g, &[h, gb, p, yes, n]);
    assert!(
        shown.contains(&(n, true, false, 1)),
        "a's own N is newer, shedding T: {shown:?}"
    );
}

/// R9-10 (b) of K1's ninth round, ported (P426, P430, P443, P452, P455): past the cap a share named another
/// seat's cut shares before the frontier, so with 64 of seat b's cut a's share named none of eight tips.
/// Seat a's sub-maker M makes the key `n` shares on its chain, claimed far ahead; seat b's sub-maker makes it
/// `cut` shares beside one another, claimed ahead, and seat b revokes each (the round's test revoked the
/// sub-maker, which leaves none of them a share the key held, B28, but plain frontier tips claimed ahead,
/// named first as P430 says); eight of a's sub-makers sign a note each, claimed far behind; seat a's client
/// signs the key a share. It names every live share of a's, then a's cut ones, then another seat's cut ones
/// while fewer than 32 are kept, then the frontier and what was asked, and the rest of another seat's cut
/// shares only in the room left: all eight tips each time, and 31 of b's cut shares where it has as many.
#[test]
fn another_seats_cut_shares_take_at_most_half_the_room_before_the_frontier() {
    let mut out = Vec::new();
    for (n, cut) in [
        (64usize, 0usize),
        (64, 70),
        (10, 70),
        (1, 64),
        (1, 57),
        (1, 56),
    ] {
        let mut g = obliging(&[1, 2, 3], Some(3));
        let (a, b_) = (g.seat("a"), g.seat("b"));
        let key = 7910;
        let m = g.share_listing(a, 7011, true, None).unwrap();
        let mut made = vec![m];
        g.time = 10_000_000;
        let mut mine = Vec::new();
        for _ in 0..n {
            let s = g.share_seeing(m, key, Some(20), None, &[]);
            made.push(s);
            mine.push(s);
        }
        let qb = g.share_listing(b_, 7012, true, None).unwrap();
        made.push(qb);
        let mut cuts = Vec::new();
        for i in 0..cut {
            let p = g.share_listing(qb, 77_000 + i as u64, true, None).unwrap();
            let s = g.share_seeing(p, key, Some(20), None, &[]);
            made.extend([p, s]);
            cuts.push(s);
        }
        // Seat b revokes each share itself, so each stays a share the key held, cut: revoking qb instead
        // leaves none of them full on the line, so none is the key's (B28), and they are only frontier tips.
        for s in &cuts {
            made.push(g.revoke(b_, *s, &[]));
        }
        g.time = -10_000_000;
        let mut notes = Vec::new();
        for i in 0..8u64 {
            let p = g.share_listing(a, 78_000 + i, true, None).unwrap();
            let e = g.add(p, "x.note", int(i as i64), &[]);
            made.extend([p, e]);
            notes.push(e);
        }
        g.time = 0;
        let (x, seen) = client_signs(
            &mut g,
            &made,
            a,
            100,
            "share",
            share_body(key, Some(20), &None, false),
        )
        .unwrap();
        made.push(x);
        let state = client_state(&g, &[1, 2, 3], &made);
        let reached = plain_walk(&state, &x);
        let all_mine = mine.iter().all(|s| reached.contains(s));
        let tips = notes.iter().filter(|e| seen.contains(e)).count();
        let cut_named = cuts.iter().filter(|e| seen.contains(e)).count();
        eprintln!(
            "{n} of a's shares, {cut} of b's cut: named {} events: every share of a's reached {all_mine}, \
             {tips} of the 8 tips, {cut_named} of b's cut shares",
            seen.len()
        );
        out.push((n, cut, all_mine, tips, cut_named));
    }
    assert!(
        out.iter().all(|r| r.2),
        "every live share of a's is reached: {out:?}"
    );
    assert!(
        out.iter().all(|r| r.3 == 8),
        "all eight tips are named: {out:?}"
    );
    assert!(
        out.iter().all(|r| r.4 >= r.1.min(31)),
        "another seat's cut shares fill half the room before the frontier, a's newest in it: {out:?}"
    );
}

/// A proposal on main under `by`, or none where the kernel refuses it.
fn try_propose_main(g: &mut Group, by: Digest) -> Option<Digest> {
    let rows = vec![list(vec![
        b("diff"),
        Value::Null,
        Digest::of(ENTRY, &[1]).value(),
    ])];
    let body = fields([
        (0, b("main")),
        (1, Manifest::new().root(Root::Full).value()),
        (2, list(rows)),
    ]);
    g.sign(by, "proposal", body, &[]).ok()
}

/// K1's tenth-round differential at larger worlds, ported (P440, P451, P452, P456): on `seat_world`s of 200
/// to 500 steps (`R10_WORLDS` of them, 24 by default; the round ran 120), (1) `reach_in` with each key's live shares a group names, within a group, exactly what a plain
/// walk does, and across groups nothing; (2) `key_choices` of every key at once is each key's
/// `key_choice_as`, under each setting and a mix; (3) every split's `signs` is what revoking the other tips
/// for real signs under, and every tip left out of `keep` signs nothing so; the refusal names the other
/// share where it differs; (4) `seat_of` agrees with each share's `seat`; (5) for a proposal under each live
/// victim share with events left, the summary's `key_split` is true exactly where the unset client is split
/// or run out under several seats with events left, never where it signs; and no other seat's share is newer
/// or beside, and `same_seat` is the seats' equality.
#[test]
fn choices_reach_and_keeps_agree_at_larger_worlds() {
    let worlds = env_or("R10_WORLDS", 24);
    let first = env_or("R10_SEED", 5001) as u64;
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut bad: Vec<String> = Vec::new();
    for world in 0..worlds as u64 {
        let seed = first + world;
        let steps = 200 + (seed as usize * 13) % 300;
        let w = seat_world(seed, steps);
        let state = client_state(&w.g, &[1, 2, 3], &w.made);
        let view = state.view().unwrap();
        let seats = [w.g.seat("a"), w.g.seat("b"), w.g.seat("c")];
        let keys = state.share_keys();
        bump(&mut counts, "worlds");
        *counts.entry("events").or_insert(0) += w.made.len();
        // (1)
        let ever = state.shares_ever_of(&view, &keys);
        let live: Vec<Vec<Digest>> = ever
            .iter()
            .map(|e| e.iter().filter(|s| s.live).map(|s| s.id).collect())
            .collect();
        let groups: Vec<&[Digest]> = live.iter().map(Vec::as_slice).collect();
        let reach = state.reach_in(&groups);
        let all: Vec<(usize, Digest)> = live
            .iter()
            .enumerate()
            .flat_map(|(i, g)| g.iter().map(move |d| (i, *d)))
            .collect();
        let plain: BTreeMap<Digest, std::collections::BTreeSet<Digest>> = all
            .iter()
            .map(|(_, d)| (*d, plain_walk(&state, d)))
            .collect();
        for (gx, x) in &all {
            for (gy, y) in &all {
                bump(&mut counts, "pairs");
                let want = gx == gy && x != y && plain[x].contains(y);
                if reach.names(x, y) != want {
                    bad.push(format!(
                        "seed {seed}: reach_in names({}, {}) is {}, same key {}",
                        client::hex::short(x),
                        client::hex::short(y),
                        !want,
                        gx == gy
                    ));
                }
            }
        }
        // (2)
        let mut mix = Xorshift(seed | 1);
        let mut settings: Vec<Vec<Option<Digest>>> =
            [None, Some(seats[0]), Some(seats[1]), Some(seats[2])]
                .iter()
                .map(|s| vec![*s; keys.len()])
                .collect();
        settings.push(
            (0..keys.len())
                .map(|_| match mix.below(4) {
                    0 => None,
                    n => Some(seats[n - 1]),
                })
                .collect(),
        );
        for set in &settings {
            let ks: Vec<(kernel::PublicKey, Option<Digest>)> =
                keys.iter().copied().zip(set.iter().copied()).collect();
            for ((k, s), c) in ks.iter().zip(state.key_choices(&view, &ks)) {
                bump(&mut counts, "choices compared");
                if format!("{:?}", state.key_choice_as(&view, k, s.as_ref())) != format!("{c:?}") {
                    bad.push(format!(
                        "seed {seed}: key_choices differs from key_choice_as"
                    ));
                }
            }
        }
        for key in &w.victims {
            let public = Signer::new(*key).public();
            // (4)
            for s in state.key_shares(&view, &public) {
                bump(&mut counts, "seat_of checked");
                if state.seat_of(&s.id) != Some(s.seat) {
                    bad.push(format!(
                        "seed {seed}: seat_of {} differs from its seat",
                        client::hex::short(&s.id)
                    ));
                }
            }
            // (3)
            for setting in [None, Some(seats[0]), Some(seats[1]), Some(seats[2])] {
                let choice = state.key_choice_as(&view, &public, setting.as_ref());
                if let client::state::KeyChoice::Split {
                    tips, keep, signs, ..
                } = &choice
                {
                    bump(&mut counts, "splits");
                    let said = choice.refusal("the key").unwrap_or_default();
                    for (k, _) in tips {
                        let others: Vec<(Digest, Digest)> = tips
                            .iter()
                            .filter(|(t, _)| t.id != k.id)
                            .map(|(t, _)| (t.id, t.seat))
                            .collect();
                        let after = after_revoking(&w, &others, &public, setting);
                        bump(&mut counts, "keep tries");
                        let named = signs.iter().find(|(t, _)| *t == k.id).map(|(_, o)| *o);
                        match (&after, named) {
                            (client::state::KeyChoice::Signs(s), Some(o)) => {
                                if s.id != o {
                                    bad.push(format!(
                                        "seed {seed}: keep {} names {} but signs under {}",
                                        client::hex::short(&k.id),
                                        client::hex::short(&o),
                                        client::hex::short(&s.id)
                                    ));
                                }
                                if o != k.id {
                                    bump(&mut counts, "keeps signing under an older share");
                                    if !said.contains(&client::hex::short(&o)) {
                                        bad.push(format!(
                                            "seed {seed}: the refusal doesn't name {}",
                                            client::hex::short(&o)
                                        ));
                                    }
                                }
                            }
                            (client::state::KeyChoice::Signs(s), None) => bad.push(format!(
                                "seed {seed}: {} isn't kept but revoking the rest signs under {}",
                                client::hex::short(&k.id),
                                client::hex::short(&s.id)
                            )),
                            (_, Some(_)) => bad.push(format!(
                                "seed {seed}: {} is kept but revoking the rest signs nothing",
                                client::hex::short(&k.id)
                            )),
                            _ => {}
                        }
                        if keep.contains(&k.id) != named.is_some() {
                            bad.push(format!("seed {seed}: keep and signs disagree"));
                        }
                    }
                }
            }
            // (5)
            let mine: Vec<client::state::KeyShare> = state
                .key_shares(&view, &public)
                .into_iter()
                .filter(|s| s.left())
                .take(3)
                .collect();
            for s in mine {
                let mut g = fork(&w.g);
                let Some(p) = try_propose_main(&mut g, s.id) else {
                    bump(&mut counts, "proposals refused");
                    continue;
                };
                let mut made = w.made.clone();
                made.push(p);
                let st = client_state(&g, &[1, 2, 3], &made);
                let v = st.view().unwrap();
                let chain = st.chain(&v, "main").unwrap();
                let Ok(sum) = client::summary::Summary::of(&st, &v, &chain, "main", &p) else {
                    bump(&mut counts, "summaries refused");
                    continue;
                };
                bump(&mut counts, "summaries");
                let unset = st.key_choice_as(&v, &public, None);
                let by_seat = match &unset {
                    client::state::KeyChoice::Split { seats, .. } => !seats.is_empty(),
                    client::state::KeyChoice::RunOut { seats, .. } => !seats.is_empty(),
                    _ => false,
                };
                // Seats of the newest live with events left, per seat, read plainly.
                let lv: Vec<client::state::KeyShare> = st.key_shares(&v, &public);
                let ids: Vec<Digest> = lv.iter().map(|x| x.id).collect();
                let r = st.reach(&ids);
                let seats_left: std::collections::BTreeSet<Digest> = r
                    .newest_by_seat(&lv)
                    .iter()
                    .filter(|x| x.left())
                    .map(|x| x.seat)
                    .collect();
                let want = seats_left.len() > 1;
                if sum.key_split != want {
                    bad.push(format!(
                        "seed {seed}: key_split {} but {} seats' newest have events left",
                        sum.key_split,
                        seats_left.len()
                    ));
                }
                if sum.key_split && matches!(unset, client::state::KeyChoice::Signs(_)) {
                    bad.push(format!(
                        "seed {seed}: key_split, yet the unset client signs"
                    ));
                }
                if sum.key_split != by_seat {
                    bump(&mut counts, "key_split differs from a refusal naming seats");
                    if counts["key_split differs from a refusal naming seats"] <= 5 {
                        eprintln!(
                            "seed {seed}: key_split {} where the unset choice is {}",
                            sum.key_split,
                            unset
                                .refusal("K")
                                .unwrap_or_else(|| "signed".into())
                                .chars()
                                .take(160)
                                .collect::<String>()
                        );
                    }
                }
                for o in &sum.key_shares {
                    bump(&mut counts, "other shares shown");
                    let same = st.seat_of(&o.id) == st.seat_of(&s.id);
                    if o.same_seat != same {
                        bad.push(format!("seed {seed}: same_seat {} differs", o.same_seat));
                    }
                    if !o.same_seat && (o.newer || o.beside) {
                        bad.push(format!(
                            "seed {seed}: another seat's share is newer or beside"
                        ));
                    }
                }
            }
        }
    }
    eprintln!("{counts:?}");
    for b in bad.iter().take(30) {
        eprintln!("{b}");
    }
    eprintln!("{} disagreements", bad.len());
    assert!(bad.is_empty(), "{} disagreements", bad.len());
}

/// P451's plans at larger sizes than its test's 65 to 74 tips, K1's tenth-round test ported (P442, P451,
/// P456): on wide worlds of 100 to 260 tips, revoking exactly the ids a refusal names frees the key in one
/// pass, and they are the plan.
#[test]
fn plans_free_the_key_in_one_pass_at_larger_sizes() {
    let worlds = env_or("R10_WIDE", 16);
    let mut bad = Vec::new();
    let mut rows = Vec::new();
    for w in 0..worlds as u64 {
        let (tips, beside, deep) = match w % 4 {
            0 => (100 + (w as usize * 11) % 60, 0, 6),
            1 => (130, 1, 12),
            2 => (180, 3, 2),
            _ => (260, 0, 3),
        };
        let (g, made) = wide_world(1000 + w, tips, |r| r.below(deep + 1), beside);
        let (room, wide) = plan_at(&g, &made);
        if wide <= 64 {
            continue;
        }
        let refused =
            match seat_a_signs(&g, &made, "share", share_body(7900, Some(20), &None, false)) {
                Ok(_) => {
                    bad.push(format!("world {w}: {wide} newest, and a share was signed"));
                    continue;
                }
                Err(e) => e,
            };
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let named: Vec<Digest> = state
            .key_shares(&view, &Signer::new(7900).public())
            .into_iter()
            .map(|s| s.id)
            .filter(|id| refused.contains(&client::hex::short(id)))
            .collect();
        let plan: std::collections::BTreeSet<Digest> = room.revoke.iter().copied().collect();
        let got: std::collections::BTreeSet<Digest> = named.iter().copied().collect();
        if got != plan {
            bad.push(format!(
                "world {w}: the refusal names {} of the plan's {}, and {} others",
                got.intersection(&plan).count(),
                plan.len(),
                got.difference(&plan).count()
            ));
        }
        let mut g2 = fork(&g);
        let mut made2 = made.clone();
        let a = g.seat("a");
        for id in &named {
            made2.push(g2.revoke(a, *id, &[]));
        }
        let freed = seat_a_signs(
            &g2,
            &made2,
            "share",
            share_body(7900, Some(20), &None, false),
        );
        eprintln!(
            "world {w}: {tips} tips, {wide} newest; plan {} ids; refusal names {}; {} bytes of refusal; revoking them: {}",
            room.revoke.len(),
            named.len(),
            refused.len(),
            if freed.is_ok() { "signed" } else { "refused" }
        );
        rows.push((wide, room.revoke.len(), freed.is_ok()));
        if let Err(e) = freed {
            bad.push(format!(
                "world {w}: still refused: {}",
                e.chars().take(200).collect::<String>()
            ));
        }
    }
    for b in &bad {
        eprintln!("{b}");
    }
    eprintln!("{rows:?}");
    assert!(bad.is_empty(), "{} disagreements", bad.len());
}

/// R10-3 of K1's tenth round, ported (P458): P455 filled its half of the room before the frontier with every
/// other seat's newest cut shares at once, highest claimed first, so in A869's world (seat b's cut C listing
/// T, claimed far behind a flood of 128 tips) seat c's 32 cut shares claimed ahead, about 97 events, filled
/// it: a's share N named c's and not C, the summary dropped C, and a later draft noted C again; with 31 of
/// c's, N still named C. Now the half is filled one seat at a time, round robin, so with 31, 32 and 40 of c's
/// N names C, the summary lists it, and no later draft notes it.
#[test]
fn another_seats_cut_shares_claimed_ahead_never_push_out_a_third_seats() {
    let t = id_of(&test_az(false));
    let mut bad = Vec::new();
    for extra in [31usize, 32, 40] {
        let mut g = obliging3();
        let (a, b_, c_) = (g.seat("a"), g.seat("b"), g.seat("c"));
        let key = 7950;
        let mut made = Vec::new();
        for i in 0..128u64 {
            let s = g.share_to(b_, 7960 + i, 5, None);
            let p = g.propose(s, &[("x", 1)], &[]);
            made.extend([s, p]);
        }
        g.time = -10_000_000_000;
        let c = g.share_to(b_, key, 20, Some(vec![test_az(false)]));
        let cut = g.revoke(b_, c, &[c]);
        made.extend([c, cut]);
        g.time = 20_000_000_000;
        let qc = g.share_listing(c_, 7012, true, None).unwrap();
        made.push(qc);
        let mut theirs = Vec::new();
        for i in 0..extra {
            let p = g.share_listing(qc, 77_000 + i as u64, true, None).unwrap();
            let s = g.share_seeing(p, key, Some(20), None, &[]);
            made.extend([p, s]);
            theirs.push(s);
        }
        for s in &theirs {
            made.push(g.revoke(c_, *s, &[]));
        }
        g.time = 100_000;
        let body = sim::share(&Signer::new(key).public(), everything(), false, Some(20));
        let (n, seen) = client_signs(&mut g, &made, a, 100, "share", body).unwrap();
        g.keys.insert(n, key);
        let p = g.propose(n, &[("d", 1)], &[]);
        made.extend([n, p]);
        let state = client_state(&g, &[1, 2, 3], &made);
        let view = state.view().unwrap();
        let chain = state.chain(&view, "main").unwrap();
        let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
        let lists_c = s
            .key_shares
            .iter()
            .any(|o| o.id == c && o.sheds.contains(&t));
        let later = state.beside(&view, &Signer::new(key).public(), &Default::default(), &a);
        let notes_c = later.gone.iter().any(|(x, _)| x.id == c);
        let named_theirs = theirs.iter().filter(|x| seen.contains(x)).count();
        eprintln!(
            "{extra} of c's cut shares claimed ahead: N names {} events, {named_theirs} of c's, C: {}; the summary \
             lists C: {lists_c}; a later draft notes C again: {notes_c}",
            seen.len(),
            seen.contains(&c)
        );
        if !seen.contains(&c) || !lists_c || notes_c {
            bad.push(extra);
        }
    }
    assert!(
        bad.is_empty(),
        "with {bad:?} of c's cut shares, N leaves C out"
    );
}

/// GONESEAT of K1's tenth-round compare (seed 1, world 26; P439, P455, P462): the summary read the newest of
/// the shares a proposal's share names across seats, so a seat's share run out, named by another seat's,
/// wasn't shown, though a share supersedes only its own seat's shares by naming them. Seat a's X0 for the key
/// ends after one event, which it signed; seat c's X1, listing T, names X0; seat b's X2, listing T, names X1,
/// and the key's proposal goes under X2. The summary shows X1, with events left, and X0, seat a's newest of
/// the shares X2 names, run out: each another seat's, never newer nor beside.
#[test]
fn a_summary_shows_the_newest_named_share_of_each_seat() {
    let mut g = obliging3();
    let (a, b_, c) = (g.seat("a"), g.seat("b"), g.seat("c"));
    let key = 7960;
    let t = test_az(false);
    let x0 = g.share_to(a, key, 1, None);
    let used = g.propose(x0, &[("c", 1)], &[]);
    let x1 = g.share_seeing(c, key, Some(20), Some(vec![t.clone()]), &[x0, used]);
    let x2 = g.share_seeing(b_, key, Some(20), Some(vec![t]), &[x1]);
    let p = g.propose(x2, &[("b", 1)], &[]);
    let made = vec![x0, used, x1, x2, p];
    let state = client_state(&g, &[1, 2, 3], &made);
    let view = state.view().unwrap();
    let chain = state.chain(&view, "main").unwrap();
    let s = client::summary::Summary::of(&state, &view, &chain, "main", &p).unwrap();
    let shown: Vec<(Digest, bool, bool, bool, bool, bool)> = s
        .key_shares
        .iter()
        .map(|o| (o.id, o.same_seat, o.live, o.left, o.newer, o.beside))
        .collect();
    eprintln!(
        "the summary's other shares: {shown:?}; X0 {}, X1 {}",
        client::hex::short(&x0),
        client::hex::short(&x1)
    );
    assert!(
        shown.contains(&(x1, false, true, true, false, false)),
        "X1, seat c's, with events left: {shown:?}"
    );
    assert!(
        shown.contains(&(x0, false, true, false, false, false)),
        "X0, seat a's newest of the shares X2 names, run out, though seat c's X1 names it: {shown:?}"
    );
    assert_eq!(shown.len(), 2, "nothing else: {shown:?}");
}
