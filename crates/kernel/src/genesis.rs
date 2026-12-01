//! Genesis (§9).

use crate::adopt::{self, Elector, Electorate};
use crate::cbor::{self, Value};
use crate::charter::{Entry, Seat, Text, Unfit, read_entry};
use crate::event::Change;
use crate::id::{Digest, ENTRY, GENESIS, SEAT};
use crate::manifest::Manifest;
use crate::rule::{Obligation, Rule};
use crate::shape;
use std::collections::{BTreeMap, BTreeSet};

/// The protocol this kernel reads.
pub const PROTOCOL: i64 = 1;

/// The start of a ledger. Unsigned: its digest is the ledger's id, and founders agree by signing after it.
#[derive(Clone, Debug)]
pub struct Genesis {
    /// The ledger's id.
    pub id: Digest,
    /// The first charter.
    pub(crate) text: Text,
    /// Every kernel version the ledger may name, rising.
    pub(crate) versions: Vec<u64>,
    /// Its bytes, as read: what a proof carries (proofs §7).
    pub(crate) bytes: Vec<u8>,
}

/// Why bytes aren't a genesis this kernel can judge under (§9): the first check that fails, in a fixed
/// order. Those about an entry name it whole, the lowest name as a byte string where several fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotGenesis {
    /// Not the one encoding of a genesis map, or with a key it doesn't have.
    Bytes,
    /// It names a parent: a fork, not built yet.
    Parent,
    /// The protocol isn't 1.
    Protocol,
    /// The hash isn't 1, SHA-256.
    Hash,
    /// The kernel versions are empty, not rising, or start at 0.
    Versions,
    /// The nonce is shorter than 16 bytes.
    Nonce,
    /// An entry whose name the kernel reads doesn't read.
    Entry(Vec<u8>),
    /// An `ended/` entry: nothing has ended yet.
    Ended(Vec<u8>),
    /// The `kernel` entry names a version the list lacks.
    Kernel,
    /// A `root/` entry with no seat at its name.
    Root(Vec<u8>),
    /// An `oblige/` entry that reads a commons the entries don't have.
    Reads(Vec<u8>),
    /// No `rule/charter`, and not sealed.
    Rule,
    /// No seat holds `order` on every name of the charter, and not sealed.
    Order,
    /// No seat holds `propose` on every name of the charter, and not sealed.
    Propose,
    /// A charter obligation fewer than two voices may waive, and not sealed.
    Waive(Vec<u8>),
    /// The charter's rule could open no change, and not sealed.
    Open,
}

impl NotGenesis {
    /// Its name in formats §9.
    pub fn name(&self) -> &'static str {
        match self {
            NotGenesis::Bytes => "bytes",
            NotGenesis::Parent => "parent",
            NotGenesis::Protocol => "protocol",
            NotGenesis::Hash => "hash",
            NotGenesis::Versions => "versions",
            NotGenesis::Nonce => "nonce",
            NotGenesis::Entry(_) => "entry",
            NotGenesis::Ended(_) => "ended",
            NotGenesis::Kernel => "kernel",
            NotGenesis::Root(_) => "root",
            NotGenesis::Reads(_) => "reads",
            NotGenesis::Rule => "rule",
            NotGenesis::Order => "order",
            NotGenesis::Propose => "propose",
            NotGenesis::Waive(_) => "waive",
            NotGenesis::Open => "open",
        }
    }

    /// The entry it names, if it names one.
    pub fn entry(&self) -> Option<&[u8]> {
        match self {
            NotGenesis::Entry(name)
            | NotGenesis::Ended(name)
            | NotGenesis::Root(name)
            | NotGenesis::Reads(name)
            | NotGenesis::Waive(name) => Some(name),
            _ => None,
        }
    }
}

