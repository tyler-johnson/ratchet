//! Events and their bodies (§3, §6).
//!
//! Reading is all or nothing: whatever isn't exactly an event of a known shape isn't one.

use crate::cbor::{self, Map, Value};
use crate::charter::{self, CHARTER};
use crate::id::{BLOCK, Digest, ENTRY, EVENT};
use crate::key::{PublicKey, Signature};
use crate::manifest::Root;
use crate::rule::{self, Obligation, SET_ASIDE, WAIVE};
use crate::scope::{Cap, Range, Region};
use crate::shape;
use std::collections::{BTreeMap, BTreeSet};

/// The wire's number for an event.
pub const WIRE_EVENT: i64 = 1;
/// How many events `seen` may list.
pub const MAX_SEEN: usize = 64;
/// How long a name may be.
pub const MAX_NAME: usize = 1024;
/// How long an inline body may be, encoded.
pub const MAX_BODY: usize = 64 * 1024;

/// A signed entry in a grant's chain.
#[derive(Clone, Debug)]
pub struct Event {
    /// The digest of the bytes signed.
    pub id: Digest,
    /// Which ledger it is in.
    pub ledger: Digest,
    /// Its kind, as text.
    pub kind: String,
    /// The grant it is done under, which names the key.
    pub under: Digest,
    /// Its place in that grant's chain.
    pub seq: u64,
    /// The event before it in that chain.
    pub prev: Option<Digest>,
    /// Events known from others.
    pub seen: Vec<Digest>,
    /// What it says.
    pub body: Body,
}

/// What an event says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// A grant under a grant.
    Share(Share),
    /// The end of a share.
    Unshare(Unshare),
    /// A change to a commons.
    Proposal(Proposal),
    /// A granted power, used.
    Ruling {
        /// Which power.
        action: Vec<u8>,
        /// On what.
        target: Target,
        /// Why, by digest.
        reason: Digest,
    },
    /// A new charter.
    Charter(CharterBlock),
    /// A report that another commons moved.
    Block(Report),
    /// An obligation added by a key: on one proposal, or standing.
    Obligation {
        /// The proposal it binds, or none if it is standing.
        proposal: Option<Digest>,
        /// Its definition.
        obligation: Obligation,
    },
    /// What a key found, toward an obligation.
    Evidence(Evidence),
    /// A sponsorship path to a seat's voice, by the seat's id.
    Vouch(Digest),
    /// What a key says the kernel computes for a proposal in the verdict's own reach.
    Verdict(Verdict),
    /// A kind this kernel doesn't know. Kept, and has no effect.
    Unknown(Value),
    /// The same, given by digest.
    UnknownDigest(Digest),
}

/// A change to a commons, offered for decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    /// Which commons.
    pub commons: Vec<u8>,
    /// The root it starts from.
    pub base: Digest,
    /// What it changes, by name.
    pub change: Vec<Change>,
    /// For the charter, the content of each entry it sets, in order.
    pub contents: Vec<Vec<u8>>,
    /// Obligations it binds itself to.
    pub obligations: Vec<Obligation>,
}

/// What evidence found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It holds.
    Pass,
    /// It doesn't.
    Fail,
    /// It couldn't be told. On the record, and changes nothing.
    Unable,
}

/// Evidence toward an obligation (§8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    /// The obligation's id.
    pub obligation: Digest,
    /// What it found.
    pub outcome: Outcome,
    /// Its kind. Opaque.
    pub kind: Vec<u8>,
    /// The version it was made on.
    pub at: At,
    /// What it read.
    pub slices: Vec<Slice>,
    /// Whether it read something no commons holds.
    pub unpinned: bool,
    /// Its details, by digest.
    pub detail: Option<Digest>,
}

/// The version evidence was made on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    /// The proposal, or none for a block.
    pub proposal: Option<Digest>,
    /// A valid block event, a charter block, or the ledger's id for genesis.
    pub base: Digest,
    /// A block of each other commons it read.
    pub heads: BTreeMap<Vec<u8>, Digest>,
    /// Without a proposal, the commons of the base.
    pub commons: Option<Vec<u8>>,
}

/// A part of a manifest that evidence read, and its root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    /// The commons whose current version it is of, or none for the proposed version.
    pub of: Option<Vec<u8>>,
    /// The names.
    pub names: Range,
    /// Whether digests were read, or only names.
    pub view: Root,
    /// The root of the manifest restricted to the names, in that view.
    pub root: Digest,
}

