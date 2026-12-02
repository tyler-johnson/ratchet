//! The kernel's proofs against the checker of the model in `research/proofs`: every proof the model's
//! scenarios and random worlds hand a checker, built again as bytes with real keys, encodings,
//! signatures and ids, checked by `kernel::proof::Checker` on checkers that see the same proofs in the
//! same order, and compared outcome by outcome: accepted with the same answer, refused with the same
//! code and, for `not-an-event`, the same event, or held for the same version. Each honest proof is also
//! made again by `kernel::proof::prove`, byte for byte.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod worlds;

use kernel::cbor::{Map, Value, decode, encode};
use kernel::genesis::seat_id;
use kernel::id::{EVENT, GENESIS};
use kernel::proof::{self, Checker, Outcome, Question};
use kernel::{Body, Digest, Event};
use serde_json::Value as J;
use sim::{Rng, Signer};
use std::collections::{BTreeMap, BTreeSet};
use worlds::{Defs, Signed, World, build, caps, genesis_of, junk};

/// A world of the contract, built again: its events and forged events by index, each as bytes signed.
struct Built<'d, 'j> {
    w: World<'d>,
    world: &'j J,
    /// Every event's id, body and signer: those offered, then the forged ones.
    ids: Vec<Digest>,
    bodies: Vec<Vec<u8>>,
    signed: Vec<Signed>,
    /// A key that is no grant's.
    forger: Signer,
}

fn wire(body: &[u8], signature: &[u8]) -> Value {
    Value::Array(vec![
        Value::Int(1),
        Value::Bytes(body.to_vec()),
        Value::Bytes(signature.to_vec()),
    ])
}

/// A JSON value as CBOR, as it is.
fn plain(v: &J) -> Value {
    match v {
        J::Array(items) => Value::Array(items.iter().map(plain).collect()),
        J::String(s) => Value::Text(s.clone()),
        J::Number(n) => Value::Int(n.as_i64().unwrap_or(0)),
        J::Bool(b) => Value::Bool(*b),
        J::Null => Value::Null,
        J::Object(_) => Value::Text(v.to_string()),
    }
}

/// Not even bytes: a value as an array.
fn notid(v: &J) -> Value {
    match plain(v) {
        Value::Array(items) => Value::Array(items),
        other => Value::Array(vec![other]),
    }
}

/// The CBOR key of a model's body field.
fn field(kind: &str, charter: bool, name: &str) -> i64 {
    match (kind, name) {
        ("share", "acts") => 1,
        ("share", "may") => 2,
        ("share", _) => 3,
        ("unshare", "of") => 0,
        ("unshare", _) => 1,
        ("proposal", "commons") => 0,
        ("proposal", "base") => 1,
        ("proposal", "change") => 2,
        ("proposal", _) => 4,
        ("ruling", "say") => 0,
        ("ruling", "target" | "ob") => 1,
        ("ruling", _) => 2,
        ("obligation", "target") => 0,
        ("obligation", _) => 1,
        ("evidence", "ob") => 0,
        ("evidence", "result") => 1,
        ("evidence", "kind") => 2,
        ("evidence", "slices") => 4,
        ("evidence", "unpinned") => 5,
        ("evidence", _) => 3,
        ("vouch", _) => 0,
        ("verdict", "p") => 0,
        ("verdict", "at") => 1,
        ("verdict", "rule") => 2,
        ("verdict", "kernel") => 3,
        ("verdict", _) => 4,
        ("block", name) if charter => match name {
            "prev" => 0,
            "change" => 1,
            "root" => 2,
            "proposal" => 3,
            _ => 4,
        },
        ("block", name) => match name {
            "commons" => 0,
            "height" => 1,
            "prev" => 2,
            "change" => 3,
            "root" => 4,
            "outside" => 5,
            _ => 6,
        },
        _ => 99,
    }
}

fn entries(value: Value) -> BTreeMap<i64, Value> {
    let Value::Map(map) = value else {
        panic!("not a map")
    };
    map.into_entries()
        .map(|(k, v)| match k {
            Value::Int(k) => (k, v),
            _ => panic!("not an integer key"),
        })
        .collect()
}

