//! Copies that wait for what they refer to (§3, Waiting): offered, kept within bounds the caller sets, and
//! admitted by a drain once what they wait for is held.

use crate::id::Digest;
use crate::key::Signature;
use crate::ledger::Refused;
use std::collections::{BTreeMap, BTreeSet};

/// How much may wait. The caller sets them; a kernel's defaults are [`Bounds::default`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Copies of one id.
    pub copies: usize,
    /// Bytes of one account's copies.
    pub account: usize,
    /// Copies in all.
    pub events: usize,
    /// Bytes in all.
    pub bytes: usize,
}

impl Bounds {
    /// No bound: for a caller that holds everything it offers already, as a reader of its own store.
    pub const NONE: Bounds = Bounds {
        copies: usize::MAX,
        account: usize::MAX,
        events: usize::MAX,
        bytes: usize::MAX,
    };
}

impl Default for Bounds {
    /// 4 copies of an id, 16 MiB an account, 100,000 copies and 64 MiB in all.
    fn default() -> Self {
        Bounds {
            copies: 4,
            account: 16 << 20,
            events: 100_000,
            bytes: 64 << 20,
        }
    }
}

/// Why bytes that are missing something weren't kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unkept {
    /// They wait for the ledger id, which no event is.
    Ledger,
    /// `copies` of that id wait already.
    Copies,
    /// The account would pass `account`.
    Account,
    /// `events` copies wait already.
    Events,
    /// What waits would pass `bytes`.
    Bytes,
}

impl Unkept {
    /// Its name in formats §3.
    pub fn name(&self) -> &'static str {
        match self {
            Unkept::Ledger => "ledger",
            Unkept::Copies => "copies",
            Unkept::Account => "account",
            Unkept::Events => "events",
            Unkept::Bytes => "bytes",
        }
    }
}

/// What an offer did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offered {
    /// An event, admitted now or held already.
    Admitted(Digest),
    /// Missing these, rising; the copy waits.
    Waiting(Vec<Digest>),
    /// Missing these, and not kept.
    Unkept(Unkept, Vec<Digest>),
    /// Not an event, or held for a version: never [`Refused::Missing`]. Nothing waits.
    Refused(Refused),
}

/// A copy that waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// The event's id.
    pub id: Digest,
    /// Its bytes, as offered.
    pub wire: Vec<u8>,
    /// Who the caller keeps it for. The kernel only compares it.
    pub account: Vec<u8>,
    /// The caller's number. The kernel never reads it.
    pub stamp: u64,
    /// The kernel's number: one more than the last it gave.
    pub arrival: u64,
    /// What trying it last found missing, rising.
    pub list: Vec<Digest>,
}

/// What a drain did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drained {
    /// The events it admitted, in order.
    pub admitted: Vec<Digest>,
    /// The copies it refused, each with why: never [`Refused::Missing`].
    pub refused: Vec<(Waiting, Refused)>,
}

/// Everything that waits, with its indexes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pool {
    pub(crate) bounds: Bounds,
    copies: BTreeMap<u64, (Waiting, Signature)>,
    /// By id and signature: the bytes are the one encoding of those, so this names a copy.
    by_wire: BTreeMap<(Digest, Signature), u64>,
    by_id: BTreeMap<Digest, BTreeSet<u64>>,
    /// By each reference its list holds.
    pub(crate) by_ref: BTreeMap<Digest, BTreeSet<u64>>,
    accounts: BTreeMap<Vec<u8>, usize>,
    bytes: usize,
    next: u64,
}

impl Pool {
    pub(crate) fn new(bounds: Bounds) -> Self {
        Pool {
            bounds,
            ..Pool::default()
        }
    }

    pub(crate) fn same(&self, id: &Digest, signature: &Signature) -> Option<u64> {
        self.by_wire.get(&(*id, *signature)).copied()
    }

    /// The first bound a copy of these bytes would pass.
    pub(crate) fn full(&self, id: &Digest, account: &[u8], len: usize) -> Option<Unkept> {
        let b = &self.bounds;
        let of_id = self.by_id.get(id).map_or(0, BTreeSet::len);
        let of_account = self.accounts.get(account).copied().unwrap_or(0);
        if of_id.saturating_add(1) > b.copies {
            Some(Unkept::Copies)
        } else if of_account.saturating_add(len) > b.account {
            Some(Unkept::Account)
        } else if self.copies.len().saturating_add(1) > b.events {
            Some(Unkept::Events)
        } else if self.bytes.saturating_add(len) > b.bytes {
            Some(Unkept::Bytes)
        } else {
            None
        }
    }

    /// Keeps a copy, with the next arrival.
    pub(crate) fn put(&mut self, mut copy: Waiting, signature: Signature) {
        copy.arrival = self.next;
        self.next = self.next.saturating_add(1);
        self.insert(copy, signature);
    }

    fn insert(&mut self, copy: Waiting, signature: Signature) {
        let arrival = copy.arrival;
        let len = copy.wire.len();
        self.by_wire.insert((copy.id, signature), arrival);
        self.by_id.entry(copy.id).or_default().insert(arrival);
        for r in &copy.list {
            self.by_ref.entry(*r).or_default().insert(arrival);
        }
        let held = self.accounts.entry(copy.account.clone()).or_default();
        *held = held.saturating_add(len);
        self.bytes = self.bytes.saturating_add(len);
        self.copies.insert(arrival, (copy, signature));
    }

    /// Takes a copy out, with what indexes it.
    pub(crate) fn take(&mut self, arrival: u64) -> Option<(Waiting, Signature)> {
        let (copy, signature) = self.copies.remove(&arrival)?;
        self.by_wire.remove(&(copy.id, signature));
        unindex(&mut self.by_id, &copy.id, arrival);
        for r in &copy.list {
            unindex(&mut self.by_ref, r, arrival);
        }
        let len = copy.wire.len();
        if let Some(held) = self.accounts.get_mut(&copy.account) {
            *held = held.saturating_sub(len);
            if *held == 0 {
                self.accounts.remove(&copy.account);
            }
        }
        self.bytes = self.bytes.saturating_sub(len);
        Some((copy, signature))
    }

    /// Puts a copy back with a new list, keeping its arrival, account and stamp. No bound is checked.
    pub(crate) fn again(&mut self, mut copy: Waiting, signature: Signature, list: Vec<Digest>) {
        copy.list = list;
        self.insert(copy, signature);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Waiting> {
        self.copies.values().map(|(copy, _)| copy)
    }

    pub(crate) fn of(&self, id: &Digest) -> impl Iterator<Item = &Waiting> {
        let arrivals = self.by_id.get(id).into_iter().flatten();
        arrivals.filter_map(|a| self.copies.get(a).map(|(copy, _)| copy))
    }

    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    pub(crate) fn arrivals(&self) -> Vec<u64> {
        self.copies.keys().copied().collect()
    }

    pub(crate) fn get(&self, arrival: u64) -> Option<&Waiting> {
        self.copies.get(&arrival).map(|(copy, _)| copy)
    }
}

fn unindex(index: &mut BTreeMap<Digest, BTreeSet<u64>>, key: &Digest, arrival: u64) {
    if let Some(set) = index.get_mut(key) {
        set.remove(&arrival);
        if set.is_empty() {
            index.remove(key);
        }
    }
}
