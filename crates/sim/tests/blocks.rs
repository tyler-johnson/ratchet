//! The kernel against the answers of the model in `research/blocks`, which shares no code with it, on
//! worlds the model grew. Each world's events are built again with real keys, encodings and signatures.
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
use kernel::{Digest, Genesis, Ledger, Level, Manifest, Report, Root};
use serde_json::Value as J;
use sim::make::fields;
use sim::{Draft, Signer, cap};
use std::collections::{BTreeMap, BTreeSet};

fn seed(text: &str) -> u64 {
    text.bytes().fold(1469598103934665603u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(1099511628211)
    })
}

fn bytes(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

fn caps(acts: &J) -> Vec<Value> {
    let all = |action: &str, to: &str| cap((action, to), ("", ""));
    let one = |act: &J| match act.as_str().unwrap() {
        "order" => all("order", "order\0"),
        "propose" => all("propose", "propose\0"),
        "rule" => all("rule/", "rule0"),
        other => panic!("{other}"),
    };
    acts.as_array().unwrap().iter().map(one).collect()
}

struct World {
    ledger: Ledger,
    /// Every event's id, refused or not.
    ids: Vec<Digest>,
    /// The model's block ids, as the kernel's.
    blocks: BTreeMap<String, Digest>,
    seats: BTreeMap<String, Signer>,
    shares: BTreeMap<usize, Signer>,
    refused: BTreeSet<usize>,
}

impl World {
    fn genesis_id(&self) -> Digest {
        self.ledger.genesis().id
    }

    fn charter(&self, at: &J) -> Digest {
        match at {
            J::String(g) if g == "genesis" => self.genesis_id(),
            J::Number(n) => self.ids[n.as_u64().unwrap() as usize],
            _ => panic!(),
        }
    }

    fn grant(&self, under: &J) -> Digest {
        match under {
            J::Array(parts) => seat_id(
                &self.charter(&parts[1]),
                parts[2].as_str().unwrap().as_bytes(),
            ),
            J::Number(n) => self.ids[n.as_u64().unwrap() as usize],
            _ => panic!(),
        }
    }

    fn block(&self, id: &J) -> Digest {
        let id = id.as_str().unwrap();
        if id == "genesis" {
            return self.genesis_id();
        }
        self.blocks
            .get(id)
            .copied()
            .unwrap_or_else(|| Digest::of("unknown block", id.as_bytes()))
    }

    /// A content's bytes. Anything the model doesn't give a shape is opaque.
    fn content(&self, value: &J) -> Vec<u8> {
        let kind = value.as_array().and_then(|v| v.first()).and_then(J::as_str);
        let parts = value.as_array();
        match (kind, parts.map(Vec::len)) {
            (Some("seat"), Some(3)) => {
                let key = Signer::new(seed(parts.unwrap()[1].as_str().unwrap_or("?"))).public();
                let caps = caps(&parts.unwrap()[2]);
                encode(&fields([
                    (0, key.value()),
                    (1, Value::Array(caps)),
                    (2, Value::Bool(true)),
                ]))
            }
            (Some("commons"), Some(1)) => encode(&fields([])),
            (Some("rule"), Some(2)) if parts.unwrap()[1].is_u64() => {
                encode(&Value::Int(parts.unwrap()[1].as_i64().unwrap()))
            }
            (Some("ended"), Some(3)) => {
                let p = parts.unwrap();
                let seat = if p[1].is_array() || p[1].is_number() {
                    self.grant(&p[1]).value()
                } else {
                    Value::Null
                };
                let mut honor = kernel::cbor::Map::new();
                let mut fine = true;
                for pair in p[2].as_array().unwrap() {
                    let event = self
                        .ids
                        .get(pair[1].as_u64().unwrap_or(u64::MAX) as usize)
                        .map(|d| d.value());
                    fine &=
                        honor.insert(self.grant(&pair[0]).value(), event.unwrap_or(Value::Null));
                }
                let honor = if fine { Value::Map(honor) } else { Value::Null };
                encode(&fields([(0, seat), (1, honor)]))
            }
            _ => encode(&Value::Text(value.to_string())),
        }
    }

    fn digest(&self, value: &J) -> Value {
        if value.is_null() {
            Value::Null
        } else {
            Digest::of(ENTRY, &self.content(value)).value()
        }
    }

    /// A change, in name order, and the content of each entry it sets.
    fn change(&self, change: &J) -> (Value, Vec<Vec<u8>>) {
        let mut rows: Vec<&J> = change.as_array().unwrap().iter().collect();
        rows.sort_by_key(|row| row[0].as_str().unwrap().to_owned());
        let contents = rows
            .iter()
            .filter(|r| !r[2].is_null())
            .map(|r| self.content(&r[2]))
            .collect();
        let row = |r: &&J| {
            Value::Array(vec![
                bytes(r[0].as_str().unwrap()),
                self.digest(&r[1]),
                self.digest(&r[2]),
            ])
        };
        (Value::Array(rows.iter().map(row).collect()), contents)
    }

    fn manifest(&self, entries: &J) -> Manifest {
        let entry = |pair: &J| {
            (
                pair[0].as_str().unwrap().as_bytes().to_vec(),
                Digest::of(ENTRY, &self.content(&pair[1])),
            )
        };
        entries.as_array().unwrap().iter().map(entry).collect()
    }
}

fn build(world: &J) -> World {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut w = World {
        ledger: Ledger::new(Genesis::read(&sim::genesis_of(&[])).unwrap()),
        ids: Vec::new(),
        blocks: BTreeMap::new(),
        seats: BTreeMap::new(),
        shares: BTreeMap::new(),
        refused: BTreeSet::new(),
    };
    for (name, content) in world["genesis"].as_object().unwrap() {
        entries.push((name.clone(), w.content(content)));
    }
    w.ledger = Ledger::new(Genesis::read(&sim::genesis_of(&entries)).unwrap());
    // The model's roots, as the kernel's: from the first event the model says has it right, made when it
    // is first needed, so that whatever its entries name exists by then.
    let mut roots: BTreeMap<String, Digest> = BTreeMap::new();
    let events = world["events"].as_array().unwrap();
    let right: Vec<(&str, &J)> = events
        .iter()
        .filter_map(|e| {
            let r = e["root"]
                .as_object()
                .filter(|r| r["ok"].as_bool().unwrap())?;
            Some((e["body"]["root"].as_str()?, r.get("new")?))
        })
        .collect();
    for (n, e) in world["events"].as_array().unwrap().iter().enumerate() {
        let b = &e["body"];
        let kind = e["kind"].as_str().unwrap();
        let (kind, body): (&'static str, Value) =
            match kind {
                "share" => {
                    let signer = Signer::new(10_000 + n as u64);
                    let mut endings = Vec::new();
                    if let Some(max) = b["max"].as_i64() {
                        endings.push(Value::Array(vec![Value::Int(1), Value::Int(max)]));
                    }
                    if let Some(at) = b["at"].as_array() {
                        endings.push(Value::Array(vec![
                            Value::Int(0),
                            bytes(at[0].as_str().unwrap()),
                            Value::Int(at[1].as_i64().unwrap()),
                        ]));
                    }
                    let mut parts = vec![
                        (0, signer.public().value()),
                        (1, Value::Array(caps(&b["acts"]))),
                        (2, Value::Bool(b["may"].as_bool().unwrap())),
                    ];
                    if !endings.is_empty() {
                        parts.push((3, Value::Array(endings)));
                    }
                    w.shares.insert(n, signer);
                    ("share", fields(parts))
                }
                "unshare" => {
                    let mut honor = kernel::cbor::Map::new();
                    for pair in b["honor"].as_array().unwrap() {
                        assert!(honor.insert(
                            w.grant(&pair[0]).value(),
                            w.ids[pair[1].as_u64().unwrap() as usize].value()
                        ));
                    }
                    (
                        "unshare",
                        fields([
                            (0, w.ids[b["of"].as_u64().unwrap() as usize].value()),
                            (1, Value::Map(honor)),
                        ]),
                    )
                }
                "ruling" => {
                    let target = Value::Array(vec![
                        Value::Int(0),
                        w.ids[b["target"].as_u64().unwrap() as usize].value(),
                    ]);
                    (
                        "ruling",
                        fields([
                            (0, bytes(b["say"].as_str().unwrap())),
                            (1, target),
                            (2, Digest::of("why", b"").value()),
                        ]),
                    )
                }
                "proposal" => {
                    let (change, contents) = w.change(&b["change"]);
                    let mut parts = vec![
                        (0, bytes(b["commons"].as_str().unwrap())),
                        (1, Digest::of("base", b"").value()),
                        (2, change),
                    ];
                    if b["commons"] == "charter" {
                        parts.push((
                            3,
                            Value::Array(contents.into_iter().map(Value::Bytes).collect()),
                        ));
                    }
                    ("proposal", fields(parts))
                }
                "block" => {
                    let said = b["root"].as_str().unwrap();
                    if !roots.contains_key(said)
                        && let Some((_, new)) = right.iter().find(|(r, _)| *r == said)
                    {
                        roots.insert(said.to_owned(), w.manifest(new).root(Root::Full));
                    }
                    let root = roots
                        .get(said)
                        .copied()
                        .unwrap_or_else(|| Digest::of("wrong root", said.as_bytes()));
                    let proposal = b["proposal"]
                        .as_u64()
                        .map_or(Value::Null, |p| w.ids[p as usize].value());
                    let (change, _) = w.change(&b["change"]);
                    if b["commons"] == "charter" {
                        let mut pins = kernel::cbor::Map::new();
                        for pair in b["pins"].as_array().unwrap() {
                            assert!(pins.insert(
                                bytes(pair[0].as_str().unwrap()),
                                w.block(&pair[1]).value()
                            ));
                        }
                        let prev = w.charter(&b["prev"]);
                        (
                            "charter",
                            fields([
                                (0, prev.value()),
                                (1, change),
                                (2, root.value()),
                                (3, proposal),
                                (4, Value::Map(pins)),
                            ]),
                        )
                    } else {
                        let outside = b["outside"]
                            .as_i64()
                            .map_or(Value::Null, |o| Value::Bytes(vec![o as u8]));
                        let prev = w.block(&b["prev"]);
                        let body = fields([
                            (0, bytes(b["commons"].as_str().unwrap())),
                            (1, Value::Int(b["height"].as_i64().unwrap())),
                            (2, prev.value()),
                            (3, change.clone()),
                            (4, root.value()),
                            (5, outside.clone()),
                            (6, proposal),
                        ]);
                        if let Some(bid) = e["bid"].as_str() {
                            let report = Report {
                                commons: b["commons"].as_str().unwrap().as_bytes().to_vec(),
                                height: b["height"].as_u64().unwrap_or(0),
                                prev,
                                change: Vec::new(),
                                root,
                                outside: b["outside"].as_i64().map(|o| vec![o as u8]),
                                proposal: None,
                            };
                            w.blocks.entry(bid.to_owned()).or_insert(report.id());
                        }
                        ("block", body)
                    }
                }
                other => panic!("{other}"),
            };
        let under = w.grant(&e["under"]);
        let signer = match &e["under"] {
            J::Array(parts) => {
                let charter = &parts[1];
                let name = parts[2].as_str().unwrap();
                let content = if charter == "genesis" {
                    world["genesis"][format!("seat/{name}")].clone()
                } else {
                    let change =
                        &world["events"][charter.as_u64().unwrap() as usize]["body"]["change"];
                    change
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|r| r[0] == format!("seat/{name}"))
                        .map(|r| r[2].clone())
                        .unwrap_or(J::Null)
                };
                let key = content.get(1).and_then(J::as_str).unwrap_or("?").to_owned();
                w.seats
                    .entry(key.clone())
                    .or_insert_with(|| Signer::new(seed(&key)));
                w.seats.get(&key).unwrap()
            }
            J::Number(s) => w.shares.get(&(s.as_u64().unwrap() as usize)).unwrap(),
            _ => panic!(),
        };
        let draft = Draft {
            ledger: w.genesis_id(),
            kind,
            under,
            seq: e["seq"].as_i64().unwrap(),
            prev: e["prev"].as_u64().map(|p| w.ids[p as usize]),
            seen: e["seen"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| w.ids[s.as_u64().unwrap() as usize])
                .collect(),
            body,
            time: n as i64,
        };
        let wire = draft.wire(signer);
        w.ids.push(draft.id());
        if w.ledger.admit(&wire).is_err() {
            w.refused.insert(n);
        }
    }
    w
}

/// Whether the model's world can be built here at all: a few things it allows are spelled differently.
fn buildable(world: &J) -> bool {
    let events = world["events"].as_array().unwrap();
    events.iter().all(|e| {
        let b = &e["body"];
        let empty = e["kind"] == "share" && b["acts"].as_array().unwrap().is_empty();
        let target = e["kind"] == "ruling"
            && events[b["target"].as_u64().unwrap() as usize]["kind"] != "proposal";
        !empty && !target
    })
}

fn check(n: usize, world: &J, answers: &J) -> usize {
    let w = build(world);
    let name = |at: &J| -> Digest { w.charter(at) };
    let expected: BTreeSet<usize> = answers["refused"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_u64().unwrap() as usize)
        .collect();
    assert_eq!(w.refused, expected, "world {n}: refused");
    let lines: BTreeSet<Digest> = answers["leaves"]
        .as_array()
        .unwrap()
        .iter()
        .map(name)
        .collect();
    assert_eq!(
        w.ledger.lines().into_iter().collect::<BTreeSet<_>>(),
        lines,
        "world {n}: lines"
    );
    let mut checked = 0;
    for (q, (query, answer)) in world["queries"]
        .as_array()
        .unwrap()
        .iter()
        .zip(answers["queries"].as_array().unwrap())
        .enumerate()
    {
        let view = match query.get("line") {
            Some(line) => w.ledger.line(&name(line)),
            None => {
                let heads: Vec<Digest> = query["heads"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|i| w.ids[i.as_u64().unwrap() as usize])
                    .collect();
                w.ledger.reach(&heads)
            }
        };
        let Some(answer) = answer.as_object() else {
            assert!(view.is_none(), "world {n} query {q}: two lines");
            continue;
        };
        let view = view.unwrap_or_else(|| panic!("world {n} query {q}: one line"));
        let charter: Vec<Digest> = answer["charter"]
            .as_array()
            .unwrap()
            .iter()
            .map(name)
            .collect();
        assert_eq!(view.charter(), charter, "world {n} query {q}: charter");
        for (commons, chain) in answer["chains"].as_object().unwrap() {
            let chain: Vec<Digest> = chain
                .as_array()
                .unwrap()
                .iter()
                .map(|b| w.block(b))
                .collect();
            let (found, halted) = view.chain(commons.as_bytes()).unwrap();
            if found != chain {
                for (event, block) in w.ledger.valid_reports() {
                    let at = w.ids.iter().position(|i| *i == event).unwrap();
                    println!("valid {at} for {block:?}");
                }
            }
            assert_eq!(found, chain, "world {n} query {q}: {commons}");
            assert_eq!(
                halted,
                answer["halted"][commons].as_bool().unwrap(),
                "world {n} query {q}: {commons} halted"
            );
            for (block, status) in answer["status"][commons].as_object().unwrap() {
                assert_eq!(
                    view.status(&w.block(&J::String(block.clone()))),
                    status.as_str().unwrap(),
                    "world {n} query {q}: status of {block}"
                );
            }
        }
        for (at, level) in answer["levels"].as_object().unwrap() {
            let at: usize = at.parse().unwrap();
            let level =
                [Level::None, Level::Closing, Level::Full][level.as_u64().unwrap() as usize];
            assert_eq!(
                view.level(&w.ids[at]),
                Some(level),
                "world {n} query {q}: level of {at}: {}",
                view.explain(&w.ids[at])
            );
            checked += 1;
        }
        let open: BTreeSet<usize> = answer["open"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_u64().unwrap() as usize)
            .collect();
        for at in 0..w.ids.len() {
            if world["events"][at]["kind"] == "proposal"
                && !w.refused.contains(&at)
                && answer["levels"].get(at.to_string()).is_some()
            {
                assert_eq!(
                    view.is_open(&w.ids[at]),
                    open.contains(&at),
                    "world {n} query {q}: open {at}"
                );
            }
        }
    }
    checked
}

#[test]
fn the_kernel_agrees_with_the_model() {
    // WORLDS and ANSWERS name larger files made the same way: `research/blocks/dump.py`.
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    let worlds: Vec<J> =
        serde_json::from_slice(&std::fs::read(path("WORLDS", "blocks.json")).unwrap()).unwrap();
    let answers: Vec<J> =
        serde_json::from_slice(&std::fs::read(path("ANSWERS", "blocks-answers.json")).unwrap())
            .unwrap();
    let (mut built, mut levels) = (0, 0);
    for (n, (world, answer)) in worlds.iter().zip(&answers).enumerate() {
        if buildable(world) {
            built += 1;
            levels += check(n, world, answer);
        }
    }
    println!("{built} of {} worlds, {levels} levels", worlds.len());
    assert!(built * 10 > worlds.len() * 8);
}