fn map_of(entries: BTreeMap<i64, Value>) -> Value {
    let mut map = Map::new();
    for (k, v) in entries {
        assert!(map.insert(Value::Int(k), v));
    }
    Value::Map(map)
}

fn longer(value: &Value) -> Value {
    match value {
        Value::Bytes(b) => Value::Bytes([b.as_slice(), b"x"].concat()),
        other => other.clone(),
    }
}

impl<'d, 'j> Built<'d, 'j> {
    fn new(world: &'j J, defs: &'d Defs) -> Option<Self> {
        let w = build(world, defs)?;
        let ids = w.ids.clone();
        let bodies = w.drafts.iter().map(|d| d.bytes()).collect();
        let signed = w.signed.clone();
        let mut b = Built {
            w,
            world,
            ids,
            bodies,
            signed,
            forger: Signer::new(999_999),
        };
        let offered = b.ids.len();
        for (k, recipe) in world["forged"].as_array().unwrap().iter().enumerate() {
            let (body, signed) = b.forge(offered + k, recipe);
            b.ids.push(Digest::of(EVENT, &body));
            b.w.ids = b.ids.clone();
            b.bodies.push(body);
            b.signed.push(signed);
        }
        Some(b)
    }

    fn lid(&self) -> Digest {
        self.w.genesis_id()
    }

    /// A forged event's bytes from its recipe, and whose key signs it.
    fn forge(&mut self, n: usize, recipe: &J) -> (Vec<u8>, Signed) {
        let time = recipe["time"].as_i64();
        if let Some(e) = recipe.get("raw") {
            self.w.as_given = recipe["as-given"].as_bool().unwrap_or(false);
            let (kind, body) = self.w.body(n, e);
            self.w.as_given = false;
            let signed = self.w.signer_of(self.world, &e["under"]);
            let draft = sim::Draft {
                ledger: self.lid(),
                kind,
                under: self.w.grant(&e["under"]),
                seq: e["seq"].as_i64().unwrap(),
                prev: e["prev"].as_u64().map(|p| self.ids[p as usize]),
                seen: e["seen"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| self.ids[s.as_u64().unwrap() as usize])
                    .collect(),
                body,
                time: time.unwrap(),
            };
            return (draft.bytes(), signed);
        }
        let of = recipe["of"].as_u64().unwrap() as usize;
        let signed = self.signed[of].clone();
        let Some(op) = recipe.get("surgery").and_then(J::as_array) else {
            let mut draft = self.w.drafts[of].clone();
            draft.time = time.unwrap();
            return (draft.bytes(), signed);
        };
        let mut e = entries(decode(&self.bodies[of]).unwrap());
        let event = &self.world["events"][of];
        fn seen(e: &mut BTreeMap<i64, Value>) -> &mut Vec<Value> {
            match e.get_mut(&5) {
                Some(Value::Array(items)) => items,
                _ => panic!("no seen"),
            }
        }
        match op[0].as_str().unwrap() {
            "seen-reversed" => seen(&mut e).reverse(),
            "seen-null" => {
                e.insert(5, Value::Null);
            }
            "seen-without" => {
                let gone = self.ids[op[1].as_u64().unwrap() as usize].value();
                seen(&mut e).retain(|v| *v != gone);
            }
            "seen-junk" => {
                let items = seen(&mut e);
                let last = items.len() - 1;
                items[last] = longer(&items[last]);
            }
            "seq" => {
                e.insert(3, Value::Int(op[1].as_i64().unwrap()));
            }
            "under-junk" => {
                let v = longer(&e[&2]);
                e.insert(2, v);
            }
            "prev" => {
                e.insert(4, Value::Int(op[1].as_i64().unwrap()));
            }
            "prev-junk" => {
                let v = longer(&e[&4]);
                e.insert(4, v);
            }
            "ledger-junk" => {
                let v = longer(&e[&0]);
                e.insert(0, v);
            }
            "ledger-other" => {
                e.insert(0, junk("another ledger", "").value());
            }
            "body-without" | "verdict-at-int" => {
                let Some(Value::Array(form)) = e.get_mut(&6) else {
                    panic!("no body")
                };
                let mut body = entries(form[1].clone());
                let kind = event["kind"].as_str().unwrap();
                let charter = event["body"]["commons"] == "charter";
                if op[0] == "body-without" {
                    body.remove(&field(kind, charter, op[1].as_str().unwrap()));
                } else {
                    body.insert(1, Value::Int(op[1].as_i64().unwrap()));
                }
                form[1] = map_of(body);
            }
            other => panic!("surgery {other}"),
        }
        (encode(&map_of(e)), signed)
    }

