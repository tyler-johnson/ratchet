//! Checks of a signature a caller makes apart from trying, or keeps between runs (§3, Kept checks).
//!
//! Trying bytes checks their signature against their grant's key (check 5), and that is most of what
//! admitting costs. A [`Verified`] lets a caller give trying that check: one the kernel made on its own, as
//! on another thread, or a keyed record of one it made in an earlier run, which trying checks with the
//! grant's key in place of the signature. Either is taken only for the bytes and the key it is of; any other
//! is passed over and the signature checked. So no answer of trying changes: a check is the signature's
//! own answer, and a record says what one check said, under a secret only its caller holds.
//!
//! A check vouches only that a key signed bytes with an id and a signature: not that they are an event, or of
//! which ledger, or admitted anywhere. A ledger gives a check of an event it admitted only where it checked
//! the signature or took a check of it, never where a record stood for it (`Ledger::verified`).

use crate::cbor;
use crate::event::Event;
use crate::id::{Digest, EVENT};
use crate::key::{PublicKey, Signature};
use sha2::{Digest as _, Sha256};
use std::fmt;
use std::sync::Arc;

/// What a record's MAC covers first, so it stands for nothing else made under the same secret.
const LABEL: &[u8] = b"ratchet kept check v1\0";

/// A caller's secret, under which records of checks are made and read back. The kernel makes none: it has
/// no randomness, and a secret anyone can read lets anyone make a record (§3, Kept checks). Cloning it
/// shares it: a record given keeps the secret it is read under, not a copy, so a copy that waits with one
/// holds no more than a check (§3, Bounds).
#[derive(Clone)]
pub struct Secret(Arc<Keyed>);

/// HMAC-SHA256's inner and outer hashes, keyed.
struct Keyed {
    inner: Sha256,
    outer: Sha256,
}

impl Secret {
    /// A secret from 32 bytes the caller keeps: random, and readable only by whoever may make records.
    pub fn new(bytes: &[u8; 32]) -> Secret {
        let mut key = [0u8; 64];
        for (k, b) in key.iter_mut().zip(bytes) {
            *k = *b;
        }
        let mut inner = Sha256::new();
        inner.update(key.map(|b| b ^ 0x36));
        let mut outer = Sha256::new();
        outer.update(key.map(|b| b ^ 0x5c));
        Secret(Arc::new(Keyed { inner, outer }))
    }

    /// HMAC-SHA256 of a message under the secret.
    fn mac(&self, message: &[&[u8]]) -> [u8; 32] {
        let mut inner = self.0.inner.clone();
        for part in message {
            inner.update(part);
        }
        let mut outer = self.0.outer.clone();
        outer.update(inner.finalize());
        outer.finalize().into()
    }

    /// The record of a check: the MAC of the key, the event's id and the signature.
    fn record(&self, key: &PublicKey, id: &Digest, signature: &Signature) -> Record {
        let key = cbor::encode(&key.value());
        Record(self.mac(&[LABEL, &key, id.as_bytes(), signature]))
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret")
    }
}

/// A keyed record that a key signed an event's bytes: the 32 bytes of HMAC-SHA256, under a [`Secret`], of a
/// label, the key's encoding, the event's id and the signature (§3, Kept checks). It names nothing: what it
/// is of is found only by making the MAC again from the bytes tried and their grant's key. The caller keeps
/// it where it likes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Record([u8; 32]);

impl Record {
    /// A record as kept.
    pub fn from_bytes(bytes: [u8; 32]) -> Record {
        Record(bytes)
    }

    /// Its bytes, to keep.
    pub fn to_bytes(&self) -> [u8; 32] {
        self.0
    }

    /// Whether two records are the same, taking the same time wherever they differ.
    fn same(&self, other: &Record) -> bool {
        self.0
            .iter()
            .zip(&other.0)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
    }
}

impl fmt::Debug for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Record")
    }
}

/// What may stand in for checking an event's signature when it is tried (§3, Kept checks). Only the
/// kernel makes one: by checking the signature ([`Verified::check`]), from an event whose signature it
/// checked or took a check of ([`Ledger::verified`](crate::Ledger::verified)), or from a record under a
/// secret ([`Verified::recorded`]), which trying checks against the grant's key. Trying takes it only where
/// it is of the bytes tried and their grant's key, and checks the signature otherwise.
#[derive(Clone)]
pub struct Verified(Kind);

