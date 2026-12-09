//! Drafting and signing events on the signer's chain (formats §3): the next `seq`, its `prev`, and what
//! it has seen. A key signs under a seat, or under a share a seat made for it, as an agent's.

use crate::constitution::{CapInfo, fields};
use crate::keys::KeyHolder;
use crate::state::{KeyChoice, State};
use crate::{Error, Result, hex};
use kernel::cbor::{self, Value};
use kernel::event::MAX_SEEN;
use kernel::{Body, Digest, Event};
use std::collections::{BTreeMap, BTreeSet};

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
    /// Whether it may make shares, as the kernel reads its grant (P415).
    pub may_share: bool,
    /// For a share: how many events it may sign, and has.
    pub budget: Option<(u64, u64)>,
}

impl Me {
    /// The grant a key holds: its seat, or else its newest live share, the one no other live share of the key
    /// under its seat names, where that share has events left and no other live share of the key with events
    /// left carries a check it doesn't; of several newest, the one carrying every check the others do, where
    /// they are under one seat and nothing else tells them apart (P412, P418, P425, P437, P439). The choice
    /// where the key names no seat it speaks for: [`Me::find_as`].
    pub fn find(state: &State, key: Box<dyn KeyHolder>) -> Result<Me> {
        Me::find_as(state, key, None)
    }

    /// [`Me::find`] where the key's local config names the seat it speaks for, by name (P439): a key holding
    /// a seat signs under it whatever the setting says, and one holding none, under its newest share from
    /// that seat alone, never one from another seat. Refused where the name is no seat here, and where the key
    /// holds no live share from that seat, naming the seats it holds shares from.
    pub fn find_as(state: &State, key: Box<dyn KeyHolder>, speaks: Option<&str>) -> Result<Me> {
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
        let seat = match speaks {
            None => None,
            Some(name) => Some(state.seat_named(name).ok_or_else(|| {
                Error::new(format!(
                    "key `{}`'s seat setting names `{name}`, which is no seat here: the client signs a key's \
                     work only under its shares from the seat it speaks for. Name one of this ledger's seats \
                     with `ratchet key seat <seat>`, or unset it with `ratchet key seat --unset` (decisions \
                     P439)",
                    key.name()
                ))
            })?),
        };
        // The newest live share made for the key, and never an older one: one key can hold several, and a
        // proposal carries the checks on its own share's path and no other share's, so falling back to an
        // older share, or signing beside one with events left that carries a check the newest doesn't,
        // would put the work under a share without its intent's checks (P399, P412).
        let newest = match state.key_choice_as(&view, &public, seat.as_ref()) {
            KeyChoice::Signs(newest) => newest,
            KeyChoice::None => {
                let (Some(name), Some(seat)) = (speaks, seat) else {
                    return Err(Error::new(format!(
                        "key `{}` ({}) holds no seat in this ledger, and no grant: no live share is made for it",
                        key.name(),
                        key.public_text()?
                    )));
                };
                let mut from: Vec<String> = state
                    .key_shares(&view, &public)
                    .iter()
                    .filter(|s| s.seat != seat)
                    .map(|s| state.who(&s.id))
                    .collect();
                from.sort();
                from.dedup();
                return Err(Error::new(format!(
                    "key `{}` ({}) speaks for seat `{name}` (its seat setting), and holds no live share from \
                     it{}: the client never signs under another seat's share. A member of `{name}` makes the \
                     key a share, or `ratchet key seat` names another seat (decisions P439)",
                    key.name(),
                    key.public_text()?,
                    if from.is_empty() {
                        String::new()
                    } else {
                        format!(", only from {}", from.join(", "))
                    },
                )));
            }
            refused => {
                let who = format!("key `{}` ({})", key.name(), key.public_text()?);
                return Err(Error::new(refused.refusal(&who).unwrap_or(who)));
            }
        };
        Me::under(state, key, newest.id)
    }