    /// An event's bytes on the wire: with its own key's signature, another key's, or 64 zeros.
    fn wire_of(&self, n: usize, sig: &str) -> Value {
        if sig == "own" && n < self.w.wires.len() {
            return decode(&self.w.wires[n]).unwrap();
        }
        let body = &self.bodies[n];
        let signature = match sig {
            "own" => self.w.signer(&self.signed[n]).sign(body).to_vec(),
            "zero" => vec![0; 64],
            _ => self.forger.sign(body).to_vec(),
        };
        wire(body, &signature)
    }

    fn seat(&self, s: &J) -> Digest {
        let block = match &s[0] {
            J::String(l) if l == "ledger" => self.lid(),
            n => self.ids[n.as_u64().unwrap() as usize],
        };
        seat_id(&block, s[1].as_str().unwrap().as_bytes())
    }

    /// An id where the bytes put one: an event, the ledger, a seat, or junk.
    fn reference(&self, r: &J, case: Option<Digest>) -> Value {
        match r {
            J::Number(n) => self.ids[n.as_u64().unwrap() as usize].value(),
            J::String(s) if s == "ledger" => self.lid().value(),
            J::String(s) if s == "case-ledger" => case.unwrap().value(),
            J::Object(o) if o.contains_key("junk") => {
                let text = o["junk"].as_str().unwrap();
                if o["digest"].as_bool().unwrap() {
                    junk("junk", text).value()
                } else {
                    Value::Bytes(text.as_bytes().to_vec())
                }
            }
            J::Object(o) if o.contains_key("seat") => self.seat(&o["seat"]).value(),
            J::Object(o) if o.contains_key("notid") => notid(&o["notid"]),
            J::Object(o) if o.contains_key("e") => self.reference(&o["e"], case),
            J::Object(o) if o.contains_key("name") => {
                Value::Bytes(o["name"].as_str().unwrap().as_bytes().to_vec())
            }
            J::Object(o) if o.contains_key("block") => self.w.block(&o["block"]).value(),
            other => panic!("not a reference: {other}"),
        }
    }

    fn question(&self, q: &J, case: Option<Digest>) -> Value {
        match q {
            J::Array(parts) => {
                let mut out = vec![Value::Int(parts[0].as_i64().unwrap())];
                out.extend(parts[1..].iter().map(|p| self.reference(p, case)));
                Value::Array(out)
            }
            J::Object(o) if o.contains_key("notid") => plain(&o["notid"]),
            other => panic!("not a question: {other}"),
        }
    }

