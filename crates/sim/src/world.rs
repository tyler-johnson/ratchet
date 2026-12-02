//! Seeded worlds of every size, for checking that two kernels behave alike.
//!
//! A world is a genesis and a list of bytes offered to a kernel: events of every kind the kernel knows,
//! and bytes that aren't events. It is grown by actors who mostly behave: seats and their sessions
//! propose, approve, give evidence, sign verdicts, order blocks and change the charter. Some lie, go
//! stale, branch their chains, fork the charter, act after they have ended or been revoked, or send
//! garbage. The generator asks the kernel it is built with what a member would see (heads, whether a
//! decision is open, what a verdict should say), so a kernel that judges differently also grows a
//! different world.

use crate::OneWay;
use crate::make::fields;
use crate::{Draft, Rng, Signer, cap};
use kernel::cbor::{Value, encode};
use kernel::genesis::seat_id;
use kernel::id::{ENTRY, OBLIGATION};
use kernel::{Body, Digest, Event, Genesis, Ledger, Manifest, Refused, Report, Root};
use std::collections::{BTreeMap, BTreeSet};

/// A generated world.
pub struct World {
    /// The seed it was grown from.
    pub seed: u64,
    /// Genesis's bytes.
    pub genesis: Vec<u8>,
    /// Everything offered, in the order it was made.
    pub wires: Vec<Vec<u8>>,
    /// The versions a kernel that lacks one implements, where the world names more than one.
    pub lacking: Option<Vec<u64>>,
    /// Every commons ever named.
    pub commons: Vec<Vec<u8>>,
    /// Sets of heads whose reach is judged.
    pub reaches: Vec<Vec<Digest>>,
    /// Proposals whose acts are asked about.
    pub acts: Vec<Digest>,
    /// Grants asked whether they may act.
    pub actors: Vec<Digest>,
    /// What the generator made that the kernel took.
    pub features: BTreeSet<String>,
}

fn b(text: &str) -> Value {
    Value::Bytes(text.as_bytes().to_vec())
}

fn raw(bytes: &[u8]) -> Value {
    Value::Bytes(bytes.to_vec())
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

fn seats(from: &str, to: &str) -> Value {
    list(vec![b(from), b(to)])
}

fn why() -> Value {
    Digest::of("why", b"").value()
}

fn junk(text: &str, n: u64) -> Digest {
    Digest::of(text, &n.to_be_bytes())
}

/// An action over every commons and name.
fn exact(action: &str) -> Value {
    cap((action, &format!("{action}\0")), ("", ""))
}

/// Every action under a prefix ending in `/`, over every commons and name.
fn prefix(action: &str) -> Value {
    let end = format!("{}0", action.trim_end_matches('/'));
    cap((action, &end), ("", ""))
}

/// Everything on one commons.
fn on_commons(commons: &str) -> Value {
    list(vec![b(""), Value::Null, b(commons), b(""), Value::Null])
}

// ---- rules

fn all(rules: Vec<Value>) -> Value {
    list(vec![int(0), list(rules)])
}

fn any(rules: Vec<Value>) -> Value {
    list(vec![int(1), list(rules)])
}

fn met() -> Value {
    list(vec![int(2)])
}

fn count(action: &str, who: Value, n: i64, apart: i64) -> Value {
    list(vec![int(3), b(action), who, int(n), int(apart)])
}

fn share_of(action: &str, who: Value, num: i64, den: i64, apart: i64) -> Value {
    list(vec![int(4), b(action), who, int(num), int(den), int(apart)])
}

fn by(seat: &str, action: &str) -> Value {
    list(vec![int(5), b(seat), b(action)])
}

fn none(action: &str, who: Value, apart: i64) -> Value {
    list(vec![int(6), b(action), who, int(apart)])
}

fn changes(from: &str, to: Option<&str>, rule: Value) -> Value {
    list(vec![int(7), b(from), to.map_or(Value::Null, b), rule])
}

fn certified(who: Value, n: i64, rule: Value, apart: i64) -> Value {
    list(vec![int(8), who, int(n), rule, int(apart)])
}

/// What a grant may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// Everything.
    Full,
    /// Verdicts, evidence, narrowing, approving and vouching.
    Judge,
    /// Ordering, approving and proposing.
    Orderer,
    /// Evidence, vetoes, approvals, objections and obligations.
    Reviewer,
    /// Everything on `main` only.
    Main,
}

impl Role {
    fn caps(self) -> Vec<Value> {
        match self {
            Role::Full => vec![cap(("", ""), ("", ""))],
            Role::Judge => vec![
                exact("verdict"),
                prefix("evidence/"),
                prefix("narrow/"),
                exact("rule/approve"),
                exact("vouch"),
            ],
            Role::Orderer => vec![exact("order"), exact("rule/approve"), exact("propose")],
            Role::Reviewer => vec![
                prefix("evidence/"),
                exact("rule/veto"),
                exact("rule/approve"),
                exact("rule/object"),
                exact("oblige"),
            ],
            Role::Main => vec![on_commons("main")],
        }
    }

    fn may(self, need: Need, commons: &[u8]) -> bool {
        use Need::*;
        match self {
            Role::Full => true,
            Role::Judge => matches!(need, Verdict | Evidence | Approve | Vouch),
            Role::Orderer => matches!(need, Order | Approve | Propose),
            Role::Reviewer => matches!(need, Evidence | Veto | Approve | Oblige),
            Role::Main => commons == b"main" && !matches!(need, Vouch),
        }
    }
}

/// What an act needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    Propose,
    Approve,
    Veto,
    Rule,
    Evidence,
    Oblige,
    Verdict,
    Order,
    Vouch,
    Share,
}

/// A seat or a share, and its chain.
#[derive(Clone, Debug)]
struct Actor {
    grant: Digest,
    key: u64,
    role: Role,
    /// The actor whose grant this is under.
    parent: Option<usize>,
    seat: Vec<u8>,
    /// The last event on its chain, and its place.
    tip: Option<(u64, Digest)>,
    /// The event before the tip.
    before_tip: Option<Digest>,
    events: Vec<Digest>,
    may_share: bool,
    /// Whether the generator thinks it still stands.
    live: bool,
    /// The charter block that made its seat, or genesis; for a share, the share.
    made: Digest,
    /// A line other than the main one it was fooled onto, and where it was before.
    stranded: Option<Stranded>,
    budget: Option<u64>,
    /// The block that ends it, by commons and height.
    ends: Option<(Vec<u8>, usize)>,
}

/// The rival charter block a member was fooled onto, and its chain's tip and the event before it, from
/// before.
type Stranded = (Digest, Option<(u64, Digest)>, Option<Digest>);

/// A charter block, or genesis, as the generator knows it.
#[derive(Clone, Debug)]
struct Ch {
    prev: Option<Digest>,
    height: usize,
    entries: BTreeMap<Vec<u8>, Vec<u8>>,
    last_change: Digest,
}

impl Ch {
    fn manifest(&self) -> Manifest {
        self.entries
            .iter()
            .map(|(name, content)| (name.clone(), Digest::of(ENTRY, content)))
            .collect()
    }

    fn commons(&self) -> Vec<Vec<u8>> {
        self.entries
            .keys()
            .filter_map(|n| n.strip_prefix(b"commons/").map(<[u8]>::to_vec))
            .collect()
    }

    fn version(&self, versions: &[u64]) -> u64 {
        match self.entries.get(b"kernel".as_slice()) {
            Some(content) => match kernel::cbor::decode(content) {
                Ok(Value::Int(v)) => v as u64,
                _ => versions[0],
            },
            None => versions[0],
        }
    }

    fn rule_digest(&self, commons: &[u8]) -> Option<Digest> {
        let name = [b"rule/".as_slice(), commons].concat();
        self.entries.get(&name).map(|c| Digest::of(ENTRY, c))
    }
}

type Change = (Vec<u8>, Option<Digest>, Option<Digest>);

/// How many set-asides and vouches a world holds at most.
const COSTLY: usize = 40;

/// How often a landing after the first, in percent, races a charter change that leaves it out, up to two
/// and one more for each thousand bytes the world is grown to: each costs some judgments.
const RACE: usize = 30;

#[derive(Clone, Debug)]
struct Prop {
    id: Digest,
    commons: Vec<u8>,
    change: Vec<Change>,
    contents: Vec<Vec<u8>>,
    /// The block event (or charter block, or genesis) whose manifest it changes.
    base: Digest,
    manifest: Manifest,
    own: Vec<Digest>,
    done: bool,
    tries: usize,
    /// The last judgment that steered work on it, and when.
    judged: Option<(usize, kernel::Judgment)>,
}

#[derive(Clone, Debug)]
struct Ob {
    id: Digest,
    value: Value,
    commons: Vec<u8>,
    kinds: Vec<String>,
    /// Standing, and from an event or a proposal: it can be lifted.
    liftable: bool,
}

struct Gen {
    rng: Rng,
    gid: Digest,
    versions: Vec<u64>,
    ledger: Ledger,
    wires: Vec<Vec<u8>>,
    time: i64,
    actors: Vec<Actor>,
    charters: BTreeMap<Digest, Ch>,
    main: Digest,
    line_of: BTreeMap<Digest, Digest>,
    recent: Vec<Digest>,
    /// Admitted reports, by block id.
    reports: BTreeMap<Digest, Vec<Digest>>,
    manifests: BTreeMap<Digest, Manifest>,
    commons: BTreeSet<Vec<u8>>,
    proposals: Vec<Prop>,
    obligations: Vec<Ob>,
    /// Events about each proposal.
    support: BTreeMap<Digest, Vec<Digest>>,
    /// Evidence and the rulings a set-aside may target.
    asides: Vec<Digest>,
    /// Failing evidence on each proposal, and its obligation.
    fails: BTreeMap<Digest, Vec<(Digest, Digest)>>,
    /// Set-asides and vouches made: every judgment weighs each one's level, which costs most in the
    /// kernel as it stands, so a large world has no more of them than a middling one.
    costly: usize,
    /// How many bytes the world is grown to.
    size: usize,
    /// Passing evidence.
    passes: BTreeSet<Digest>,
    /// Waivers and set-asides, which a stale report may miss and a charter block hold.
    rulings: BTreeSet<Digest>,
    /// Whether the main line's last change of an entry changed the kernel version.
    left_out_kernel: bool,
    /// Whether the main line has changed the kernel version in force.
    upgraded: bool,
    /// The charter block before the main line's last change of an entry, for landings that leave it out.
    left_out: Option<Digest>,
    /// The highest block reported on each commons.
    tallest: BTreeMap<Vec<u8>, usize>,
    /// Each block's commons, height and the block before.
    block_info: BTreeMap<Digest, (Vec<u8>, usize, Digest)>,
    /// Seats ended, with the actor that held each.
    ended: Vec<(Vec<u8>, Digest, usize)>,
    next_key: u64,
    next_seat: u64,
    next_name: u64,
    /// Bytes that look like events but aren't.
    nonevents: Vec<Digest>,
    forked: bool,
    features: BTreeSet<String>,
    genesis_bytes: Vec<u8>,
    /// The key and role of each seat a charter proposal sets, by its content's digest.
    plans: BTreeMap<Digest, (u64, Role)>,
    /// How many landings have raced a charter change.
    raced: usize,
}

/// Grows a world of about `size` offered bytes from a seed.
pub fn generate(seed: u64, size: usize) -> World {
    let mut rng = Rng::new(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ 0x5eed);
    for attempt in 0..8 {
        if let Some(world) = Gen::start(&mut rng, seed, attempt).map(|g| g.grow(size, seed)) {
            return world;
        }
    }
    panic!("no genesis for seed {seed} could be adopted")
}

impl Gen {
    fn chance(&mut self, percent: usize) -> bool {
        self.rng.below(100) < percent
    }

