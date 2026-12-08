//! Drafting and signing events on the signer's chain (formats §3): the next `seq`, its `prev`, and what
//! it has seen. A key signs under a seat, or under a share a seat made for it, as an agent's.

use crate::constitution::{CapInfo, fields};
use crate::keys::KeyHolder;
use crate::state::State;
use crate::{Error, Result, hex};
use kernel::cbor::{self, Value};
use kernel::event::MAX_SEEN;
use kernel::{Body, Digest, Event};
use std::collections::BTreeSet;

/// Who signs: a key, the grant it signs under, and the seat whose voice that is.
pub struct Me {
    /// What holds the key: a key file, or the signer process.
    pub key: Box<dyn KeyHolder>,
    /// The grant: a seat's id, or a share's event id.
    pub grant: Digest,
    /// The voice's seat, by name.
    pub seat: String,
    /// What the grant may do.
    pub caps: Vec<CapInfo>,
    /// Whether it may share.
    pub may_share: bool,
    /// For a share: how many events it may sign, and has.
    pub budget: Option<(u64, u64)>,
}

impl Me {
    /// The grant a key holds: its seat, or else the newest full share made for it, where it has events left
    /// and no other share of the key with events left lists a check it doesn't (P399).
    pub fn find(state: &State, key: Box<dyn KeyHolder>) -> Result<Me> {
        let public = key.public()?;
        let seats = state.charter.seat_by_key(&public);
        match seats.as_slice() {
            [seat] => {
                return Ok(Me {
                    grant: seat.id,
                    seat: seat.name.clone(),
                    caps: seat.caps.clone(),
                    may_share: seat.may_share,
                    budget: None,
                    key,
                });
            }
            [] => {}
            _ => {
                return Err(Error::new(format!(
                    "key `{}` holds several seats; this trial signs for one",
                    key.name()
                )));
            }
        }
        let view = state.view()?;
        // The newest full share made for the key, and never an older one: one key can hold several, and
        // a proposal carries only the list of the share it is signed under, so falling back to an older
        // share, or signing beside one with events left that lists a check the newest doesn't, would put
        // the work under a share without its intent's checks (P399).
        let shares = state.key_shares(&view, &public);
        let Some(newest) = shares.last() else {
            return Err(Error::new(format!(
                "key `{}` ({}) holds no seat in this ledger, and no grant with events left",
                key.name(),
                key.public_text()?
            )));
        };
        if !newest.left() {
            return Err(Error::new(format!(
                "key `{}` ({}) holds no seat in this ledger, and its newest share, {}, has no events left: \
                 the client signs under no older share, which may not list the checks the newest does. A \
                 member makes the key a new share, as `ratchet intent ready` does (decisions P399)",
                key.name(),
                key.public_text()?,
                hex::short(&newest.id)
            )));
        }
        if let Some(other) = shares
            .iter()
            .find(|s| s.id != newest.id && s.left() && !s.lists.is_subset(&newest.lists))
        {
            return Err(Error::new(format!(
                "key `{}` ({}) holds share {}, with events left, listing check(s) its newest share, {}, \
                 doesn't: a proposal carries only the list of the share it is signed under, so the client \
                 signs under neither. A member lets one run out, or gives each intent a key of its own \
                 (decisions P399)",
                key.name(),
                key.public_text()?,
                hex::short(&other.id),
                hex::short(&newest.id)
            )));
        }
        let grant = newest.id;
        let Some(Body::Share(share)) = state.event(&grant).map(|l| &l.event.body) else {
            return Err(Error::new("a key's share isn't one here"));
        };
        let used = newest.used;
        Ok(Me {
            grant,
            seat: state.who(&grant),
            caps: share.caps.iter().map(CapInfo::of).collect(),
            may_share: share.may_share,
            budget: share.max_events().map(|m| (m, used)),
            key,
        })
    }

    /// Whether the grant holds an action on some names of a commons.
    pub fn may(&self, action: &str, commons: &str) -> bool {
        self.caps.iter().any(|c| c.holds(action, commons))
    }

    /// Whether one capability holds an action on every one of these names (formats §4).
    pub fn may_all(&self, action: &str, commons: &str, names: &[Vec<u8>]) -> bool {
        names
            .iter()
            .all(|n| self.caps.iter().any(|c| c.holds_name(action, commons, n)))
    }

    /// How it reads: `dev/a`, or `dev/a (share 1a2b3c4d5e)`.
    pub fn label(&self, state: &State) -> String {
        if state.is_share(&self.grant) {
            format!("{} (share {})", self.seat, hex::short(&self.grant))
        } else {
            self.seat.clone()
        }
    }
}

/// A run of new events on one chain, each after the last.
pub struct Signer<'a> {
    state: &'a State,
    me: &'a Me,
    seq: u64,
    prev: Option<Digest>,
    /// What it has signed: `(id, wire)`.
    pub made: Vec<(Digest, Vec<u8>)>,
}

impl<'a> Signer<'a> {
    /// The next events of a grant's chain.
    pub fn new(state: &'a State, me: &'a Me) -> Result<Signer<'a>> {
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
                        "`{}` has two events at seq {top}: its chain has branched, and it can now only \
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
    pub fn sign(&mut self, kind: &str, body: Value, also: &[Digest]) -> Result<Digest> {
        if let Some((max, used)) = self.me.budget
            && used + self.made.len() as u64 >= max
        {
            return Err(Error::new(format!(
                "the grant has signed {used} of its {max} events: ask for another"
            )));
        }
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
        let wire = Event::seal(&bytes, &self.me.key.sign_event(&bytes)?);
        let id = Digest::of(kernel::id::EVENT, &bytes);
        self.made.push((id, wire));
        self.prev = Some(id);
        self.seq += 1;
        Ok(id)
    }
}