    /// A value of an answer, its ids tagged.
    fn tagged(&self, v: &J, case: Option<Digest>) -> Value {
        let sorted = |mut items: Vec<Value>, key: &dyn Fn(&Value) -> Vec<u8>| {
            items.sort_by_key(|v| key(v));
            Value::Array(items)
        };
        match v {
            J::Array(items) => Value::Array(items.iter().map(|x| self.tagged(x, case)).collect()),
            J::Object(o) => {
                if let Some(e) = o.get("e") {
                    return self.reference(e, case);
                }
                if let Some(s) = o.get("seat") {
                    return self.seat(s).value();
                }
                if let Some(ob) = o.get("ob") {
                    return self.w.defs.id(ob).value();
                }
                if let Some(side) = o.get("side") {
                    return Value::Int(i64::from(side == "landed"));
                }
                if let Some(t) = o.get("text") {
                    return Value::Text(t.as_str().unwrap_or_default().to_owned());
                }
                if let Some(set) = o.get("set") {
                    let items = set.as_array().unwrap();
                    let items = items.iter().map(|x| self.tagged(x, case)).collect();
                    return sorted(items, &encode);
                }
                if let Some(rows) = o.get("rows") {
                    let items = rows.as_array().unwrap();
                    let items = items.iter().map(|x| self.tagged(x, case)).collect();
                    let first = |v: &Value| match v {
                        Value::Array(parts) => parts.first().map(encode).unwrap_or_default(),
                        other => encode(other),
                    };
                    return sorted(items, &first);
                }
                if let Some(acts) = o.get("caps") {
                    let acts: Vec<J> = acts
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|a| a["text"].clone())
                        .collect();
                    return Value::Array(caps(&J::Array(acts)));
                }
                self.reference(v, case)
            }
            J::String(s) if s == "ledger" || s == "case-ledger" => self.reference(v, case),
            J::String(s) => Value::Text(s.clone()),
            J::Number(n) => Value::Int(n.as_i64().unwrap()),
            J::Bool(b) => Value::Bool(*b),
            J::Null => Value::Null,
        }
    }

    fn ids_of(&self, refs: &J) -> Vec<Digest> {
        refs.as_array()
            .unwrap()
            .iter()
            .map(|r| match self.reference(r, None) {
                Value::Bytes(b) => Digest::from_bytes(&b).unwrap(),
                _ => panic!("not an id"),
            })
            .collect()
    }

    /// The genesis of a case or checker: the world's with entries added and dropped, and its kernels.
    fn genesis(&self, diff: &J) -> Vec<u8> {
        let mut entries: BTreeMap<String, J> = self.world["genesis"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_str().unwrap().to_owned(), p[1].clone()))
            .collect();
        for pair in diff.get("add").and_then(J::as_array).into_iter().flatten() {
            entries.insert(pair[0].as_str().unwrap().to_owned(), pair[1].clone());
        }
        for name in diff.get("drop").and_then(J::as_array).into_iter().flatten() {
            entries.remove(name.as_str().unwrap());
        }
        let kernels = diff
            .get("kernels")
            .or_else(|| self.world.get("kernels"))
            .and_then(J::as_array)
            .map(|k| k.iter().map(|v| v.as_i64().unwrap()).collect())
            .unwrap_or_else(|| vec![1]);
        let entries: Vec<(String, J)> = entries.into_iter().collect();
        genesis_of(&entries, &kernels, &self.w)
    }

    fn checker(&self, cfg: &J) -> Checker {
        let ledger = match &cfg["ledger"] {
            J::String(_) => self.lid(),
            J::Object(o) if o.contains_key("genesis") => {
                Digest::of(GENESIS, &self.genesis(&o["genesis"]))
            }
            J::Object(o) => junk("junk", o["junk"].as_str().unwrap()),
            other => panic!("{other}"),
        };
        let implements: Option<Vec<u64>> = cfg["impl"]
            .as_array()
            .map(|v| v.iter().map(|x| x.as_u64().unwrap()).collect());
        let line = cfg["line"].as_array().map(|_| self.ids_of(&cfg["line"]));
        let limit = cfg["limit"].as_u64().map(|n| n as usize);
        Checker::new(ledger, implements.as_deref(), line, limit)
            .judging_every_as(worlds::rules_of(self.world))
    }

    /// The answer the prover gives at some anchors, to a question.
    fn proved(&self, p: &J) -> Result<Value, String> {
        let anchors = self.ids_of(&p["anchors"]);
        let question = Question::read(self.question(&p["question"], None)).ok_or("question")?;
        let view = self.w.ledger.reach(&anchors).ok_or("two lines")?;
        let answer = proof::answer(&view, &question).map_err(|e| format!("{e:?}"))?;
        Ok(answer.value())
    }
}

/// Old ids' bytes to new ones'.
type Names = BTreeMap<Vec<u8>, Vec<u8>>;

