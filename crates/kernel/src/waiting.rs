//! Copies that wait for what they refer to (§3, Waiting): offered, kept within bounds the caller sets, and
//! admitted by a drain once what they wait for is held.

use crate::event::{Body, Event};
use crate::genesis::seat_id;
use crate::id::Digest;
use crate::key::Signature;
use crate::ledger::Refused;
use crate::verified::Verified;
use std::collections::{BTreeMap, BTreeSet};

/// What each reference a copy waits for adds to its charge, for the kernel's indexes of it (§3, Bounds).
pub const REFERENCE_CHARGE: usize = 160;

/// What each copy adds to its charge beside its bytes and references, for the kernel's record of it.
pub const COPY_CHARGE: usize = 1_280;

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
    /// Charge in all: each copy's bytes and account's length, [`COPY_CHARGE`], and [`REFERENCE_CHARGE`] for
    /// each reference it waits for.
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
    /// nobody holds yet may be forged. A grant held since says so only after the next drain.
    pub signed: bool,
    /// What it counts toward the bounds: its bytes, its account's length, [`COPY_CHARGE`], and
    /// [`REFERENCE_CHARGE`] for each reference it waited for when it was kept. Fixed while it waits.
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
    /// A check of its signature the caller gave, which the drain that tries it takes (§3, Kept checks).
    pub(crate) verified: Option<Box<Verified>>,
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
    /// Each account's copies and charge, by the account's digest, so an account is kept once, with its copy.
    accounts: BTreeMap<Digest, (usize, usize)>,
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
        let (held, held_charge) = self
            .accounts
            .get(&account_key(account))
            .copied()
            .unwrap_or((0, 0));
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
        let held = self.accounts.entry(account_key(&copy.account)).or_default();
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
        let key = account_key(&copy.account);
        if let Some(held) = self.accounts.get_mut(&key) {
            *held = (held.0.saturating_sub(1), held.1.saturating_sub(copy.charge));
            if held.0 == 0 {
                self.accounts.remove(&key);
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
    /// A copy whose bytes wait here already isn't moved: the one here keeps waiting. The other pool's
    /// wake-ups stay behind: what is held there needn't be held here.
    pub(crate) fn absorb(&mut self, other: Pool) {
        let keep = self.copies.is_empty();
        if keep {
            self.next = self.next.max(other.next);
        }
        for (_, entry) in other.copies {
            if self.by_wire.contains_key(&(entry.copy.id, entry.signature)) {
                continue;
            }
            if keep {
                self.insert(entry);
            } else {
                self.put(entry);
            }
        }
    }

    /// An empty pool with these bounds whose next arrival is this one's: what a pool is after its copies
    /// moved, so arrivals are never given twice.
    pub(crate) fn emptied(&self) -> Pool {
        Pool {
            bounds: self.bounds,
            next: self.next,
            ..Pool::default()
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

/// What an account is counted by.
fn account_key(account: &[u8]) -> Digest {
    Digest::of("application/vnd.ratchet.account.v1", account)
}

/// An order for a batch of bytes, as a caller offers it (§3, Offering a batch): each after every other in the
/// batch it names, a seat counting as the charter block in the batch that makes it; ties by `under` and `seq`,
/// then as given. Bytes that don't read go first, as given, and nothing names them. Then no event in a batch that
/// holds all it names, with what is held already, waits. It costs about the batch's bytes and references: each
/// id is waited on once, whatever the number of its copies.
pub fn arrange(batch: &[&[u8]]) -> Vec<usize> {
    let events: Vec<Option<Event>> = batch
        .iter()
        .map(|w| Event::open(w).and_then(|(body, _)| Event::read(&body)))
        .collect();
    // What each item stands for: its id, and the seats a charter block makes; and how many copies of each.
    let mut copies: BTreeMap<Digest, usize> = BTreeMap::new();
    for e in events.iter().flatten() {
        for id in stands_for(e) {
            let n = copies.entry(id).or_default();
            *n = n.saturating_add(1);
        }
    }
    // What each item waits on: the ids in the batch it names, each once.
    let mut waits = vec![0usize; batch.len()];
    let mut users: BTreeMap<Digest, Vec<usize>> = BTreeMap::new();
    for (i, e) in events.iter().enumerate() {
        let Some(e) = e else {
            continue;
        };
        let own = stands_for(e);
        let mut names = e.refs();
        if let Body::Verdict(v) = &e.body {
            names.insert(v.at);
        }
        for r in names {
            if copies.contains_key(&r) && !own.contains(&r) {
                if let Some(w) = waits.get_mut(i) {
                    *w = w.saturating_add(1);
                }
                users.entry(r).or_default().push(i);
            }
        }
    }
    let key = |i: usize| {
        events
            .get(i)
            .and_then(|e| e.as_ref().map(|e| (e.under, e.seq)))
    };
    let mut ready: BTreeSet<(Option<(Digest, u64)>, usize)> = (0..batch.len())
        .filter(|i| waits.get(*i) == Some(&0))
        .map(|i| (key(i), i))
        .collect();
    let mut out = Vec::with_capacity(batch.len());
    let mut placed = vec![false; batch.len()];
    while let Some((_, i)) = ready.pop_first() {
        out.push(i);
        if let Some(p) = placed.get_mut(i) {
            *p = true;
        }
        let Some(Some(e)) = events.get(i) else {
            continue;
        };
        for id in stands_for(e) {
            let Some(left) = copies.get_mut(&id) else {
                continue;
            };
            *left = left.saturating_sub(1);
            if *left > 0 {
                continue;
            }
            // The last copy of what it stands for is placed: its users wait on it no more.
            for u in users.remove(&id).unwrap_or_default() {
                if let Some(w) = waits.get_mut(u) {
                    *w = w.saturating_sub(1);
                    if *w == 0 {
                        ready.insert((key(u), u));
                    }
                }
            }
        }
    }
    // Ids are hashes, so nothing names itself through others; whatever is left goes last, in the same order.
    let mut rest: Vec<usize> = (0..batch.len())
        .filter(|i| !placed.get(*i).copied().unwrap_or(true))
        .collect();
    rest.sort_by_key(|i| (key(*i), *i));
    out.extend(rest);
    out
}

/// What an event stands for in a batch: its id, and for a charter block, the seat each `seat/` row it sets makes.
fn stands_for(e: &Event) -> Vec<Digest> {
    let mut out = vec![e.id];
    if let Body::Charter(block) = &e.body {
        for (name, _, to) in &block.change {
            if let (Some(seat), Some(_)) = (name.strip_prefix(b"seat/"), to) {
                out.push(seat_id(&e.id, seat));
            }
        }
    }
    out
}