    /// The key signing under a grant it holds: one of its seats, or a share made for it, as `ratchet unshare`
    /// signs under whichever of the key's live grants is above the share it revokes (P427). Refused where the
    /// grant isn't one here or isn't the key's.
    pub fn under(state: &State, key: Box<dyn KeyHolder>, grant: Digest) -> Result<Me> {
        let public = key.public()?;
        if let Some(seat) = state.charter.seat(&grant) {
            if seat.key != public {
                return Err(Error::new(format!(
                    "key `{}` doesn't hold seat `{}`",
                    key.name(),
                    seat.name
                )));
            }
            return Ok(Me {
                grant: seat.id,
                seat: seat.name.clone(),
                caps: seat.caps.clone(),
                may_share: seat.may_share,
                budget: None,
                key,
            });
        }
        let Some(Body::Share(share)) = state.event(&grant).map(|l| &l.event.body) else {
            return Err(Error::new(format!(
                "{} is no grant here",
                hex::short(&grant)
            )));
        };
        if share.key != public {
            return Err(Error::new(format!(
                "key `{}` doesn't hold share {}",
                key.name(),
                hex::short(&grant)
            )));
        }
        let used = state
            .events
            .iter()
            .filter(|l| l.event.under == grant)
            .count() as u64;
        Ok(Me {
            grant,
            seat: state.who(&grant),
            caps: share.caps.iter().map(CapInfo::of).collect(),
            // The kernel's test: a share with a `max-events` ending, or 16 deep, may not share further,
            // whatever its may-share flag says, and one it made would cover nothing (formats §4, P415).
            may_share: state.ledger.may_make_shares(&grant),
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

    /// Signs the next event. It says it has seen the frontier of what is held, and `also`; a share, every
    /// live share of its key under the signer's seat too, and the newest of the shares the key has held where
    /// they were cut, kept through `seen`'s cap of 64 (P419, P426, P429): a share supersedes only its own
    /// seat's shares by naming them, so another seat's count for nothing here (P439). Past the cap the key's
    /// newest come first, then its newest cut ones under the signer's seat, then the newest cut ones under
    /// other seats, one seat at a time, round robin, while what is kept is under half the cap, then the
    /// frontier, then the rest of other seats' newest cut ones, then its older shares as room is left, at any
    /// count of them (P430, P443, P452, P455, P458).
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
        // A share names every live share of its key under its seat, so it is after each wherever it is
        // admitted, and the seat's newest where none is made beside it (P418, P419, P439); and the seat's
        // newest that were cut, so what it leaves behind is read from what it names, never from claimed time
        // (P421, P426).
        let (live, cut) = if kind == "share" {
            self.key_shares(&body)
        } else {
            (Vec::new(), Vec::new())
        };
        seen.extend(live.iter().chain(&cut).map(|s| s.id));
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
        if seen.len() > MAX_SEEN {
            let time = |id: &Digest| self.state.event(id).map_or(i64::MAX, |l| l.time);
            let by_time =
                |ids: &mut Vec<Digest>| ids.sort_by_key(|id| (std::cmp::Reverse(time(id)), *id));
            // Past the cap, in this order, as room allows: the key's newest live shares under the seat, which
            // name the rest of them, all of them or nothing is signed; its newest cut ones under the seat; the
            // newest cut ones under other seats while fewer than half the cap are kept (P455); then the rest of
            // the frontier and of `also`, what was seen last first, since that is what a landing must reach; then
            // the rest of other seats' newest cut ones (P452); and only then its older live shares, each named
            // already through the newest. A cut share never counts toward the 64: it stays cut, so revoking one
            // always makes room (P419, P429, P430, P443).
            let ids: Vec<Digest> = live.iter().map(|s| s.id).collect();
            let reach = self.state.reach(&ids);
            let newest: BTreeSet<Digest> = reach
                .newest_by_seat(&live)
                .iter()
                .map(|s| s.id)
                .filter(|id| seen.contains(id))
                .collect();
            if newest.len() > MAX_SEEN {
                // What to revoke, planned as a remedy is tried: a newest share revoked brings up the older
                // ones only it names, so each goes with it (R8-3 of K1's eighth round, P442).
                let room = reach.room(&live);
                return Err(Error::new(format!(
                    "the key this share is for holds {} live shares made beside one another, none naming \
                     another, more than the {MAX_SEEN} events an event may name (formats §3): a share signed \
                     now would be beside some of them, never after them all. A member revokes {}; or a \
                     grant above them, which cuts each; a cut share never counts toward the {MAX_SEEN} \
                     (decisions P419, P420, P426, P429, P442, P451){}",
                    newest.len(),
                    room.words(),
                    room.rest(),
                )));
            }
            let shares: BTreeSet<Digest> = live.iter().chain(&cut).map(|s| s.id).collect();
            let pick = |ids: Vec<Digest>| {
                let mut ids: Vec<Digest> = ids.into_iter().filter(|id| seen.contains(id)).collect();
                by_time(&mut ids);
                ids
            };
            // The cut newest under the signer's seat come before the frontier; another seat's before it only
            // while fewer than half the cap are kept, a seat at a time, so a flood of tips never drops them from
            // what a draft notes it leaves behind (P421, A869), nor one seat's another's, and their count never
            // takes the frontier's room (P452, P455, P458).
            let seat = self.state.seat_of(&self.me.grant);
            let cut_of = |mine: bool| {
                pick(
                    cut.iter()
                        .filter(|s| (Some(s.seat) == seat) == mine)
                        .map(|s| s.id)
                        .filter(|id| !newest.contains(id))
                        .collect(),
                )
            };
            let gone = cut_of(true);
            // Other seats' in turn, one share of each seat a round, seats by id, each seat's in the order
            // above: no seat's shares claimed ahead crowd another's out of the half (R10-3 of K1's tenth round,
            // P458).
            let theirs = {
                let seat_of: BTreeMap<Digest, Digest> =
                    cut.iter().map(|s| (s.id, s.seat)).collect();
                let mut by_seat: BTreeMap<Digest, std::collections::VecDeque<Digest>> =
                    BTreeMap::new();
                for id in cut_of(false) {
                    if let Some(s) = seat_of.get(&id) {
                        by_seat.entry(*s).or_default().push_back(id);
                    }
                }
                let mut out = Vec::new();
                while by_seat.values().any(|q| !q.is_empty()) {
                    for q in by_seat.values_mut() {
                        out.extend(q.pop_front());
                    }
                }
                out
            };
            let rest = pick(
                seen.iter()
                    .copied()
                    .filter(|id| !shares.contains(id))
                    .collect(),
            );
            let older = pick(
                live.iter()
                    .map(|s| s.id)
                    .filter(|id| !newest.contains(id))
                    .collect(),
            );
            let mut kept = newest;
            let fill = |kept: &mut BTreeSet<Digest>, ids: &[Digest], upto: usize| {
                for id in ids {
                    if kept.len() >= upto {
                        break;
                    }
                    kept.insert(*id);
                }
            };
            fill(&mut kept, &gone, MAX_SEEN);
            fill(&mut kept, &theirs, MAX_SEEN / 2);
            fill(&mut kept, &rest, MAX_SEEN);
            fill(&mut kept, &theirs, MAX_SEEN);
            fill(&mut kept, &older, MAX_SEEN);
            seen = kept;
        }
        let seen: Vec<Digest> = seen.into_iter().collect();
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

    /// The shares of the key a share's body is for that it names, on the state's one line: every live one
    /// under the signer's seat, as a share supersedes only its own seat's (P439); and the newest of all it has
    /// held, under any seat, where they aren't live, cut by an `unshare`, a charter's `ended/` entry or a block
    /// ending (P419, P426), apart. A cut share never blocks one, and naming it keeps what a draft notes it
    /// leaves behind off claimed time, under whichever seat it was. None where the body names no key this
    /// kernel reads, or the line can't be read.
    fn key_shares(
        &self,
        body: &Value,
    ) -> (Vec<crate::state::KeyShare>, Vec<crate::state::KeyShare>) {
        let Value::Map(map) = body else {
            return (Vec::new(), Vec::new());
        };
        let key = match map.clone().take(0) {
            Some(Value::Array(k)) => match k.as_slice() {
                [Value::Int(alg), Value::Bytes(public)] => {
                    kernel::PublicKey::from_parts(*alg, public)
                }
                _ => None,
            },
            _ => None,
        };
        let (Some(key), Ok(view)) = (key, self.state.view()) else {
            return (Vec::new(), Vec::new());
        };
        let seat = self.state.seat_of(&self.me.grant);
        let ever = self.state.key_shares_ever(&view, &key);
        let ids: Vec<Digest> = ever.iter().map(|s| s.id).collect();
        let cut: Vec<crate::state::KeyShare> = self
            .state
            .reach(&ids)
            .newest(&ever)
            .into_iter()
            .filter(|s| !s.live)
            .collect();
        (
            ever.into_iter()
                .filter(|s| s.live && Some(s.seat) == seat)
                .collect(),
            cut,
        )
    }
}