/// Every id in a value renamed, as a replayer without the keys can: the events under another genesis.
fn rename(v: &Value, names: &BTreeMap<Vec<u8>, Vec<u8>>) -> Value {
    match v {
        Value::Bytes(b) => Value::Bytes(names.get(b).cloned().unwrap_or_else(|| b.clone())),
        Value::Array(items) => Value::Array(items.iter().map(|x| rename(x, names)).collect()),
        Value::Map(map) => {
            let mut out = Map::new();
            for (k, x) in map.clone().into_entries() {
                assert!(out.insert(rename(&k, names), rename(&x, names)));
            }
            Value::Map(out)
        }
        other => other.clone(),
    }
}

/// The world's events re-encoded under another genesis's ledger id, every id renamed in order, seats too,
/// the signatures kept (`sim.py` `relabel`). Gives the new wires by old index, and the names.
fn relabel(
    b: &Built,
    events: &[usize],
    genesis: &[u8],
) -> (BTreeMap<usize, (Digest, Value)>, Names) {
    let old = b.lid();
    let new = Digest::of(GENESIS, genesis);
    let mut names: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
    names.insert(old.as_bytes().to_vec(), new.as_bytes().to_vec());
    for (name, _) in b.w.ledger.genesis().seats() {
        let (o, n) = (seat_id(&old, &name), seat_id(&new, &name));
        names.insert(o.as_bytes().to_vec(), n.as_bytes().to_vec());
    }
    let mut out = BTreeMap::new();
    let mut order: Vec<usize> = events.to_vec();
    order.sort_unstable();
    for n in order {
        let Value::Array(parts) = b.wire_of(n, "own") else {
            panic!()
        };
        let (Value::Bytes(body), signature) = (&parts[1], parts[2].clone()) else {
            panic!()
        };
        let renamed = encode(&rename(&decode(body).unwrap(), &names));
        let id = Digest::of(EVENT, &renamed);
        names.insert(b.ids[n].as_bytes().to_vec(), id.as_bytes().to_vec());
        if let Some(Event {
            body: Body::Charter(block),
            ..
        }) = Event::read(body)
        {
            for (name, _, to) in &block.change {
                if let (Some(seat), Some(_)) = (name.strip_prefix(b"seat/"), to) {
                    let (o, n) = (seat_id(&b.ids[n], seat), seat_id(&id, seat));
                    names.insert(o.as_bytes().to_vec(), n.as_bytes().to_vec());
                }
            }
        }
        let Value::Bytes(_) = &signature else {
            panic!()
        };
        out.insert(
            n,
            (
                id,
                Value::Array(vec![Value::Int(1), Value::Bytes(renamed), signature]),
            ),
        );
    }
    (out, names)
}

#[derive(Default)]
struct Tally {
    worlds: usize,
    cases: usize,
    proved: usize,
    choices: usize,
    outcomes: BTreeMap<String, usize>,
    kinds: BTreeMap<String, usize>,
    differences: Vec<String>,
}

fn label(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Accepted(_) => "accepted".into(),
        Outcome::Refused(r) => r.name().into(),
        Outcome::Held(_) => "held".into(),
    }
}

