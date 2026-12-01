//! Moving a loaded state to a newer version of the store without reading it all again: a layer over
//! [`State::load`], which stays the one definition of what a version's state is.
//!
//! When the newer version only adds paths to the one loaded (none changed or dropped), only what it adds is
//! read, and only its events (and those still waiting for events they refer to) go to the kernel, on top
//! of the ledger already admitted. The kernel folds concurrent events to the same state in any order
//! (foundations §4), so the ledger is the one a load gives. What a load also fixes is the order of
//! `events`, which readers that take the first of something see: a load admits in passes over every event
//! sorted by claimed time and path, so an event stands at the pass where the last of what it refers to
//! is in, earlier in a pass the lower its key. [`order`] gives each event that pass from what it refers to,
//! and `events` is put in the order a load would give it. When anything was changed or dropped, it loads
//! the newer version in full instead.
//!
//! This mirrors the order of [`State::load`]'s admission loop: a change to that loop's order is a change
//! here too. `crates/cli/tests/scale.rs` compares the two, and with `RATCHET_CHECK_STATE` set the
//! command line compares every advance it makes with a load.

use super::{Loaded, State, claimed_time};
use crate::store::{self, Store};
use crate::{Result, hex};
use kernel::{Body, Digest, Event, Ledger, Refused};
use std::collections::{BTreeMap, BTreeSet};

/// How a state moved to a newer version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Advanced {
    /// It was at that version already.
    Same,
    /// Only what the version adds was read and admitted.
    Added {
        /// Events the kernel admitted.
        events: usize,
        /// Paths the version adds, of any kind.
        paths: usize,
    },
    /// It was loaded in full, and why.
    Loaded(&'static str),
}

impl Clone for Loaded {
    fn clone(&self) -> Self {
        Loaded {
            id: self.id,
            event: self.event.clone(),
            time: self.time,
        }
    }
}

impl Clone for State {
    fn clone(&self) -> Self {
        State {
            head: self.head.clone(),
            listing: self.listing.clone(),
            genesis: self.genesis.clone(),
            charter: self.charter.clone(),
            ledger: self.ledger.clone(),
            events: self.events.clone(),
            index: self.index.clone(),
            details: self.details.clone(),
            unadmitted: self.unadmitted.clone(),
        }
    }
}

/// An event's place in a load's sort: its claimed time, then its path, which for an event at its own
/// path is its id's order.
type Key = (i64, Digest);

fn key(l: &Loaded) -> Key {
    (l.time, l.id)
}

/// What an event names that the kernel needs held before it admits it, among events: what it refers to,
/// and a charter verdict's `at` (formats §3).
fn names(ledger: &Ledger, e: &Event) -> BTreeSet<Digest> {
    let mut out = e.refs();
    if let Body::Verdict(v) = &e.body
        && matches!(ledger.event(&v.proposal).map(|p| &p.body), Some(Body::Proposal(p)) if p.commons == kernel::CHARTER)
    {
        out.insert(v.at);
    }
    out
}

/// The pass of a load each event in `events` went in at, read off their order: within a pass the keys
/// rise, and each pass after the first starts below where the one before ended (its first event waited
/// for one admitted later in that pass).
fn passes(events: &[Loaded]) -> Vec<u32> {
    let mut out = Vec::with_capacity(events.len());
    let mut pass = 1u32;
    let mut last: Option<Key> = None;
    for l in events {
        let k = key(l);
        if last.is_some_and(|prev| k < prev) {
            pass += 1;
        }
        last = Some(k);
        out.push(pass);
    }
    out
}