    fn pick<T: Clone>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.rng.below(items.len())].clone())
    }

    /// How many tries a judgment that steers stays good for: longer in a larger world, where each one
    /// costs more.
    fn patience(&self, tries: usize) -> usize {
        tries + self.size / 800
    }

    fn feature(&mut self, what: &str) {
        self.features.insert(what.to_string());
    }

    fn key(&mut self) -> u64 {
        self.next_key += 2;
        // Mostly Ed25519; some P-256, which is odd.
        let odd = u64::from(self.rng.below(100) < 12);
        self.next_key + odd
    }

    /// A genesis, or none if this one can't be adopted.
    fn start(rng: &mut Rng, seed: u64, attempt: usize) -> Option<Gen> {
        let mut g = Gen {
            rng: Rng::new(rng.word()),
            gid: junk("placeholder", 0),
            versions: Vec::new(),
            ledger: Ledger::new(Genesis::read(&crate::genesis(&[(
                "p",
                crate::share(
                    &Signer::new(2).public(),
                    vec![cap(("", ""), ("", ""))],
                    true,
                    None,
                ),
            )]))?),
            wires: Vec::new(),
            time: 0,
            actors: Vec::new(),
            charters: BTreeMap::new(),
            main: junk("placeholder", 0),
            line_of: BTreeMap::new(),
            recent: Vec::new(),
            reports: BTreeMap::new(),
            manifests: BTreeMap::new(),
            commons: BTreeSet::new(),
            proposals: Vec::new(),
            obligations: Vec::new(),
            support: BTreeMap::new(),
            asides: Vec::new(),
            fails: BTreeMap::new(),
            block_info: BTreeMap::new(),
            tallest: BTreeMap::new(),
            left_out: None,
            upgraded: false,
            left_out_kernel: false,
            rulings: BTreeSet::new(),
            passes: BTreeSet::new(),
            costly: 0,
            size: 0,
            ended: Vec::new(),
            next_key: 1000 + 1000 * (seed % 1000),
            next_seat: 0,
            next_name: 0,
            nonevents: Vec::new(),
            forked: false,
            features: BTreeSet::new(),
            genesis_bytes: Vec::new(),
            plans: BTreeMap::new(),
            raced: 0,
        };
        let simple = attempt > 0;
        g.versions = match g.rng.below(3) {
            0 => vec![1],
            1 => vec![1, 2],
            // 4 is a version no text defines: a kernel that implements 1 to 3 holds where it is in force.
            _ => vec![1, 2, 3, 4],
        };
        let mut entries: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
        let mut founders: Vec<(Vec<u8>, u64, Role)> = Vec::new();
        let full = 2 + g.rng.below(4);
        for n in 0..full {
            founders.push((format!("s{n}").into_bytes(), g.key(), Role::Full));
        }
        for n in 0..g.rng.below(4) {
            founders.push((format!("j{n}").into_bytes(), g.key(), Role::Judge));
        }
        if g.chance(50) {
            founders.push((b"o0".to_vec(), g.key(), Role::Orderer));
        }
        if g.chance(50) {
            founders.push((b"r0".to_vec(), g.key(), Role::Reviewer));
        }
        if g.chance(30) {
            founders.push((b"m0".to_vec(), g.key(), Role::Main));
        }
        for (n, (name, key, role)) in founders.iter().enumerate() {
            let content = crate::share(&Signer::new(*key).public(), role.caps(), true, None);
            entries.insert([b"seat/", name.as_slice()].concat(), encode(&content));
            if n < 2 || g.chance(80) {
                entries.insert([b"root/", name.as_slice()].concat(), encode(&fields([])));
            }
        }
        let mut commons = vec!["main"];
        for other in ["docs", "acts", "time"] {
            if g.chance(55) {
                commons.push(other);
            }
        }
        for c in &commons {
            entries.insert(format!("commons/{c}").into_bytes(), encode(&fields([])));
            if *c == "main" || g.chance(85) {
                let rule = if simple {
                    all(vec![met(), count("approve", every(), 1, 0)])
                } else if *c == "main" && g.versions.len() > 1 && g.chance(40) {
                    certified(
                        every(),
                        1,
                        all(vec![met(), count("approve", every(), 1, 0)]),
                        0,
                    )
                } else {
                    g.commons_rule(c)
                };
                entries.insert(format!("rule/{c}").into_bytes(), encode(&rule));
            }
        }
        let charter_rule = if simple {
            count("approve", every(), 1, 0)
        } else {
            g.charter_rule()
        };
        entries.insert(b"rule/charter".to_vec(), encode(&charter_rule));
        if !simple {
            for n in 0..g.rng.below(3) {
                let on = g.pick(&commons).unwrap_or("main");
                let on = if g.chance(30) { "charter" } else { on };
                let reads: Vec<&str> = commons.iter().copied().filter(|c| *c != on).collect();
                let value = g.definition(on, false, &reads);
                entries.insert(format!("oblige/o{n}").into_bytes(), encode(&value));
            }
            if g.versions.len() > 1 && g.chance(25) {
                entries.insert(b"kernel".to_vec(), encode(&int(g.versions[1] as i64)));
                g.feature("genesis names a kernel version");
            }
        }
        let listed: Vec<(String, Vec<u8>)> = entries
            .iter()
            .map(|(n, c)| (String::from_utf8_lossy(n).into_owned(), c.clone()))
            .collect();
        // Names here are all text.
        let versions = g.versions.iter().map(|v| int(*v as i64)).collect();
        let bytes = crate::genesis_listing(&listed, versions);
        let genesis = Genesis::read(&bytes)?;
        g.gid = genesis.id;
        g.main = genesis.id;
        g.ledger = Ledger::new(genesis);
        g.wires.clear();
        g.charters.insert(
            g.gid,
            Ch {
                prev: None,
                height: 0,
                entries: entries.clone(),
                last_change: g.gid,
            },
        );
        g.manifests.insert(g.gid, Manifest::new());
        for c in &commons {
            g.commons.insert(c.as_bytes().to_vec());
        }
        for (name, key, role) in founders {
            let grant = seat_id(&g.gid, &name);
            g.actors.push(Actor {
                grant,
                key,
                role,
                parent: None,
                seat: name,
                tip: None,
                before_tip: None,
                events: Vec::new(),
                may_share: true,
                live: true,
                made: g.gid,
                stranded: None,
                budget: None,
                ends: None,
            });
        }
        for (name, content) in &entries {
            if name.starts_with(b"oblige/") {
                g.learn_definition(kernel::cbor::decode(content).ok()?, false);
            }
        }
        g.genesis_bytes = bytes;
        Some(g)
    }

    fn commons_rule(&mut self, commons: &str) -> Value {
        let k = 1 + self.rng.below(2) as i64;
        let apart = self.rng.below(2) as i64;
        if commons == "time" {
            return count("approve", every(), 1, 0);
        }
        match self.rng.below(12) {
            0 | 1 => all(vec![met(), count("approve", every(), k, apart)]),
            2 => all(vec![
                met(),
                count("approve", every(), 1, 0),
                none("veto", every(), 0),
            ]),
            3 => any(vec![met(), by("s0", "approve")]),
            4 => certified(
                every(),
                k,
                all(vec![met(), count("approve", every(), 1, 0)]),
                apart,
            ),
            5 => certified(seats("j", "k"), 1, met(), 1),
            6 => all(vec![met(), share_of("approve", every(), 1, 2, 0)]),
            7 => all(vec![
                met(),
                changes("f/a", Some("f/h"), count("approve", every(), 2, 0)),
                count("approve", every(), 1, 0),
            ]),
            8 => all(vec![
                met(),
                count("approve", every(), 1, 0),
                changes("f/", Some("f0"), certified(every(), 1, met(), 0)),
            ]),
            9 => any(vec![by("s0", "approve"), certified(every(), 2, met(), 1)]),
            10 => all(vec![
                count("ratify", every(), 1, 0),
                none("object", seats("r", "s"), 0),
                met(),
            ]),
            _ => self.random_rule(1),
        }
    }

    fn random_rule(&mut self, depth: usize) -> Value {
        let leaf = depth >= 3 || self.chance(40);
        let apart = self.rng.below(8) as i64;
        let who = match self.rng.below(4) {
            0 => seats("j", "k"),
            1 => int(0),
            _ => every(),
        };
        if leaf {
            return match self.rng.below(5) {
                0 => met(),
                1 => count("approve", who, 1 + self.rng.below(2) as i64, apart),
                2 => none("veto", who, apart),
                3 => by("s1", "approve"),
                _ => share_of("approve", who, 1, 2 + self.rng.below(2) as i64, apart),
            };
        }
        let n = 1 + self.rng.below(2);
        let parts: Vec<Value> = (0..n).map(|_| self.random_rule(depth + 1)).collect();
        match self.rng.below(4) {
            0 => all(parts),
            1 => any(parts),
            2 => changes("f/", Some("f/m"), parts.into_iter().next().unwrap_or(met())),
            _ => certified(
                who,
                1 + self.rng.below(2) as i64,
                parts.into_iter().next().unwrap_or(met()),
                apart & 1,
            ),
        }
    }

    fn charter_rule(&mut self) -> Value {
        match self.rng.below(9) {
            0 | 1 => count("approve", every(), 1, 0),
            2 => all(vec![
                count("approve", every(), 1, 1),
                none("veto", every(), 1),
            ]),
            3 => all(vec![
                count("approve", every(), 1, 0),
                changes("seat/", Some("seat0"), none("veto", int(0), 0)),
            ]),
            4 => certified(every(), 1, count("approve", every(), 1, 0), 0),
            5 => any(vec![by("s0", "approve"), certified(every(), 2, met(), 1)]),
            6 => all(vec![
                met(),
                count("approve", every(), 1, 0),
                changes("rule/", Some("rule0"), certified(every(), 1, met(), 0)),
            ]),
            7 => share_of("approve", every(), 1, 2, 0),
            _ => all(vec![met(), count("approve", every(), 1, 0)]),
        }
    }

    /// An obligation's definition, its defaults left out.
    fn definition(&mut self, commons: &str, standing: bool, others: &[&str]) -> Value {
        let (from, to) = if commons == "charter" {
            match self.rng.below(3) {
                0 => ("rule/", Some("rule0")),
                1 => ("note/", Some("note0")),
                _ => ("", None),
            }
        } else {
            match self.rng.below(5) {
                0 => ("", None),
                1 => ("f/a", Some("f/h")),
                2 => ("act/", Some("act0")),
                _ => ("f/", Some("f0")),
            }
        };
        let mut parts = vec![
            (0, b(commons)),
            (1, b(from)),
            (2, to.map_or(Value::Null, b)),
        ];
        let kinds: Vec<&str> = match self.rng.below(4) {
            0 => vec!["lint"],
            1 => vec!["lint", "test"],
            _ => vec!["test"],
        };
        parts.push((3, list(kinds.iter().map(|k| b(k)).collect())));
        if self.chance(15) {
            parts.push((4, seats("j", "k")));
        }
        if self.chance(20) {
            parts.push((5, int(2)));
        }
        if self.chance(15) {
            parts.push((6, int(1 + self.rng.below(7) as i64)));
        }
        let read = (!others.is_empty() && self.chance(20)).then(|| others[0]);
        if let Some(read) = read {
            parts.push((7, list(vec![b(read)])));
        }
        if self.chance(20) {
            let floor = match read {
                Some(read) if self.chance(50) => list(vec![b(read), b(""), Value::Null, int(1)]),
                _ => list(vec![
                    Value::Null,
                    b(from),
                    to.map_or(Value::Null, b),
                    int(self.rng.below(2) as i64),
                ]),
            };
            parts.push((8, list(vec![floor])));
        }
        if standing {
            parts.push((9, Value::Bool(true)));
        }
        if self.chance(10) {
            parts.push((10, junk("question", self.rng.word()).value()));
        }
        fields(parts)
    }

    fn learn_definition(&mut self, value: Value, liftable: bool) -> Digest {
        let id = Digest::of(OBLIGATION, &encode(&value));
        if self.obligations.iter().any(|o| o.id == id) {
            return id;
        }
        let Some(read) = kernel::Obligation::read(value.clone()) else {
            return id;
        };
        self.obligations.push(Ob {
            id,
            value,
            commons: read.region.commons.clone(),
            kinds: read
                .kinds
                .iter()
                .map(|k| String::from_utf8_lossy(k).into_owned())
                .collect(),
            liftable: liftable && read.standing,
        });
        id
    }

    // ---- lines

    fn height(&self, block: &Digest) -> usize {
        self.charters.get(block).map_or(0, |c| c.height)
    }

    /// Whether one charter block is the other or before it.
    fn below(&self, low: &Digest, high: &Digest) -> bool {
        let mut at = *high;
        loop {
            if at == *low {
                return true;
            }
            match self.charters.get(&at).and_then(|c| c.prev) {
                Some(up) if self.height(&at) > self.height(low) => at = up,
                _ => return false,
            }
        }
    }

    /// The line of a set of admitted events: the last charter block in their reach.
    fn line(&self, refs: impl IntoIterator<Item = Digest>) -> Digest {
        let mut top = self.gid;
        for r in refs {
            if let Some(line) = self.line_of.get(&r)
                && self.height(line) > self.height(&top)
            {
                top = *line;
            }
        }
        top
    }

    fn on_main(&self, id: &Digest) -> bool {
        self.line_of
            .get(id)
            .is_some_and(|line| self.below(line, &self.main))
    }

    // ---- signing

    /// Offers bytes, and learns what the kernel says.
    fn offer(&mut self, wire: Vec<u8>) -> Result<Digest, Refused> {
        let result = self.ledger.admit(&wire);
        if let Ok(id) = result
            && !self.line_of.contains_key(&id)
        {
            let event = Event::open(&wire).and_then(|(bytes, _)| Event::read(&bytes));
            let line = match event {
                Some(e) if matches!(e.body, Body::Charter(_)) => id,
                Some(e) => {
                    let mut refs = e.refs();
                    if let Body::Verdict(v) = &e.body {
                        refs.insert(v.at);
                    }
                    self.line(refs)
                }
                None => self.gid,
            };
            self.line_of.insert(id, line);
            if self.below(&line, &self.main) {
                self.recent.push(id);
            }
        }
        self.wires.push(wire);
        result
    }

    fn draft(
        &self,
        a: usize,
        kind: &'static str,
        body: Value,
        seen: &[Digest],
        branch: bool,
    ) -> Draft {
        let actor = &self.actors[a];
        let (seq, prev) = match (actor.tip, branch) {
            (Some((seq, _)), true) => (seq, actor.before_tip),
            (Some((seq, tip)), false) => (seq + 1, Some(tip)),
            (None, _) => (0, None),
        };
        // Genesis is no event: the ledger id is never seen.
        let mut seen: Vec<Digest> = seen
            .iter()
            .copied()
            .filter(|s| Some(*s) != prev && *s != self.gid)
            .collect();
        seen.sort();
        seen.dedup();
        seen.truncate(kernel::event::MAX_SEEN);
        Draft {
            ledger: self.gid,
            kind,
            under: actor.grant,
            seq: seq as i64,
            prev,
            seen,
            body,
            time: self.time,
        }
    }

    fn sign(
        &mut self,
        a: usize,
        kind: &'static str,
        body: Value,
        seen: &[Digest],
    ) -> Result<Digest, Refused> {
        self.sign_as(a, kind, body, seen, false)
    }

    fn sign_as(
        &mut self,
        a: usize,
        kind: &'static str,
        body: Value,
        seen: &[Digest],
        branch: bool,
    ) -> Result<Digest, Refused> {
        self.time += 1;
        let draft = self.draft(a, kind, body, seen, branch);
        let wire = draft.wire(&Signer::new(self.actors[a].key));
        let result = self.offer(wire);
        if let Ok(id) = result {
            let actor = &mut self.actors[a];
            actor.before_tip = draft.prev;
            actor.tip = Some((draft.seq as u64, id));
            actor.events.push(id);
            if branch {
                self.feature("equivocation");
            }
        }
        result
    }

    // ---- choosing

    fn usable(&self, a: usize) -> bool {
        let actor = &self.actors[a];
        actor.live
            && actor.stranded.is_none()
            && actor
                .budget
                .is_none_or(|b| actor.events.len() as u64 + 1 < b)
            && actor
                .ends
                .as_ref()
                .is_none_or(|(c, h)| self.tallest.get(c).copied().unwrap_or(0) + 1 < *h)
    }

    /// An actor that may do something, now and then one that may not or has ended.
    fn actor(&mut self, need: Need, commons: &[u8]) -> Option<usize> {
        let able: Vec<usize> = (0..self.actors.len())
            .filter(|a| self.usable(*a) && self.actors[*a].role.may(need, commons))
            .filter(|a| need != Need::Share || self.actors[*a].may_share)
            .collect();
        if self.chance(4) {
            let gone: Vec<usize> = (0..self.actors.len())
                .filter(|a| !self.actors[*a].live && self.actors[*a].stranded.is_none())
                .collect();
            if let Some(a) = self.pick(&gone) {
                self.feature("an ended or revoked grant acts");
                return Some(a);
            }
        }
        if self.chance(3) {
            let rest: Vec<usize> = (0..self.actors.len())
                .filter(|a| self.actors[*a].stranded.is_none())
                .collect();
            return self.pick(&rest);
        }
        self.pick(&able)
    }

    /// What an actor cites: what it needs, the charter in force, and some recent events.
    fn context(&mut self, a: usize, need: &[Digest], synced: bool) -> Vec<Digest> {
        let mut seen: Vec<Digest> = need
            .iter()
            .copied()
            .filter(|n| self.line_of.contains_key(n))
            .collect();
        let made = self.actors[a].made;
        if self.charters.contains_key(&made) && made != self.gid {
            seen.push(made);
        }
        if synced {
            if self.main != self.gid {
                seen.push(self.main);
            }
            let n = self.rng.below(4);
            let window = self.recent.len().min(16);
            for _ in 0..n {
                if window > 0 {
                    let r = self.recent[self.recent.len() - 1 - self.rng.below(window)];
                    seen.push(r);
                }
            }
        } else {
            self.feature("an unsynced context");
        }
        seen
    }

    /// The heads of what an event would reach: its context and the actor's tip.
    fn heads(&self, a: usize, ctx: &[Digest]) -> Vec<Digest> {
        let mut heads: Vec<Digest> = ctx
            .iter()
            .copied()
            .filter(|h| self.line_of.contains_key(h))
            .collect();
        heads.extend(self.actors[a].tip.map(|(_, id)| id));
        heads.sort();
        heads.dedup();
        heads
    }

    fn chain(&self, heads: &[Digest], commons: &[u8]) -> Option<(Vec<Digest>, bool)> {
        self.ledger.reach(heads)?.chain(commons)
    }

    /// A valid report of a block, or genesis.
    fn block_event(&self, block: &Digest) -> Option<Digest> {
        if *block == self.gid {
            return Some(self.gid);
        }
        let found = self.reports.get(block)?;
        found
            .iter()
            .find(|r| self.ledger.report_of(r).is_some())
            .copied()
    }

    /// A proposal still in flight, the oldest most often. One worked on long enough is given up.
    fn pending(&mut self, charter: Option<bool>) -> Option<Prop> {
        let mut open: Vec<usize> = (0..self.proposals.len())
            .rev()
            .filter(|p| !self.proposals[*p].done)
            .filter(|p| charter.is_none_or(|c| (self.proposals[*p].commons == b"charter") == c))
            .take(12)
            .collect();
        open.reverse();
        if open.len() > 4 && self.chance(70) {
            open.truncate(4);
        }
        let p = self.pick(&open)?;
        let q = &mut self.proposals[p];
        q.tries += 1;
        if q.tries > 16 {
            q.done = true;
        }
        Some(q.clone())
    }

    fn supported(&self, p: &Digest, extra: usize) -> Vec<Digest> {
        let support = self.support.get(p).cloned().unwrap_or_default();
        let skip = support.len().saturating_sub(40 + extra);
        let mut out: Vec<Digest> = support.into_iter().skip(skip).collect();
        out.push(*p);
        out
    }

    fn note(&mut self, p: Digest, id: Result<Digest, Refused>) -> Option<Digest> {
        let id = id.ok()?;
        self.support.entry(p).or_default().push(id);
        Some(id)
    }

    // ---- growing

    fn grow(mut self, size: usize, seed: u64) -> World {
        self.size = size;
        // Sessions first, as members start their agents.
        for a in 0..self.actors.len() {
            if self.chance(60) {
                self.share(Some(a));
            }
        }
        while self.wires.len() < size {
            let roll = self.rng.below(1000);
            match roll {
                0..75 => {
                    let commons: Vec<Vec<u8>> = self.charters[&self.main].commons();
                    if let Some(c) = self.pick(&commons) {
                        self.propose(c);
                    }
                }
                75..520 => self.activity(),
                520..625 => self.land(),
                625..640 => self.stale_land(),
                // Landings that leave out a change are what first pins judge again; more where judges
                // are asked for.
                640..650
                    if self.left_out.is_some()
                        && (self.certified_on(b"main") || self.left_out_kernel) =>
                {
                    self.stale_land()
                }
                640..665 => self.raw_block(),
                665..695 => self.charter_proposal(),
                695..740 => self.charter_block(),
                740..770 => self.share(None),
                770..785 => self.unshare(),
                785..800 => self.vouch(),
                800..810 => self.equivocate(),
                810..815 => self.fork(),
                815..830 => self.stranded(),
                830..870 => self.garbage(),
                870..873 => self.standing(),
                _ => self.activity(),
            }
        }
        self.finish(seed)
    }

    fn finish(mut self, seed: u64) -> World {
        // A kernel that implements only the version genesis puts in force, and so holds from the first
        // change of it on.
        let first = self.charters[&self.gid].version(&self.versions);
        let lacking = (self.versions.len() > 1).then(|| vec![first]);
        let admitted: Vec<Digest> = self.line_of.keys().copied().collect();
        let mut reaches = Vec::new();
        for _ in 0..4 {
            if let Some(one) = self.pick(&admitted) {
                reaches.push(vec![one]);
            }
        }
        for _ in 0..2 {
            let window = self.recent.len().min(30);
            if window >= 2 {
                let x = self.recent[self.recent.len() - 1 - self.rng.below(window)];
                let y = self.recent[self.rng.below(self.recent.len())];
                let mut pair = vec![x, y];
                pair.sort();
                pair.dedup();
                reaches.push(pair);
            }
        }
        for a in &self.actors {
            if a.stranded.is_some()
                && let Some((_, tip)) = a.tip
            {
                reaches.push(vec![tip]);
            }
        }
        reaches.sort();
        reaches.dedup();
        let mut acts: Vec<Digest> = self
            .proposals
            .iter()
            .filter(|p| p.commons == b"acts")
            .map(|p| p.id)
            .collect();
        let others: Vec<Digest> = self
            .proposals
            .iter()
            .filter(|p| p.commons != b"acts" && p.commons != b"charter")
            .map(|p| p.id)
            .collect();
        for _ in 0..6 {
            if let Some(p) = self.pick(&others) {
                acts.push(p);
            }
        }
        acts.sort();
        acts.dedup();
        let mut actors: Vec<Digest> = self
            .actors
            .iter()
            .filter(|a| matches!(a.role, Role::Full | Role::Orderer))
            .map(|a| a.grant)
            .collect();
        actors.truncate(10);
        let rest: Vec<Digest> = self.actors.iter().map(|a| a.grant).collect();
        for _ in 0..3 {
            if let Some(g) = self.pick(&rest) {
                actors.push(g);
            }
        }
        actors.sort();
        actors.dedup();
        World {
            seed,
            genesis: self.genesis_bytes.clone(),
            wires: self.wires,
            lacking,
            commons: self.commons.into_iter().collect(),
            reaches,
            acts,
            actors,
            features: self.features,
        }
    }
}