fn check_world(t: &mut Tally, wi: usize, world: &J, answers: &J, defs: &Defs) {
    let Some(mut b) = Built::new(world, defs) else {
        t.differences.push(format!("world {wi}: genesis refused"));
        return;
    };
    b.w.ids = b.ids.clone();
    t.worlds += 1;
    let configs = world["checkers"].as_array().unwrap();
    let mut checkers: Vec<Checker> = configs.iter().map(|c| b.checker(c)).collect();
    let cases = world["proofs"].as_array().unwrap();
    let outcomes = answers["outcomes"].as_array().unwrap();
    for (i, (case, want)) in cases.iter().zip(outcomes).enumerate() {
        t.cases += 1;
        let place = format!(
            "world {wi} case {i} ({})",
            case["kind"].as_str().unwrap_or("")
        );
        let src = match case.get("as") {
            Some(j) => &cases[j.as_u64().unwrap() as usize],
            None => case,
        };
        let (bytes, relabeled) = match materialize(&b, src) {
            Ok(x) => x,
            Err(e) => {
                t.differences.push(format!("{place}: can't build: {e}"));
                continue;
            }
        };
        let k = case["checker"].as_u64().unwrap() as usize;
        let checker = &mut checkers[k];
        let got = if configs[k]["shuffle"].as_bool().unwrap() {
            let mut rng = Rng::new(1000 + i as u64);
            checker.check_in_order(&bytes, &mut |n| rng.below(n))
        } else {
            checker.check(&bytes)
        };
        // Where a proposal landed by one of several first reports: the lowest id of each set.
        let want = match want.get("sets") {
            Some(sets) => {
                t.choices += 1;
                let lowest = |set: &J| {
                    let set = set
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|j| j.as_u64().unwrap() as usize);
                    set.min_by_key(|j| b.ids[*j]).unwrap().to_string()
                };
                let picks: Vec<String> = sets.as_array().unwrap().iter().map(lowest).collect();
                &want["by"][picks.join(",")]
            }
            None => want,
        };
        *t.outcomes.entry(label(&got)).or_default() += 1;
        let kind = case["kind"].as_str().unwrap_or("?");
        let kind = if kind.starts_with('A') {
            "scenarios"
        } else {
            kind
        };
        *t.kinds
            .entry(format!("{kind}: {}", label(&got)))
            .or_default() += 1;
        let ok = match (&got, want) {
            (Outcome::Accepted(answer), w) if w.get("accepted").is_some() => {
                let value = padded(b.tagged(&w["accepted"]["value"], None));
                answer.encode() == encode(&value)
            }
            (Outcome::Refused(r), w) if w.get("refused").is_some() => {
                let code = w["refused"].as_str().unwrap();
                let named = match r {
                    proof::Refusal::NotAnEvent(id) => {
                        let named = w.get("named").and_then(J::as_array);
                        let among = named.into_iter().flatten().map(|r| match r {
                            J::Object(o) if o.contains_key("relabeled") => {
                                let n = o["relabeled"].as_u64().unwrap() as usize;
                                relabeled[&n]
                            }
                            other => b.ids_of(&J::Array(vec![other.clone()]))[0],
                        });
                        among.min() == Some(*id)
                    }
                    _ => true,
                };
                r.name() == code && named
            }
            (Outcome::Held(v), w) => w["held"].as_u64() == Some(*v),
            _ => false,
        };
        if !ok {
            let shown = match (&got, want.get("accepted")) {
                (Outcome::Accepted(a), Some(w)) => {
                    let value = padded(b.tagged(&w["value"], None));
                    let at = first_difference(&decode(&a.encode()).unwrap(), &value, String::new());
                    format!("accepted, differing at {at:?}")
                }
                (Outcome::Accepted(a), None) => {
                    format!("accepted {:?}", decode(&a.encode()).unwrap())
                }
                (other, _) => format!("{other:?}"),
            };
            let mut shown = shown;
            shown.truncate(600);
            let mut wanted = want.to_string();
            wanted.truncate(600);
            t.differences
                .push(format!("{place}: {shown}, model {wanted}"));
        }
        // An honest proof, made again by the prover.
        let honest = ["events", "order", "genesis", "relabel"]
            .iter()
            .all(|k| case.get(k).is_none() && src.get(k).is_none());
        if let Some(p) = src["answer"].get("proved").filter(|_| honest) {
            let same = p["anchors"] == src["anchors"]
                && p["question"] == src["question"]
                && p.get("base") == src.get("base");
            if same && case.get("as").is_none() {
                t.proved += 1;
                let anchors = b.ids_of(&src["anchors"]);
                let base = src.get("base").map(|x| b.ids_of(x)).unwrap_or_default();
                let question = Question::read(b.question(&src["question"], None)).unwrap();
                match proof::prove(&b.w.ledger, &anchors, &question, &base) {
                    Ok(made) if made == bytes => {}
                    other => t.differences.push(format!(
                        "{place}: the prover makes other bytes: {:?}",
                        other.map(|m| m.len())
                    )),
                }
            }
        }
    }
}

