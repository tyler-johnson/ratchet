//! What an event is worth, inside a reach (§4).

use crate::event::{Body, Unshare};
use crate::id::Digest;
use crate::ledger::{Ledger, Reach};
use std::collections::{BTreeMap, BTreeSet};

/// What an event can still do. Losing authority takes away an event's power to open, never its power to
/// close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Nothing.
    None,
    /// Close only: its fails, vetoes, obligations and halts stand.
    Closing,
    /// Open and close.
    Full,
}

/// Authority as it stands inside one reach. Nothing outside it matters.
pub struct Authority<'a> {
    ledger: &'a Ledger,
    reach: &'a Reach,
    /// The first place where each chain branches.
    branches: BTreeMap<Digest, u64>,
    /// The revocations of each share.
    revocations: BTreeMap<Digest, Vec<Revocation>>,
}

struct Revocation {
    /// What it had seen.
    reach: BTreeSet<usize>,
    /// What it says still stands.
    honored: BTreeSet<usize>,
}

impl<'a> Authority<'a> {
    /// Reads authority from a reach.
    pub fn new(ledger: &'a Ledger, reach: &'a Reach) -> Self {
        let mut places = BTreeSet::new();
        let mut branches: BTreeMap<Digest, u64> = BTreeMap::new();
        let mut revocations: BTreeMap<Digest, Vec<Revocation>> = BTreeMap::new();
        for at in &reach.0 {
            let Some(record) = ledger.records.get(*at) else {
                continue;
            };
            let (under, seq) = (record.event.under, record.event.seq);
            if !places.insert((under, seq)) {
                let first = branches.entry(under).or_insert(seq);
                *first = seq.min(*first);
            }
            // Judged on the grant tree alone, so a revocation always stands and nothing un-revokes.
            if let Body::Unshare(said) = &record.event.body
                && record.covered
            {
                let revocation = Revocation {
                    reach: ledger.closure(vec![*at]),
                    honored: honored(ledger, said),
                };
                revocations.entry(said.share).or_default().push(revocation);
            }
        }
        Authority {
            ledger,
            reach,
            branches,
            revocations,
        }
    }

    /// What an event is worth here. `None` if it isn't in this reach.
    pub fn level(&self, id: &Digest) -> Option<Level> {
        let at = self.ledger.position(id)?;
        self.reach.0.contains(&at).then(|| self.level_at(at))
    }

    fn level_at(&self, at: usize) -> Level {
        let Some(record) = self.ledger.records.get(at) else {
            return Level::None;
        };
        if !record.covered {
            return Level::None;
        }
        if matches!(record.event.body, Body::Unshare(_)) {
            return Level::Full;
        }
        let Some(grant) = self.ledger.grants.get(&record.event.under) else {
            return Level::None;
        };
        // A share is itself an event, and what is done under it is worth no more than it is. Its own level
        // answers for the shares above it.
        let share = grant.path.last().and_then(|id| self.ledger.position(id));
        let mut level = share.map_or(Level::Full, |share| self.level_at(share));
        let mut settled = false;
        for grant in &grant.path {
            for revocation in self.revocations.get(grant).into_iter().flatten() {
                if revocation.honored.contains(&at) {
                    settled = true;
                } else if revocation.reach.contains(&at) {
                    level = level.min(Level::Closing);
                } else {
                    level = Level::None;
                }
            }
        }
        let branch = self.branches.get(&record.event.under);
        if !settled && branch.is_some_and(|first| record.event.seq >= *first) {
            level = level.min(Level::Closing);
        }
        level
    }
}

/// Every event a revocation honors: each one it names, and those before it on the chain it names it for.
fn honored(ledger: &Ledger, said: &Unshare) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    for (grant, last) in &said.honor {
        let mut next = ledger.position(last);
        while let Some(at) = next {
            let Some(record) = ledger.records.get(at) else {
                break;
            };
            if record.event.under != *grant {
                break;
            }
            found.insert(at);
            next = record.prev;
        }
    }
    found
}
