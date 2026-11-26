//! The kernel against the answers of the model in `research/judging`, which shares no code with it, on
//! the model's hand-built scenarios and on worlds it grew. Each world's events are built again with real
//! keys, encodings, signatures, tries and ids. Every refusal, line, chain, halt, status and level is
//! compared, and every judgment: each obligation's state, bare state and mark, and the decision, both
//! ways, where we stand, at each landing and at each charter block.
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
use kernel::{Digest, Genesis, Judgment, Ledger, Level, Manifest, Report, Root, View};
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

fn junk(what: &str, text: &str) -> Digest {
    Digest::of(what, text.as_bytes())
}

/// The model's actions as capabilities over every commons and name. Its `rule` is every ordinary ruling:
/// everything under `rule/` but waivers and set-asides, which are their own.
fn caps(acts: &J) -> Vec<Value> {
    let every = |from: &str, to: &str| cap((from, to), ("", ""));
    let exact = |action: &str| every(action, &format!("{action}\0"));
    let mut out = Vec::new();
    for act in acts.as_array().unwrap() {
        match act.as_str().unwrap() {
            "rule" => out.extend([
                every("rule/", "rule/set-aside"),
                every("rule/set-aside\0", "rule/waive"),
                every("rule/waive\0", "rule0"),
            ]),
            "waive" => out.push(exact("rule/waive")),
            "set-aside" => out.push(exact("rule/set-aside")),
            other => out.push(exact(other)),
        }
    }
    out
}

fn range(from: &J, to: &J) -> [Value; 2] {
    let end = to.as_str().map_or(Value::Null, bytes);
    [bytes(from.as_str().unwrap_or("")), end]
}

fn apart(flags: &J) -> i64 {
    let bit = |f: &J| match f.as_str().unwrap() {
        "author" => 1,
        "sponsors" => 2,
        "subjects" => 4,
        other => panic!("{other}"),
    };
    flags
        .as_array()
        .unwrap()
        .iter()
        .map(bit)
        .fold(0, |a, b| a | b)
}

/// A rule in the model's form, as bytes' value. `None` if it has no encoding.
fn rule(r: &J) -> Option<Value> {
    let parts = r.as_array()?;
    let seats = |s: &J| match s {
        J::String(x) if x == "subjects" => Some(Value::Int(0)),
        J::Array(p) if p.len() == 2 => Some(Value::Array(range(&p[0], &p[1]).to_vec())),
        _ => None,
    };
    let int = |v: &J| v.as_i64().map(Value::Int);
    let text = |v: &J| v.as_str().map(bytes);
    let list = |rs: &[J]| {
        rs.iter()
            .map(rule)
            .collect::<Option<Vec<_>>>()
            .map(Value::Array)
    };
    let op = parts.first()?.as_str()?;
    let value = match op {
        "all" => vec![Value::Int(0), list(&parts[1..])?],
        "any" => vec![Value::Int(1), list(&parts[1..])?],
        "met" => vec![Value::Int(2)],
        "count" => vec![
            Value::Int(3),
            text(&parts[1])?,
            seats(&parts[2])?,
            int(&parts[3])?,
            Value::Int(apart(&parts[4])),
        ],
        "share" => vec![
            Value::Int(4),
            text(&parts[1])?,
            seats(&parts[2])?,
            int(&parts[3])?,
            int(&parts[4])?,
            Value::Int(apart(&parts[5])),
        ],
        "by" => vec![Value::Int(5), text(&parts[1])?, text(&parts[2])?],
        "none" => vec![
            Value::Int(6),
            text(&parts[1])?,
            seats(&parts[2])?,
            Value::Int(apart(&parts[3])),
        ],
        "changes" => {
            let [from, to] = range(&parts[1], &parts[2]);
            vec![Value::Int(7), from, to, rule(&parts[3])?]
        }
        _ => return None,
    };
    Some(Value::Array(value))
}

