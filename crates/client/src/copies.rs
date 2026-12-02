//! Two copies at one path: which a union keeps.
//!
//! A path names its content, but not all of it. An event's path is the digest of its signed body, so two
//! copies can carry the same body under different signatures: one its signer made, one anyone else made.
//! A detail's path is the digest of its bytes under the purpose it was kept for, so a copy that isn't its
//! path's content can be told by hashing it. A union that picked by content id alone would let a member
//! who can push replace an honest copy with one whose id sorts lower.
//!
//! So a union keeps, at a path where the two sides differ, the copy that proves itself: an event whose
//! signature its grant's key makes (a seat's key, from genesis; a share's, from the share event in either
//! side), a detail whose digest is its path's. Where both or neither do, the lower content id, so the result
//! doesn't depend on order. Whether a copy proves itself is a fact of the copy and of keys that never change,
//! so whichever order stores meet in, an honest copy wins wherever it meets a forged one; the share an
//! event is signed under travels with it, since every store that admitted the event holds the share.

use crate::constitution::{Charter, QUESTION};
use crate::store::{self, Listing, Store};
use crate::{Result, hex};
use kernel::{Body, Digest, Event, Genesis, PublicKey};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// The purpose of an evidence's detail.
pub const DETAIL: &str = "application/vnd.ratchet.detail.v1+json";
/// The purpose of a ruling's reason.
pub const REASON: &str = "application/vnd.ratchet.reason.v1+text";
/// The purposes details are kept for: an evidence's detail, a ruling's reason, an obligation's question.
pub const DETAIL_PURPOSES: [&str; 3] = [DETAIL, REASON, QUESTION];

/// Whether bytes are the content of a detail's path: their digest, under a purpose details are kept for, is
/// the path's.
pub fn detail_proves(path: &str, bytes: &[u8]) -> bool {
    path.strip_prefix("details/")
        .and_then(hex::parse_digest)
        .is_some_and(|d| {
            store::detail_path(&d) == path
                && DETAIL_PURPOSES.iter().any(|p| Digest::of(p, bytes) == d)
        })
}

/// Chooses between copies, reading what it needs from a store and the two listings being joined.
pub struct Judge<'a> {
    store: &'a dyn Store,
    a: &'a Listing,
    b: &'a Listing,
    charter: Option<Charter>,
    keys: BTreeMap<Digest, Option<PublicKey>>,
}

impl<'a> Judge<'a> {
    /// A judge for joining `a` and `b`, which share a genesis.
    pub fn new(store: &'a dyn Store, a: &'a Listing, b: &'a Listing) -> Result<Judge<'a>> {
        let charter = match a.get(store::GENESIS).or_else(|| b.get(store::GENESIS)) {
            Some(id) => {
                let bytes = store.read(std::slice::from_ref(id))?;
                bytes
                    .first()
                    .and_then(|g| Genesis::read(g))
                    .and_then(|g| Charter::read(&g).ok())
            }
            None => None,
        };
        Ok(Judge {
            store,
            a,
            b,
            charter,
            keys: BTreeMap::new(),
        })
    }

    /// The key a grant signs with: a seat's from genesis, a share's from its event.
    fn key_of(&mut self, grant: &Digest) -> Result<Option<PublicKey>> {
        if let Some(k) = self.keys.get(grant) {
            return Ok(*k);
        }
        let mut key = self
            .charter
            .as_ref()
            .and_then(|c| c.seat(grant))
            .map(|s| s.key);
        if key.is_none() {
            let path = store::event_path(grant);
            if let Some(oid) = self.a.get(&path).or_else(|| self.b.get(&path)) {
                let wire = self.store.read(std::slice::from_ref(oid))?;
                key = wire
                    .first()
                    .and_then(|w| Event::open(w))
                    .and_then(|(body, _)| Event::read(&body))
                    .and_then(|e| match e.body {
                        Body::Share(s) => Some(s.key),
                        _ => None,
                    });
            }
        }
        self.keys.insert(*grant, key);
        Ok(key)
    }

    /// Whether a copy proves itself at its path.
    fn proves(&mut self, path: &str, bytes: &[u8]) -> Result<bool> {
        if path.starts_with("details/") {
            return Ok(detail_proves(path, bytes));
        }
        let Some(id) = path.strip_prefix("events/").and_then(hex::parse_digest) else {
            return Ok(false);
        };
        let Some((body, signature)) = Event::open(bytes) else {
            return Ok(false);
        };
        if Digest::of(kernel::id::EVENT, &body) != id || store::event_path(&id) != path {
            return Ok(false);
        }
        let Some(event) = Event::read(&body) else {
            return Ok(false);
        };
        Ok(self
            .key_of(&event.under)?
            .is_some_and(|k| k.verify(kernel::id::EVENT, &body, &signature)))
    }

    /// Of two different copies at a path, by content id, the one to keep.
    pub fn choose(&mut self, path: &str, x: &str, y: &str) -> Result<String> {
        let blobs = self.store.read(&[x.to_string(), y.to_string()])?;
        let (bx, by) = match blobs.as_slice() {
            [bx, by] => (bx, by),
            _ => return Ok(lower(x, y)),
        };
        let px = self.proves(path, bx)?;
        let py = self.proves(path, by)?;
        Ok(match (px, py) {
            (true, false) => x.to_string(),
            (false, true) => y.to_string(),
            _ => lower(x, y),
        })
    }
}

fn lower(x: &str, y: &str) -> String {
    match x.cmp(y) {
        Ordering::Greater => y.to_string(),
        _ => x.to_string(),
    }
}