/// A case's proof as bytes, as the case says, and where it is relabeled, each event's new id.
fn materialize(b: &Built, c: &J) -> Result<(Vec<u8>, BTreeMap<usize, Digest>), String> {
    let genesis = match c.get("genesis") {
        Some(diff) => b.genesis(diff),
        None => b.w.ledger.genesis().bytes().to_vec(),
    };
    let case = c.get("genesis").map(|_| Digest::of(GENESIS, &genesis));
    let refs = |key: &str| -> Option<Vec<Value>> {
        let list = c.get(key)?;
        Some(match list {
            J::Array(items) => {
                let mut values: Vec<Value> = items.iter().map(|r| b.reference(r, case)).collect();
                values.sort_by_key(encode);
                values
            }
            other => vec![b.reference(other, case)],
        })
    };
    let anchors = refs("anchors").ok_or("no anchors")?;
    let base = refs("base");
    let digest = |v: &Value| match v {
        Value::Bytes(x) => Digest::from_bytes(x),
        _ => None,
    };
    let index: BTreeMap<Digest, usize> = b.ids.iter().enumerate().map(|(i, d)| (*d, i)).collect();
    // The events: as listed, or the anchors' reach less the base's in the world's ledger.
    let mut events: Vec<(usize, Value)> = match c.get("events").and_then(J::as_array) {
        Some(list) => list
            .iter()
            .map(|e| match e {
                J::Number(n) => {
                    let n = n.as_u64().unwrap() as usize;
                    (n, b.wire_of(n, "own"))
                }
                J::Object(o) => {
                    let n = o["e"].as_u64().unwrap() as usize;
                    (n, b.wire_of(n, o["sig"].as_str().unwrap()))
                }
                other => panic!("{other}"),
            })
            .collect(),
        None => {
            let ids = |vs: &[Value]| -> Option<Vec<Digest>> { vs.iter().map(digest).collect() };
            let a = ids(&anchors).ok_or("anchors not ids")?;
            let reach = b.w.ledger.reach_ids(&a).ok_or("anchors not held")?;
            let left: BTreeSet<Digest> = match &base {
                Some(base) => {
                    let base = ids(base).ok_or("base not ids")?;
                    b.w.ledger
                        .reach_ids(&base)
                        .ok_or("base not held")?
                        .into_iter()
                        .collect()
                }
                None => BTreeSet::new(),
            };
            reach
                .into_iter()
                .filter(|id| !left.contains(id))
                .map(|id| {
                    let n = index[&id];
                    (n, b.wire_of(n, "own"))
                })
                .collect()
        }
    };
    let mut relabeled = BTreeMap::new();
    let mut anchors = anchors;
    let mut question = b.question(&c["question"], case);
    let mut answer = match c["answer"].get("proved") {
        Some(p) => b.proved(p)?,
        None => padded(b.tagged(&c["answer"]["value"], case)),
    };
    if c["relabel"].as_bool().unwrap_or(false) {
        let ns: Vec<usize> = events.iter().map(|(n, _)| *n).collect();
        let (wires, names) = relabel(b, &ns, &genesis);
        events = ns.iter().map(|n| (*n, wires[n].1.clone())).collect();
        relabeled = wires.iter().map(|(n, (id, _))| (*n, *id)).collect();
        anchors = anchors.iter().map(|a| rename(a, &names)).collect();
        anchors.sort_by_key(encode);
        question = rename(&question, &names);
        answer = rename(&answer, &names);
    }
    let id_of = |w: &Value| match w {
        Value::Array(parts) => match &parts[1] {
            Value::Bytes(body) => Digest::of(EVENT, body),
            _ => panic!(),
        },
        _ => panic!(),
    };
    events.sort_by_key(|(_, w)| id_of(w));
    let mut wires: Vec<Value> = events.into_iter().map(|(_, w)| w).collect();
    if let Some(order) = c.get("order").and_then(J::as_array) {
        let at = order[1].as_u64().unwrap() as usize;
        match order[0].as_str().unwrap() {
            "swap" => wires.swap(at, at + 1),
            _ => {
                let again = wires[at].clone();
                wires.insert(at, again);
            }
        }
    }
    let mut map = Map::new();
    map.insert(Value::Int(0), Value::Int(proof::VERSION));
    map.insert(Value::Int(1), Value::Bytes(genesis));
    map.insert(Value::Int(2), Value::Array(anchors));
    map.insert(Value::Int(3), Value::Array(wires));
    map.insert(Value::Int(4), question);
    map.insert(Value::Int(5), answer);
    if let Some(base) = base {
        map.insert(Value::Int(6), Value::Array(base));
    }
    Ok((encode(&Value::Map(map)), relabeled))
}

