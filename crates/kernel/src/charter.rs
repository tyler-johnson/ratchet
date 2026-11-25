//! Charters: what their entries say, and whether one could be adopted (blocks §3).

use crate::cbor::{self, Map};
use crate::event::{self, Change, Proposal};
use crate::id::{Digest, ENTRY};
use crate::key::PublicKey;
use crate::manifest::Manifest;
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
    Rule(u64),
    Ended(Ended),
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
        let least = shape::natural(value()?).filter(|n| *n > 0)?;
        return Some(Entry::Rule(least));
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

/// A charter's text: its entries, as read, and the manifest of their digests.
#[derive(Clone, Debug, Default)]
pub(crate) struct Text {
    pub(crate) manifest: Manifest,
    pub(crate) seats: BTreeMap<Vec<u8>, Seat>,
    pub(crate) commons: BTreeSet<Vec<u8>>,
    pub(crate) rules: BTreeMap<Vec<u8>, u64>,
    pub(crate) sealed: bool,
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
            if let Some(Entry::Rule(least)) = entry {
                self.rules.insert(rule.to_vec(), least);
            }
        } else if name == b"sealed" {
            self.sealed = entry.is_some();
        }
    }

    /// Whether this text could replace another, by this change.
    pub(crate) fn can_follow(&self, before: &Text, change: &[Change]) -> bool {
        if before.sealed {
            return change.iter().all(|(name, ..)| name.starts_with(b"ended/"));
        }
        if !before.commons.is_subset(&self.commons) {
            return false;
        }
        if self.sealed {
            return true;
        }
        let Some(least) = self.rules.get(CHARTER) else {
            return false;
        };
        let holding = |action: &[u8]| -> u64 {
            let wanted = Cap::from(everywhere(action, CHARTER));
            let holds = |seat: &&Seat| seat.caps.iter().any(|cap| cap.covers(&wanted));
            self.seats.values().filter(holds).count() as u64
        };
        holding(b"order") > 0 && holding(b"propose") > 0 && holding(b"rule/approve") >= *least
    }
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
