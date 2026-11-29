//! Genesis (§9).

use crate::adopt::{self, Elector, Electorate};
use crate::cbor::{self, Value};
use crate::charter::{Entry, Text, read_entry};
use crate::event::Change;
use crate::id::{Digest, ENTRY, GENESIS, SEAT};
use crate::shape;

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

impl Genesis {
    /// Reads genesis bytes. `None` if they aren't one this kernel can judge under.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut map = shape::map(cbor::decode(bytes).ok()?)?;
        let protocol = shape::int(map.take(0)?)?;
        let hash = shape::int(map.take(1)?)?;
        let versions = shape::list(map.take(2)?, shape::natural)?;
        let entries = shape::map(map.take(3)?)?;
        let _purpose = shape::optional(map.take(5), shape::digest)?;
        let nonce = shape::bytes(map.take(6)?)?;
        // A fork's parent isn't read yet, so a genesis with one is refused like any unknown key.
        let known = map.is_empty() && protocol == PROTOCOL && hash == 1;
        // At least one version, rising, none twice, each above 0.
        let listed = versions.first().is_some_and(|v| *v > 0) && shape::rising(&versions);
        if !known || !listed || nonce.len() < 16 {
            return None;
        }
        let mut set: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for (name, content) in entries.into_entries() {
            let (name, content) = (shape::bytes(name)?, shape::bytes(content)?);
            // Nothing has ended yet.
            if matches!(read_entry(&name, &content)?, Entry::Ended(_)) {
                return None;
            }
            set.push((name, content));
        }
        set.sort();
        let entry = |(name, content): &(Vec<u8>, Vec<u8>)| -> Change {
            (name.clone(), None, Some(Digest::of(ENTRY, content)))
        };
        let change: Vec<Change> = set.iter().map(entry).collect();
        let contents: Vec<Vec<u8>> = set.into_iter().map(|(_, content)| content).collect();
        let id = Digest::of(GENESIS, bytes);
        let text = Text::default().with(&change, &contents)?;
        // A `kernel` entry names a version the list holds (verdicts §2).
        text.version(&versions)?;
        // Judged as a charter block with nothing before it: if it couldn't be adopted, nothing is an
        // event on it.
        if !text.can_follow(None, &change) {
            return None;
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
            if !adopt::could_open(&text, &electorate) {
                return None;
            }
        }
        Some(Genesis {
            id,
            text,
            versions,
            bytes: bytes.to_vec(),
        })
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