/// Puts events newly admitted in the place a load gives them: each at the pass after the last pass, or
/// in it, of what it names, as a load's passes over the sorted events reach it.
fn order(
    ledger: &Ledger,
    held: &[Loaded],
    held_pass: &[u32],
    index: &BTreeMap<Digest, usize>,
    new: Vec<Loaded>,
) -> Vec<(u32, Loaded)> {
    let mut placed: BTreeMap<Digest, (u32, Key)> = BTreeMap::new();
    let mut out = Vec::with_capacity(new.len());
    // `new` is in the order the kernel took them, so what each names is placed before it.
    for l in new {
        let k = key(&l);
        let mut pass = 1u32;
        for d in names(ledger, &l.event) {
            let of = placed.get(&d).copied().or_else(|| {
                let at = *index.get(&d)?;
                Some((*held_pass.get(at)?, key(held.get(at)?)))
            });
            if let Some((p, dk)) = of {
                pass = pass.max(if dk > k { p + 1 } else { p });
            }
        }
        placed.insert(l.id, (pass, k));
        out.push((pass, l));
    }
    out.sort_by_key(|(p, l)| (*p, key(l)));
    out
}

impl State {
    /// Moves this state to `head`, a version of the same store: by reading and admitting only what it adds
    /// when it only adds, else by loading it in full. Either way the state is then what
    /// [`State::load`] gives for `head`, but for the order of `unadmitted`.
    pub fn advance(&mut self, store: &dyn Store, head: &str) -> Result<Advanced> {
        if self.head.as_deref() == Some(head) {
            return Ok(Advanced::Same);
        }
        let added = match &self.head {
            Some(old) => store.added(old, head)?,
            None => None,
        };
        let Some(added) = added else {
            *self = State::load(store, Some(head))?;
            return Ok(Advanced::Loaded("the version changes or drops paths"));
        };
        self.add(store, head, added)
    }

    fn add(&mut self, store: &dyn Store, head: &str, added: store::Listing) -> Result<Advanced> {
        let event_paths: Vec<(&String, &String)> = added
            .iter()
            .filter(|(p, _)| p.starts_with("events/"))
            .collect();
        let detail_paths: Vec<(&String, &String)> = added
            .iter()
            .filter(|(p, _)| p.starts_with("details/"))
            .collect();
        // What a load would try again: every stored event that isn't in, as the kernel answers alike.
        let retried: BTreeSet<&String> = self
            .unadmitted
            .iter()
            .map(|(p, _)| p)
            .filter(|p| p.starts_with("events/"))
            .collect();
        let retried: Vec<(&String, &String)> = retried
            .into_iter()
            .filter_map(|p| self.listing.get_key_value(p))
            .collect();
        let mut ids: Vec<String> = Vec::new();
        ids.extend(event_paths.iter().map(|(_, o)| (*o).clone()));
        ids.extend(retried.iter().map(|(_, o)| (*o).clone()));
        ids.extend(detail_paths.iter().map(|(_, o)| (*o).clone()));
        let blobs = store.read(&ids)?;
        if blobs.len() != ids.len() {
            return Err(crate::Error::new("the store ended early"));
        }
        let mut blobs = blobs.into_iter();
        let mut pending: Vec<(String, Vec<u8>, i64)> = Vec::new();
        let mut not_own: Vec<String> = Vec::new();
        let mut retrying: BTreeSet<String> = BTreeSet::new();
        for (n, (path, _)) in event_paths.iter().chain(&retried).enumerate() {
            let wire = blobs.next().unwrap_or_default();
            // Only at its own path, as a load reads it.
            let body = Event::open(&wire)
                .map(|(body, _)| body)
                .filter(|body| store::event_path(&Digest::of(kernel::id::EVENT, body)) == **path);
            let Some(body) = body else {
                if n < event_paths.len() {
                    not_own.push((*path).clone());
                }
                continue;
            };
            if n >= event_paths.len() {
                retrying.insert((*path).clone());
            }
            let time = claimed_time(&body);
            pending.push(((*path).clone(), wire, time));
        }
        let mut details = Vec::new();
        for (path, _) in &detail_paths {
            let bytes = blobs.next().unwrap_or_default();
            if let Some(d) = path.strip_prefix("details/").and_then(hex::parse_digest)
                && store::detail_path(&d) == **path
            {
                details.push((d, bytes));
            }
        }
        self.unadmitted.retain(|(p, _)| !retrying.contains(p));
        self.unadmitted.extend(
            not_own
                .into_iter()
                .map(|p| (p, "not at its own path".to_string())),
        );
        pending.sort_by_key(|(p, _, t)| (*t, p.clone()));
        let mut admitted: Vec<(Digest, i64)> = Vec::new();
        loop {
            let mut progress = false;
            let mut waiting = Vec::new();
            for (path, wire, time) in pending {
                match self.ledger.admit(&wire) {
                    Ok(id) => {
                        admitted.push((id, time));
                        progress = true;
                    }
                    Err(Refused::Missing(_)) => waiting.push((path, wire, time)),
                    Err(Refused::NotAnEvent(why)) => {
                        self.unadmitted
                            .push((path, format!("not an event: {why:?}")));
                    }
                    Err(Refused::Held(v)) => {
                        self.unadmitted
                            .push((path, format!("held for kernel version {v}")));
                    }
                }
            }
            pending = waiting;
            if pending.is_empty() || !progress {
                break;
            }
        }
        for (path, _, _) in pending {
            self.unadmitted
                .push((path, "held: it refers to events this store lacks".into()));
        }
        let new: Vec<Loaded> = admitted
            .into_iter()
            .filter(|(id, _)| !self.index.contains_key(id))
            .filter_map(|(id, time)| {
                let event = self.ledger.event(&id)?.clone();
                Some(Loaded { id, event, time })
            })
            .collect();
        let events = new.len();
        self.place(new);
        for (d, bytes) in details {
            self.details.insert(d, bytes);
        }
        let paths = added.len();
        self.listing.extend(added);
        self.head = Some(head.to_string());
        Ok(Advanced::Added { events, paths })
    }