fn rows(change: &[Change]) -> Value {
    let row = |(name, from, to): &Change| {
        list(vec![
            raw(name),
            from.map_or(Value::Null, |d| d.value()),
            to.map_or(Value::Null, |d| d.value()),
        ])
    };
    list(change.iter().map(row).collect())
}

fn slice(
    of: Option<&[u8]>,
    manifest: &Manifest,
    from: &[u8],
    to: Option<&[u8]>,
    names: bool,
) -> Value {
    let range = kernel::scope::Range::new(from.to_vec(), to.map(<[u8]>::to_vec))
        .unwrap_or_else(kernel::scope::Range::all);
    let view = if names { Root::Names } else { Root::Full };
    let root = manifest.restrict(&range).root(view);
    list(vec![
        of.map_or(Value::Null, raw),
        raw(from),
        to.map_or(Value::Null, raw),
        int(i64::from(names)),
        root.value(),
    ])
}

/// An event's bytes with its body given whole, as `[form, content]`.
fn event_bytes(draft: &Draft, ledger: Digest, body: Value) -> Vec<u8> {
    encode(&fields([
        (0, ledger.value()),
        (1, Value::Text(draft.kind.into())),
        (2, draft.under.value()),
        (3, int(draft.seq)),
        (4, draft.prev.map_or(Value::Null, |id| id.value())),
        (5, list(draft.seen.iter().map(Digest::value).collect())),
        (6, body),
        (7, int(draft.time)),
    ]))
}

impl Gen {
    fn share(&mut self, from: Option<usize>) {
        let Some(a) = from.or_else(|| self.actor(Need::Share, b"")) else {
            return;
        };
        let key = self.key();
        let parent = self.actors[a].role;
        let (role, caps) = match self.rng.below(10) {
            0 => (Role::Judge, Role::Judge.caps()),
            1 => (Role::Main, Role::Main.caps()),
            2 => (parent, vec![cap(("", ""), ("", ""))]),
            _ => (parent, parent.caps()),
        };
        let mut may_share = self.chance(30);
        let mut endings = Vec::new();
        let mut budget = None;
        let mut ends = None;
        if self.chance(15) {
            let max = 5 + self.rng.below(35) as u64;
            endings.push(list(vec![int(1), int(max as i64)]));
            budget = Some(max);
            may_share = false;
            self.feature("a share ending after some events");
        }
        if self.chance(10) {
            let commons: Vec<Vec<u8>> = self.commons.iter().cloned().collect();
            let c = if self.commons.contains(b"time".as_slice()) {
                b"time".to_vec()
            } else {
                self.pick(&commons).unwrap_or_else(|| b"main".to_vec())
            };
            let heads = self.heads(a, &[self.main]);
            let height = self.chain(&heads, &c).map_or(1, |(chain, _)| chain.len());
            let at = height + 1 + self.rng.below(3);
            endings.push(list(vec![int(0), raw(&c), int(at as i64)]));
            ends = Some((c, at));
            self.feature("a share ending at a block");
        }
        let mut parts = vec![
            (0, Signer::new(key).public().value()),
            (1, list(caps)),
            (2, Value::Bool(may_share)),
        ];
        if !endings.is_empty() {
            parts.push((3, list(endings)));
        }
        let synced = self.chance(90);
        let ctx = self.context(a, &[], synced);
        if let Ok(id) = self.sign(a, "share", fields(parts), &ctx) {
            let seat = self.actors[a].seat.clone();
            self.actors.push(Actor {
                grant: id,
                key,
                role,
                parent: Some(a),
                seat,
                tip: None,
                before_tip: None,
                events: Vec::new(),
                may_share,
                live: true,
                made: self.actors[a].made,
                stranded: None,
                budget,
                ends,
            });
            if !self.actors[a].live {
                self.feature("a share from an ended or revoked grant");
            }
        }
    }

    /// The actor and every actor below it.
    fn below_actor(&self, a: usize) -> Vec<usize> {
        let mut out = vec![a];
        let mut at = 0;
        while at < out.len() {
            let top = out[at];
            out.extend((0..self.actors.len()).filter(|b| self.actors[*b].parent == Some(top)));
            at += 1;
        }
        out
    }

    fn unshare(&mut self) {
        let shares: Vec<usize> = (0..self.actors.len())
            .filter(|a| self.actors[*a].parent.is_some() && self.usable(*a))
            .collect();
        let Some(s) = self.pick(&shares) else {
            return;
        };
        let mut by = self.actors[s].parent.unwrap_or(s);
        if self.chance(20)
            && let Some(up) = self.actors[by].parent
        {
            by = up;
        }
        let mut honor = kernel::cbor::Map::new();
        let mut named = Vec::new();
        for under in self.below_actor(s) {
            let events = self.actors[under].events.clone();
            if events.is_empty() || self.chance(30) {
                continue;
            }
            let event = if self.chance(60) {
                *events.last().unwrap_or(&events[0])
            } else {
                self.pick(&events).unwrap_or(events[0])
            };
            honor.insert(self.actors[under].grant.value(), event.value());
            named.push(event);
        }
        if self.chance(8) {
            let others: Vec<Digest> = self.recent.iter().rev().take(10).copied().collect();
            if let Some(other) = self.pick(&others) {
                honor = kernel::cbor::Map::new();
                honor.insert(self.actors[s].grant.value(), other.value());
                named = vec![other];
            }
        }
        let synced = self.chance(85);
        let ctx = self.context(by, &named, synced);
        let body = fields([(0, self.actors[s].grant.value()), (1, Value::Map(honor))]);
        if self.sign(by, "unshare", body, &ctx).is_ok() {
            for under in self.below_actor(s) {
                self.actors[under].live = false;
            }
            self.feature("a revocation");
        }
    }

