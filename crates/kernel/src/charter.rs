//! Charters: what their entries say, and whether one could be adopted (blocks §3).

use crate::cbor::{self, Map};
use crate::event::{self, Change, Proposal};
use crate::id::{Digest, ENTRY};
use crate::key::PublicKey;
use crate::manifest::Manifest;
use crate::rule::{Obligation, Rule};
use crate::scope::{Cap, Need, Range, Region};
use crate::shape;
use std::collections::{BTreeMap, BTreeSet};

/// The charter's name as a commons.
pub const CHARTER: &[u8] = b"charter";

/// A seat: a voice. What the charter entry that set it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// The key that holds it.
    pub key: PublicKey,
    /// What it may do.
    pub caps: Vec<Cap>,
    /// Whether it may make shares.
    pub may_share: bool,
}

/// The end of a seat whose key was stolen: what still stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// The seat.
    pub seat: Digest,
    /// The last event that stands on each chain.
    pub honor: BTreeMap<Digest, Digest>,
}

/// What an entry under a name the kernel reads says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Seat(Seat),
    Commons,
    Rule(Rule),
    Ended(Ended),
    Root,
    Oblige(Obligation),
    Lifted(Digest),
    Kernel(u64),
    Other,
}

/// Reads an entry. `None` if its name is one the kernel reads, and it doesn't read.
pub(crate) fn read_entry(name: &[u8], content: &[u8]) -> Option<Entry> {
    let value = || cbor::decode(content).ok();
    if name.starts_with(b"seat/") {
        let mut map: Map = shape::map(value()?)?;
        let seat = Seat {
            key: shape::key(map.take(0)?)?,
            caps: shape::caps(map.take(1)?)?,
            may_share: shape::boolean(map.take(2)?)?,
        };
        return map.is_empty().then_some(Entry::Seat(seat));
    }
    if let Some(commons) = name.strip_prefix(b"commons/") {
        let empty = shape::map(value()?)?.is_empty();
        return (empty && commons != CHARTER).then_some(Entry::Commons);
    }
    if name.starts_with(b"rule/") {
        return Rule::read(value()?).map(Entry::Rule);
    }
    if name.starts_with(b"root/") {
        return shape::map(value()?)?.is_empty().then_some(Entry::Root);
    }
    if name.starts_with(b"oblige/") {
        return Obligation::read(value()?).map(Entry::Oblige);
    }
    if let Some(id) = name.strip_prefix(b"lifted/") {
        let id = Digest::from_bytes(id)?;
        return shape::map(value()?)?
            .is_empty()
            .then_some(Entry::Lifted(id));
    }
    // A version; whether genesis lists it is checked where the charter is made.
    if name == b"kernel" {
        return shape::natural(value()?).map(Entry::Kernel);
    }
    if name.starts_with(b"ended/") {
        let mut map: Map = shape::map(value()?)?;
        let ended = Ended {
            seat: shape::digest(map.take(0)?)?,
            honor: event::read_honor(map.take(1)?)?,
        };
        return map.is_empty().then_some(Entry::Ended(ended));
    }
    Some(Entry::Other)
}

/// The `ended/` entries a proposal sets, by name, where they read.
pub(crate) fn endings(proposal: &Proposal) -> Vec<(Vec<u8>, Ended)> {
    let set = proposal.change.iter().filter(|(_, _, to)| to.is_some());
    set.zip(&proposal.contents)
        .filter_map(|((name, ..), content)| {
            let ended = name.strip_prefix(b"ended/")?;
            match read_entry(name, content)? {
                Entry::Ended(entry) => Some((ended.to_vec(), entry)),
                _ => None,
            }
        })
        .collect()
}

/// The charter in force on a line, read only: what its entries say and each live seat's id.
#[derive(Clone, Copy, Debug)]
pub struct InForce<'a> {
    pub(crate) text: &'a Text,
    pub(crate) live: &'a BTreeMap<Vec<u8>, Digest>,
}