    /// How this state differs from another, if it does: the version, the listing, the ledger, the events
    /// and their order, the details, or what isn't admitted (in any order). For checking that an advanced
    /// state is the one a load gives.
    pub fn differs(&self, other: &State) -> Option<String> {
        let order =
            |s: &State| -> Vec<(Digest, i64)> { s.events.iter().map(|l| (l.id, l.time)).collect() };
        let unadmitted = |s: &State| {
            let mut u = s.unadmitted.clone();
            u.sort();
            u
        };
        let why = if self.head != other.head {
            "the version"
        } else if self.listing != other.listing {
            "the listing"
        } else if self.ledger.len() != other.ledger.len() {
            "the ledger"
        } else if order(self) != order(other) {
            "the events or their order"
        } else if self.index != other.index {
            "the index of events"
        } else if self.details != other.details {
            "the details"
        } else if unadmitted(self) != unadmitted(other) {
            "what isn't admitted"
        } else {
            return None;
        };
        Some(why.to_string())
    }

    /// Puts newly admitted events into `events` where a load would have them.
    fn place(&mut self, new: Vec<Loaded>) {
        if new.is_empty() {
            return;
        }
        let held_pass = passes(&self.events);
        let new = order(&self.ledger, &self.events, &held_pass, &self.index, new);
        let last = held_pass.last().copied().zip(self.events.last().map(key));
        let after = new
            .first()
            .is_some_and(|(p, l)| last.is_none_or(|lk| (*p, key(l)) > lk));
        if after {
            // The usual case: all after what is held, so nothing held moves.
            for (_, l) in new {
                self.index.insert(l.id, self.events.len());
                self.events.push(l);
            }
            return;
        }
        let held = std::mem::take(&mut self.events);
        let mut merged: Vec<(u32, Loaded)> = Vec::with_capacity(held.len() + new.len());
        let mut a = held_pass.into_iter().zip(held).peekable();
        let mut b = new.into_iter().peekable();
        loop {
            let take_a = match (a.peek(), b.peek()) {
                (Some((pa, la)), Some((pb, lb))) => (*pa, key(la)) < (*pb, key(lb)),
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => break,
            };
            let next = if take_a { a.next() } else { b.next() };
            merged.extend(next);
        }
        self.index.clear();
        for (at, (_, l)) in merged.iter().enumerate() {
            self.index.insert(l.id, at);
        }
        self.events = merged.into_iter().map(|(_, l)| l).collect();
    }
}