    fn vouch(&mut self) {
        if self.costly >= COSTLY {
            return;
        }
        self.costly += 1;
        let Some(a) = self.actor(Need::Vouch, b"charter") else {
            return;
        };
        let seats: Vec<usize> = (0..self.actors.len())
            .filter(|s| self.actors[*s].parent.is_none())
            .filter(|s| self.below(&self.actors[*s].made, &self.main))
            .collect();
        let Some(s) = self.pick(&seats) else {
            return;
        };
        let seat = self.actors[s].grant;
        let made = self.actors[s].made;
        let synced = self.chance(90);
        let ctx = self.context(a, &[made], synced);
        if self
            .sign(a, "vouch", fields([(0, seat.value())]), &ctx)
            .is_ok()
        {
            self.feature("a vouch");
        }
    }

    fn change_on(&mut self, commons: &[u8], manifest: &Manifest) -> Vec<Change> {
        let mut names = BTreeSet::new();
        for _ in 0..1 + self.rng.below(3) {
            let name = if commons == b"acts" {
                self.next_name += 1;
                format!("act/{}", self.next_name)
            } else {
                format!("f/{}", char::from(b'a' + self.rng.below(16) as u8))
            };
            names.insert(name.into_bytes());
        }
        let mut out = Vec::new();
        for name in names {
            let mut from = manifest.get(&name);
            let to = if from.is_some() && self.chance(15) {
                None
            } else {
                Some(Digest::of(ENTRY, &self.rng.word().to_be_bytes()))
            };
            if self.chance(3) {
                from = Some(junk("stale", self.rng.word()));
                self.feature("a proposal whose change doesn't apply");
            }
            out.push((name, from, to));
        }
        out
    }

    fn propose(&mut self, commons: Vec<u8>) {
        let Some(a) = self.actor(Need::Propose, &commons) else {
            return;
        };
        let synced = self.chance(88);
        let ctx = self.context(a, &[], synced);
        let heads = self.heads(a, &ctx);
        let Some((chain, _)) = self.chain(&heads, &commons) else {
            return;
        };
        let block = if self.chance(90) {
            chain[chain.len() - 1]
        } else {
            self.feature("a proposal from an older block");
            self.pick(&chain).unwrap_or(self.gid)
        };
        let (Some(manifest), Some(base)) = (
            self.manifests.get(&block).cloned(),
            self.block_event(&block),
        ) else {
            return;
        };
        let change = self.change_on(&commons, &manifest);
        let root = if self.chance(3) {
            self.feature("a proposal with a base root nothing has");
            junk("root", self.rng.word())
        } else {
            manifest.root(Root::Full)
        };
        let mut parts = vec![(0, raw(&commons)), (1, root.value()), (2, rows(&change))];
        let mut own = Vec::new();
        if self.chance(10) {
            let standing = self.chance(25);
            let name = String::from_utf8_lossy(&commons).into_owned();
            let others: Vec<String> = self
                .commons
                .iter()
                .filter(|c| **c != commons)
                .map(|c| String::from_utf8_lossy(c).into_owned())
                .collect();
            let others: Vec<&str> = others.iter().map(String::as_str).collect();
            own.push(self.definition(&name, standing, &others));
        }
        if !own.is_empty() {
            parts.push((4, list(own.clone())));
        }
        if let Ok(id) = self.sign(a, "proposal", fields(parts), &ctx) {
            let own: Vec<Digest> = own
                .into_iter()
                .map(|v| self.learn_definition(v, true))
                .collect();
            if !own.is_empty() {
                self.feature("a proposal with its own obligations");
            }
            self.proposals.push(Prop {
                id,
                commons,
                change,
                contents: Vec::new(),
                base,
                manifest,
                own,
                done: false,
                tries: 0,
                judged: None,
            });
        }
    }

    fn activity(&mut self) {
        let Some(p) = self.pending(None) else {
            if let Some(c) = self.pick(&self.charters[&self.main].commons()) {
                self.propose(c);
            }
            return;
        };
        if self.chance(70) && self.guided(&p) {
            return;
        }
        match self.rng.below(100) {
            0..38 => self.rule(&p, "approve"),
            38..44 => self.rule(&p, "veto"),
            44..47 => {
                let action = if self.chance(50) { "ratify" } else { "object" };
                self.rule(&p, action);
            }
            47..49 => self.region_ruling(&p),
            49..72 => self.evidence(&p),
            72..76 => self.waive(&p),
            76..79 => self.set_aside(&p),
            81..85 => self.oblige(&p),
            _ => self.verdict(&p),
        }
    }

    /// Whether a rule in force on the main line has a `certified` term.
    fn certified_on(&self, commons: &[u8]) -> bool {
        let name = [b"rule/".as_slice(), commons].concat();
        self.charters[&self.main]
            .entries
            .get(&name)
            .and_then(|c| kernel::cbor::decode(c).ok())
            .and_then(kernel::Rule::read)
            .is_some_and(|r| r.is_certified())
    }

