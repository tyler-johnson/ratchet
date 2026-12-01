//! Copies that wait for what they refer to (§3, Waiting): offered, kept within bounds the caller sets, and
//! admitted by a drain once what they wait for is held.

use crate::id::Digest;
use crate::key::Signature;
use crate::ledger::Refused;
use std::collections::{BTreeMap, BTreeSet};

/// What each reference a copy waits for adds to its charge, for the kernel's indexes of it (§3, Bounds).
pub const REFERENCE_CHARGE: usize = 160;

/// What each copy adds to its charge beside its bytes and references, for the kernel's record of it.
pub const COPY_CHARGE: usize = 1024;

/// How much may wait. The caller sets them; a kernel's defaults are [`Bounds::default`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Copies of one id.
    pub copies: usize,
    /// How many accounts share the totals: one account holds at most `events / share` copies and
    /// `bytes / share` of charge. A number below 2 counts as 2, so no account fills a total alone.
    pub share: usize,
    /// Copies in all.
    pub events: usize,
    /// Charge in all: each copy's bytes, and [`REFERENCE_CHARGE`] for each reference it waits for.
    pub bytes: usize,
}

impl Bounds {
    /// No bound: for a caller that holds everything it offers already, as a reader of its own store.
    pub const NONE: Bounds = Bounds {
        copies: usize::MAX,
        share: 2,
        events: usize::MAX,
        bytes: usize::MAX,
    };

    /// The copies and the charge one account may hold.
    pub fn per_account(&self) -> (usize, usize) {
        let share = self.share.max(2);
        let part = |total: usize| total.checked_div(share).unwrap_or(total);
        (part(self.events), part(self.bytes))
    }
}

impl Default for Bounds {
    /// 4 copies of an id; 100,000 copies and 64 MiB of charge in all, a quarter of each for one account.
    fn default() -> Self {
        Bounds {
            copies: 4,
            share: 4,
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
    /// The account would pass its share of `events` or of `bytes`.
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
    /// Missing these, rising, and not kept.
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
    /// Who the caller keeps it for: the account of the first offer of these bytes. The kernel only
    /// compares it.
    pub account: Vec<u8>,
    /// The caller's number. The kernel never reads it.
    pub stamp: u64,
    /// The kernel's number: 0 for the first copy a ledger keeps, then one more each time.
    pub arrival: u64,
    /// What it waits for: what trying it last found missing, less what has been held since, as of the
    /// last drain.
    pub list: BTreeSet<Digest>,
    /// Whether its grant was held when it was last tried, so its key signed it. A copy under a grant
    /// nobody holds yet may be forged.
    pub signed: bool,
    /// What it counts toward the bounds: its bytes, and [`REFERENCE_CHARGE`] for each reference it waited
    /// for when it was kept. Fixed while it waits.
    pub charge: usize,
}

/// What a drain did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drained {
    /// The events it admitted, in order.
    pub admitted: Vec<Digest>,
    /// The copies it refused, each with why: never [`Refused::Missing`].
    pub refused: Vec<(Waiting, Refused)>,
}

/// A copy with what the pool needs of it.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) copy: Waiting,
    pub(crate) signature: Signature,
    /// What can change its answer before its list is all held: its `under`, its `prev`, and a verdict's
    /// proposal.
    pub(crate) triggers: Vec<Digest>,
}

