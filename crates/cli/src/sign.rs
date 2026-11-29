//! Drafting and signing events on the signer's chain (formats §3): the next `seq`, its `prev`, and what
//! it has seen.

use crate::constitution::fields;
use crate::keys::Key;
use crate::state::State;
use crate::{Error, Result};
use kernel::cbor::{self, Value};
use kernel::event::MAX_SEEN;
use kernel::{Digest, Event};
use std::collections::BTreeSet;

/// Who signs: a key and the seat it holds.
pub(crate) struct Me {
    pub(crate) key: Key,
    pub(crate) grant: Digest,
    pub(crate) seat: String,
}

impl Me {
    pub(crate) fn find(state: &State, key: Key) -> Result<Me> {
        let public = key.public()?;
        let seats = state.charter.seat_by_key(&public);
        match seats.as_slice() {
            [seat] => Ok(Me {
                grant: seat.id,
                seat: seat.name.clone(),
                key,
            }),
            [] => Err(Error::new(format!(
                "key `{}` ({}) holds no seat in this ledger",
                key.name,
                key.public_text()?
            ))),
            _ => Err(Error::new(format!(
                "key `{}` holds several seats; this trial signs for one",
                key.name
            ))),
        }
    }

    /// Whether the seat holds an action on some names of a commons.
    pub(crate) fn may(&self, state: &State, action: &str, commons: &str) -> bool {
        let Some(seat) = state.charter.seats.iter().find(|s| s.id == self.grant) else {
            return false;
        };
        seat.caps.iter().any(|cap| {
            let mut words = cap.split_whitespace();
            let (Some(a), Some(c)) = (words.next(), words.next()) else {
                return false;
            };
            let action_ok = crate::rules::pattern(a).is_ok_and(|(from, to)| {
                from.as_slice() <= action.as_bytes()
                    && to.is_none_or(|t| action.as_bytes() < t.as_slice())
            });
            action_ok && (c == "*" || c == commons)
        })
    }
}

/// A run of new events on one chain, each after the last.
pub(crate) struct Signer<'a> {
    state: &'a State,
    me: &'a Me,
    seq: u64,
    prev: Option<Digest>,
    pub(crate) made: Vec<(Digest, Vec<u8>)>,
}

impl<'a> Signer<'a> {
    pub(crate) fn new(state: &'a State, me: &'a Me) -> Result<Signer<'a>> {
        let mine: Vec<&Event> = state
            .events
            .iter()
            .map(|l| &l.event)
            .filter(|e| e.under == me.grant)
            .collect();
        let top = mine.iter().map(|e| e.seq).max();
        let (seq, prev) = match top {
            None => (0, None),
            Some(top) => {
                let at: Vec<&&Event> = mine.iter().filter(|e| e.seq == top).collect();
                if at.len() > 1 {
                    return Err(Error::new(format!(
                        "seat `{}` has two events at seq {top}: its chain has branched, and it can now only \
                         close things (docs/foundations.md §4). Was this key used from two clones without syncing?",
                        me.seat
                    )));
                }
                (top + 1, at.first().map(|e| e.id))
            }
        };
        Ok(Signer {
            state,
            me,
            seq,
            prev,
            made: Vec::new(),
        })
    }

    /// Signs the next event. It says it has seen the frontier of what is held, and `also`.
    pub(crate) fn sign(&mut self, kind: &str, body: Value, also: &[Digest]) -> Result<Digest> {
        let mut seen: BTreeSet<Digest> = self.state.frontier().into_iter().collect();
        seen.extend(also.iter().copied());
        for (id, _) in &self.made {
            seen.remove(id);
        }
        seen.retain(|id| {
            Some(*id) != self.prev
                && self
                    .state
                    .event(id)
                    .is_none_or(|l| l.event.under != self.me.grant)
        });
        let mut seen: Vec<Digest> = seen.into_iter().collect();
        if seen.len() > MAX_SEEN {
            // The newest matter most: what was seen last is what a landing must reach.
            let time = |id: &Digest| self.state.event(id).map_or(i64::MAX, |l| l.time);
            seen.sort_by_key(|id| std::cmp::Reverse(time(id)));
            seen.truncate(MAX_SEEN);
            seen.sort();
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        let seq =
            i64::try_from(self.seq).map_err(|_| Error::new("a chain this long can't go on"))?;
        let bytes = cbor::encode(&fields([
            (0, self.state.lid().value()),
            (1, Value::Text(kind.into())),
            (2, self.me.grant.value()),
            (3, Value::Int(seq)),
            (4, self.prev.map_or(Value::Null, |id| id.value())),
            (5, Value::Array(seen.iter().map(Digest::value).collect())),
            (6, Value::Array(vec![Value::Int(0), body])),
            (7, Value::Int(now)),
        ]));
        let wire = Event::seal(&bytes, &self.me.key.sign(&bytes));
        let id = Digest::of(kernel::id::EVENT, &bytes);
        self.made.push((id, wire));
        self.prev = Some(id);
        self.seq += 1;
        Ok(id)
    }
}