impl<'a> InForce<'a> {
    /// Each live seat: its name, its id and what its entry says.
    pub fn seats(&self) -> Vec<(Vec<u8>, Digest, &'a Seat)> {
        self.text
            .seats
            .iter()
            .filter_map(|(name, seat)| Some((name.clone(), *self.live.get(name)?, seat)))
            .collect()
    }

    /// Its rules, by commons.
    pub fn rules(&self) -> &'a BTreeMap<Vec<u8>, Rule> {
        &self.text.rules
    }

    /// Its `oblige/` entries, by name, whole.
    pub fn obligations(&self) -> &'a BTreeMap<Vec<u8>, Obligation> {
        &self.text.obliges
    }

    /// The commons it has, the charter left out.
    pub fn commons(&self) -> &'a BTreeSet<Vec<u8>> {
        &self.text.commons
    }

    /// Names with a `root/` entry.
    pub fn roots(&self) -> &'a BTreeSet<Vec<u8>> {
        &self.text.roots
    }

    /// Its manifest: each entry's name and its content's digest.
    pub fn manifest(&self) -> &'a Manifest {
        &self.text.manifest
    }

    /// Whether it is sealed.
    pub fn sealed(&self) -> bool {
        self.text.sealed
    }
}

/// A charter's text: its entries, as read, and the manifest of their digests.
#[derive(Clone, Debug, Default)]
pub(crate) struct Text {
    pub(crate) manifest: Manifest,
    pub(crate) seats: BTreeMap<Vec<u8>, Seat>,
    pub(crate) commons: BTreeSet<Vec<u8>>,
    pub(crate) rules: BTreeMap<Vec<u8>, Rule>,
    /// Names with a `root/` entry.
    pub(crate) roots: BTreeSet<Vec<u8>>,
    /// `oblige/` entries, by name.
    pub(crate) obliges: BTreeMap<Vec<u8>, Obligation>,
    /// The ids of `lifted/` entries.
    pub(crate) lifted: BTreeSet<Digest>,
    pub(crate) sealed: bool,
    /// The `kernel` entry: the version in force, if it names one.
    pub(crate) kernel: Option<u64>,
}

impl Text {
    /// This text with a change made, given the content of each entry it sets, in order. `None` if it
    /// doesn't apply, or something in it doesn't read.
    pub(crate) fn with(&self, change: &[Change], contents: &[Vec<u8>]) -> Option<Text> {
        let mut text = self.clone();
        text.manifest = self.manifest.apply(change)?;
        let mut contents = contents.iter();
        for (name, _, to) in change {
            let entry = match to {
                None => None,
                Some(digest) => {
                    let content = contents
                        .next()
                        .filter(|c| Digest::of(ENTRY, c) == *digest)?;
                    Some(read_entry(name, content)?)
                }
            };
            text.set(name, entry);
        }
        contents.next().is_none().then_some(text)
    }

    fn set(&mut self, name: &[u8], entry: Option<Entry>) {
        if let Some(seat) = name.strip_prefix(b"seat/") {
            self.seats.remove(seat);
            if let Some(Entry::Seat(entry)) = entry {
                self.seats.insert(seat.to_vec(), entry);
            }
        } else if let Some(commons) = name.strip_prefix(b"commons/") {
            self.commons.remove(commons);
            if entry.is_some() {
                self.commons.insert(commons.to_vec());
            }
        } else if let Some(rule) = name.strip_prefix(b"rule/") {
            self.rules.remove(rule);
            if let Some(Entry::Rule(r)) = entry {
                self.rules.insert(rule.to_vec(), r);
            }
        } else if let Some(root) = name.strip_prefix(b"root/") {
            self.roots.remove(root);
            if entry.is_some() {
                self.roots.insert(root.to_vec());
            }
        } else if name.starts_with(b"oblige/") {
            self.obliges.remove(name);
            if let Some(Entry::Oblige(obligation)) = entry {
                self.obliges.insert(name.to_vec(), obligation);
            }
        } else if let Some(id) = name.strip_prefix(b"lifted/") {
            if let Some(id) = Digest::from_bytes(id) {
                self.lifted.remove(&id);
                if entry.is_some() {
                    self.lifted.insert(id);
                }
            }
        } else if name == b"sealed" {
            self.sealed = entry.is_some();
        } else if name == b"kernel" {
            self.kernel = match entry {
                Some(Entry::Kernel(version)) => Some(version),
                _ => None,
            };
        }
    }

