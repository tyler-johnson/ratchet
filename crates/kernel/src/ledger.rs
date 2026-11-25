//! The set of events, and their reach (§3).

use crate::event::{self, Body, Event, Share, Target};
use crate::genesis::Genesis;
use crate::id::{Digest, EVENT};
use crate::key::PublicKey;
use crate::scope::{self, Cap, Need, Region};
use std::collections::{BTreeMap, BTreeSet};

/// A path from a seat may hold this many shares.
pub const MAX_PATH: usize = 16;

/// Why bytes weren't admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// These aren't known here. With them, it may be an event.
    Missing(Vec<Digest>),
    /// It isn't an event, and nothing that comes later can make it one.
    NotAnEvent(Why),
}

/// Why bytes can never be an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The bytes aren't the one encoding of an event.
    Bytes,
    /// It is in another ledger.
    Ledger,
    /// What it is done under isn't a grant.
    Grant,
    /// Its chain is broken: a gap, a wrong start, or another grant's chain.
    Chain,
    /// The grant's key didn't sign it.
    Signature,
}

/// A grant: a seat, or a share.
#[derive(Clone, Debug)]
pub(crate) struct Grant {
    pub(crate) key: PublicKey,
    caps: Vec<Cap>,
    may_share: bool,
    max_events: Option<u64>,
    /// The seat and then each share down to this one.
    pub(crate) path: Vec<Digest>,
    /// Whether every grant on the path was made within the one above it. Fixed forever.
    sound: bool,
}

/// An event with what is fixed about it when it is admitted.
#[derive(Clone, Debug)]
pub(crate) struct Record {
    pub(crate) event: Event,
    /// Whether the grant, as granted, covers it.
    pub(crate) covered: bool,
    pub(crate) refs: Vec<usize>,
    pub(crate) prev: Option<usize>,
}

/// Every event held, and nothing that isn't one. Events are admitted only after all they refer to, so any
/// reach is complete.
#[derive(Clone, Debug)]
pub struct Ledger {
    genesis: Genesis,
    pub(crate) records: Vec<Record>,
    index: BTreeMap<Digest, usize>,
    pub(crate) grants: BTreeMap<Digest, Grant>,
}

/// A set of events closed under what they refer to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach(pub(crate) BTreeSet<usize>);

impl Reach {
    /// How many events it holds.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Ledger {
    /// An empty ledger.
    pub fn new(genesis: Genesis) -> Self {
        let grants = genesis
            .seats
            .iter()
            .map(|(id, seat)| {
                let grant = Grant {
                    key: seat.key,
                    caps: seat.caps.clone(),
                    may_share: seat.may_share,
                    max_events: None,
                    path: vec![*id],
                    sound: true,
                };
                (*id, grant)
            })
            .collect();
        Ledger {
            genesis,
            records: Vec::new(),
            index: BTreeMap::new(),
            grants,
        }
    }

    /// The genesis it starts from.
    pub fn genesis(&self) -> &Genesis {
        &self.genesis
    }

    /// The event with an id.
    pub fn event(&self, id: &Digest) -> Option<&Event> {
        self.position(id)
            .and_then(|at| self.records.get(at))
            .map(|record| &record.event)
    }