#[derive(Clone)]
enum Kind {
    /// The kernel found that this key signed the event with this id, with this signature.
    Checked {
        key: PublicKey,
        id: Digest,
        signature: Signature,
    },
    /// A record of such a finding, under a secret, shared with its caller: what it is of is known only once
    /// the key is.
    Recorded { secret: Secret, record: Record },
}

impl Verified {
    /// Checks that a key signed an event's bytes, as trying does at check 5, apart from trying: on another
    /// thread, or before the grant is held. None where the bytes aren't `[1, body, signature]` or the key
    /// didn't sign them. The body isn't read: a check of bytes whose body is no event says only that the key
    /// signed them, and stands for nothing, since check 1 refuses those bytes before check 5. Taken by trying
    /// only where the key is the grant's.
    pub fn check(wire: &[u8], key: &PublicKey) -> Option<Verified> {
        let (body, signature) = Event::open(wire)?;
        key.verify(EVENT, &body, &signature).then(|| {
            Verified(Kind::Checked {
                key: *key,
                id: Digest::of(EVENT, &body),
                signature,
            })
        })
    }

    /// A record kept from an earlier check, under the secret it was made with. It says nothing until it is
    /// tried: trying takes it where it is the record of the grant's key, the bytes' id and their signature,
    /// under this secret, and checks the signature otherwise.
    pub fn recorded(secret: &Secret, record: Record) -> Verified {
        Verified(Kind::Recorded {
            secret: secret.clone(),
            record,
        })
    }

    pub(crate) fn checked(key: PublicKey, id: Digest, signature: Signature) -> Verified {
        Verified(Kind::Checked { key, id, signature })
    }

    /// The id of the event checked; none for a record, which names none.
    pub fn id(&self) -> Option<Digest> {
        match &self.0 {
            Kind::Checked { id, .. } => Some(*id),
            Kind::Recorded { .. } => None,
        }
    }

    /// A record of this check under a secret, to keep; none for a record, since a kernel makes a record only
    /// of a check.
    pub fn record(&self, secret: &Secret) -> Option<Record> {
        match &self.0 {
            Kind::Checked { key, id, signature } => Some(secret.record(key, id, signature)),
            Kind::Recorded { .. } => None,
        }
    }

    /// Whether it says that this key signed the event with this id with this signature.
    pub(crate) fn holds(&self, key: &PublicKey, id: &Digest, signature: &Signature) -> bool {
        match &self.0 {
            Kind::Checked {
                key: k,
                id: i,
                signature: s,
            } => k == key && i == id && s == signature,
            Kind::Recorded { secret, record } => secret.record(key, id, signature).same(record),
        }
    }

    /// Whether it is a record, which trusts its secret, rather than a check, which trusts nothing.
    pub(crate) fn is_record(&self) -> bool {
        matches!(self.0, Kind::Recorded { .. })
    }
}

impl fmt::Debug for Verified {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Kind::Checked { id, .. } => write!(f, "Verified({id:?})"),
            Kind::Recorded { .. } => f.write_str("Verified(record)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// HMAC-SHA256 as RFC 4231 has it: its test case 2. HMAC pads a short key with zeros to the block, so
    /// "Jefe" padded to 32 bytes is the same key.
    #[test]
    fn the_mac_is_hmac_sha256() {
        let mut key = [0u8; 32];
        for (k, b) in key.iter_mut().zip(b"Jefe") {
            *k = *b;
        }
        let secret = Secret::new(&key);
        let got = secret.mac(&[b"what do ya want ", b"for nothing?"]);
        let want = [
            0x5b, 0xdc, 0xc1, 0x46, 0xbf, 0x60, 0x75, 0x4e, 0x6a, 0x04, 0x24, 0x26, 0x08, 0x95,
            0x75, 0xc7, 0x5a, 0x00, 0x3f, 0x08, 0x9d, 0x27, 0x39, 0x83, 0x9d, 0xec, 0x58, 0xb9,
            0x64, 0xec, 0x38, 0x43,
        ];
        assert_eq!(got, want);
    }
}