impl Genesis {
    /// Reads genesis bytes. `None` if they aren't one this kernel can judge under; [`Genesis::parse`]
    /// says why.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        Self::parse(bytes).ok()
    }

    /// Reads genesis bytes, or says why they aren't one this kernel can judge under (§9).
    pub fn parse(bytes: &[u8]) -> Result<Self, NotGenesis> {
        use NotGenesis as No;
        let bad = || No::Bytes;
        let mut map = cbor::decode(bytes)
            .ok()
            .and_then(shape::map)
            .ok_or_else(bad)?;
        let protocol = map.take(0).and_then(shape::int).ok_or_else(bad)?;
        let hash = map.take(1).and_then(shape::int).ok_or_else(bad)?;
        let versions = map
            .take(2)
            .and_then(|v| shape::list(v, shape::natural))
            .ok_or_else(bad)?;
        let entries = map.take(3).and_then(shape::map).ok_or_else(bad)?;
        let _purpose = shape::optional(map.take(5), shape::digest).ok_or_else(bad)?;
        let nonce = map.take(6).and_then(shape::bytes).ok_or_else(bad)?;
        // A fork's parent isn't read yet.
        let parent = map.take(4).is_some();
        if !map.is_empty() {
            return Err(No::Bytes);
        }
        let mut set: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for (name, content) in entries.into_entries() {
            let name = shape::bytes(name).ok_or_else(bad)?;
            set.push((name, shape::bytes(content).ok_or_else(bad)?));
        }
        if parent {
            return Err(No::Parent);
        }
        if protocol != PROTOCOL {
            return Err(No::Protocol);
        }
        if hash != 1 {
            return Err(No::Hash);
        }
        // At least one version, rising, none twice, each above 0.
        if !(versions.first().is_some_and(|v| *v > 0) && shape::rising(&versions)) {
            return Err(No::Versions);
        }
        if nonce.len() < 16 {
            return Err(No::Nonce);
        }
        set.sort();
        for (name, content) in &set {
            match read_entry(name, content) {
                None => return Err(No::Entry(name.clone())),
                // Nothing has ended yet.
                Some(Entry::Ended(_)) => return Err(No::Ended(name.clone())),
                Some(_) => {}
            }
        }
        let entry = |(name, content): &(Vec<u8>, Vec<u8>)| -> Change {
            (name.clone(), None, Some(Digest::of(ENTRY, content)))
        };
        let change: Vec<Change> = set.iter().map(entry).collect();
        let contents: Vec<Vec<u8>> = set.into_iter().map(|(_, content)| content).collect();
        let id = Digest::of(GENESIS, bytes);
        // Every entry read above, and their names are distinct, so this is made.
        let text = Text::default().with(&change, &contents).ok_or_else(bad)?;
        // A `kernel` entry names a version the list holds (verdicts §2).
        text.version(&versions).ok_or(No::Kernel)?;
        // Judged as a charter block with nothing before it: if it couldn't be adopted, nothing is an
        // event on it.
        if let Some(unfit) = text.unfit(None, &change) {
            return Err(match unfit {
                Unfit::Root(name) => No::Root(name),
                Unfit::Reads(name) => No::Reads(name),
                Unfit::Rule => No::Rule,
                Unfit::Order => No::Order,
                Unfit::Propose => No::Propose,
                // Only with a text before.
                Unfit::Commons | Unfit::Sealed => No::Open,
            });
        }
        if !text.sealed {
            let mut electorate = Electorate::default();
            for (name, seat) in &text.seats {
                let voice = seat_id(&id, name);
                if text.roots.contains(name) {
                    electorate.graph.roots.insert(voice);
                }
                electorate.seats.push(Elector {
                    name: name.clone(),
                    voice,
                    caps: seat.caps.clone(),
                });
            }
            match adopt::closed(&text, &electorate) {
                Some(Some(name)) => return Err(No::Waive(name)),
                Some(None) => return Err(No::Open),
                None => {}
            }
        }
        Ok(Genesis {
            id,
            text,
            versions,
            bytes: bytes.to_vec(),
        })
    }

    /// A first seat, by name: its key, capabilities, and whether it may share.
    pub fn seat(&self, name: &[u8]) -> Option<&Seat> {
        self.text.seats.get(name)
    }

    /// The first charter's rules, by commons.
    pub fn rules(&self) -> &BTreeMap<Vec<u8>, Rule> {
        &self.text.rules
    }

    /// The first charter's `oblige/` entries, by name, whole.
    pub fn obligations(&self) -> &BTreeMap<Vec<u8>, Obligation> {
        &self.text.obliges
    }

    /// The commons the first charter has, the charter left out.
    pub fn commons(&self) -> &BTreeSet<Vec<u8>> {
        &self.text.commons
    }

    /// The first charter's manifest: each entry's name and its content's digest.
    pub fn manifest(&self) -> &Manifest {
        &self.text.manifest
    }

    /// Whether the first charter is sealed.
    pub fn sealed(&self) -> bool {
        self.text.sealed
    }

    /// Every kernel version the ledger may name.
    pub fn versions(&self) -> &[u64] {
        &self.versions
    }

    /// Its bytes, whose digest is the ledger's id.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The ids of the first seats, by name.
    pub fn seats(&self) -> Vec<(Vec<u8>, Digest)> {
        let names = self.text.seats.keys();
        names
            .map(|name| (name.clone(), seat_id(&self.id, name)))
            .collect()
    }
}

/// A seat's id: the charter block that set its entry, and its name.
pub fn seat_id(block: &Digest, name: &[u8]) -> Digest {
    let parts = vec![block.value(), Value::Bytes(name.to_vec())];
    Digest::of(SEAT, &cbor::encode(&Value::Array(parts)))
}