/// A verdict (verdicts §2): the judged decision of a proposal with its change put onto a block, and the
/// rule and kernel version in force, in the verdict's own reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// What it judges.
    pub proposal: Digest,
    /// The block it puts the change onto. For the charter, the charter block that last changed an
    /// entry, or the ledger's id, and a reference; otherwise a block id of the proposal's commons, or the
    /// ledger's id, and not a reference.
    pub at: Digest,
    /// The digest of the `rule/<commons>` entry in force, or none.
    pub rule: Option<Digest>,
    /// The kernel version in force.
    pub kernel: u64,
    /// Whether the judged decision is open.
    pub open: bool,
}

/// A charter block. The event is the block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharterBlock {
    /// The charter block before it, or the ledger's id for genesis.
    pub prev: Digest,
    /// What it changes.
    pub change: Vec<Change>,
    /// The charter's root after it.
    pub root: Digest,
    /// The proposal it carries out.
    pub proposal: Option<Digest>,
    /// A block of every other commons.
    pub pins: BTreeMap<Vec<u8>, Digest>,
}

/// A block on another commons, as one observer reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Which commons.
    pub commons: Vec<u8>,
    /// How many blocks are below it.
    pub height: u64,
    /// The block before it, or the ledger's id for genesis.
    pub prev: Digest,
    /// What it changes.
    pub change: Vec<Change>,
    /// The commons' root after it.
    pub root: Digest,
    /// What an outside system calls it.
    pub outside: Option<Vec<u8>>,
    /// The proposal it carries out.
    pub proposal: Option<Digest>,
}

impl Report {
    /// The block's id. Observers who saw the same thing agree on it.
    pub fn id(&self) -> Digest {
        let outside = self.outside.clone().map_or(Value::Null, Value::Bytes);
        let height = i64::try_from(self.height).map_or(Value::Null, Value::Int);
        let parts = vec![
            Value::Bytes(self.commons.clone()),
            height,
            self.prev.value(),
            self.root.value(),
            outside,
        ];
        Digest::of(BLOCK, &cbor::encode(&Value::Array(parts)))
    }
}

/// One name's change: the digest it had and the digest it gets. `None` is absence.
pub type Change = (Vec<u8>, Option<Digest>, Option<Digest>);

/// What a ruling is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A proposal, and so the names it changes.
    Event(Digest),
    /// A region. Judging doesn't read it.
    Region(Region),
    /// A waiver's: a proposal and an obligation's id.
    Waive(Digest, Digest),
    /// A set-aside's: evidence, or a ruling that is neither a waiver nor a set-aside.
    Aside(Digest),
}

/// A grant of some of what its maker holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    /// The key that gets it.
    pub key: PublicKey,
    /// What it may do.
    pub caps: Vec<Cap>,
    /// Whether it may be shared again.
    pub may_share: bool,
    /// What ends it.
    pub endings: Vec<Ending>,
    /// The obligations every proposal made under it, or under a share below it, carries where they touch
    /// its change, under kernel version 3 (formats §4, judging §2). None standing.
    pub obligations: Vec<Obligation>,
}

/// What ends a share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The block that reaches a height on a commons.
    AtBlock(Vec<u8>, u64),
    /// A number of events on its chain.
    MaxEvents(u64),
}

impl Share {
    /// The fewest events any of its endings allows.
    pub fn max_events(&self) -> Option<u64> {
        self.endings
            .iter()
            .filter_map(|ending| match ending {
                Ending::MaxEvents(n) => Some(*n),
                _ => None,
            })
            .min()
    }

    /// The blocks that end it.
    pub fn at_blocks(&self) -> Vec<(Vec<u8>, u64)> {
        let at = |ending: &Ending| match ending {
            Ending::AtBlock(commons, height) => Some((commons.clone(), *height)),
            Ending::MaxEvents(_) => None,
        };
        self.endings.iter().filter_map(at).collect()
    }
}

/// The end of a share, naming what still stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unshare {
    /// The share that ends.
    pub share: Digest,
    /// The last event that stands on each chain, for the share and anything under it.
    pub honor: BTreeMap<Digest, Digest>,
}