    /// How many events it holds.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub(crate) fn position(&self, id: &Digest) -> Option<usize> {
        self.index.get(id).copied()
    }

    /// Admits an event from the wire. Admitting one twice changes nothing.
    ///
    /// Whether bytes are an event depends only on them and on what they refer to, never on what else is
    /// held or when they came.
    pub fn admit(&mut self, wire: &[u8]) -> Result<Digest, Refused> {
        let never = |why| Err(Refused::NotAnEvent(why));
        let Some((bytes, signature)) = Event::open(wire) else {
            return never(Why::Bytes);
        };
        let Some(event) = Event::read(&bytes) else {
            return never(Why::Bytes);
        };
        if event.ledger != self.genesis.id {
            return never(Why::Ledger);
        }
        let refs = event.refs();
        let known =
            |id: &Digest| self.index.contains_key(id) || self.genesis.seats.contains_key(id);
        let missing: Vec<Digest> = refs.iter().filter(|id| !known(id)).copied().collect();
        if !missing.is_empty() {
            return Err(Refused::Missing(missing));
        }
        let Some(grant) = self.grants.get(&event.under) else {
            return never(Why::Grant);
        };
        let prev = event.prev.and_then(|id| self.position(&id));
        if !self.follows(&event, prev) {
            return never(Why::Chain);
        }
        if !grant.key.verify(EVENT, &bytes, &signature) {
            return never(Why::Signature);
        }
        let id = event.id;
        if self.index.contains_key(&id) {
            return Ok(id);
        }
        let covered = self.covers(grant, &event);
        let shared = match &event.body {
            Body::Share(share) => Some(made(grant, id, share, covered)),
            _ => None,
        };
        let refs = refs.iter().filter_map(|id| self.position(id)).collect();
        self.grants.extend(shared.map(|grant| (id, grant)));
        self.index.insert(id, self.records.len());
        self.records.push(Record {
            event,
            covered,
            refs,
            prev,
        });
        Ok(id)
    }

    /// Whether an event is next after the one it names in its own chain, or starts it.
    fn follows(&self, event: &Event, prev: Option<usize>) -> bool {
        match prev.and_then(|at| self.records.get(at)) {
            Some(prev) => {
                let next = prev.event.seq.checked_add(1) == Some(event.seq);
                next && prev.event.under == event.under
            }
            // All it names is known, so a `prev` that isn't an event is a seat.
            None => event.prev.is_none() && event.seq == 0,
        }
    }

    fn covers(&self, grant: &Grant, event: &Event) -> bool {
        if !grant.sound || grant.max_events.is_some_and(|max| event.seq >= max) {
            return false;
        }
        match &event.body {
            Body::Share(share) => {
                let may = grant.may_share && grant.max_events.is_none();
                let fits = grant.path.len() <= MAX_PATH && share.judgeable();
                may && fits && scope::all_inside(&share.caps, &grant.caps)
            }
            Body::Unshare(unshare) => self.above(&event.under, &unshare.share),
            Body::Unknown(_) | Body::UnknownDigest(_) => false,
            Body::Proposal { .. } | Body::Ruling { .. } => self.needs(event).is_some_and(|needs| {
                let wanted: Vec<Cap> = needs.into_iter().map(Cap::from).collect();
                scope::all_inside(&wanted, &grant.caps)
            }),
        }
    }

    /// What a proposal or a ruling needs. `None` if that can't be said.
    fn needs(&self, event: &Event) -> Option<Vec<Need>> {
        let (action, regions) = match &event.body {
            Body::Proposal {
                commons, change, ..
            } => (b"propose".to_vec(), event::changed(commons, change)),
            Body::Ruling { action, target, .. } => (
                [b"rule/", action.as_slice()].concat(),
                self.regions(target)?,
            ),
            _ => return None,
        };
        let need = |region| Need {
            action: action.clone(),
            region,
        };
        Some(regions.into_iter().map(need).collect())
    }

    fn regions(&self, target: &Target) -> Option<Vec<Region>> {
        match target {
            Target::Region(region) => Some(vec![region.clone()]),
            Target::Event(id) => match &self.event(id)?.body {
                Body::Proposal {
                    commons, change, ..
                } => Some(event::changed(commons, change)),
                _ => None,
            },
        }
    }

    /// Whether a grant is above a share, on the share's own path.
    fn above(&self, grant: &Digest, share: &Digest) -> bool {
        self.grants.get(share).is_some_and(|share| {
            let above = share.path.split_last().map_or(&[][..], |(_, above)| above);
            share.sound && above.contains(grant)
        })
    }

    /// Everything these events refer to, directly or through others, and themselves. `None` if one isn't
    /// held.
    pub fn reach(&self, heads: &[Digest]) -> Option<Reach> {
        let start: Option<Vec<usize>> = heads.iter().map(|id| self.position(id)).collect();
        Some(Reach(self.closure(start?)))
    }

    /// The reach of everything held.
    pub fn everything(&self) -> Reach {
        Reach((0..self.records.len()).collect())
    }

    pub(crate) fn closure(&self, mut waiting: Vec<usize>) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        while let Some(at) = waiting.pop() {
            if found.insert(at)
                && let Some(record) = self.records.get(at)
            {
                waiting.extend(&record.refs);
            }
        }
        found
    }
}

/// The grant a share makes.
fn made(parent: &Grant, id: Digest, share: &Share, sound: bool) -> Grant {
    let mut path = parent.path.clone();
    // An unsound share never becomes sound, so its path isn't needed, and paths stay short.
    if sound {
        path.push(id);
    }
    Grant {
        key: share.key,
        caps: share.caps.clone(),
        may_share: share.may_share,
        max_events: share.max_events(),
        path,
        sound,
    }
}
