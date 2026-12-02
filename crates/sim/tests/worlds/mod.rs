//! Worlds of the models in `research/`, built again with real keys, encodings, signatures, tries and
//! ids, and the kernel's answers on them compared with the model's.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic,
    dead_code
)]

use kernel::cbor::{Map, Value, encode};
use kernel::genesis::seat_id;
use kernel::id::{ENTRY, OBLIGATION};
use kernel::{
    Counted, Digest, Genesis, Judgment, Ledger, Level, Manifest, Refused, Report, Root, Tri, View,
};
use serde_json::Value as J;
use sim::make::fields;
use sim::{Draft, Signer, cap};
use std::collections::{BTreeMap, BTreeSet};

pub fn seed(text: &str) -> u64 {
    text.bytes().fold(1469598103934665603u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(1099511628211)
    })
}

fn bytes(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

pub fn junk(what: &str, text: &str) -> Digest {
    Digest::of(what, text.as_bytes())
}

/// The model's actions as capabilities over every commons and name. Its `rule` is every ordinary ruling:
/// everything under `rule/` but waivers and set-asides, which are their own.
pub fn caps(acts: &J) -> Vec<Value> {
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
        "certified" => vec![
            Value::Int(8),
            seats(&parts[1])?,
            int(&parts[2])?,
            rule(&parts[4])?,
            Value::Int(apart(&parts[3])),
        ],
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

pub struct Defs {
    values: BTreeMap<String, Value>,
    ids: BTreeMap<String, Digest>,
}

impl Defs {
    pub fn new(table: &J) -> Self {
        let mut values = BTreeMap::new();
        let mut ids = BTreeMap::new();
        for (oid, d) in table.as_object().unwrap() {
            let value = definition(d);
            ids.insert(oid.clone(), Digest::of(OBLIGATION, &encode(&value)));
            values.insert(oid.clone(), value);
        }
        Defs { values, ids }
    }

    pub fn id(&self, oid: &J) -> Digest {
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

/// Whose key signs an event: a seat's, by the key's name in the model, or a share's, by its event.
#[derive(Clone, Debug)]
pub enum Signed {
    Seat(String),
    Share(usize),
    /// A share the world doesn't have: the first seat's key.
    First,
}

pub struct World<'d> {
    pub defs: &'d Defs,
    pub ledger: Ledger,
    pub ids: Vec<Digest>,
    pub blocks: BTreeMap<String, Digest>,
    pub seats: BTreeMap<String, Signer>,
    pub shares: BTreeMap<usize, Signer>,
    pub refused: BTreeSet<usize>,
    /// Refused because judging them needs a version this kernel lacks.
    pub held: BTreeSet<usize>,
    /// Each event's grant.
    pub unders: Vec<Digest>,
    /// Each event as drafted, its wire, and whose key signed it.
    pub drafts: Vec<Draft>,
    pub wires: Vec<Vec<u8>>,
    pub signed: Vec<Signed>,
    /// Write a change in the order given, not sorted (a forged event's, A188).
    pub as_given: bool,
}

impl World<'_> {
    pub fn genesis_id(&self) -> Digest {
        self.ledger.genesis().id
    }

    pub fn event(&self, at: &J) -> Digest {
        match at {
            J::String(g) if g == "genesis" => self.genesis_id(),
            J::Number(n) => match self.ids.get(n.as_u64().unwrap() as usize) {
                Some(id) => *id,
                None => junk("no event", &n.to_string()),
            },
            other => junk("not an event", &other.to_string()),
        }
    }

    pub fn grant(&self, under: &J) -> Digest {
        match under {
            J::Array(parts) => seat_id(
                &self.event(&parts[1]),
                parts[2].as_str().unwrap().as_bytes(),
            ),
            other => self.event(other),
        }
    }

    pub fn block(&self, id: &J) -> Digest {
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
    pub fn content(&self, value: &J) -> Vec<u8> {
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
            (Some("kernel"), Some(2)) => match parts.unwrap()[1].as_i64() {
                Some(version) => encode(&Value::Int(version)),
                None => opaque(),
            },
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
        if !self.as_given {
            rows.sort_by_key(|row| self.name(row[0].as_str().unwrap()));
        }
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

    pub fn body(&mut self, n: usize, e: &J) -> (&'static str, Value) {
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
                // Version 3: the obligations it lists, an empty list included, which doesn't read.
                if let Some(obliges) = b.get("obliges").and_then(J::as_array) {
                    parts.push((
                        4,
                        Value::Array(obliges.iter().map(|d| self.defs.value(d)).collect()),
                    ));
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
            "verdict" => {
                let rule = match &b["rule"] {
                    J::Null => Value::Null,
                    J::String(digest) => match &e["rule"] {
                        J::Null => junk("no rule", digest).value(),
                        entry => self.digest(entry),
                    },
                    other => Value::Int(other.as_i64().unwrap_or(-1)),
                };
                let result = match b["result"].as_str() {
                    Some("open") => 0,
                    Some("closed") => 1,
                    _ => 7,
                };
                // A block by the model's id, or an event, or genesis.
                let onto = match &b["at"] {
                    J::String(_) => self.block(&b["at"]).value(),
                    other => at(self, other),
                };
                let mut parts = vec![
                    (0, at(self, &b["p"])),
                    (1, onto),
                    (2, rule),
                    (3, Value::Int(b["kernel"].as_i64().unwrap())),
                    (4, Value::Int(result)),
                ];
                // Anything else it holds isn't a field of a verdict.
                let known = ["p", "at", "rule", "kernel", "result"];
                if b.as_object()
                    .unwrap()
                    .keys()
                    .any(|k| !known.contains(&k.as_str()))
                {
                    parts.push((5, Value::Array(Vec::new())));
                }
                ("verdict", fields(parts))
            }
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
    let entries: Vec<(String, J)> = world["genesis"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| (pair[0].as_str().unwrap().to_owned(), pair[1].clone()))
        .collect();
    // The kernel versions the ledger may name; worlds without any list only the first.
    let versions = match world.get("kernels").and_then(J::as_array) {
        Some(list) => list.iter().map(|v| v.as_i64().unwrap()).collect(),
        None => vec![1],
    };
    genesis_of(&entries, &versions, w)
}

/// Genesis bytes from entries in the model's form, and the kernel versions it lists.
pub fn genesis_of(entries: &[(String, J)], versions: &[i64], w: &World) -> Vec<u8> {
    let mut charter = Map::new();
    for (name, content) in entries {
        let name = w.name(name);
        assert!(charter.insert(Value::Bytes(name), Value::Bytes(w.content(content))));
    }
    let versions: Vec<Value> = versions.iter().map(|v| Value::Int(*v)).collect();
    encode(&fields([
        (0, Value::Int(kernel::genesis::PROTOCOL)),
        (1, Value::Int(1)),
        (2, Value::Array(versions)),
        (3, Value::Map(charter)),
        (6, Value::Bytes(vec![9; 16])),
    ]))
}

impl World<'_> {
    /// Whose key signs an event done under a grant in the model's form.
    pub fn signer_of(&mut self, world: &J, under: &J) -> Signed {
        match under {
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
                self.seats
                    .entry(key.clone())
                    .or_insert_with(|| Signer::new(seed(&key)));
                Signed::Seat(key)
            }
            J::Number(s) => {
                let s = s.as_u64().unwrap() as usize;
                if self.shares.contains_key(&s) {
                    Signed::Share(s)
                } else {
                    Signed::First
                }
            }
            _ => panic!(),
        }
    }

    pub fn signer(&self, signed: &Signed) -> &Signer {
        match signed {
            Signed::Seat(key) => &self.seats[key],
            Signed::Share(s) => &self.shares[s],
            Signed::First => self.seats.values().next().unwrap(),
        }
    }
}

/// The version whose rules a world's model judged every version under: 1 unless it says.
pub fn rules_of(world: &J) -> u64 {
    world.get("judging").and_then(J::as_u64).unwrap_or(1)
}

pub fn build<'d>(world: &J, defs: &'d Defs) -> Option<World<'d>> {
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
        held: BTreeSet::new(),
        unders: Vec::new(),
        drafts: Vec::new(),
        wires: Vec::new(),
        signed: Vec::new(),
        as_given: false,
    };
    let genesis = Genesis::read(&genesis_bytes(world, &w))?;
    // The models know one set of rules, and judge every version under it: version 1's, or those a
    // world names.
    let versions: Option<Vec<u64>> = world
        .get("impl")
        .and_then(J::as_array)
        .map(|v| v.iter().map(|v| v.as_u64().unwrap()).collect());
    w.ledger = Ledger::judging_every_as(genesis, versions.as_deref(), rules_of(world));
    for (n, e) in world["events"].as_array().unwrap().iter().enumerate() {
        let (kind, body) = w.body(n, e);
        let under = w.grant(&e["under"]);
        let signed = w.signer_of(world, &e["under"]);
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
        let wire = draft.wire(w.signer(&signed));
        w.ids.push(draft.id());
        w.unders.push(under);
        w.drafts.push(draft);
        w.wires.push(wire.clone());
        w.signed.push(signed);
        match w.ledger.admit(&wire) {
            Ok(_) => {}
            Err(Refused::Held(_)) => {
                w.refused.insert(n);
                w.held.insert(n);
            }
            Err(_) => {
                w.refused.insert(n);
            }
        }
    }
    Some(w)
}

/// What differed, for the report.
#[derive(Default)]
pub struct Tally {
    pub worlds: usize,
    pub events: usize,
    pub judgments: usize,
    pub states: usize,
    /// Obligation states the model gives as none: an obligation binding one way only.
    pub one_way: usize,
    /// Bare statuses compared, and of those, how many differ from the status.
    pub bare: usize,
    pub bare_differ: usize,
    /// Queries whose charter line differs bare.
    pub line_differs: usize,
    /// Bare values the model gives as unknown: results, states, statuses and counts.
    pub unknown: usize,
    pub levels: usize,
    /// Judgments of proposals landed by several first reports, chosen by real id.
    pub lowest: usize,
    pub verdicts: usize,
    pub counted: usize,
    pub rejudged: usize,
    /// Marks in judgments a pin makes again.
    pub pin_marks: usize,
    /// Statuses compared, and under version 2 the judgments their first pins made in a synced set and
    /// with the blocks below read as final, and of those, how many closed (P265).
    pub statuses: usize,
    pub synced: usize,
    pub finals: usize,
    pub finals_closed: usize,
    pub marks: usize,
    pub permits: usize,
    pub held: usize,
    pub differences: Vec<String>,
}

impl Tally {
    fn differ(&mut self, n: usize, what: String) {
        self.differences.push(format!("world {n}: {what}"));
    }
}

/// An obligation's states with rulings and bare, each none where it doesn't bind that way, and its mark.
type Way<'s> = (Option<&'s str>, Option<&'s str>, BTreeSet<Digest>);

fn compare(t: &mut Tally, n: usize, w: &World, where_: &str, got: Option<Judgment>, want: &J) {
    t.judgments += 1;
    // Landed by one of several first reports naming it, with rulings or bare: from each set the model
    // chose among, the one with the lowest id, as bytes.
    let want = match want.get("landed").and_then(J::as_object) {
        Some(landed) => {
            t.lowest += 1;
            let lowest = |set: &J| {
                let set = set
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|j| j.as_u64().unwrap() as usize);
                set.min_by_key(|j| w.ids[*j]).unwrap().to_string()
            };
            let picks: Vec<String> = landed["sets"]
                .as_array()
                .unwrap()
                .iter()
                .map(lowest)
                .collect();
            &landed["by"][picks.join(",")]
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
            (v[0].as_str(), v[1].as_str(), ids(&v[2])),
        );
        t.states += 1;
        t.one_way += usize::from(v[0].is_null() || v[1].is_null());
    }
    // A state is none where the obligation doesn't bind that way, null in the model's answers.
    let got_states: BTreeMap<Digest, Way> = got
        .states
        .iter()
        .map(|(id, s)| {
            let name = |s: Option<kernel::State>| s.map(kernel::State::name);
            (*id, (name(s.state), name(s.bare), s.mark.clone()))
        })
        .collect();
    if got_states != want_states {
        let name = |d: &Digest| {
            w.defs
                .ids
                .iter()
                .find(|(_, v)| *v == d)
                .map_or("?".into(), |(k, _)| k.clone())
        };
        let show = |m: &BTreeMap<Digest, Way>| -> Vec<String> {
            m.iter()
                .map(|(k, (a, b, c))| {
                    let (a, b) = (a.unwrap_or("none"), b.unwrap_or("none"));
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
    let want_open = (want["open"].as_bool().unwrap(), tri(&want["bare"]));
    t.unknown += usize::from(want_open.1 == Tri::Unknown);
    t.unknown += want["states"]
        .as_object()
        .unwrap()
        .values()
        .filter(|v| v[1] == "unknown")
        .count();
    if open != want_open {
        t.differ(n, format!("{where_}: open {open:?}, model {want_open:?}"));
    }
    if got.mark != ids(&want["mark"]) {
        t.differ(n, format!("{where_}: decision's mark"));
    }
}

pub fn check(t: &mut Tally, n: usize, world: &J, answers: &J, defs: &Defs) {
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
        t.line_differs += usize::from(view.line_differs_bare());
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
                let id = w.block(&J::String(block.clone()));
                let finals = view.finals(&id);
                t.statuses += 1;
                t.synced += view.rejudged(&id).len();
                t.finals += finals.len();
                t.finals_closed += finals.iter().filter(|(_, j)| !j.open).count();
                if view.status(&id) != status.as_str().unwrap() {
                    t.differ(n, format!("query {q}: status of {block}"));
                }
            }
            // Bare, with no waiver or set-aside anywhere (judging §4).
            for (block, bare) in answer["bare"][commons].as_object().unwrap() {
                let found = view.bare_status(&w.block(&J::String(block.clone())));
                t.bare += 1;
                t.bare_differ += usize::from(answer["status"][commons][block] != *bare);
                t.unknown += usize::from(*bare == "unknown");
                if found != bare.as_str().unwrap() {
                    t.differ(
                        n,
                        format!("query {q}: bare status of {block}: {found}, model {bare}"),
                    );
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
        // The same view is first asked each proposal at other heights, landed and as a judged decision, as
        // a proof builder may: what it keeps for one height must not answer another (round 13's probe).
        let heights = answer["chains"]
            .as_object()
            .unwrap()
            .values()
            .filter_map(J::as_array)
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .max(3);
        for p in answer["judged"].as_object().unwrap().keys() {
            let at: usize = p.parse().unwrap();
            for h in 1..=heights {
                let _ = view.judge_landing(&w.ids[at], h);
                let _ = view.decided(&w.ids[at], Some(h));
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
        if answer.contains_key("decided") {
            verdicts(t, n, &w, q, &view, answer);
        }
    }
    for landing in answers["landings"].as_array().unwrap() {
        let (r, p) = (
            landing["report"].as_u64().unwrap() as usize,
            landing["proposal"].as_u64().unwrap() as usize,
        );
        let height = landing["height"].as_u64().unwrap() as usize;
        let view = w.ledger.before(&w.ids[r]);
        let by = &w.unders[r];
        let place = format!("landing {r} of {p}");
        let got = view
            .as_ref()
            .and_then(|v| v.judge_made(&w.ids[p], Some(height), by));
        compare(t, n, &w, &place, got, &landing["judged"]);
        if let Some(decided) = landing.get("decided") {
            let got = view
                .as_ref()
                .and_then(|v| v.decided(&w.ids[p], Some(height)));
            compare(t, n, &w, &format!("{place}, decided"), got, decided);
            let got = view
                .as_ref()
                .and_then(|v| v.counted(&w.ids[p], Some(height), Some(by)));
            counted(t, n, &w, &place, got, &landing["certified"]);
        }
    }
    for block in answers["charters"].as_array().unwrap() {
        let (c, p) = (
            block["block"].as_u64().unwrap() as usize,
            block["proposal"].as_u64().unwrap() as usize,
        );
        let view = w.ledger.before(&w.ids[c]);
        let by = &w.unders[c];
        let place = format!("charter block {c} of {p}");
        let got = view
            .as_ref()
            .and_then(|v| v.judge_made(&w.ids[p], None, by));
        compare(t, n, &w, &place, got, &block["judged"]);
        if let Some(want) = block.get("certified") {
            let got = view
                .as_ref()
                .and_then(|v| v.counted(&w.ids[p], None, Some(by)));
            counted(t, n, &w, &place, got, want);
        }
    }
    if answers.get("truth").is_some() {
        events(t, n, &w, answers);
    }
}

/// Positions as ids.
fn ids_of(w: &World, list: &J) -> BTreeSet<Digest> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|i| w.ids[i.as_u64().unwrap() as usize])
        .collect()
}

/// A bare value in the model's answers: a bool, or "unknown".
pub fn tri(value: &J) -> Tri {
    match value {
        J::Bool(b) => Tri::known(*b),
        J::String(s) if s == "unknown" => Tri::Unknown,
        other => panic!("not a bare value: {other}"),
    }
}

/// The verdicts each `certified` term counts, with rulings and bare: "unknown" bare where that can't be
/// said.
fn counted(t: &mut Tally, n: usize, w: &World, place: &str, got: Option<Vec<Counted>>, want: &J) {
    let want: Vec<Counted> = want
        .as_array()
        .unwrap()
        .iter()
        .map(|term| Counted {
            ruled: ids_of(w, &term[0]),
            bare: term[1].is_array().then(|| ids_of(w, &term[1])),
        })
        .collect();
    t.counted += want
        .iter()
        .map(|c| c.ruled.len() + c.bare.as_ref().map_or(0, BTreeSet::len))
        .sum::<usize>();
    t.unknown += want.iter().filter(|c| c.bare.is_none()).count();
    if got.as_ref() != Some(&want) {
        t.differ(n, format!("{place}: verdicts counted"));
    }
}

/// What is fixed about events: which were held, each verdict's truth, each report's match.
fn events(t: &mut Tally, n: usize, w: &World, answers: &J) {
    let held: BTreeSet<usize> = answers["held"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_u64().unwrap() as usize)
        .collect();
    t.held += held.len();
    if w.held != held {
        t.differ(n, format!("held {:?}, by the model {held:?}", w.held));
    }
    let truths = answers["truth"].as_object().unwrap();
    for (j, truth) in truths {
        let j: usize = j.parse().unwrap();
        t.verdicts += 1;
        if w.ledger.truth(&w.ids[j]) != Some(truth.as_bool()) {
            t.differ(n, format!("truth of verdict {j}"));
        }
    }
    let verdicts = w
        .ids
        .iter()
        .filter(|id| w.ledger.truth(id).is_some())
        .count();
    if verdicts != truths.len() {
        t.differ(n, "a verdict the model doesn't have".into());
    }
    let reports = answers["reports"].as_object().unwrap();
    for (j, state) in reports {
        let j: usize = j.parse().unwrap();
        let want = (state[0].as_bool().unwrap(), state[1].as_bool().unwrap());
        let got = w.ledger.report_of(&w.ids[j]).map(|(_, m, h)| (m, h));
        if got != Some(want) {
            t.differ(n, format!("report {j}: {got:?}, model {want:?}"));
        }
    }
    if w.ledger.valid_reports().len() != reports.len() {
        t.differ(n, "a valid report the model doesn't have".into());
    }
}

/// What a query adds for verdicts: judged decisions, counted verdicts, pins' judgments, marks and acts.
fn verdicts(
    t: &mut Tally,
    n: usize,
    w: &World,
    q: usize,
    view: &View,
    answer: &serde_json::Map<String, J>,
) {
    for (p, decided) in answer["decided"].as_object().unwrap() {
        let at: usize = p.parse().unwrap();
        let place = format!("query {q} proposal {at}");
        compare(
            t,
            n,
            w,
            &format!("{place}, decided"),
            view.decided(&w.ids[at], None),
            decided,
        );
        let got = view.counted(&w.ids[at], None, None);
        // The same verdicts as pairs, bare none read as empty.
        let pairs = got.as_ref().map(|terms| {
            let pair = |c: &kernel::Counted| [c.ruled.clone(), c.bare.clone().unwrap_or_default()];
            terms.iter().map(pair).collect::<Vec<_>>()
        });
        if view.certified(&w.ids[at], None, None) != pairs {
            t.differences
                .push(format!("world {n}: {place}: certified, as counted"));
        }
        counted(t, n, w, &place, got, &answer["certified"][p]);
    }
    for (commons, chain) in answer["chains"].as_object().unwrap() {
        for block in chain.as_array().unwrap().iter().skip(1) {
            let id = w.block(block);
            let key = block.as_str().unwrap();
            let again = view.rejudged(&id);
            let want = answer["pins"].get(commons).and_then(|x| x.get(key));
            let want = want.and_then(J::as_array).cloned().unwrap_or_default();
            t.rejudged += want.len();
            let ids: Vec<Digest> = want
                .iter()
                .map(|r| w.ids[r[0].as_u64().unwrap() as usize])
                .collect();
            if again.iter().map(|(r, _)| *r).collect::<BTreeSet<_>>()
                != ids.iter().copied().collect()
            {
                t.differ(
                    n,
                    format!("query {q}: reports judged again at the pin of {key}"),
                );
                continue;
            }
            for (r, judged) in want.iter().zip(&ids) {
                let got = again
                    .iter()
                    .find(|(x, _)| x == judged)
                    .and_then(|(_, j)| j.clone());
                let place = format!("query {q}: report {} judged again", r[0]);
                if r[1] == "held" {
                    if got.is_some() {
                        t.differ(n, format!("{place}: judged, held by the model"));
                    }
                    continue;
                }
                t.pin_marks += r[1]["mark"].as_array().map_or(0, Vec::len);
                compare(t, n, w, &place, got, &r[1]);
            }
            let marks = answer["marks"].get(commons).and_then(|x| x.get(key));
            let marks = marks.map_or_else(BTreeSet::new, |m| ids_of(w, m));
            t.marks += marks.len();
            if view.marks(&id) != marks {
                t.differ(n, format!("query {q}: marks of {key}"));
            }
        }
    }
    for (commons, blocks) in answer["others"].as_object().unwrap() {
        for (block, status) in blocks.as_object().unwrap() {
            let found = view.status(&w.block(&J::String(block.clone())));
            if found != status.as_str().unwrap() {
                t.differ(n, format!("query {q}: status of {block} off the chain of {commons}: {found}, model {status}"));
            }
        }
    }
    for (p, acts) in answer["permits"].as_object().unwrap() {
        let at: usize = p.parse().unwrap();
        for act in acts.as_array().unwrap() {
            t.permits += 1;
            let actor = w.grant(&act[0]);
            if view.permits(&w.ids[at], &actor) != act[1].as_bool().unwrap() {
                t.differ(n, format!("query {q}: act on {at} by {}", act[0]));
            }
            if view.permits_bare(&w.ids[at], &actor) != tri(&act[2]) {
                t.differ(n, format!("query {q}: bare act on {at} by {}", act[0]));
            }
        }
    }
}