/// Everything that waits, with its indexes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pool {
    pub(crate) bounds: Bounds,
    copies: BTreeMap<u64, Entry>,
    /// By id and signature: the bytes are the one encoding of those, so this names a copy.
    by_wire: BTreeMap<(Digest, Signature), u64>,
    by_id: BTreeSet<(Digest, u64)>,
    /// Each reference a list holds, with the copy's arrival: one entry for each, so what indexes a reference
    /// costs about what the reference does.
    by_ref: BTreeSet<(Digest, u64)>,
    /// Each account's copies and charge.
    accounts: BTreeMap<Vec<u8>, (usize, usize)>,
    charge: usize,
    next: u64,
    /// References some list holds that have been held since: what the next drain takes out of lists.
    pub(crate) woken: BTreeSet<Digest>,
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

    /// Whether some list holds this reference.
    pub(crate) fn listed(&self, reference: &Digest) -> bool {
        self.of_ref(reference).next().is_some()
    }

    /// The first bound a copy with this charge would pass.
    pub(crate) fn full(&self, id: &Digest, account: &[u8], charge: usize) -> Option<Unkept> {
        let b = &self.bounds;
        let (account_copies, account_charge) = b.per_account();
        let of_id = self.of_id(id).count();
        let (held, held_charge) = self.accounts.get(account).copied().unwrap_or((0, 0));
        if of_id.saturating_add(1) > b.copies {
            Some(Unkept::Copies)
        } else if held.saturating_add(1) > account_copies
            || held_charge.saturating_add(charge) > account_charge
        {
            Some(Unkept::Account)
        } else if self.copies.len().saturating_add(1) > b.events {
            Some(Unkept::Events)
        } else if self.charge.saturating_add(charge) > b.bytes {
            Some(Unkept::Bytes)
        } else {
            None
        }
    }

    /// Keeps a copy, with the next arrival.
    pub(crate) fn put(&mut self, mut entry: Entry) {
        entry.copy.arrival = self.next;
        self.next = self.next.saturating_add(1);
        self.insert(entry);
    }

    fn insert(&mut self, entry: Entry) {
        let copy = &entry.copy;
        let arrival = copy.arrival;
        self.by_wire.insert((copy.id, entry.signature), arrival);
        self.by_id.insert((copy.id, arrival));
        for r in &copy.list {
            self.by_ref.insert((*r, arrival));
        }
        let held = self.accounts.entry(copy.account.clone()).or_default();
        *held = (held.0.saturating_add(1), held.1.saturating_add(copy.charge));
        self.charge = self.charge.saturating_add(copy.charge);
        self.copies.insert(arrival, entry);
    }

    /// Takes a copy out, with what indexes it.
    pub(crate) fn take(&mut self, arrival: u64) -> Option<Entry> {
        let entry = self.copies.remove(&arrival)?;
        let copy = &entry.copy;
        self.by_wire.remove(&(copy.id, entry.signature));
        self.by_id.remove(&(copy.id, arrival));
        for r in &copy.list {
            self.by_ref.remove(&(*r, arrival));
        }
        if let Some(held) = self.accounts.get_mut(&copy.account) {
            *held = (held.0.saturating_sub(1), held.1.saturating_sub(copy.charge));
            if held.0 == 0 {
                self.accounts.remove(&copy.account);
            }
        }
        self.charge = self.charge.saturating_sub(copy.charge);
        Some(entry)
    }

    /// Puts a copy back with a new list, keeping its arrival, account, stamp and charge. No bound is checked.
    pub(crate) fn again(&mut self, mut entry: Entry, list: Vec<Digest>, signed: bool) {
        entry.copy.list = list.into_iter().collect();
        entry.copy.signed = signed;
        self.insert(entry);
    }

    /// Takes a reference that is held now out of every list that holds it: the arrivals whose answer may
    /// have changed, because it was one of their triggers or their list is empty now.
    pub(crate) fn held(&mut self, reference: &Digest) -> Vec<u64> {
        let arrivals: Vec<u64> = self.of_ref(reference).collect();
        let mut out = Vec::new();
        for a in arrivals {
            self.by_ref.remove(&(*reference, a));
            if let Some(entry) = self.copies.get_mut(&a) {
                entry.copy.list.remove(reference);
                if entry.copy.list.is_empty() || entry.triggers.contains(reference) {
                    out.push(a);
                }
            }
        }
        out
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Waiting> {
        self.copies.values().map(|e| &e.copy)
    }

    pub(crate) fn of(&self, id: &Digest) -> impl Iterator<Item = &Waiting> {
        self.of_id(id)
            .filter_map(|a| self.copies.get(&a).map(|e| &e.copy))
    }

    pub(crate) fn charge(&self) -> usize {
        self.charge
    }

    pub(crate) fn arrivals(&self) -> Vec<u64> {
        self.copies.keys().copied().collect()
    }

    pub(crate) fn get(&self, arrival: u64) -> Option<&Waiting> {
        self.copies.get(&arrival).map(|e| &e.copy)
    }

    /// Everything another pool holds, moved here after what this one holds, in its order: with its own
    /// arrivals where this pool is empty, and numbered on from this pool's otherwise. No bound is checked.
    pub(crate) fn absorb(&mut self, other: Pool) {
        let keep = self.copies.is_empty();
        if keep {
            self.next = self.next.max(other.next);
        }
        self.woken.extend(other.woken);
        for (_, entry) in other.copies {
            if keep {
                self.insert(entry);
            } else {
                self.put(entry);
            }
        }
    }

    /// Every reference some list holds.
    pub(crate) fn references(&self) -> Vec<Digest> {
        let mut out: Vec<Digest> = self.by_ref.iter().map(|(r, _)| *r).collect();
        out.dedup();
        out
    }

    /// The arrivals of the copies of an id.
    fn of_id(&self, id: &Digest) -> impl Iterator<Item = u64> + '_ {
        let (from, to) = ((*id, 0), (*id, u64::MAX));
        self.by_id.range(from..=to).map(|(_, a)| *a)
    }

    /// The arrivals whose list holds a reference.
    fn of_ref(&self, reference: &Digest) -> impl Iterator<Item = u64> + '_ {
        let from = (*reference, 0);
        let to = (*reference, u64::MAX);
        self.by_ref.range(from..=to).map(|(_, a)| *a)
    }
}