    /// What a member who has synced would do next for a proposal: answer an unmet obligation, clear a
    /// fail, approve, or sign a verdict.
    fn guided(&mut self, p: &Prop) -> bool {
        let mut heads = self.supported(&p.id, 0);
        if self.main != self.gid {
            heads.push(self.main);
        }
        heads.retain(|h| self.line_of.contains_key(h));
        heads.sort();
        heads.dedup();
        // Judging is the costly part: what a member saw a few steps ago is good enough to steer by.
        let cached = self
            .proposals
            .iter()
            .find(|q| q.id == p.id)
            .and_then(|q| q.judged.clone())
            .filter(|(at, _)| p.tries < at + self.patience(4));
        let judged = match cached {
            Some((_, judged)) => Some(judged),
            None => {
                let judged = self.ledger.reach(&heads).and_then(|view| {
                    if p.commons == b"charter" {
                        view.judge(&p.id)
                    } else {
                        let (chain, _) = view.chain(&p.commons)?;
                        view.judge_landing(&p.id, chain.len())
                    }
                });
                if let (Some(j), Some(q)) =
                    (&judged, self.proposals.iter_mut().find(|q| q.id == p.id))
                {
                    q.judged = Some((p.tries, j.clone()));
                }
                judged
            }
        };
        let Some(judged) = judged else {
            return false;
        };
        let find = |g: &Gen, id: &Digest| g.obligations.iter().find(|o| o.id == *id).cloned();
        let unmet: Vec<Ob> = judged
            .states
            .iter()
            .filter(|(_, s)| s.state.way() == Some(kernel::State::Unmet))
            .filter_map(|(id, _)| find(self, id))
            .collect();
        let refuted: Vec<Digest> = judged
            .states
            .iter()
            .filter(|(_, s)| {
                matches!(
                    s.state.way(),
                    Some(kernel::State::Refuted | kernel::State::Disputed)
                )
            })
            .map(|(id, _)| *id)
            .collect();
        if !refuted.is_empty() && self.chance(60) {
            let fails: Vec<(Digest, Digest)> = self
                .fails
                .get(&p.id)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|(_, ob)| refuted.contains(ob))
                .collect();
            match self.pick(&fails) {
                Some((fail, _)) if self.chance(60) => self.aside_of(p, fail),
                _ => {
                    let ob = self.pick(&refuted).and_then(|id| find(self, &id));
                    self.waive_on(p, ob);
                }
            }
            return true;
        }
        if let Some(ob) = self.pick(&unmet) {
            if self.chance(12) {
                self.waive_on(p, Some(ob));
            } else {
                self.evidence_on(p, Some(ob), Some(0));
            }
            return true;
        }
        if !judged.open {
            let action = if self.chance(85) { "approve" } else { "ratify" };
            self.rule(p, action);
            return true;
        }
        if self.certified_on(&p.commons) && self.chance(75) {
            self.verdict(p);
            return true;
        }
        false
    }

    fn rule(&mut self, p: &Prop, action: &str) {
        let need = if action == "approve" {
            Need::Approve
        } else {
            Need::Veto
        };
        let Some(a) = self.actor(need, &p.commons) else {
            return;
        };
        let synced = self.chance(90);
        let ctx = self.context(a, &[p.id], synced);
        let body = fields([
            (0, b(action)),
            (1, list(vec![int(0), p.id.value()])),
            (2, why()),
        ]);
        let r = self.sign(a, "ruling", body, &ctx);
        if let Some(id) = self.note(p.id, r) {
            self.asides.push(id);
            if action != "approve" {
                self.feature("a veto or an opaque ruling");
            }
        }
    }

    fn region_ruling(&mut self, p: &Prop) {
        let Some(a) = self.actor(Need::Approve, &p.commons) else {
            return;
        };
        let ctx = self.context(a, &[p.id], true);
        let target = list(vec![int(1), raw(&p.commons), b("f/"), b("f0")]);
        let body = fields([(0, b("approve")), (1, target), (2, why())]);
        if self.sign(a, "ruling", body, &ctx).is_ok() {
            self.feature("a ruling on a region");
        }
    }

    fn evidence(&mut self, p: &Prop) {
        self.evidence_on(p, None, None);
    }

    /// An actor that may give evidence, by preference one whose evidence the obligation counts.
    fn reviewer(&mut self, p: &Prop, ob: &Ob) -> Option<usize> {
        let by = kernel::Obligation::read(ob.value.clone()).map(|o| o.by);
        let fit: Vec<usize> = (0..self.actors.len())
            .filter(|a| self.usable(*a) && self.actors[*a].role.may(Need::Evidence, &p.commons))
            .filter(|a| {
                by.as_ref()
                    .is_none_or(|r| r.contains(&self.actors[*a].seat))
            })
            .collect();
        match self.pick(&fit) {
            Some(a) if self.chance(85) => Some(a),
            _ => self.actor(Need::Evidence, &p.commons),
        }
    }

    fn evidence_on(&mut self, p: &Prop, wanted: Option<Ob>, outcome: Option<i64>) {
        let applicable: Vec<Ob> = self
            .obligations
            .iter()
            .filter(|o| o.commons == p.commons || p.own.contains(&o.id))
            .cloned()
            .collect();
        let ob = if wanted.is_some() {
            wanted
        } else if !applicable.is_empty() && self.chance(88) {
            self.pick(&applicable)
        } else {
            let every = self.obligations.clone();
            self.pick(&every)
        };
        let Some(ob) = ob else {
            return;
        };
        let Some(a) = self.reviewer(p, &ob) else {
            return;
        };
        let kind = if self.chance(94) {
            self.pick(&ob.kinds).unwrap_or_default()
        } else {
            "other".to_string()
        };
        let outcome = match outcome {
            Some(o) if self.chance(90) => o,
            _ => match self.rng.below(100) {
                0..68 => 0,
                68..90 => 1,
                _ => 2,
            },
        };
        let synced = self.chance(85);
        let ctx = self.context(a, &[p.id], synced);
        let heads = self.heads(a, &ctx);
        let charter = p.commons == b"charter";
        let alone = !charter && self.chance(8);
        let (base, manifest) = if charter {
            let line = self.line(heads.iter().copied());
            (line, self.charters[&line].manifest())
        } else if self.chance(85) {
            (p.base, p.manifest.clone())
        } else {
            let Some((chain, _)) = self.chain(&heads, &p.commons) else {
                return;
            };
            let head = chain[chain.len() - 1];
            let (Some(event), Some(m)) =
                (self.block_event(&head), self.manifests.get(&head).cloned())
            else {
                return;
            };
            self.feature("evidence on a newer base");
            (event, m)
        };
        let proposed = if alone {
            Some(manifest.clone())
        } else {
            manifest.apply(&p.change)
        };
        let Some(proposed) = proposed else {
            return;
        };
        let reads = kernel::Obligation::read(ob.value.clone())
            .map(|o| o.reads)
            .unwrap_or_default();
        let mut read_heads: BTreeMap<Vec<u8>, (Digest, Manifest)> = BTreeMap::new();
        for c in reads {
            if c == p.commons || c == b"charter" {
                continue;
            }
            if let Some((chain, _)) = self.chain(&heads, &c) {
                let head = chain[chain.len() - 1];
                if let (Some(event), Some(m)) = (self.block_event(&head), self.manifests.get(&head))
                {
                    read_heads.insert(c, (event, m.clone()));
                }
            }
        }
        let names: Vec<Vec<u8>> = p.change.iter().map(|(n, ..)| n.clone()).collect();
        let mut slices = Vec::new();
        match self.rng.below(100) {
            0..40 => {}
            40..75 => {
                let view = self.chance(30);
                for name in &names {
                    let end = [name.as_slice(), &[0]].concat();
                    slices.push(slice(None, &proposed, name, Some(&end), view));
                }
                self.feature("narrowed evidence");
            }
            75..85 => {
                slices.push(slice(None, &proposed, &names[0], None, false));
                self.feature("narrowed evidence");
            }
            85..93 => match read_heads.iter().next() {
                Some((c, (_, m))) => {
                    slices.push(slice(Some(c), m, b"", None, true));
                    self.feature("a slice of a commons it reads");
                }
                None => slices.push(slice(None, &proposed, b"", None, false)),
            },
            _ => slices.push(slice(
                Some(&p.commons),
                &manifest,
                b"f/",
                Some(b"f0"),
                false,
            )),
        }
        if self.chance(2) && !slices.is_empty() {
            slices[0] = list(vec![
                Value::Null,
                b(""),
                Value::Null,
                int(0),
                junk("wrong root", 0).value(),
            ]);
            self.feature("evidence with a wrong root");
        }
        let mut at = vec![
            (0, if alone { Value::Null } else { p.id.value() }),
            (1, base.value()),
        ];
        if !read_heads.is_empty() {
            let mut map = kernel::cbor::Map::new();
            for (c, (event, _)) in &read_heads {
                map.insert(raw(c), event.value());
            }
            at.push((2, Value::Map(map)));
        }
        if alone {
            at.push((3, raw(&p.commons)));
        }
        let mut parts = vec![
            (0, ob.id.value()),
            (1, int(outcome)),
            (2, b(&kind)),
            (3, fields(at)),
            (4, list(slices)),
        ];
        if self.chance(12) {
            parts.push((5, Value::Bool(true)));
            self.feature("unpinned evidence");
        }
        if self.chance(10) {
            parts.push((6, junk("detail", self.rng.word()).value()));
        }
        let r = self.sign(a, "evidence", fields(parts), &ctx);
        if let Some(id) = self.note(p.id, r) {
            self.asides.push(id);
            if outcome == 1 {
                self.fails.entry(p.id).or_default().push((id, ob.id));
            }
            if outcome == 0 {
                self.passes.insert(id);
            }
            if alone {
                self.feature("evidence on a block, with no proposal");
            }
        }
    }

    fn applicable(&mut self, p: &Prop) -> Option<Ob> {
        let found: Vec<Ob> = self
            .obligations
            .iter()
            .filter(|o| o.commons == p.commons || p.own.contains(&o.id))
            .cloned()
            .collect();
        self.pick(&found)
    }

    fn waive(&mut self, p: &Prop) {
        let ob = self.applicable(p);
        self.waive_on(p, ob);
    }

    fn waive_on(&mut self, p: &Prop, ob: Option<Ob>) {
        let Some(a) = self.actor(Need::Rule, &p.commons) else {
            return;
        };
        let Some(ob) = ob else {
            return;
        };
        let ctx = self.context(a, &[p.id], true);
        let target = list(vec![int(2), p.id.value(), ob.id.value()]);
        let body = fields([(0, b("waive")), (1, target), (2, why())]);
        let r = self.sign(a, "ruling", body, &ctx);
        if let Some(id) = self.note(p.id, r) {
            self.rulings.insert(id);
            self.feature("a waiver");
        }
    }

    fn set_aside(&mut self, p: &Prop) {
        if self.costly >= COSTLY {
            return;
        }
        let Some(a) = self.actor(Need::Rule, &p.commons) else {
            return;
        };
        let support = self.support.get(&p.id).cloned().unwrap_or_default();
        let targets: Vec<Digest> = support
            .into_iter()
            .filter(|s| self.asides.contains(s))
            .collect();
        let Some(t) = self.pick(&targets) else {
            return;
        };
        self.aside_by(a, p, t);
    }

    fn aside_of(&mut self, p: &Prop, t: Digest) {
        if let Some(a) = self.actor(Need::Rule, &p.commons) {
            self.aside_by(a, p, t);
        }
    }

    fn aside_by(&mut self, a: usize, p: &Prop, t: Digest) {
        if self.costly >= COSTLY {
            return;
        }
        self.costly += 1;
        let ctx = self.context(a, &[p.id, t], true);
        let body = fields([
            (0, b("set-aside")),
            (1, list(vec![int(3), t.value()])),
            (2, why()),
        ]);
        let r = self.sign(a, "ruling", body, &ctx);
        if let Some(id) = self.note(p.id, r) {
            self.rulings.insert(id);
            self.feature("a set-aside");
        }
    }

    fn oblige(&mut self, p: &Prop) {
        if p.commons == b"charter" && !self.chance(10) {
            return;
        }
        let Some(a) = self.actor(Need::Oblige, &p.commons) else {
            return;
        };
        let name = String::from_utf8_lossy(&p.commons).into_owned();
        let value = self.definition(&name, false, &[]);
        let ctx = self.context(a, &[p.id], true);
        let body = fields([(0, p.id.value()), (1, value.clone())]);
        let r = self.sign(a, "obligation", body, &ctx);
        if self.note(p.id, r).is_some() {
            self.learn_definition(value, false);
            self.feature("an obligation on a proposal");
        }
    }

    fn standing(&mut self) {
        let commons: Vec<Vec<u8>> = self.charters[&self.main].commons();
        let Some(c) = self.pick(&commons) else {
            return;
        };
        let Some(a) = self.actor(Need::Oblige, &c) else {
            return;
        };
        let name = String::from_utf8_lossy(&c).into_owned();
        let value = self.definition(&name, true, &[]);
        let ctx = self.context(a, &[], true);
        let body = fields([(0, Value::Null), (1, value.clone())]);
        if self.sign(a, "obligation", body, &ctx).is_ok() {
            self.learn_definition(value, true);
            self.feature("a standing obligation");
        }
    }

    fn verdict(&mut self, p: &Prop) {
        let Some(a) = self.actor(Need::Verdict, &p.commons) else {
            return;
        };
        let synced = self.chance(85);
        let need = if self.chance(70) {
            self.supported(&p.id, 0)
        } else {
            vec![p.id]
        };
        let ctx = self.context(a, &need, synced);
        let heads = self.heads(a, &ctx);
        let line = self.line(heads.iter().copied());
        let ch = self.charters[&line].clone();
        let (mut at, height, older) = if p.commons == b"charter" {
            (ch.last_change, None, ch.prev.unwrap_or(self.gid))
        } else {
            let Some((chain, _)) = self.chain(&heads, &p.commons) else {
                return;
            };
            (chain[chain.len() - 1], Some(chain.len()), chain[0])
        };
        let decided = self
            .ledger
            .reach(&heads)
            .and_then(|v| v.decided(&p.id, height));
        let mut open = decided.is_some_and(|j| j.open);
        let mut rule = ch.rule_digest(&p.commons);
        let mut version = ch.version(&self.versions);
        if self.chance(22) {
            match self.rng.below(5) {
                0 | 1 => open = !open,
                2 => at = older,
                3 => version = if version == 1 { 2 } else { 1 },
                _ => rule = None,
            }
            self.feature("a lying verdict");
        }
        let body = fields([
            (0, p.id.value()),
            (1, at.value()),
            (2, rule.map_or(Value::Null, |d| d.value())),
            (3, int(version as i64)),
            (4, int(if open { 0 } else { 1 })),
        ]);
        let r = self.sign(a, "verdict", body, &ctx);
        self.note(p.id, r);
    }

    #[allow(clippy::too_many_arguments)]
    fn report(
        &mut self,
        a: usize,
        commons: &[u8],
        height: usize,
        prev: Digest,
        change: &[Change],
        new: &Manifest,
        outside: Option<Vec<u8>>,
        proposal: Option<Digest>,
        ctx: &[Digest],
    ) -> Option<Digest> {
        let root = new.root(Root::Full);
        let body = fields([
            (0, raw(commons)),
            (1, int(height as i64)),
            (2, prev.value()),
            (3, rows(change)),
            (4, root.value()),
            (5, outside.clone().map_or(Value::Null, Value::Bytes)),
            (6, proposal.map_or(Value::Null, |p| p.value())),
        ]);
        let id = self.sign(a, "block", body, ctx).ok()?;
        let block = Report {
            commons: commons.to_vec(),
            height: height as u64,
            prev,
            change: Vec::new(),
            root,
            outside,
            proposal: None,
        }
        .id();
        self.reports.entry(block).or_default().push(id);
        self.manifests.insert(block, new.clone());
        self.block_info
            .insert(block, (commons.to_vec(), height, prev));
        let tallest = self.tallest.entry(commons.to_vec()).or_default();
        *tallest = (*tallest).max(height);
        if let Some(p) = proposal {
            self.support.entry(p).or_default().push(id);
        }
        Some(id)
    }

    /// A landing by an orderer who hasn't seen the charter's last change: its first pin judges it again.
    fn stale_land(&mut self) {
        let Some(before) = self.left_out else {
            return self.land();
        };
        let old = |g: &Gen, id: &Digest| g.line_of.get(id).is_some_and(|l| g.below(l, &before));
        let made: Vec<Prop> = self
            .proposals
            .iter()
            .rev()
            .filter(|p| !p.done && p.commons != b"charter" && old(self, &p.id))
            .take(12)
            .cloned()
            .collect();
        // Most often on a commons whose rule asks for judges, where a pin judges it again.
        let judged: Vec<Prop> = made
            .iter()
            .filter(|p| self.certified_on(&p.commons))
            .cloned()
            .collect();
        let made = if !judged.is_empty() && self.chance(70) {
            judged
        } else {
            made
        };
        let Some(p) = self.pick(&made) else {
            return self.land();
        };
        let orderers: Vec<usize> = (0..self.actors.len())
            .filter(|a| self.usable(*a) && self.actors[*a].role.may(Need::Order, &p.commons))
            .filter(|a| self.actors[*a].tip.is_none_or(|(_, t)| old(self, &t)))
            .filter(|a| self.below(&self.actors[*a].made, &before))
            .collect();
        let Some(a) = self.pick(&orderers) else {
            return self.land();
        };
        // It missed some of the work on the proposal, too.
        let support: Vec<Digest> = self
            .supported(&p.id, 0)
            .into_iter()
            .filter(|s| old(self, s))
            .collect();
        let mut ctx = Vec::new();
        for s in support {
            let keep = if self.rulings.contains(&s) { 30 } else { 60 };
            if s == p.id || self.chance(keep) {
                ctx.push(s);
            }
        }
        if before != self.gid {
            ctx.push(before);
        }
        let heads = self.heads(a, &ctx);
        let Some((chain, _)) = self.chain(&heads, &p.commons) else {
            return;
        };
        let height = chain.len();
        // Mostly onto the head everyone knows: a rival would leave the landing off the chain, unpinned.
        if self.tallest.get(&p.commons).copied().unwrap_or(0) + 1 != height && self.chance(50) {
            return;
        }
        let prev = chain[height - 1];
        let Some(new) = self.manifests.get(&prev).and_then(|m| m.apply(&p.change)) else {
            return;
        };
        let grant = self.actors[a].grant;
        let open = self
            .ledger
            .reach(&heads)
            .and_then(|v| v.judge_made(&p.id, Some(height), &grant))
            .is_some_and(|j| j.open);
        if !open {
            return;
        }
        if let Some(report) = self.report(
            a,
            &p.commons,
            height,
            prev,
            &p.change,
            &new,
            None,
            Some(p.id),
            &ctx,
        ) {
            self.feature("a landing that left out the charter's last change");
            if self.certified_on(&p.commons) && self.chance(70) {
                self.pin_episode(report, height, &p);
            }
            if open && let Some(q) = self.proposals.iter_mut().find(|q| q.id == p.id) {
                q.done = true;
            }
        }
    }

    fn land(&mut self) {
        let Some(p) = self.pending(Some(false)) else {
            return;
        };
        let Some(a) = self.actor(Need::Order, &p.commons) else {
            return;
        };
        let synced = self.chance(85);
        let need = self.supported(&p.id, 0);
        let ctx = self.context(a, &need, synced);
        let heads = self.heads(a, &ctx);
        let Some((chain, halted)) = self.chain(&heads, &p.commons) else {
            return;
        };
        if halted {
            self.feature("a report on a halted commons");
        }
        let height = chain.len();
        let prev = chain[height - 1];
        let Some(manifest) = self.manifests.get(&prev).cloned() else {
            return;
        };
        let Some(mut new) = manifest.apply(&p.change) else {
            if let Some(q) = self.proposals.iter_mut().find(|q| q.id == p.id) {
                q.done = true;
            }
            return;
        };
        let grant = self.actors[a].grant;
        // An orderer who last saw it closed doesn't judge it again yet, and now and then lands it anyway.
        let seen_closed = p
            .judged
            .as_ref()
            .is_some_and(|(at, j)| !j.open && p.tries < at + self.patience(3));
        if seen_closed {
            if self.chance(85) {
                return;
            }
            let outside = None;
            let named = self.chance(50).then_some(p.id);
            self.report(
                a, &p.commons, height, prev, &p.change, &new, outside, named, &ctx,
            );
            return;
        }
        let (open, permitted) = match self.ledger.reach(&heads) {
            Some(view) => (
                view.judge_made(&p.id, Some(height), &grant)
                    .is_some_and(|j| j.open),
                p.commons == b"acts" && view.permits(&p.id, &grant),
            ),
            None => (false, false),
        };
        if permitted {
            self.feature("a permitted act, carried out");
        }
        let name = open || self.chance(50);
        if !open && self.chance(80) {
            return;
        }
        let mut change = p.change.clone();
        if name && self.chance(4) {
            let extra = format!("f/z{}", self.rng.below(1000)).into_bytes();
            if manifest.get(&extra).is_none() {
                change.push((extra, None, Some(junk("extra", self.rng.word()))));
                change.sort();
                if let Some(more) = manifest.apply(&change) {
                    new = more;
                    self.feature("a report with more than its proposal");
                } else {
                    change = p.change.clone();
                }
            }
        }
        let outside = self.chance(10).then(|| vec![self.rng.below(256) as u8]);
        let proposal = name.then_some(p.id);
        let Some(first) = self.report(
            a,
            &p.commons,
            height,
            prev,
            &change,
            &new,
            outside.clone(),
            proposal,
            &ctx,
        ) else {
            return;
        };
        if open
            && name
            && let Some(q) = self.proposals.iter_mut().find(|q| q.id == p.id)
        {
            q.done = true;
        }
        if !name {
            self.feature("a report naming no proposal");
        }
        // Sometimes a second orderer reports the same block.
        if self.chance(15)
            && let Some(other) = self.actor(Need::Order, &p.commons)
            && other != a
        {
            let mut need = need;
            if self.chance(50) {
                need.push(first);
            }
            let ctx = self.context(other, &need, true);
            let proposal = if self.chance(70) { proposal } else { None };
            if self
                .report(
                    other, &p.commons, height, prev, &change, &new, outside, proposal, &ctx,
                )
                .is_some()
            {
                self.feature("two reports of one block");
            }
        }
        // The first open landing always races a change, so that a small world has one too; now and then
        // one that isn't open does.
        if name
            && p.commons != b"acts"
            && (open || self.chance(25))
            && (self.raced == 0 || self.raced < 2 + self.size / 1000 && self.chance(RACE))
        {
            self.raced += 1;
            self.race(first, &p);
        }
    }

    fn raw_block(&mut self) {
        let commons: Vec<Vec<u8>> = self.charters[&self.main].commons();
        let c = if commons.iter().any(|c| c == b"time") && self.chance(60) {
            b"time".to_vec()
        } else {
            match self.pick(&commons) {
                Some(c) => c,
                None => return,
            }
        };
        let Some(a) = self.actor(Need::Order, &c) else {
            return;
        };
        let synced = self.chance(90);
        let ctx = self.context(a, &[], synced);
        let heads = self.heads(a, &ctx);
        let Some((chain, _)) = self.chain(&heads, &c) else {
            return;
        };
        let rival = chain.len() >= 2 && self.chance(5);
        let height = if rival { chain.len() - 1 } else { chain.len() };
        let prev = chain[height - 1];
        let Some(manifest) = self.manifests.get(&prev).cloned() else {
            return;
        };
        let name = format!("t/{}", self.rng.below(50)).into_bytes();
        let change = vec![(
            name.clone(),
            manifest.get(&name),
            Some(junk("tick", self.rng.word())),
        )];
        let Some(new) = manifest.apply(&change) else {
            return;
        };
        if self
            .report(a, &c, height, prev, &change, &new, None, None, &ctx)
            .is_some()
        {
            self.feature(if rival {
                "a rival block"
            } else {
                "a block with no proposal"
            });
        }
    }

    fn charter_proposal(&mut self) {
        let Some(a) = self.actor(Need::Propose, b"charter") else {
            return;
        };
        let synced = self.chance(92);
        let ctx = self.context(a, &[], synced);
        let heads = self.heads(a, &ctx);
        let line = self.line(heads.iter().copied());
        let ch = self.charters[&line].clone();
        let mut set: BTreeMap<Vec<u8>, Option<Vec<u8>>> = BTreeMap::new();
        let seat_names: Vec<Vec<u8>> = ch
            .entries
            .keys()
            .filter_map(|n| n.strip_prefix(b"seat/").map(<[u8]>::to_vec))
            .collect();
        let commons = ch.commons();
        // Where genesis lists several versions, changing the one in force comes up early and often, so
        // that a kernel lacking one has something to hold.
        let upgrade = self.versions.len() > 1 && !self.upgraded && self.chance(40);
        let what = if upgrade { 75 } else { self.rng.below(100) };
        match what {
            0..12 => {
                self.next_seat += 1;
                let name = format!("n{}", self.next_seat).into_bytes();
                let role = match self.rng.below(4) {
                    0 => Role::Judge,
                    1 => Role::Reviewer,
                    2 => Role::Orderer,
                    _ => Role::Full,
                };
                let key = self.key();
                let content = encode(&crate::share(
                    &Signer::new(key).public(),
                    role.caps(),
                    true,
                    None,
                ));
                self.plans.insert(Digest::of(ENTRY, &content), (key, role));
                set.insert([b"seat/", name.as_slice()].concat(), Some(content));
                if self.chance(70) {
                    set.insert(
                        [b"root/", name.as_slice()].concat(),
                        Some(encode(&fields([]))),
                    );
                }
            }
            12..22 => {
                let Some(name) = self.pick(&seat_names) else {
                    return;
                };
                let role = self
                    .actors
                    .iter()
                    .rev()
                    .find(|x| x.parent.is_none() && x.seat == name)
                    .map_or(Role::Full, |x| x.role);
                let key = self.key();
                let content = encode(&crate::share(
                    &Signer::new(key).public(),
                    role.caps(),
                    true,
                    None,
                ));
                self.plans.insert(Digest::of(ENTRY, &content), (key, role));
                set.insert([b"seat/", name.as_slice()].concat(), Some(content));
            }
            22..28 => {
                let removable: Vec<Vec<u8>> = seat_names
                    .iter()
                    .filter(|n| n.as_slice() != b"s0" && n.as_slice() != b"s1")
                    .cloned()
                    .collect();
                let Some(name) = self.pick(&removable) else {
                    return;
                };
                set.insert([b"seat/", name.as_slice()].concat(), None);
                let root = [b"root/", name.as_slice()].concat();
                if ch.entries.contains_key(&root) {
                    set.insert(root, None);
                }
            }
            28..33 => {
                self.next_name += 1;
                let c = format!("c{}", self.next_name);
                set.insert(
                    format!("commons/{c}").into_bytes(),
                    Some(encode(&fields([]))),
                );
                let rule = self.commons_rule(&c);
                set.insert(format!("rule/{c}").into_bytes(), Some(encode(&rule)));
            }
            33..45 => {
                let Some(c) = self.pick(&commons) else {
                    return;
                };
                let name = String::from_utf8_lossy(&c).into_owned();
                let rule = if self.chance(15) {
                    None
                } else {
                    Some(encode(&self.commons_rule(&name)))
                };
                set.insert([b"rule/", c.as_slice()].concat(), rule);
            }
            45..50 => {
                let rule = self.charter_rule();
                set.insert(b"rule/charter".to_vec(), Some(encode(&rule)));
            }
            50..56 => {
                let mut on: Vec<String> = commons
                    .iter()
                    .map(|c| String::from_utf8_lossy(c).into_owned())
                    .collect();
                on.push("charter".into());
                let target = self.pick(&on).unwrap_or_else(|| "main".into());
                let others: Vec<String> = commons
                    .iter()
                    .map(|c| String::from_utf8_lossy(c).into_owned())
                    .filter(|c| *c != target)
                    .collect();
                let others: Vec<&str> = others.iter().map(String::as_str).collect();
                let value = self.definition(&target, false, &others);
                self.learn_definition(value.clone(), false);
                self.next_name += 1;
                set.insert(
                    format!("oblige/x{}", self.next_name).into_bytes(),
                    Some(encode(&value)),
                );
            }
            56..60 => {
                let obliges: Vec<Vec<u8>> = ch
                    .entries
                    .keys()
                    .filter(|n| n.starts_with(b"oblige/"))
                    .cloned()
                    .collect();
                let Some(name) = self.pick(&obliges) else {
                    return;
                };
                set.insert(name, None);
            }
            60..66 => {
                let lifted: Vec<Vec<u8>> = ch
                    .entries
                    .keys()
                    .filter(|n| n.starts_with(b"lifted/"))
                    .cloned()
                    .collect();
                if !lifted.is_empty() && self.chance(40) {
                    let name = self.pick(&lifted).unwrap_or_default();
                    set.insert(name, None);
                } else {
                    let liftable: Vec<Ob> = self
                        .obligations
                        .iter()
                        .filter(|o| o.liftable)
                        .cloned()
                        .collect();
                    let Some(ob) = self.pick(&liftable) else {
                        return;
                    };
                    set.insert(
                        [b"lifted/".as_slice(), ob.id.as_bytes()].concat(),
                        Some(encode(&fields([]))),
                    );
                }
            }
            66..71 => {
                let ended = self.ended.clone();
                let Some((name, seat, actor)) = self.pick(&ended) else {
                    return;
                };
                let mut honor = kernel::cbor::Map::new();
                for under in self.below_actor(actor) {
                    let events = self.actors[under].events.clone();
                    if let Some(e) = self.pick(&events) {
                        honor.insert(self.actors[under].grant.value(), e.value());
                    }
                }
                let content = encode(&fields([(0, seat.value()), (1, Value::Map(honor))]));
                set.insert([b"ended/", name.as_slice()].concat(), Some(content));
            }
            71..80 => {
                let now = ch.version(&self.versions);
                let others: Vec<u64> = self
                    .versions
                    .iter()
                    .copied()
                    .filter(|v| *v != now)
                    .collect();
                let version = if self.chance(5) {
                    99
                } else {
                    match self.pick(&others) {
                        Some(v) => v,
                        None => return,
                    }
                };
                set.insert(b"kernel".to_vec(), Some(encode(&int(version as i64))));
            }
            _ => {
                let note = format!("note/{}", self.rng.below(20)).into_bytes();
                set.insert(note, Some(encode(&int(self.rng.below(1000) as i64))));
            }
        }
        let mut change = Vec::new();
        let mut contents = Vec::new();
        for (name, content) in set {
            let from = ch.entries.get(&name).map(|c| Digest::of(ENTRY, c));
            let to = content.as_ref().map(|c| Digest::of(ENTRY, c));
            if from == to {
                continue;
            }
            change.push((name, from, to));
            contents.extend(content);
        }
        if change.is_empty() {
            return;
        }
        let body = fields([
            (0, b("charter")),
            (1, junk("ignored", 0).value()),
            (2, rows(&change)),
            (3, list(contents.iter().map(|c| raw(c)).collect())),
        ]);
        if let Ok(id) = self.sign(a, "proposal", body, &ctx) {
            self.proposals.push(Prop {
                id,
                commons: b"charter".to_vec(),
                change,
                contents,
                base: line,
                manifest: ch.manifest(),
                own: Vec::new(),
                done: false,
                tries: 0,
                judged: None,
            });
        }
    }

    fn charter_block(&mut self) {
        let Some(a) = self.actor(Need::Order, b"charter") else {
            return;
        };
        // After an upgrade, checkpoints come more often: a kernel lacking the new version admits them.
        let checkpoint = if self.upgraded { 45 } else { 25 };
        let p = if self.chance(100 - checkpoint) {
            self.pending(Some(true))
        } else {
            None
        };
        let mut need = p
            .as_ref()
            .map(|p| self.supported(&p.id, 0))
            .unwrap_or_default();
        // A synced orderer cites the work in flight it holds, which a stale report may have missed.
        for _ in 0..2 {
            if let Some(q) = self.pending(Some(false)) {
                let support = self.support.get(&q.id).cloned().unwrap_or_default();
                need.extend(support.iter().rev().take(6));
                need.extend(support.iter().filter(|s| self.rulings.contains(s)));
            }
        }
        self.make_charter(a, p, &need, true);
    }

    /// A charter block on the line an actor's context is on, carrying out a proposal or a checkpoint.
    /// A synced orderer cites the charter in force and recent events besides what it needs.
    fn make_charter(
        &mut self,
        a: usize,
        p: Option<Prop>,
        need: &[Digest],
        synced: bool,
    ) -> Option<Digest> {
        let mut ctx = self.context(a, need, synced);
        let mut heads = self.heads(a, &ctx);
        let prev = self.line(heads.iter().copied());
        let ch = self.charters[&prev].clone();
        // A halted commons is settled by pinning one of its rivals: reach a report of one.
        let mut settle: BTreeMap<Vec<u8>, Digest> = BTreeMap::new();
        for c in ch.commons() {
            let Some((chain, true)) = self.chain(&heads, &c) else {
                continue;
            };
            let top = chain[chain.len() - 1];
            let rivals: Vec<Digest> = self
                .block_info
                .iter()
                .filter(|(_, (cc, height, before))| {
                    *cc == c && *height == chain.len() && *before == top
                })
                .map(|(id, _)| *id)
                .collect();
            if let Some(r) = self.pick(&rivals)
                && let Some(report) = self.block_event(&r)
                && self.on_main(&report)
            {
                ctx.push(report);
                settle.insert(c, r);
            }
        }
        if !settle.is_empty() {
            heads = self.heads(a, &ctx);
        }
        let mut entries = ch.entries.clone();
        let grant = self.actors[a].grant;
        let change = match &p {
            Some(p) => {
                let mut contents = p.contents.iter();
                let mut fits = true;
                for (name, from, to) in &p.change {
                    fits &= entries.get(name).map(|c| Digest::of(ENTRY, c)) == *from;
                    match to {
                        Some(_) => {
                            let content = contents.next().cloned().unwrap_or_default();
                            entries.insert(name.clone(), content);
                        }
                        None => {
                            entries.remove(name);
                        }
                    }
                }
                if !fits && !self.chance(15) {
                    if let Some(q) = self.proposals.iter_mut().find(|q| q.id == p.id) {
                        q.done = true;
                    }
                    return None;
                }
                let open = self
                    .ledger
                    .reach(&heads)
                    .and_then(|v| v.judge_made(&p.id, None, &grant))
                    .is_some_and(|j| j.open);
                if !open && (!synced || !self.chance(8)) {
                    return None;
                }
                p.change.clone()
            }
            None => Vec::new(),
        };
        let after = Ch {
            prev: Some(prev),
            height: ch.height + 1,
            entries,
            last_change: ch.last_change,
        };
        let mut pins = kernel::cbor::Map::new();
        for c in after.commons() {
            let had = ch
                .entries
                .contains_key(&[b"commons/", c.as_slice()].concat());
            let pin = if !had {
                self.gid
            } else if let Some(r) = settle.get(&c) {
                self.feature("a charter block pinning a rival, ending a halt");
                *r
            } else {
                match self.chain(&heads, &c) {
                    Some((chain, _)) if self.chance(5) => {
                        self.feature("a charter block pinning below the head");
                        chain[chain.len().saturating_sub(2)]
                    }
                    Some((chain, _)) => chain[chain.len() - 1],
                    None => self.gid,
                }
            };
            pins.insert(raw(&c), pin.value());
        }
        let body = fields([
            (0, prev.value()),
            (1, rows(&change)),
            (2, after.manifest().root(Root::Full).value()),
            (3, p.as_ref().map_or(Value::Null, |p| p.id.value())),
            (4, Value::Map(pins)),
        ]);
        match self.sign(a, "charter", body, &ctx) {
            Ok(id) => {
                self.adopt(id, after, &change, p.map(|p| p.id));
                Some(id)
            }
            Err(_) => {
                self.feature("a charter block refused");
                None
            }
        }
    }

    /// Whether everything these heads reach holds an event.
    fn reaches(&self, heads: &[Digest], event: &Digest) -> bool {
        self.ledger
            .reach(heads)
            .is_some_and(|v| v.level(event).is_some())
    }

    /// An actor who may do something without having seen an event, and its heads with a context.
    fn unaware(
        &mut self,
        need: Need,
        commons: &[u8],
        ctx: &[Digest],
        of: &Digest,
    ) -> Option<usize> {
        for _ in 0..4 {
            let a = self.actor(need, commons)?;
            if self.usable(a) && !self.reaches(&self.heads(a, ctx), of) {
                return Some(a);
            }
        }
        None
    }

    /// After a landing that left out a charter change: a ruling on its proposal that closes it, a
    /// charter change that holds that ruling and not the landing, and a checkpoint that pins the
    /// landing. The pin judges the landing again, with the ruling, and marks the block with it.
    fn pin_episode(&mut self, report: Digest, height: usize, p: &Prop) {
        let main = self.main;
        // What the pin will judge: the landing's own reach with the charter's last change.
        let Some(event) = self.ledger.event(&report).cloned() else {
            return;
        };
        let mut heads: Vec<Digest> = event
            .refs()
            .into_iter()
            .filter(|r| self.line_of.contains_key(r))
            .collect();
        heads.push(main);
        let Some(judged) = self
            .ledger
            .reach(&heads)
            .and_then(|v| v.judge_made(&p.id, Some(height), &event.under))
        else {
            return;
        };
        let mut rulings = Vec::new();
        if judged.open {
            // Open there: setting aside the one pass an obligation rests on, which it never saw, closes
            // it.
            let alone: Vec<Digest> = judged
                .states
                .values()
                .filter(|s| s.state.way() == Some(kernel::State::Met) && s.current.len() == 1)
                .flat_map(|s| s.current.iter().copied())
                .filter(|e| self.passes.contains(e))
                .collect();
            let Some(t) = self.pick(&alone) else {
                return;
            };
            let (need, action, target) = (Need::Rule, "set-aside", list(vec![int(3), t.value()]));
            let ctx = [p.id, t, main];
            let Some(a) = self.unaware(need, &p.commons, &ctx, &report) else {
                return;
            };
            let body = fields([(0, b(action)), (1, target), (2, why())]);
            let r = self.sign(a, "ruling", body, &ctx);
            rulings.extend(self.note(p.id, r));
        } else {
            // Closed there by what the landing left out: waivers it never saw open it.
            for (id, state) in &judged.states {
                if !matches!(
                    state.state.way(),
                    Some(kernel::State::Unmet | kernel::State::Refuted | kernel::State::Disputed)
                ) {
                    continue;
                }
                let ctx = [p.id, main];
                let Some(a) = self.unaware(Need::Rule, &p.commons, &ctx, &report) else {
                    continue;
                };
                let target = list(vec![int(2), p.id.value(), id.value()]);
                let body = fields([(0, b("waive")), (1, target), (2, why())]);
                let r = self.sign(a, "ruling", body, &ctx);
                rulings.extend(self.note(p.id, r));
            }
        }
        if rulings.is_empty() {
            return;
        }
        // A charter change, approved without seeing the landing.
        let mut ctx = rulings.clone();
        ctx.push(main);
        let Some(a) = self.unaware(Need::Propose, b"charter", &ctx, &report) else {
            return;
        };
        let ch = self.charters[&main].clone();
        let note = format!("note/{}", self.rng.below(20)).into_bytes();
        let content = encode(&int(1000 + self.rng.below(1000) as i64));
        let from = ch.entries.get(&note).map(|c| Digest::of(ENTRY, c));
        let change = vec![(note, from, Some(Digest::of(ENTRY, &content)))];
        let body = fields([
            (0, b("charter")),
            (1, junk("ignored", 0).value()),
            (2, rows(&change)),
            (3, list(vec![Value::Bytes(content.clone())])),
        ]);
        let Ok(q) = self.sign(a, "proposal", body, &ctx) else {
            return;
        };
        let prop = Prop {
            id: q,
            commons: b"charter".to_vec(),
            change,
            contents: vec![content],
            base: main,
            manifest: ch.manifest(),
            own: Vec::new(),
            done: false,
            tries: 0,
            judged: None,
        };
        self.proposals.push(prop.clone());
        let mut need = rulings;
        need.extend([q, main]);
        for _ in 0..3 {
            let ctx = [q, main];
            if let Some(a) = self.unaware(Need::Approve, b"charter", &ctx, &report) {
                let body = fields([
                    (0, b("approve")),
                    (1, list(vec![int(0), q.value()])),
                    (2, why()),
                ]);
                let r = self.sign(a, "ruling", body, &ctx);
                need.extend(self.note(q, r));
            }
        }
        let Some(o) = self.unaware(Need::Order, b"charter", &need, &report) else {
            return;
        };
        if self.make_charter(o, Some(prop), &need, false).is_none() {
            return;
        }
        // A checkpoint that reaches the landing pins it.
        let Some(o) = self.actor(Need::Order, b"charter") else {
            return;
        };
        let need = [self.main, report];
        if self.make_charter(o, None, &need, false).is_some() {
            self.feature("a pin that judges a landing again, after a ruling it left out");
        }
    }

    /// Seats and shares that may act on a commons and wouldn't reach an event with a context, at most so
    /// many.
    fn all_unaware(
        &self,
        need: Need,
        commons: &[u8],
        ctx: &[Digest],
        of: &Digest,
        most: usize,
    ) -> Vec<usize> {
        let mut out = Vec::new();
        for a in 0..self.actors.len() {
            if out.len() < most
                && self.usable(a)
                && self.actors[a].role.may(need, commons)
                && !self.reaches(&self.heads(a, ctx), of)
            {
                out.push(a);
            }
        }
        out
    }

    /// After a landing: a charter change made beside it by members who hadn't seen it, and a checkpoint
    /// after both that pins it. The checkpoint is its first pin, and judges it again as if its orderer had
    /// seen the change (verdicts §6). The change sets a certified rule on the commons where its rule has
    /// none, and where genesis lists several versions it is often the upgrade too, which a kernel lacking
    /// the new version holds; otherwise a second change sets the rule back. Often the first also holds a
    /// ruling the landing never saw, which marks the block at its pin.
    fn race(&mut self, report: Digest, p: &Prop) {
        let main = self.main;
        let ch = self.charters[&main].clone();
        let mut need = vec![main];
        // Rulings the landing never saw that change its decision: a waiver of what it left unmet, or a
        // set-aside of the one pass an obligation it met rests on; or else an obligation on it, and a
        // waiver of that.
        let mut held = Vec::new();
        if self.chance(70) {
            let states = self
                .ledger
                .before(&report)
                .and_then(|v| v.judge(&p.id))
                .map(|j| j.states)
                .unwrap_or_default();
            let unmet: Vec<Digest> = states
                .iter()
                .filter(|(_, s)| {
                    !matches!(
                        s.state.way(),
                        None | Some(kernel::State::Met | kernel::State::Waived)
                    )
                })
                .map(|(id, _)| *id)
                .collect();
            let alone: Vec<Digest> = states
                .values()
                .filter(|s| s.state.way() == Some(kernel::State::Met) && s.current.len() == 1)
                .flat_map(|s| s.current.iter().copied())
                .filter(|e| self.passes.contains(e))
                .collect();
            let mut ctx = vec![p.id, main];
            let mut ruling = None;
            if let Some(id) = self.pick(&unmet) {
                ruling = Some(("waive", list(vec![int(2), p.id.value(), id.value()])));
            } else if let Some(t) = self.pick(&alone)
                && self.costly < COSTLY
            {
                self.costly += 1;
                ruling = Some(("set-aside", list(vec![int(3), t.value()])));
            } else if let Some(a) = self.unaware(Need::Oblige, &p.commons, &ctx, &report) {
                let value = fields([
                    (0, raw(&p.commons)),
                    (1, b("")),
                    (2, Value::Null),
                    (3, list(vec![b("race")])),
                ]);
                let body = fields([(0, p.id.value()), (1, value.clone())]);
                let r = self.sign(a, "obligation", body, &ctx);
                if let Some(id) = self.note(p.id, r) {
                    held.push(id);
                    ctx.push(id);
                    let ob = Digest::of(OBLIGATION, &encode(&value));
                    ruling = Some(("waive", list(vec![int(2), p.id.value(), ob.value()])));
                }
            }
            if let Some((action, target)) = ruling
                && let Some(a) = self.unaware(Need::Rule, &p.commons, &ctx, &report)
            {
                let body = fields([(0, b(action)), (1, target), (2, why())]);
                let r = self.sign(a, "ruling", body, &ctx);
                if let Some(id) = self.note(p.id, r) {
                    self.rulings.insert(id);
                    held.push(id);
                }
            }
        }
        need.extend(&held);
        let mut set: Vec<(Vec<u8>, Option<Vec<u8>>)> = Vec::new();
        let ruled = !self.certified_on(&p.commons);
        if ruled {
            let rule = certified(
                every(),
                1,
                all(vec![met(), count("approve", every(), 1, 0)]),
                0,
            );
            set.push((
                [b"rule/", p.commons.as_slice()].concat(),
                Some(encode(&rule)),
            ));
        }
        let now = ch.version(&self.versions);
        let others: Vec<u64> = self
            .versions
            .iter()
            .copied()
            .filter(|v| *v != now)
            .collect();
        let mut upgrade = false;
        if !self.upgraded
            && self.chance(55)
            && let Some(v) = self.pick(&others)
        {
            set.push((b"kernel".to_vec(), Some(encode(&int(v as i64)))));
            upgrade = true;
        }
        if set.is_empty() {
            set.push(self.note_entry());
        }
        if !self.blind_change(set, &mut need, &report) {
            return;
        }
        // Where the change set the rule, a second change by members who hadn't seen the landing either
        // sets it back, so that the world doesn't go on asking for judges it has few of. The landing is
        // judged again under the rule it was made under, with what both changes held.
        if ruled && !upgrade && self.chance(80) {
            let name = [b"rule/", p.commons.as_slice()].concat();
            let before = ch.entries.get(&name).cloned();
            if !self.blind_change(vec![(name, before)], &mut need, &report) {
                return;
            }
        }
        let Some(o) = self.actor(Need::Order, b"charter") else {
            return;
        };
        if self
            .make_charter(o, None, &[self.main, report], false)
            .is_some()
        {
            self.feature("a landing pinned after a change made beside it");
            if !held.is_empty() {
                self.feature("a landing pinned after a ruling it never saw");
            }
        }
    }

    fn note_entry(&mut self) -> (Vec<u8>, Option<Vec<u8>>) {
        let note = format!("note/{}", self.rng.below(20)).into_bytes();
        (note, Some(encode(&int(1000 + self.rng.below(1000) as i64))))
    }

    /// A charter change on the main line that sets or takes out these entries, proposed, approved, judged where its
    /// rule asks for judges and made by members none of whom had seen an event, holding what is needed.
    /// Whether it was made; what it was made with is added to what is needed.
    fn blind_change(
        &mut self,
        mut set: Vec<(Vec<u8>, Option<Vec<u8>>)>,
        need: &mut Vec<Digest>,
        report: &Digest,
    ) -> bool {
        let main = self.main;
        let ch = self.charters[&main].clone();
        need.push(main);
        set.sort();
        let mut change = Vec::new();
        for (name, content) in &set {
            let from = ch.entries.get(name).map(|c| Digest::of(ENTRY, c));
            let to = content.as_ref().map(|c| Digest::of(ENTRY, c));
            if from != to {
                change.push((name.clone(), from, to));
            }
        }
        if change.is_empty() {
            return false;
        }
        let contents: Vec<Vec<u8>> = set.into_iter().filter_map(|(_, c)| c).collect();
        let Some(a) = self.unaware(Need::Propose, b"charter", need, report) else {
            return false;
        };
        let body = fields([
            (0, b("charter")),
            (1, junk("ignored", 0).value()),
            (2, rows(&change)),
            (3, list(contents.iter().map(|c| raw(c)).collect())),
        ]);
        let Ok(q) = self.sign(a, "proposal", body, need) else {
            return false;
        };
        let prop = Prop {
            id: q,
            commons: b"charter".to_vec(),
            change,
            contents,
            base: main,
            manifest: ch.manifest(),
            own: Vec::new(),
            done: false,
            tries: 0,
            judged: None,
        };
        self.proposals.push(prop.clone());
        need.push(q);
        // Approvals from every seat that may give one and hadn't seen the event, so that a rule that
        // asks for a share of them, or for one seat, holds as often as it can.
        let ctx = [q, main];
        for a in self.all_unaware(Need::Approve, b"charter", &ctx, report, 6) {
            let body = fields([
                (0, b("approve")),
                (1, list(vec![int(0), q.value()])),
                (2, why()),
            ]);
            let r = self.sign(a, "ruling", body, &ctx);
            need.extend(self.note(q, r));
        }
        if self.certified_on(b"charter") {
            let rule = ch.rule_digest(b"charter");
            let version = ch.version(&self.versions);
            for a in self.all_unaware(Need::Verdict, b"charter", &need.clone(), report, 3) {
                let heads = self.heads(a, need);
                let decided = self.ledger.reach(&heads).and_then(|v| v.decided(&q, None));
                let open = decided.is_some_and(|j| j.open);
                let body = fields([
                    (0, q.value()),
                    (1, ch.last_change.value()),
                    (2, rule.map_or(Value::Null, |d| d.value())),
                    (3, int(version as i64)),
                    (4, int(if open { 0 } else { 1 })),
                ]);
                let r = self.sign(a, "verdict", body, need);
                need.extend(self.note(q, r));
            }
        }
        let Some(o) = self.unaware(Need::Order, b"charter", need, report) else {
            return false;
        };
        match self.make_charter(o, Some(prop), need, false) {
            Some(made) => {
                need.push(made);
                true
            }
            None => false,
        }
    }

    /// What a charter block that was admitted means here.
    fn adopt(&mut self, id: Digest, mut after: Ch, change: &[Change], p: Option<Digest>) {
        let prev = after.prev.unwrap_or(self.gid);
        if !change.is_empty() {
            after.last_change = id;
        } else {
            self.feature("a checkpoint");
        }
        let on_main = prev == self.main;
        self.charters.insert(id, after);
        if on_main {
            self.main = id;
            if !change.is_empty() {
                self.left_out = Some(prev);
            }
        }
        if let Some(p) = p {
            self.feature("a charter proposal carried out");
            if let Some(q) = self.proposals.iter_mut().find(|q| q.id == p) {
                q.done = true;
            }
        }
        for (name, from, to) in change {
            if let Some(seat) = name.strip_prefix(b"seat/") {
                let held: Vec<usize> = (0..self.actors.len())
                    .filter(|x| self.actors[*x].parent.is_none() && self.actors[*x].seat == seat)
                    .filter(|x| self.actors[*x].live)
                    .collect();
                for x in held {
                    let grant = self.actors[x].grant;
                    for under in self.below_actor(x) {
                        self.actors[under].live = false;
                    }
                    self.ended.push((seat.to_vec(), grant, x));
                }
                match (from, to) {
                    (Some(_), Some(_)) => self.feature("a seat rotated"),
                    (Some(_), None) => self.feature("a seat removed"),
                    _ => self.feature("a seat added"),
                }
                if let Some(d) = to {
                    let (key, role) = self.plans.get(d).copied().unwrap_or((2, Role::Full));
                    self.actors.push(Actor {
                        grant: seat_id(&id, seat),
                        key,
                        role,
                        parent: None,
                        seat: seat.to_vec(),
                        tip: None,
                        before_tip: None,
                        events: Vec::new(),
                        may_share: true,
                        live: on_main,
                        made: id,
                        stranded: None,
                        budget: None,
                        ends: None,
                    });
                }
            } else if let Some(c) = name.strip_prefix(b"commons/") {
                self.commons.insert(c.to_vec());
                self.feature("a commons added");
            } else if name.starts_with(b"rule/") {
                self.feature("a rule changed");
                let certified = self.charters[&id]
                    .entries
                    .get(name)
                    .and_then(|c| kernel::cbor::decode(c).ok())
                    .and_then(kernel::Rule::read)
                    .is_some_and(|r| r.is_certified());
                if certified {
                    self.feature("a certified rule set");
                }
            } else if name.starts_with(b"oblige/") {
                self.feature(if to.is_some() {
                    "a charter obligation added"
                } else {
                    "a charter obligation removed"
                });
            } else if name.starts_with(b"lifted/") {
                self.feature(if to.is_some() {
                    "an obligation lifted"
                } else {
                    "a lift removed"
                });
            } else if name.starts_with(b"ended/") {
                self.feature("an ended/ entry");
            } else if name == b"kernel" {
                self.feature("a kernel version changed");
                self.upgraded = true;
            }
        }
        if on_main && !change.is_empty() {
            self.left_out_kernel = change.iter().any(|(name, ..)| name == b"kernel");
        }
    }

    fn equivocate(&mut self) {
        let seats = self.chance(15);
        let able: Vec<usize> = (0..self.actors.len())
            .filter(|a| self.usable(*a) && self.actors[*a].tip.is_some())
            .filter(|a| seats || self.actors[*a].parent.is_some())
            .collect();
        let Some(a) = self.pick(&able) else {
            return;
        };
        let Some(p) = self.pending(None) else {
            return;
        };
        let ctx = self.context(a, &[p.id], true);
        let body = fields([
            (0, b("approve")),
            (1, list(vec![int(0), p.id.value()])),
            (2, why()),
        ]);
        let r = self.sign_as(a, "ruling", body, &ctx, true);
        if self.note(p.id, r).is_some() {
            // A chain that branched opens nothing again; its holder moves on.
            self.actors[a].live = false;
        }
    }

    fn fork(&mut self) {
        if self.forked {
            return;
        }
        let Some(rival_prev) = self.charters[&self.main].prev else {
            return;
        };
        let fits = |g: &Gen, x: usize| {
            let actor = &g.actors[x];
            g.usable(x)
                && g.below(&actor.made, &rival_prev)
                && actor.tip.is_none_or(|(_, tip)| {
                    g.line_of.get(&tip).is_some_and(|l| g.below(l, &rival_prev))
                })
        };
        let orderers: Vec<usize> = (0..self.actors.len())
            .filter(|x| fits(self, *x) && self.actors[*x].role.may(Need::Order, b"charter"))
            .collect();
        let Some(a) = self.pick(&orderers) else {
            return;
        };
        let ctx: Vec<Digest> = [rival_prev]
            .into_iter()
            .filter(|c| *c != self.gid)
            .collect();
        let heads = self.heads(a, &ctx);
        let ch = self.charters[&rival_prev].clone();
        let mut pins = kernel::cbor::Map::new();
        for c in ch.commons() {
            let pin = self
                .chain(&heads, &c)
                .map_or(self.gid, |(chain, _)| chain[chain.len() - 1]);
            pins.insert(raw(&c), pin.value());
        }
        let body = fields([
            (0, rival_prev.value()),
            (1, list(Vec::new())),
            (2, ch.manifest().root(Root::Full).value()),
            (3, Value::Null),
            (4, Value::Map(pins)),
        ]);
        let Ok(rival) = self.sign(a, "charter", body, &ctx) else {
            return;
        };
        self.forked = true;
        self.feature("a fork of the charter");
        self.charters.insert(
            rival,
            Ch {
                prev: Some(rival_prev),
                height: ch.height + 1,
                entries: ch.entries.clone(),
                last_change: ch.last_change,
            },
        );
        self.actors[a].stranded = Some((rival, None, None));
        let fooled: Vec<usize> = (0..self.actors.len()).filter(|x| fits(self, *x)).collect();
        for _ in 0..2 {
            let Some(x) = self.pick(&fooled) else {
                break;
            };
            if self.actors[x].stranded.is_some() {
                continue;
            }
            let saved = (self.actors[x].tip, self.actors[x].before_tip);
            let body = fields([(0, int(self.rng.below(100) as i64))]);
            if self.sign(x, "note", body, &[rival]).is_ok() {
                self.actors[x].stranded = Some((rival, saved.0, saved.1));
                self.feature("a member fooled onto a rival line");
            }
        }
        // One event that reaches both lines isn't one.
        let able: Vec<usize> = (0..self.actors.len()).filter(|x| self.usable(*x)).collect();
        if let Some(x) = self.pick(&able) {
            let body = fields([(0, int(1))]);
            let main = self.main;
            if self.sign(x, "note", body, &[main, rival]).is_err() {
                self.feature("an event reaching two lines");
            }
        }
    }

    fn stranded(&mut self) {
        let lost: Vec<usize> = (0..self.actors.len())
            .filter(|x| self.actors[*x].stranded.is_some() && self.actors[*x].live)
            .collect();
        let Some(x) = self.pick(&lost) else {
            return;
        };
        let Some((rival, tip, before)) = self.actors[x].stranded else {
            return;
        };
        if self.chance(50) {
            let body = fields([(0, int(self.rng.below(100) as i64))]);
            let _ = self.sign(x, "note", body, &[rival]);
            return;
        }
        // Rejoins from its last event on the true line: a branch.
        self.actors[x].tip = tip;
        self.actors[x].before_tip = before;
        self.actors[x].stranded = None;
        let ctx = self.context(x, &[], true);
        let body = fields([(0, int(2))]);
        if self.sign(x, "note", body, &ctx).is_ok() {
            self.feature("a member rejoined from the true line");
        }
    }

    fn garbage(&mut self) {
        let able: Vec<usize> = (0..self.actors.len()).filter(|x| self.usable(*x)).collect();
        let Some(a) = self.pick(&able) else {
            return;
        };
        let what = self.rng.below(11);
        match what {
            0 => {
                let n = self.rng.below(80);
                let bytes: Vec<u8> = (0..n).map(|_| self.rng.below(256) as u8).collect();
                let _ = self.offer(bytes);
                self.feature("garbage: random bytes");
            }
            1 => {
                if self.wires.is_empty() {
                    return;
                }
                let wire = self.wires[self.rng.below(self.wires.len())].clone();
                let cut = self.rng.below(wire.len().max(1));
                let _ = self.offer(wire[..cut].to_vec());
                self.feature("garbage: truncated");
            }
            2 => {
                let recent: Vec<Digest> = self.recent.iter().rev().take(20).copied().collect();
                let Some(id) = self.pick(&recent) else {
                    return;
                };
                let found = self.wires.iter().rev().find_map(|w| {
                    let (bytes, sig) = Event::open(w)?;
                    (Event::read(&bytes)?.id == id).then_some((bytes, sig))
                });
                if let Some((bytes, mut sig)) = found {
                    sig[3] ^= 1;
                    let _ = self.offer(Event::seal(&bytes, &sig));
                    self.feature("garbage: a known event with a bad signature");
                }
            }
            3..6 => {
                self.time += 1;
                let ctx = self.context(a, &[], true);
                let mut draft = self.draft(a, "note", fields([(0, int(5))]), &ctx, false);
                let body = list(vec![int(0), fields([(0, int(5))])]);
                let ledger = match what {
                    3 => junk("other ledger", 0),
                    _ => self.gid,
                };
                if what == 4 {
                    draft.seq += 2;
                }
                if what == 5 {
                    draft.under = self.proposals.last().map_or(junk("grant", 0), |p| p.id);
                }
                let bytes = event_bytes(&draft, ledger, body);
                let id = Digest::of(kernel::id::EVENT, &bytes);
                let wire = Event::seal(&bytes, &Signer::new(self.actors[a].key).sign(&bytes));
                if self.offer(wire).is_err() {
                    self.nonevents.push(id);
                    self.feature(match what {
                        3 => "garbage: another ledger",
                        4 => "garbage: a gap in a chain",
                        _ => "garbage: under what isn't a grant",
                    });
                }
            }
            6 => {
                let Some(bad) = self.pick(&self.nonevents.clone()) else {
                    return;
                };
                let ctx = self.context(a, &[], true);
                let mut seen = ctx;
                seen.push(bad);
                if self.sign(a, "note", fields([(0, int(6))]), &seen).is_err() {
                    self.feature("garbage: citing what isn't an event");
                }
            }
            7 => {
                let ctx = self.context(a, &[], true);
                let n = self.rng.below(9) as i64;
                if self.sign(a, "note", fields([(0, int(n))]), &ctx).is_ok() {
                    self.feature("an event of an unknown kind");
                }
            }
            8 => {
                self.time += 1;
                let ctx = self.context(a, &[], true);
                let draft = self.draft(a, "attachment", Value::Null, &ctx, false);
                let body = list(vec![int(1), junk("attached", self.rng.word()).value()]);
                let bytes = event_bytes(&draft, self.gid, body);
                let wire = Event::seal(&bytes, &Signer::new(self.actors[a].key).sign(&bytes));
                if let Ok(id) = self.offer(wire) {
                    let actor = &mut self.actors[a];
                    actor.before_tip = draft.prev;
                    actor.tip = Some((draft.seq as u64, id));
                    actor.events.push(id);
                    self.feature("an event of an unknown kind, by digest");
                }
            }
            _ => {
                let Some(p) = self.pending(None) else {
                    return;
                };
                let ctx = self.context(a, &[p.id], true);
                let body = fields([
                    (0, b("approve")),
                    (1, list(vec![int(0), p.id.value()])),
                    (2, why()),
                    (3, int(1)),
                ]);
                if self.sign(a, "ruling", body, &ctx).is_err() {
                    self.feature("garbage: a known kind with a key it doesn't have");
                }
            }
        }
    }
}