/// Where two answers first differ: the path, and each side there.
fn first_difference(a: &Value, b: &Value, at: String) -> Option<String> {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (p, q))| first_difference(p, q, format!("{at}/{i}"))),
        _ if a == b => None,
        _ => {
            let mut shown = format!("{at}: kernel {a:?}, model {b:?}");
            shown.truncate(400);
            Some(shown)
        }
    }
}

/// A status answer as a model before version 2 gave it, two judgments to a first report, in the format
/// that gives three: the third, with the blocks below read as final, is never made there (P265).
fn padded(answer: Value) -> Value {
    let Value::Array(mut parts) = answer else {
        return answer;
    };
    if let Some(Value::Array(said)) = parts.get_mut(2)
        && said.len() == 6
        && matches!(said.first(), Some(Value::Int(_)))
        && let Some(Value::Array(rows)) = said.get_mut(4)
    {
        for row in rows.iter_mut() {
            if let Value::Array(row) = row
                && row.len() == 4
            {
                row.push(Value::Null);
            }
        }
    }
    Value::Array(parts)
}

#[test]
fn the_kernel_checks_proofs_as_the_model_does() {
    // WORLDS and ANSWERS name larger files made the same way: `research/proofs/dump.py`.
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    compare(
        &path("WORLDS", "proofs.json"),
        &path("ANSWERS", "proofs-answers.json"),
    );
}

/// The same under version 2's rules, which carry rules forward (P250 to P274), in proofs whose first
/// reports have three judgments, each with its certificate. WORLDS2 and ANSWERS2 name larger files.
#[test]
fn the_kernel_checks_proofs_as_the_model_does_under_version_2() {
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/v2/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    compare(
        &path("WORLDS2", "proofs.json"),
        &path("ANSWERS2", "proofs-answers.json"),
    );
}

/// The same under version 3's rules, which add a share's obligations (P281 to P289). WORLDS3 and ANSWERS3 name larger files.
#[test]
fn the_kernel_checks_proofs_as_the_model_does_under_version_3() {
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/v3/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    compare(
        &path("WORLDS3", "proofs.json"),
        &path("ANSWERS3", "proofs-answers.json"),
    );
}

fn compare(worlds: &str, answers: &str) {
    let file: J = serde_json::from_slice(&std::fs::read(worlds).unwrap()).unwrap();
    let answers: Vec<J> = serde_json::from_slice(&std::fs::read(answers).unwrap()).unwrap();
    let defs = Defs::new(&file["obligations"]);
    let worlds = file["worlds"].as_array().unwrap();
    assert_eq!(worlds.len(), answers.len());
    let mut t = Tally::default();
    for (n, (world, answer)) in worlds.iter().zip(&answers).enumerate() {
        check_world(&mut t, n, world, answer, &defs);
    }
    println!(
        "{} worlds, {} cases ({} made again by the prover, {} by choice of the lowest report)",
        t.worlds, t.cases, t.proved, t.choices
    );
    let mut outcomes: Vec<_> = t.outcomes.iter().collect();
    outcomes.sort_by(|a, b| b.1.cmp(a.1));
    let outcomes: Vec<String> = outcomes.iter().map(|(k, v)| format!("{v} {k}")).collect();
    println!("outcomes: {}", outcomes.join(", "));
    for (k, v) in &t.kinds {
        println!("  {k:<60} {v}");
    }
    println!("{} differences", t.differences.len());
    for d in t.differences.iter().take(40) {
        println!("{d}");
    }
    assert!(t.differences.is_empty());
}
