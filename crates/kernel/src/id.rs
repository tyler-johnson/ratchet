//! Digests, and the encoding that is signed and hashed (§1).

use crate::cbor::Value;
use sha2::{Digest as _, Sha256};
use std::fmt;

// `ratchet` is the project's name, settled (decisions O2). It is inside every signature, so changing it is a new
// format.

/// The purpose of an event's bytes.
pub const EVENT: &str = "application/vnd.ratchet.event.v1+cbor";
/// The purpose of a genesis's bytes.
pub const GENESIS: &str = "application/vnd.ratchet.genesis.v1+cbor";
/// The purpose of a manifest node's bytes.
pub const TRIE: &str = "application/vnd.ratchet.trie.v1+cbor";
/// The purpose of a charter entry's content.
pub const ENTRY: &str = "application/vnd.ratchet.entry.v1+cbor";
/// The purpose of a block id's bytes.
pub const BLOCK: &str = "application/vnd.ratchet.block.v1+cbor";
/// The purpose of a seat id's bytes.
pub const SEAT: &str = "application/vnd.ratchet.seat.v1+cbor";
/// The purpose of an obligation's definition, whose digest is its id.
pub const OBLIGATION: &str = "application/vnd.ratchet.obligation.v1+cbor";

const SHA_256: u8 = 1;

/// A digest. The first byte is the algorithm's number.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Digest([u8; 33]);

impl Digest {
    /// The digest of bytes used for one purpose.
    pub fn of(purpose: &str, body: &[u8]) -> Self {
        let mut out = [SHA_256; 33];
        let (_, hash) = out.split_at_mut(1);
        hash.copy_from_slice(&Sha256::digest(pae(purpose, body)));
        Digest(out)
    }

    /// Reads a digest whose algorithm is known.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let bytes: [u8; 33] = bytes.try_into().ok()?;
        (bytes.first() == Some(&SHA_256)).then_some(Digest(bytes))
    }

    /// The bytes, with the algorithm's number first.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// As a CBOR value.
    pub fn value(&self) -> Value {
        Value::Bytes(self.0.to_vec())
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let short = self.0.get(1..6).unwrap_or_default();
        short.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// DSSE's pre-authentication encoding.
pub fn pae(purpose: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!("DSSEv1 {} {purpose} {} ", purpose.len(), body.len()).into_bytes();
    out.extend_from_slice(body);
    out
}