/// An obligation's definition, with its defaults left out.
fn definition(d: &J) -> Value {
    let mut parts = vec![(0, bytes(d["commons"].as_str().unwrap()))];
    let [from, to] = range(&d["lo"], &d["hi"]);
    parts.push((1, from));
    parts.push((2, to));
    let mut kinds: Vec<&str> = d["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    kinds.sort();
    parts.push((3, Value::Array(kinds.into_iter().map(bytes).collect())));
    let scope = d["scope"].as_array().unwrap();
    if !(scope[0] == "" && scope[1].is_null()) {
        parts.push((4, Value::Array(range(&scope[0], &scope[1]).to_vec())));
    }
    if d["t"] != 1 {
        parts.push((5, Value::Int(d["t"].as_i64().unwrap())));
    }
    if apart(&d["apart"]) != 0 {
        parts.push((6, Value::Int(apart(&d["apart"]))));
    }
    let mut reads: Vec<&str> = d["reads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    reads.sort();
    if !reads.is_empty() {
        parts.push((7, Value::Array(reads.into_iter().map(bytes).collect())));
    }
    let floors = d["floor"].as_array().unwrap();
    if !floors.is_empty() {
        let floor = |f: &J| {
            let [from, to] = range(&f[1], &f[2]);
            let view = if f[3] == "names" { 1 } else { 0 };
            Value::Array(vec![
                f[0].as_str().map_or(Value::Null, bytes),
                from,
                to,
                Value::Int(view),
            ])
        };
        parts.push((8, Value::Array(floors.iter().map(floor).collect())));
    }
    if d["standing"].as_bool().unwrap() {
        parts.push((9, Value::Bool(true)));
    }
    if d["q"] != "" {
        parts.push((10, junk("question", d["q"].as_str().unwrap()).value()));
    }
    fields(parts)
}

struct Defs {
    values: BTreeMap<String, Value>,
    ids: BTreeMap<String, Digest>,
}

impl Defs {
    fn new(table: &J) -> Self {
        let mut values = BTreeMap::new();
        let mut ids = BTreeMap::new();
        for (oid, d) in table.as_object().unwrap() {
            let value = definition(d);
            ids.insert(oid.clone(), Digest::of(OBLIGATION, &encode(&value)));
            values.insert(oid.clone(), value);
        }
        Defs { values, ids }
    }

    fn id(&self, oid: &J) -> Digest {
        let oid = oid.as_str().unwrap_or("?");
        self.ids
            .get(oid)
            .copied()
            .unwrap_or_else(|| junk("unknown obligation", oid))
    }

    fn value(&self, d: &J) -> Value {
        self.values[d["ob"].as_str().unwrap()].clone()
    }
}

struct World<'d> {
    defs: &'d Defs,
    ledger: Ledger,
    ids: Vec<Digest>,
    blocks: BTreeMap<String, Digest>,
    seats: BTreeMap<String, Signer>,
    shares: BTreeMap<usize, Signer>,
    refused: BTreeSet<usize>,
}

impl World<'_> {
    fn genesis_id(&self) -> Digest {
        self.ledger.genesis().id
    }

    fn event(&self, at: &J) -> Digest {
        match at {
            J::String(g) if g == "genesis" => self.genesis_id(),
            J::Number(n) => self.ids[n.as_u64().unwrap() as usize],
            other => junk("not an event", &other.to_string()),
        }
    }

    fn grant(&self, under: &J) -> Digest {
        match under {
            J::Array(parts) => seat_id(
                &self.event(&parts[1]),
                parts[2].as_str().unwrap().as_bytes(),
            ),
            other => self.event(other),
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
            .unwrap_or_else(|| junk("unknown block", id))
    }

    /// A name's bytes: `lifted/` and an obligation's real id.
    fn name(&self, name: &str) -> Vec<u8> {
        match name.strip_prefix("lifted/") {
            Some(oid) if self.defs.ids.contains_key(oid) => {
                [b"lifted/".as_slice(), self.defs.ids[oid].as_bytes()].concat()
            }
            _ => name.as_bytes().to_vec(),
        }
    }

    /// A content's bytes. Anything the model doesn't give a shape is opaque.
    fn content(&self, value: &J) -> Vec<u8> {
        let parts = value.as_array();
        let kind = parts.and_then(|v| v.first()).and_then(J::as_str);
        let opaque = || encode(&Value::Text(value.to_string()));
        match (kind, parts.map(Vec::len)) {
            (Some("seat"), Some(3)) => {
                let p = parts.unwrap();
                let key = Signer::new(seed(p[1].as_str().unwrap_or("?"))).public();
                encode(&fields([
                    (0, key.value()),
                    (1, Value::Array(caps(&p[2]))),
                    (2, Value::Bool(true)),
                ]))
            }
            (Some("commons" | "root" | "lifted"), Some(1)) => encode(&fields([])),
            (Some("rule"), Some(2)) => rule(&parts.unwrap()[1]).map_or_else(opaque, |r| encode(&r)),
            (Some("oblige"), Some(2)) => encode(&self.defs.value(&parts.unwrap()[1])),
            (Some("ended"), Some(3)) => {
                let p = parts.unwrap();
                let seat = if p[1].is_array() || p[1].is_number() {
                    self.grant(&p[1]).value()
                } else {
                    Value::Null
                };
                let mut honor = Map::new();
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
            _ => opaque(),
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
        rows.sort_by_key(|row| self.name(row[0].as_str().unwrap()));
        let contents = rows
            .iter()
            .filter(|r| !r[2].is_null())
            .map(|r| self.content(&r[2]))
            .collect();
        let row = |r: &&J| {
            Value::Array(vec![
                Value::Bytes(self.name(r[0].as_str().unwrap())),
                self.digest(&r[1]),
                self.digest(&r[2]),
            ])
        };
        (Value::Array(rows.iter().map(row).collect()), contents)
    }

    fn manifest(&self, entries: &J) -> Manifest {
        let entry = |pair: &J| {
            (
                self.name(pair[0].as_str().unwrap()),
                Digest::of(ENTRY, &self.content(&pair[1])),
            )
        };
        entries.as_array().unwrap().iter().map(entry).collect()
    }

    fn body(&mut self, n: usize, e: &J) -> (&'static str, Value) {
        let b = &e["body"];
        let at = |w: &Self, v: &J| w.event(v).value();
        match e["kind"].as_str().unwrap() {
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
                self.shares.insert(n, signer);
                ("share", fields(parts))
            }
            "unshare" => {
                let mut honor = Map::new();
                for pair in b["honor"].as_array().unwrap() {
                    assert!(honor.insert(self.grant(&pair[0]).value(), at(self, &pair[1])));
                }
                (
                    "unshare",
                    fields([(0, at(self, &b["of"])), (1, Value::Map(honor))]),
                )
            }
            "ruling" => {
                let say = b["say"].as_str().unwrap();
                let target = match say {
                    "waive" => vec![
                        Value::Int(2),
                        at(self, &b["target"]),
                        self.defs.id(&b["ob"]).value(),
                    ],
                    "set-aside" => vec![Value::Int(3), at(self, &b["target"])],
                    _ => vec![Value::Int(0), at(self, &b["target"])],
                };
                let parts = [
                    (0, bytes(say)),
                    (1, Value::Array(target)),
                    (2, junk("why", "").value()),
                ];
                ("ruling", fields(parts))
            }
            "proposal" => {
                let (change, contents) = self.change(&b["change"]);
                let base = match e.get("base") {
                    Some(items) if items.is_array() => self.manifest(items).root(Root::Full),
                    _ => junk("base", b["base"].as_str().unwrap_or("")),
                };
                let mut parts = vec![
                    (0, bytes(b["commons"].as_str().unwrap())),
                    (1, base.value()),
                    (2, change),
                ];
                if b["commons"] == "charter" {
                    parts.push((
                        3,
                        Value::Array(contents.into_iter().map(Value::Bytes).collect()),
                    ));
                }
                let obliges = b
                    .get("obliges")
                    .and_then(J::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !obliges.is_empty() {
                    parts.push((
                        4,
                        Value::Array(obliges.iter().map(|d| self.defs.value(d)).collect()),
                    ));
                }
                ("proposal", fields(parts))
            }
            "obligation" => {
                let target = if b["target"].is_null() {
                    Value::Null
                } else {
                    at(self, &b["target"])
                };
                (
                    "obligation",
                    fields([(0, target), (1, self.defs.value(&b["def"]))]),
                )
            }
            "vouch" => ("vouch", fields([(0, self.grant(&b["seat"]).value())])),
            "evidence" => {
                let result = match b["result"].as_str().unwrap() {
                    "pass" => 0,
                    "fail" => 1,
                    "unable" => 2,
                    _ => 9,
                };
                let mut at_parts = vec![
                    (
                        0,
                        if b["p"].is_null() {
                            Value::Null
                        } else {
                            at(self, &b["p"])
                        },
                    ),
                    (1, at(self, &b["base"])),
                ];
                let mut heads = Map::new();
                let mut fine = true;
                for pair in b["heads"].as_array().unwrap() {
                    fine &= heads.insert(bytes(pair[0].as_str().unwrap()), at(self, &pair[1]));
                }
                if !fine {
                    heads.insert(Value::Int(0), Value::Null);
                }
                if !heads.is_empty() {
                    at_parts.push((2, Value::Map(heads)));
                }
                if b["p"].is_null() {
                    at_parts.push((3, bytes(b["commons"].as_str().unwrap())));
                }
                let made = e["slices"].as_array().unwrap();
                let slices = b["slices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip(made)
                    .map(|(s, m)| {
                        let view = match s[3].as_str() {
                            Some("full") => 0,
                            Some("names") => 1,
                            _ => 7,
                        };
                        let root = match m.as_object() {
                            Some(m) if m["ok"].as_bool().unwrap() => {
                                let r = if view == 1 { Root::Names } else { Root::Full };
                                self.manifest(&m["entries"]).root(r)
                            }
                            _ => junk("wrong root", &s.to_string()),
                        };
                        let [from, to] = range(&s[1], &s[2]);
                        Value::Array(vec![
                            s[0].as_str().map_or(Value::Null, bytes),
                            from,
                            to,
                            Value::Int(view),
                            root.value(),
                        ])
                    });
                let mut parts = vec![
                    (0, self.defs.id(&b["ob"]).value()),
                    (1, Value::Int(result)),
                    (2, bytes(b["kind"].as_str().unwrap())),
                    (3, fields(at_parts)),
                    (4, Value::Array(slices.collect())),
                ];
                if b["unpinned"].as_bool().unwrap() {
                    parts.push((5, Value::Bool(true)));
                }
                ("evidence", fields(parts))
            }
            "block" => {
                let root = match e["root"].as_object() {
                    Some(r) if r["ok"].as_bool().unwrap() => {
                        self.manifest(&r["new"]).root(Root::Full)
                    }
                    _ => junk("wrong root", b["root"].as_str().unwrap()),
                };
                let proposal = b["proposal"]
                    .as_u64()
                    .map_or(Value::Null, |p| self.ids[p as usize].value());
                let (change, _) = self.change(&b["change"]);
                if b["commons"] == "charter" {
                    let mut pins = Map::new();
                    for pair in b["pins"].as_array().unwrap() {
                        assert!(pins.insert(
                            bytes(pair[0].as_str().unwrap()),
                            self.block(&pair[1]).value()
                        ));
                    }
                    let prev = self.event(&b["prev"]);
                    let parts = [
                        (0, prev.value()),
                        (1, change),
                        (2, root.value()),
                        (3, proposal),
                        (4, Value::Map(pins)),
                    ];
                    ("charter", fields(parts))
                } else {
                    let outside = b["outside"].as_i64().map(|o| vec![o as u8]);
                    let prev = self.block(&b["prev"]);
                    let body = fields([
                        (0, bytes(b["commons"].as_str().unwrap())),
                        (1, Value::Int(b["height"].as_i64().unwrap())),
                        (2, prev.value()),
                        (3, change),
                        (4, root.value()),
                        (5, outside.clone().map_or(Value::Null, Value::Bytes)),
                        (6, proposal),
                    ]);
                    if let Some(bid) = e["bid"].as_str() {
                        let report = Report {
                            commons: b["commons"].as_str().unwrap().as_bytes().to_vec(),
                            height: b["height"].as_u64().unwrap_or(0),
                            prev,
                            change: Vec::new(),
                            root,
                            outside,
                            proposal: None,
                        };
                        self.blocks.entry(bid.to_owned()).or_insert(report.id());
                    }
                    ("block", body)
                }
            }
            other => panic!("{other}"),
        }
    }
}

fn genesis_bytes(world: &J, w: &World) -> Vec<u8> {
    let mut charter = Map::new();
    for pair in world["genesis"].as_array().unwrap() {
        let name = w.name(pair[0].as_str().unwrap());
        assert!(charter.insert(Value::Bytes(name), Value::Bytes(w.content(&pair[1]))));
    }
    encode(&fields([
        (0, Value::Int(kernel::genesis::PROTOCOL)),
        (1, Value::Int(1)),
        (2, Value::Array(vec![Value::Text("0".into())])),
        (3, Value::Map(charter)),
        (6, Value::Bytes(vec![9; 16])),
    ]))
}

fn build<'d>(world: &J, defs: &'d Defs) -> Option<World<'d>> {
    let placeholder = Genesis::read(&sim::genesis(&[(
        "p",
        sim::share(
            &Signer::new(1).public(),
            vec![cap(("", ""), ("", ""))],
            true,
            None,
        ),
    )]))
    .unwrap();
    let mut w = World {
        defs,
        ledger: Ledger::new(placeholder),
        ids: Vec::new(),
        blocks: BTreeMap::new(),
        seats: BTreeMap::new(),
        shares: BTreeMap::new(),
        refused: BTreeSet::new(),
    };
    w.ledger = Ledger::new(Genesis::read(&genesis_bytes(world, &w))?);
    for (n, e) in world["events"].as_array().unwrap().iter().enumerate() {
        let (kind, body) = w.body(n, e);
        let under = w.grant(&e["under"]);
        let signer = match &e["under"] {
            J::Array(parts) => {
                let charter = &parts[1];
                let name = parts[2].as_str().unwrap();
                let content = if charter == "genesis" {
                    world["genesis"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|p| p[0] == format!("seat/{name}"))
                        .map(|p| p[1].clone())
                        .unwrap_or(J::Null)
                } else {
                    let change =
                        &world["events"][charter.as_u64().unwrap() as usize]["body"]["change"];
                    change
                        .as_array()
                        .and_then(|c| c.iter().find(|r| r[0] == format!("seat/{name}")))
                        .map(|r| r[2].clone())
                        .unwrap_or(J::Null)
                };
                let key = content.get(1).and_then(J::as_str).unwrap_or("?").to_owned();
                w.seats
                    .entry(key.clone())
                    .or_insert_with(|| Signer::new(seed(&key)));
                w.seats.get(&key).unwrap()
            }
            J::Number(s) => w
                .shares
                .get(&(s.as_u64().unwrap() as usize))
                .unwrap_or_else(|| w.seats.values().next().unwrap()),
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
    Some(w)
}

/// What differed, for the report.
#[derive(Default)]
struct Tally {
    worlds: usize,
    events: usize,
    judgments: usize,
    states: usize,
    levels: usize,
    /// Judgments of proposals landed by several first reports, chosen by real id.
    lowest: usize,
    differences: Vec<String>,
}

impl Tally {
    fn differ(&mut self, n: usize, what: String) {
        self.differences.push(format!("world {n}: {what}"));
    }
}

fn compare(t: &mut Tally, n: usize, w: &World, where_: &str, got: Option<Judgment>, want: &J) {
    t.judgments += 1;
    // Landed by several first reports naming it: the one with the lowest id, as bytes.
    let want = match want.get("landed").and_then(J::as_object) {
        Some(by) => {
            t.lowest += 1;
            let lowest = by
                .keys()
                .min_by_key(|j| w.ids[j.parse::<usize>().unwrap()])
                .unwrap();
            &by[lowest]
        }
        None => want,
    };
    let Some(got) = got else {
        t.differ(n, format!("{where_}: no judgment"));
        return;
    };
    let ids = |list: &J| -> BTreeSet<Digest> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|i| w.ids[i.as_u64().unwrap() as usize])
            .collect()
    };
    let mut want_states = BTreeMap::new();
    for (oid, v) in want["states"].as_object().unwrap() {
        want_states.insert(
            w.defs.id(&J::String(oid.clone())),
            (v[0].as_str().unwrap(), v[1].as_str().unwrap(), ids(&v[2])),
        );
        t.states += 1;
    }
    let got_states: BTreeMap<Digest, (&str, &str, BTreeSet<Digest>)> = got
        .states
        .iter()
        .map(|(id, s)| (*id, (s.state.name(), s.bare.name(), s.mark.clone())))
        .collect();
    if got_states != want_states {
        let name = |d: &Digest| {
            w.defs
                .ids
                .iter()
                .find(|(_, v)| *v == d)
                .map_or("?".into(), |(k, _)| k.clone())
        };
        let show = |m: &BTreeMap<Digest, (&str, &str, BTreeSet<Digest>)>| -> Vec<String> {
            m.iter()
                .map(|(k, (a, b, c))| {
                    let c: Vec<usize> = c
                        .iter()
                        .map(|d| w.ids.iter().position(|i| i == d).unwrap())
                        .collect();
                    format!("{} {a}/{b} {c:?}", name(k))
                })
                .collect()
        };
        t.differ(
            n,
            format!(
                "{where_}: states {:?}, model {:?}",
                show(&got_states),
                show(&want_states)
            ),
        );
    }
    let open = (got.open, got.bare);
    let want_open = (
        want["open"].as_bool().unwrap(),
        want["bare"].as_bool().unwrap(),
    );
    if open != want_open {
        t.differ(n, format!("{where_}: open {open:?}, model {want_open:?}"));
    }
    if got.mark != ids(&want["mark"]) {
        t.differ(n, format!("{where_}: decision's mark"));
    }
}

fn check(t: &mut Tally, n: usize, world: &J, answers: &J, defs: &Defs) {
    let fit = answers["fit"].as_bool().unwrap();
    let Some(w) = build(world, defs) else {
        if fit {
            t.differ(n, "genesis refused".into());
        }
        return;
    };
    if !fit {
        t.differ(n, "genesis adopted".into());
        return;
    }
    t.worlds += 1;
    t.events += w.ids.len();
    let expected: BTreeSet<usize> = answers["refused"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_u64().unwrap() as usize)
        .collect();
    if w.refused != expected {
        let extra: Vec<_> = w.refused.difference(&expected).collect();
        let missing: Vec<_> = expected.difference(&w.refused).collect();
        t.differ(
            n,
            format!("refused here only {extra:?}, by the model only {missing:?}"),
        );
        return;
    }
    let lines: BTreeSet<Digest> = answers["leaves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| w.event(l))
        .collect();
    if w.ledger.lines().into_iter().collect::<BTreeSet<_>>() != lines {
        t.differ(n, "lines".into());
    }
    for (q, query) in answers["queries"].as_array().unwrap().iter().enumerate() {
        let view: Option<View> = match query.get("line") {
            Some(line) => w.ledger.line(&w.event(line)),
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
        let Some(answer) = query["answer"].as_object() else {
            if view.is_some() {
                t.differ(n, format!("query {q}: one line here, two in the model"));
            }
            continue;
        };
        let Some(view) = view else {
            t.differ(n, format!("query {q}: two lines here"));
            continue;
        };
        let charter: Vec<Digest> = answer["charter"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| w.event(c))
            .collect();
        if view.charter() != charter {
            t.differ(n, format!("query {q}: charter"));
        }
        for (commons, chain) in answer["chains"].as_object().unwrap() {
            let chain: Vec<Digest> = chain
                .as_array()
                .unwrap()
                .iter()
                .map(|b| w.block(b))
                .collect();
            let (found, halted) = view.chain(commons.as_bytes()).unwrap_or_default();
            if found != chain || halted != answer["halted"][commons].as_bool().unwrap() {
                t.differ(n, format!("query {q}: chain of {commons}"));
            }
            for (block, status) in answer["status"][commons].as_object().unwrap() {
                if view.status(&w.block(&J::String(block.clone()))) != status.as_str().unwrap() {
                    t.differ(n, format!("query {q}: status of {block}"));
                }
            }
        }
        for (at, level) in answer["levels"].as_object().unwrap() {
            let at: usize = at.parse().unwrap();
            let level =
                [Level::None, Level::Closing, Level::Full][level.as_u64().unwrap() as usize];
            t.levels += 1;
            if view.level(&w.ids[at]) != Some(level) {
                t.differ(
                    n,
                    format!("query {q}: level of {at}: {}", view.explain(&w.ids[at])),
                );
            }
        }
        for (p, judged) in answer["judged"].as_object().unwrap() {
            let at: usize = p.parse().unwrap();
            compare(
                t,
                n,
                &w,
                &format!("query {q} proposal {at}"),
                view.judge(&w.ids[at]),
                judged,
            );
        }
    }
    for landing in answers["landings"].as_array().unwrap() {
        let (r, p) = (
            landing["report"].as_u64().unwrap() as usize,
            landing["proposal"].as_u64().unwrap() as usize,
        );
        let height = landing["height"].as_u64().unwrap() as usize;
        let got = w
            .ledger
            .before(&w.ids[r])
            .and_then(|v| v.judge_landing(&w.ids[p], height));
        compare(
            t,
            n,
            &w,
            &format!("landing {r} of {p}"),
            got,
            &landing["judged"],
        );
    }
    for block in answers["charters"].as_array().unwrap() {
        let (c, p) = (
            block["block"].as_u64().unwrap() as usize,
            block["proposal"].as_u64().unwrap() as usize,
        );
        let got = w.ledger.before(&w.ids[c]).and_then(|v| v.judge(&w.ids[p]));
        compare(
            t,
            n,
            &w,
            &format!("charter block {c} of {p}"),
            got,
            &block["judged"],
        );
    }
}

#[test]
fn the_kernel_judges_as_the_model_does() {
    // WORLDS and ANSWERS name larger files made the same way: `research/judging/dump.py`.
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    let file: J =
        serde_json::from_slice(&std::fs::read(path("WORLDS", "judging.json")).unwrap()).unwrap();
    let answers: Vec<J> =
        serde_json::from_slice(&std::fs::read(path("ANSWERS", "judging-answers.json")).unwrap())
            .unwrap();
    let defs = Defs::new(&file["obligations"]);
    let worlds = file["worlds"].as_array().unwrap();
    assert_eq!(worlds.len(), answers.len());
    let mut t = Tally::default();
    let (mut scenarios, mut refused) = (0, 0);
    for (n, (world, answer)) in worlds.iter().zip(&answers).enumerate() {
        scenarios += usize::from(world["scenario"].as_bool().unwrap_or(false));
        refused += usize::from(!answer["fit"].as_bool().unwrap());
        check(&mut t, n, world, answer, &defs);
    }
    println!(
        "{} worlds ({scenarios} from scenarios, {refused} geneses refused), {} events, {} levels, {} judgments ({} by the lowest of several reports), {} obligation states: {} differences",
        worlds.len(),
        t.events,
        t.levels,
        t.judgments,
        t.lowest,
        t.states,
        t.differences.len()
    );
    for d in t.differences.iter().take(40) {
        println!("{d}");
    }
    assert!(t.differences.is_empty());
}