impl Body {
    /// Every event or grant the body names.
    pub fn names(&self) -> Vec<Digest> {
        let pairs = |honor: &BTreeMap<Digest, Digest>| -> Vec<Digest> {
            honor
                .iter()
                .flat_map(|(grant, event)| [*grant, *event])
                .collect()
        };
        match self {
            Body::Unshare(unshare) => [vec![unshare.share], pairs(&unshare.honor)].concat(),
            Body::Ruling { target, .. } => match target {
                Target::Event(event) | Target::Aside(event) | Target::Waive(event, _) => {
                    vec![*event]
                }
                Target::Region(_) => Vec::new(),
            },
            Body::Proposal(proposal) => charter::endings(proposal)
                .iter()
                .flat_map(|(_, ended)| pairs(&ended.honor))
                .collect(),
            Body::Charter(block) => [Some(block.prev), block.proposal]
                .into_iter()
                .flatten()
                .collect(),
            Body::Block(report) => report.proposal.into_iter().collect(),
            Body::Obligation { proposal, .. } => proposal.iter().copied().collect(),
            Body::Evidence(evidence) => {
                let at = &evidence.at;
                let mut out: Vec<Digest> = at.proposal.iter().copied().collect();
                out.push(at.base);
                out.extend(at.heads.values().copied());
                out
            }
            Body::Vouch(seat) => vec![*seat],
            // Its `at` is a reference only for a charter proposal, which the ledger tells.
            Body::Verdict(verdict) => vec![verdict.proposal],
            _ => Vec::new(),
        }
    }
}

impl Event {
    /// Splits `[type-number, body, signature]`.
    pub fn open(wire: &[u8]) -> Option<(Vec<u8>, Signature)> {
        let [number, body, signature] = shape::tuple(cbor::decode(wire).ok()?)?;
        let signature = shape::bytes(signature)?.try_into().ok()?;
        (shape::int(number)? == WIRE_EVENT).then_some((shape::bytes(body)?, signature))
    }

    /// Wraps signed bytes for the wire.
    pub fn seal(body: &[u8], signature: &Signature) -> Vec<u8> {
        cbor::encode(&Value::Array(vec![
            Value::Int(WIRE_EVENT),
            Value::Bytes(body.to_vec()),
            Value::Bytes(signature.to_vec()),
        ]))
    }

    /// Reads the bytes that were signed.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut map = shape::map(cbor::decode(bytes).ok()?)?;
        let ledger = shape::digest(map.take(0)?)?;
        let kind = shape::text(map.take(1)?)?;
        let under = shape::digest(map.take(2)?)?;
        let seq = shape::natural(map.take(3)?)?;
        let prev = shape::or_null(map.take(4)?, shape::digest)?;
        let seen = shape::list(map.take(5)?, shape::digest)?;
        let body = read_body(&kind, map.take(6)?)?;
        // Never read by the kernel, beyond being a number.
        let _claimed_time = shape::optional(map.take(7), shape::int)?;
        let fits = seen.len() <= MAX_SEEN && shape::rising(&seen);
        (map.is_empty() && fits).then(|| Event {
            id: Digest::of(EVENT, bytes),
            ledger,
            kind,
            under,
            seq,
            prev,
            seen,
            body,
        })
    }

    /// Every event and grant it refers to directly. Seats are grants too, and aren't events.
    pub fn refs(&self) -> BTreeSet<Digest> {
        let mut refs: BTreeSet<Digest> = self.body.names().into_iter().collect();
        refs.extend(self.seen.iter().copied());
        refs.extend(self.prev);
        refs.insert(self.under);
        refs
    }
}