    /// Whether this text could replace another by this change, or start a ledger, as far as its text
    /// alone says. Whether its rule could open something is the other half, and reads the sponsorship
    /// graph: see `adopt`. Every entry the kernel reads has read already, or the text wasn't made.
    /// The version in force under this text, from the versions a ledger may name: its `kernel` entry,
    /// or the first. `None` if the entry names one the list lacks.
    pub(crate) fn version(&self, versions: &[u64]) -> Option<u64> {
        match self.kernel {
            Some(version) => versions.contains(&version).then_some(version),
            None => versions.first().copied(),
        }
    }

    pub(crate) fn can_follow(&self, before: Option<&Text>, change: &[Change]) -> bool {
        self.unfit(before, change).is_none()
    }

    /// Why this text couldn't replace another by this change, or start a ledger, as far as its text alone
    /// says: the first check that fails, in a fixed order, naming the lowest entry where one is named.
    pub(crate) fn unfit(&self, before: Option<&Text>, change: &[Change]) -> Option<Unfit> {
        if before.is_some_and(|before| !before.commons.is_subset(&self.commons)) {
            return Some(Unfit::Commons);
        }
        // A root names a live seat, and an obligation reads only what the charter has.
        if let Some(name) = self
            .roots
            .iter()
            .find(|name| !self.seats.contains_key(*name))
        {
            return Some(Unfit::Root([b"root/", name.as_slice()].concat()));
        }
        let known = |commons: &Vec<u8>| commons == CHARTER || self.commons.contains(commons);
        let reads = |o: &Obligation| !o.reads.iter().all(known);
        if let Some((name, _)) = self.obliges.iter().find(|(_, o)| reads(o)) {
            return Some(Unfit::Reads(name.clone()));
        }
        if before.is_some_and(|before| before.sealed) {
            let ends = change.iter().all(|(name, ..)| name.starts_with(b"ended/"));
            return (!ends).then_some(Unfit::Sealed);
        }
        if self.sealed {
            return None;
        }
        let holding = |action: &[u8]| -> usize {
            let wanted = Cap::from(everywhere(action, CHARTER));
            let holds = |seat: &&Seat| seat.caps.iter().any(|cap| cap.covers(&wanted));
            self.seats.values().filter(holds).count()
        };
        if !self.rules.contains_key(CHARTER) {
            Some(Unfit::Rule)
        } else if holding(b"order") == 0 {
            Some(Unfit::Order)
        } else if holding(b"propose") == 0 {
            Some(Unfit::Propose)
        } else {
            None
        }
    }
}

/// Why a text couldn't follow another, or start a ledger, by its text alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unfit {
    /// It drops a commons.
    Commons,
    /// A `root/` entry, named whole, has no seat.
    Root(Vec<u8>),
    /// An `oblige/` entry, named whole, reads a commons the charter lacks.
    Reads(Vec<u8>),
    /// The text before is sealed, and this change sets more than `ended/` entries.
    Sealed,
    /// No `rule/charter`.
    Rule,
    /// No seat holds `order` on every name of the charter.
    Order,
    /// No seat holds `propose` on every name of the charter.
    Propose,
}

/// An action over every name of a commons.
pub(crate) fn everywhere(action: &[u8], commons: &[u8]) -> Need {
    Need {
        action: action.to_vec(),
        region: Region {
            commons: commons.to_vec(),
            names: Range::all(),
        },
    }
}
