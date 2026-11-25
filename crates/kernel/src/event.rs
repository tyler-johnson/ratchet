//! Events and their bodies (§3, §6).

use crate::cbor::{self, Map, Value};
use crate::id::{Digest, EVENT};
use crate::key::{PublicKey, Signature};
use crate::scope::{Cap, Range, Region};
use crate::shape;
use std::collections::{BTreeMap, BTreeSet};

/// The wire's number for an event.
pub const WIRE_EVENT: i64 = 1;
/// How many events `seen` may list.
pub const MAX_SEEN: usize = 64;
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
    Proposal {
        /// Which commons.
        commons: Vec<u8>,
        /// The root it starts from.
        base: Digest,
        /// What it changes, by name.
        change: Vec<Change>,
    },
    /// A granted power, used.
    Ruling {
        /// Which power.
        action: Vec<u8>,
        /// On what.
        target: Target,
        /// Why, by digest.
        reason: Digest,
    },
    /// A kind this kernel doesn't know. Kept, and has no effect.
    Unknown(Value),
    /// The same, given by digest.
    UnknownDigest(Digest),
}

/// One name's change: the digest it had and the digest it gets. `None` is absence.
pub type Change = (Vec<u8>, Option<Digest>, Option<Digest>);

/// What a ruling is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// An event, and so the region it concerns.
    Event(Digest),
    /// A region.
    Region(Region),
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
}

/// What ends a share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The block that reaches a height on a commons.
    AtBlock(Vec<u8>, u64),
    /// A time, as the charter attests it.
    AtTime(i64),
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

    /// Whether this kernel can judge every ending. Blocks and time aren't here yet, and what can't be
    /// judged fails closed.
    pub fn judgeable(&self) -> bool {
        self.endings
            .iter()
            .all(|ending| matches!(ending, Ending::MaxEvents(_)))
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
        match self {
            Body::Unshare(u) => {
                let honor = u.honor.iter().flat_map(|(grant, event)| [*grant, *event]);
                std::iter::once(u.share).chain(honor).collect()
            }
            Body::Ruling {
                target: Target::Event(event),
                ..
            } => vec![*event],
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
        "proposal" => {
            let commons = shape::bytes(map.take(0)?)?;
            let base = shape::digest(map.take(1)?)?;
            let change = shape::list(map.take(2)?, read_change)?;
            let names: Vec<&[u8]> = change.iter().map(|(name, ..)| name.as_slice()).collect();
            if names.is_empty() || !shape::rising(&names) {
                return None;
            }
            Body::Proposal {
                commons,
                base,
                change,
            }
        }
        "ruling" => Body::Ruling {
            action: shape::bytes(map.take(0)?)?,
            target: read_target(map.take(1)?)?,
            reason: shape::digest(map.take(2)?)?,
        },
        _ => return None,
    };
    map.is_empty().then_some(body)
}

fn is_known(kind: &str) -> bool {
    matches!(kind, "share" | "unshare" | "proposal" | "ruling")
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
    })
}

fn read_ending(value: Value) -> Option<Ending> {
    let mut parts = shape::array(value)?.into_iter();
    let ending = match shape::int(parts.next()?)? {
        0 => Ending::AtBlock(shape::bytes(parts.next()?)?, shape::natural(parts.next()?)?),
        1 => Ending::AtTime(shape::int(parts.next()?)?),
        2 => Ending::MaxEvents(shape::natural(parts.next()?).filter(|n| *n > 0)?),
        _ => return None,
    };
    parts.next().is_none().then_some(ending)
}

fn read_unshare(map: &mut Map) -> Option<Unshare> {
    let share = shape::digest(map.take(0)?)?;
    let mut honor = BTreeMap::new();
    for (grant, event) in shape::map(map.take(1)?)?.into_entries() {
        honor.insert(shape::digest(grant)?, shape::digest(event)?);
    }
    Some(Unshare { share, honor })
}

fn read_change(value: Value) -> Option<Change> {
    let [name, from, to] = shape::tuple(value)?;
    let from = shape::or_null(from, shape::digest)?;
    let to = shape::or_null(to, shape::digest)?;
    (from != to).then_some((shape::bytes(name)?, from, to))
}

fn read_target(value: Value) -> Option<Target> {
    let mut parts = shape::array(value)?.into_iter();
    let target = match shape::int(parts.next()?)? {
        0 => Target::Event(shape::digest(parts.next()?)?),
        1 => Target::Region(Region {
            commons: shape::bytes(parts.next()?)?,
            names: shape::range(parts.next()?, parts.next()?)?,
        }),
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