fn read_body(kind: &str, value: Value) -> Option<Body> {
    let [form, content] = shape::tuple(value)?;
    let content = match shape::int(form)? {
        0 if cbor::encode(&content).len() <= MAX_BODY => content,
        // Only a kind the kernel doesn't know may be a digest.
        1 if !is_known(kind) => return shape::digest(content).map(Body::UnknownDigest),
        _ => return None,
    };
    if !is_known(kind) {
        return Some(Body::Unknown(content));
    }
    let mut map = shape::map(content)?;
    let body = match kind {
        "share" => Body::Share(read_share(&mut map)?),
        "unshare" => Body::Unshare(read_unshare(&mut map)?),
        "proposal" => Body::Proposal(read_proposal(&mut map)?),
        "charter" => Body::Charter(CharterBlock {
            prev: shape::digest(map.take(0)?)?,
            change: read_changes(map.take(1)?)?,
            root: shape::digest(map.take(2)?)?,
            proposal: shape::or_null(map.take(3)?, shape::digest)?,
            pins: read_pins(map.take(4)?)?,
        }),
        "block" => Body::Block(Report {
            commons: shape::bytes(map.take(0)?).filter(|commons| commons != CHARTER)?,
            height: shape::natural(map.take(1)?)?,
            prev: shape::digest(map.take(2)?)?,
            change: read_changes(map.take(3)?).filter(|change| !change.is_empty())?,
            root: shape::digest(map.take(4)?)?,
            outside: shape::or_null(map.take(5)?, shape::bytes)?,
            proposal: shape::or_null(map.take(6)?, shape::digest)?,
        }),
        "ruling" => {
            let action = shape::bytes(map.take(0)?)?;
            Body::Ruling {
                target: read_target(&action, map.take(1)?)?,
                action,
                reason: shape::digest(map.take(2)?)?,
            }
        }
        "obligation" => {
            let proposal = shape::or_null(map.take(0)?, shape::digest)?;
            let obligation = Obligation::read(map.take(1)?)?;
            // Nothing a key adds binds the charter. It names a proposal if and only if it isn't standing.
            let fits =
                obligation.region.commons != CHARTER && proposal.is_none() == obligation.standing;
            if !fits {
                return None;
            }
            Body::Obligation {
                proposal,
                obligation,
            }
        }
        "evidence" => Body::Evidence(read_evidence(&mut map)?),
        "vouch" => Body::Vouch(shape::digest(map.take(0)?)?),
        "verdict" => Body::Verdict(Verdict {
            proposal: shape::digest(map.take(0)?)?,
            at: shape::digest(map.take(1)?)?,
            rule: shape::or_null(map.take(2)?, shape::digest)?,
            kernel: shape::natural(map.take(3)?)?,
            open: match shape::int(map.take(4)?)? {
                0 => true,
                1 => false,
                _ => return None,
            },
        }),
        _ => return None,
    };
    map.is_empty().then_some(body)
}

fn is_known(kind: &str) -> bool {
    matches!(
        kind,
        "share"
            | "unshare"
            | "proposal"
            | "ruling"
            | "charter"
            | "block"
            | "obligation"
            | "evidence"
            | "vouch"
            | "verdict"
    )
}

fn read_share(map: &mut Map) -> Option<Share> {
    Some(Share {
        key: shape::key(map.take(0)?)?,
        caps: shape::caps(map.take(1)?)?,
        may_share: shape::boolean(map.take(2)?)?,
        endings: shape::optional(map.take(3), |value| {
            shape::list(value, read_ending).filter(|endings| !endings.is_empty())
        })?
        .unwrap_or_default(),
        // A share's obligations are per proposal, never standing (P284).
        obligations: shape::optional(map.take(4), |value| {
            shape::list(value, Obligation::read)
                .filter(|list| !list.is_empty() && list.iter().all(|d| !d.standing))
        })?
        .unwrap_or_default(),
    })
}

fn read_ending(value: Value) -> Option<Ending> {
    let mut parts = shape::array(value)?.into_iter();
    let ending = match shape::int(parts.next()?)? {
        0 => {
            let commons = shape::bytes(parts.next()?)?;
            Ending::AtBlock(commons, shape::natural(parts.next()?).filter(|n| *n > 0)?)
        }
        1 => Ending::MaxEvents(shape::natural(parts.next()?).filter(|n| *n > 0)?),
        _ => return None,
    };
    parts.next().is_none().then_some(ending)
}

fn read_unshare(map: &mut Map) -> Option<Unshare> {
    Some(Unshare {
        share: shape::digest(map.take(0)?)?,
        honor: read_honor(map.take(1)?)?,
    })
}

/// A map from chains to the last event honored on each.
pub(crate) fn read_honor(value: Value) -> Option<BTreeMap<Digest, Digest>> {
    let pair = |(grant, event)| Some((shape::digest(grant)?, shape::digest(event)?));
    shape::map(value)?.into_entries().map(pair).collect()
}

fn read_proposal(map: &mut Map) -> Option<Proposal> {
    let commons = shape::bytes(map.take(0)?)?;
    let base = shape::digest(map.take(1)?)?;
    let change = read_changes(map.take(2)?).filter(|change| !change.is_empty())?;
    let contents = shape::optional(map.take(3), |value| shape::list(value, shape::bytes))?;
    let obligations = shape::optional(map.take(4), |value| {
        shape::list(value, Obligation::read).filter(|list| !list.is_empty())
    })?
    .unwrap_or_default();
    // The charter's proposals carry what they set, and no others do.
    let set: Option<Vec<Digest>> =
        (commons == CHARTER).then(|| change.iter().filter_map(|(_, _, to)| *to).collect());
    let digests = |contents: &Vec<Vec<u8>>| -> Vec<Digest> {
        contents
            .iter()
            .map(|content| Digest::of(ENTRY, content))
            .collect()
    };
    (contents.as_ref().map(digests) == set).then(|| Proposal {
        commons,
        base,
        change,
        contents: contents.unwrap_or_default(),
        obligations,
    })
}

