//! Genesis (§9), as far as seats need it.

use crate::cbor::{self, Map, Value};
use crate::id::{Digest, GENESIS, SEAT};
use crate::key::PublicKey;
use crate::scope::Cap;
use crate::shape;
use std::collections::BTreeMap;

/// The protocol this kernel reads.
pub const PROTOCOL: i64 = 1;

/// A seat: a voice. The charter entry that set it, under its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// Its name on the charter, without `seat/`.
    pub name: Vec<u8>,
    /// The key that holds it.
    pub key: PublicKey,
    /// What it may do.
    pub caps: Vec<Cap>,
    /// Whether it may make shares.
    pub may_share: bool,
}

/// The start of a ledger. Unsigned: its digest is the ledger's id, and founders agree by signing after it.
#[derive(Clone, Debug)]
pub struct Genesis {
    /// The ledger's id.
    pub id: Digest,
    /// The first charter's entries.
    pub charter: BTreeMap<Vec<u8>, Vec<u8>>,
    /// The seats among them, by seat id.
    pub seats: BTreeMap<Digest, Seat>,
    /// The commons besides the charter.
    pub commons: Vec<Vec<u8>>,
}

impl Genesis {
    /// Reads genesis bytes. `None` if they aren't one this kernel can judge under.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut map = shape::map(cbor::decode(bytes).ok()?)?;
        let protocol = shape::int(map.take(0)?)?;
        let hash = shape::int(map.take(1)?)?;
        let versions = shape::list(map.take(2)?, shape::text)?;
        let entries = shape::map(map.take(3)?)?;
        let commons = shape::list(map.take(4)?, shape::bytes)?;
        let _purpose = shape::optional(map.take(6), shape::digest)?;
        let nonce = shape::bytes(map.take(7)?)?;
        // A fork's parent isn't read yet, so a genesis with one is refused like any unknown key.
        let known = map.is_empty() && protocol == PROTOCOL && hash == 1;
        if !known || versions.is_empty() || nonce.len() < 16 || !shape::rising(&commons) {
            return None;
        }
        let id = Digest::of(GENESIS, bytes);
        let mut charter = BTreeMap::new();
        let mut seats = BTreeMap::new();
        for (name, content) in entries.into_entries() {
            let (name, content) = (shape::bytes(name)?, shape::bytes(content)?);
            if let Some(seat) = name.strip_prefix(b"seat/") {
                seats.insert(seat_id(&id, seat), read_seat(seat, &content)?);
            }
            charter.insert(name, content);
        }
        Some(Genesis {
            id,
            charter,
            seats,
            commons,
        })
    }
}

/// A seat's id: the charter block that set its entry, and its name.
pub fn seat_id(block: &Digest, name: &[u8]) -> Digest {
    let parts = vec![block.value(), Value::Bytes(name.to_vec())];
    Digest::of(SEAT, &cbor::encode(&Value::Array(parts)))
}

fn read_seat(name: &[u8], content: &[u8]) -> Option<Seat> {
    let mut map: Map = shape::map(cbor::decode(content).ok()?)?;
    let seat = Seat {
        name: name.to_vec(),
        key: shape::key(map.take(0)?)?,
        caps: shape::caps(map.take(1)?)?,
        may_share: shape::boolean(map.take(2)?)?,
    };
    map.is_empty().then_some(seat)
}