fn read_evidence(map: &mut Map) -> Option<Evidence> {
    let obligation = shape::digest(map.take(0)?)?;
    let outcome = match shape::int(map.take(1)?)? {
        0 => Outcome::Pass,
        1 => Outcome::Fail,
        2 => Outcome::Unable,
        _ => return None,
    };
    let kind = shape::bytes(map.take(2)?)?;
    let at = read_at(map.take(3)?)?;
    let slices = shape::list(map.take(4)?, read_slice)?;
    let unpinned = shape::optional(map.take(5), |v| shape::boolean(v).filter(|b| *b))?.is_some();
    let detail = shape::optional(map.take(6), shape::digest)?;
    Some(Evidence {
        obligation,
        outcome,
        kind,
        at,
        slices,
        unpinned,
        detail,
    })
}

fn read_at(value: Value) -> Option<At> {
    let mut map = shape::map(value)?;
    let proposal = shape::or_null(map.take(0)?, shape::digest)?;
    let base = shape::digest(map.take(1)?)?;
    let heads = shape::optional(map.take(2), |value| {
        let pair = |(commons, block)| Some((shape::bytes(commons)?, shape::digest(block)?));
        let heads: BTreeMap<Vec<u8>, Digest> = shape::map(value)?
            .into_entries()
            .map(pair)
            .collect::<Option<_>>()?;
        (!heads.is_empty()).then_some(heads)
    })?
    .unwrap_or_default();
    let commons = shape::optional(map.take(3), shape::bytes)?;
    // Without a proposal, the commons is required; with one, it is the proposal's, and left out.
    let fits = proposal.is_none() == commons.is_some()
        && commons.as_ref().is_none_or(|c| !heads.contains_key(c));
    (map.is_empty() && fits).then_some(At {
        proposal,
        base,
        heads,
        commons,
    })
}

fn read_slice(value: Value) -> Option<Slice> {
    let [of, from, to, view, root] = shape::tuple(value)?;
    Some(Slice {
        of: shape::or_null(of, shape::bytes)?,
        names: shape::range(from, to)?,
        view: rule::read_view(view)?,
        root: shape::digest(root)?,
    })
}

fn read_changes(value: Value) -> Option<Vec<Change>> {
    let change = shape::list(value, read_change)?;
    let names: Vec<&[u8]> = change.iter().map(|(name, ..)| name.as_slice()).collect();
    shape::rising(&names).then_some(change)
}

fn read_pins(value: Value) -> Option<BTreeMap<Vec<u8>, Digest>> {
    let pin = |(commons, block)| Some((shape::bytes(commons)?, shape::digest(block)?));
    shape::map(value)?.into_entries().map(pin).collect()
}

fn read_change(value: Value) -> Option<Change> {
    let [name, from, to] = shape::tuple(value)?;
    let from = shape::or_null(from, shape::digest)?;
    let to = shape::or_null(to, shape::digest)?;
    let name = shape::bytes(name).filter(|name| name.len() <= MAX_NAME)?;
    (from != to).then_some((name, from, to))
}

/// A ruling's target, which must pair with its action: a waiver takes a proposal and an obligation, a
/// set-aside an event, and every other action a proposal or a region.
fn read_target(action: &[u8], value: Value) -> Option<Target> {
    let mut parts = shape::array(value)?.into_iter();
    let form = shape::int(parts.next()?)?;
    let wanted = if action == WAIVE {
        2
    } else if action == SET_ASIDE {
        3
    } else {
        form.min(1)
    };
    if form != wanted {
        return None;
    }
    let target = match form {
        0 => Target::Event(shape::digest(parts.next()?)?),
        1 => Target::Region(Region {
            commons: shape::bytes(parts.next()?)?,
            names: shape::range(parts.next()?, parts.next()?)?,
        }),
        2 => Target::Waive(shape::digest(parts.next()?)?, shape::digest(parts.next()?)?),
        3 => Target::Aside(shape::digest(parts.next()?)?),
        _ => return None,
    };
    parts.next().is_none().then_some(target)
}

/// The regions a proposal concerns: each name it changes.
pub(crate) fn changed(commons: &[u8], change: &[Change]) -> Vec<Region> {
    change
        .iter()
        .map(|(name, ..)| Region {
            commons: commons.to_vec(),
            names: Range::only(name),
        })
        .collect()
}
