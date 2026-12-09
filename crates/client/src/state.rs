//! The kernel's state, rebuilt on every run by admitting every stored event, and what the core reads off
//! it: chains of blocks with the revisions their domains named, proposals, rulings, evidence, grants,
//! and the events of kinds the kernel doesn't know, which plugins define.

use crate::cache::Checks;
use crate::constitution::{Charter, Toml};
use crate::store::{self, Listing, Store};
use crate::{Error, Result, hex, json};
use kernel::cbor::{self, Value};
use kernel::event::{Change, MAX_SEEN};
use kernel::{
    Body, Bounds, Digest, Event, Genesis, Granted, Ledger, Manifest, Offered, Proposal, Refused,
    Report, Root, View,
};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

mod advance;
pub use advance::Advanced;

/// The core's own kind: a proposal's revision in its commons' domain, with what the domain found
/// around it. The kernel keeps it and gives it no effect (formats §3).
pub const REVISION: &str = "ratchet.revision";

/// The core's own kind that names an obligation, for people: `obligation` (its id), `name`, `about`, and
/// `for`, the share or `obligation` event that wrote the definition, whose signer it is. It counts only
/// from that grant, for that event ([`State::name_of`], P364), so nobody else can rename a check.
pub const NAME: &str = "ratchet.name";

/// The kinds that record an intent for a share, its body's `share` naming it: `ratchet-flow`'s `intent`. Of
/// a key's newest shares, those whose makers recorded different intents for them differ (P425, P431).
pub const INTENTS: &[&str] = &["intent"];

/// An obligation an `obligation` event added to a proposal.
pub struct Added {
    /// The `obligation` event.
    pub event: Digest,
    /// The grant that signed it.
    pub grant: Digest,
    /// Its definition.
    pub obligation: kernel::Obligation,
}

/// A share made for a key ([`State::key_shares`], [`State::key_shares_ever`]).
#[derive(Clone, Debug)]
pub struct KeyShare {
    /// The share's event id.
    pub id: Digest,
    /// How many events were signed under it.
    pub used: u64,
    /// How many it may sign, where it ends after some.
    pub max: Option<u64>,
    /// The ids of the obligations it carries: those every share on its grant's path lists, from the seat
    /// down, as the kernel reads them. A proposal made under it carries all of these, and no other share's
    /// (judging §2, P409).
    pub carries: BTreeSet<Digest>,
    /// Whether it is live: no cut, by an `unshare`, a charter's `ended/` entry or a block ending, is on its
    /// path (P411). [`State::key_shares`] gives only live ones.
    pub live: bool,
    /// The seat it is under, its path's first grant (`Granted::seat`): whose voice the key's work under it
    /// is. A share supersedes only shares under its own seat by naming them (P439).
    pub seat: Digest,
}

impl KeyShare {
    /// Whether it may sign another event.
    pub fn left(&self) -> bool {
        self.max.is_none_or(|m| self.used < m)
    }

    /// How it reads beside its id: `with no end`, or `with 3 event(s) left`.
    pub fn budget(&self) -> String {
        self.max.map_or_else(
            || "with no end".to_string(),
            |m| format!("with {} event(s) left", m.saturating_sub(self.used)),
        )
    }
}

/// Which of a key's shares the client signs under ([`State::key_choice`], P412, P418, P425): its newest live
/// share, by what each names, where that share has events left and no other live share with events left
/// carries a check it doesn't. A share is newer only than the shares under its own seat it names: one under
/// another seat never supersedes them by naming them, so each seat's newest shares are among the key's
/// newest (P439). Of several newest, the one with events left carrying every check the others carry, where
/// no newest share run out carries one it doesn't, those with events left are under one seat (P437), and the
/// others carrying as much are the same share in every other respect, the lowest id of those. It never falls
/// back to an older share or one made beside it, and no value a signer chooses, a claimed time or an id,
/// decides. Where the key's local config names the seat it speaks for, the choice is among that seat's
/// shares alone ([`State::key_choice_as`]).
#[derive(Clone, Debug)]
pub enum KeyChoice {
    /// The key holds no live share.
    None,
    /// The newest live share, which the client signs under.
    Signs(KeyShare),
    /// The newest live share has run out, so the client signs under none: the key's other live shares with
    /// events left stay unused. Of several newest, every one has run out, and this is the lowest id; or this
    /// one has run out carrying a check that none of those with events left carries, the lowest id of such
    /// (P425).
    RunOut {
        /// The newest live share.
        newest: KeyShare,
        /// The key's other live shares with events left.
        left: Vec<KeyShare>,
        /// How many newest live shares the key holds, none naming another: past 64, a new share can't name
        /// them all (P419, P429).
        wide: usize,
        /// Past 64, what a member revokes first (P442).
        room: Room,
        /// Where its newest shares are under several seats, their names: a new share names only its own
        /// seat's, so it frees the key only carrying every check theirs do (P439).
        seats: Vec<String>,
    },
    /// Several newest live shares, none naming another under one seat, so the client signs under none: none of
    /// those with events left carries every check the others with events left carry (P418); those with events
    /// left are under different seats, whatever they carry, or whichever names which (P437, P439); or several
    /// carry them, carrying the same checks, and differ in another respect, which the one signed under would
    /// decide (P425).
    Split {
        /// Each newest share with events left, with the checks the others carry that it doesn't; where they
        /// carry the same, those that do, each with none.
        tips: Vec<(KeyShare, BTreeSet<Digest>)>,
        /// Where they carry the same checks, or are under different seats, what differs between them (P437).
        differs: Vec<&'static str>,
        /// How many newest live shares the key holds, none naming another: past 64, a new share can't name
        /// them all (P419, P429).
        wide: usize,
        /// Past 64, what a member revokes first (P442).
        room: Room,
        /// Of `tips`, those the client would sign under were the rest revoked: the shares only the rest name
        /// come up as newest beside it, so not every one does (P435).
        keep: Vec<Digest>,
        /// For each of `keep`, the share the client then signs under: the tip kept, or an older share only
        /// the revoked tips named, which comes up as newest above the tip (P451).
        signs: Vec<(Digest, Digest)>,
        /// Where those with events left are under several seats, their names: no seat's share supersedes
        /// another's by naming it, so a new share frees nothing, and the key frees only where its seat is set,
        /// or the other seats revoke theirs (P439).
        seats: Vec<String>,
    },
    /// Other live shares with events left carry checks the newest doesn't, so the client signs under none.
    Sheds {
        /// The newest live share.
        newest: KeyShare,
        /// Each share in the way, with the checks it carries that the newest doesn't.
        beside: Vec<(KeyShare, BTreeSet<Digest>)>,
        /// Whether the client would sign under one of the others were the newest revoked: where that leaves
        /// several newest that differ, it wouldn't (P435).
        alone: bool,
    },
}

impl KeyChoice {
    /// Why the client signs nothing for the key, and what a member can do, beginning with `who`: none where
    /// it signs, or where the key holds no live share.
    pub fn refusal(&self, who: &str) -> Option<String> {
        match self {
            KeyChoice::None | KeyChoice::Signs(_) => None,
            KeyChoice::RunOut {
                newest,
                left,
                wide,
                room,
                seats,
            } => Some(format!(
                "{who} holds no seat in this ledger, and its newest live share, {}, has no events left: the \
                 client signs under no other share, older or made beside it, which may not carry the checks it \
                 does{}. {}{} (decisions P399, P412, P425, P429{}{}){}",
                hex::short(&newest.id),
                if left.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", so share(s) {} stay unused though they have events left",
                        shorts(left.iter().map(|s| &s.id))
                    )
                },
                if seats.is_empty() {
                    first_revoke(*wide, room)
                } else {
                    String::new()
                },
                if seats.is_empty() {
                    "makes the key a new share, which names its shares and so is then its newest, as `ratchet \
                     intent ready` does"
                        .to_string()
                } else {
                    // Under several seats, with the setting unset, no seat's new share frees the key: it
                    // supersedes only its own seat's shares, and the others' stay newest beside it (P451). What
                    // to revoke first past 64 is the set seat's plan alone, which the refusal then names.
                    format!(
                        "Its newest shares are under seats {}: on the machine that runs the key, `ratchet key \
                         seat <seat>` names the seat it speaks for, and the client then signs only under that \
                         seat's shares. Once it is set, where the client still signs under none, a member of \
                         that seat makes the key a new share carrying every check that seat's newest shares \
                         and its live shares with events left carry, which names them and so is then its \
                         newest{}. A share supersedes only its own seat's shares by naming them, so while the \
                         setting is unset no seat's new share frees the key",
                        and_list(&seats.iter().map(String::as_str).collect::<Vec<_>>()),
                        if *wide > MAX_SEEN {
                            ", once what the client then names to revoke first, where that seat's newest are \
                             more than the 64 a share can name, is revoked"
                        } else {
                            ""
                        },
                    )
                },
                if *wide > MAX_SEEN { ", P442" } else { "" },
                if seats.is_empty() { "" } else { ", P439, P451" },
                if seats.is_empty() {
                    room.rest()
                } else {
                    String::new()
                },
            )),
            KeyChoice::Split {
                tips,
                differs,
                wide,
                room,
                keep,
                signs,
                seats,
            } => {
                let them = shorts(tips.iter().map(|(s, _)| &s.id));
                let lacks: Vec<String> = tips
                    .iter()
                    .filter(|(_, m)| !m.is_empty())
                    .map(|(s, m)| format!("{} lacks {}", hex::short(&s.id), shorts(m.iter())))
                    .collect();
                let why = if differs.is_empty() {
                    format!(
                        "none of them carries every check the others with events left carry ({}): a proposal \
                         carries the checks on its own share's path and no other share's, and the time a share \
                         claims never chooses among them",
                        lacks.join("; ")
                    )
                } else if lacks.is_empty() {
                    format!(
                        "carry the same checks but differ in {}: the share signed under decides what the key may \
                         do and which intent and voice its work counts as, and neither the time a share claims \
                         nor its id chooses that",
                        and_list(differs)
                    )
                } else {
                    format!(
                        "differ in {} ({}): the share signed under decides whose voice the key's work is, so one \
                         carrying more checks never takes the key from the seat that made another (P437), and \
                         neither the time a share claims nor its id chooses",
                        and_list(differs),
                        lacks.join("; ")
                    )
                };
                if !seats.is_empty() {
                    // Under several seats no new share frees the key: a share supersedes only its own seat's
                    // shares by naming them (P439).
                    let revoke = if keep.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "; or the seats revoke all but one of them, each its own with `ratchet unshare`, \
                             keeping {}",
                            kept_words(tips.len(), signs)
                        )
                    };
                    return Some(format!(
                        "{who} holds no seat in this ledger, and its newest live shares, {them}, are under seats \
                         {}, and {why}, so the client signs under none. A share supersedes only its own seat's \
                         shares by naming them, so no seat's new share frees the key, and a seat hands it to \
                         another only by revoking its own. On the machine that runs the key, `ratchet key seat \
                         <seat>` names the seat it speaks for, and the client then signs only under that seat's \
                         shares{revoke} (decisions P412, P418, P425, P435, P437, P439)",
                        and_list(&seats.iter().map(String::as_str).collect::<Vec<_>>()),
                    ));
                }
                // Revoking all but one names only the ones kept that would then be signed under, and what the
                // client then signs under (P435, P451).
                let revoke = if keep.is_empty() {
                    String::new()
                } else {
                    format!(
                        "revokes all but one of them with `ratchet unshare`, keeping {}, and gives each revoked \
                         one's intent a key of its own where its work goes on (P412); or ",
                        kept_words(tips.len(), signs)
                    )
                };
                Some(format!(
                    "{who} holds no seat in this ledger, and its newest live shares, {them}, were made beside one \
                     another, none naming another, and {why}, so the client signs under none. A \
                     member {revoke}{}makes the key a new share carrying every check its live shares with events \
                     left carry, \
                     which names them all and so is then its newest (decisions P412, P418, P420, P425, P429, \
                     P435{}){}",
                    once_named(*wide, room),
                    if *wide > MAX_SEEN {
                        ", P442, P451"
                    } else {
                        ", P451"
                    },
                    if *wide > MAX_SEEN {
                        room.rest()
                    } else {
                        String::new()
                    },
                ))
            }
            KeyChoice::Sheds {
                newest,
                beside,
                alone,
            } => {
                let missing: BTreeSet<&Digest> = beside.iter().flat_map(|(_, m)| m).collect();
                let them = shorts(beside.iter().map(|(s, _)| &s.id));
                let newest = hex::short(&newest.id);
                Some(format!(
                    "{who} holds share(s) {them}, with events left, carrying check(s) {} its newest live \
                     share, {newest}, doesn't: a proposal carries the checks on its own share's path and no \
                     other share's, so the client signs under none of them. A member revokes {them}, leaving \
                     {newest} to sign under, with `ratchet unshare`; or makes the key a new share carrying every \
                     check its live shares with events left carry, which is then its newest{} (decisions P399, \
                     P412, P420, P435)",
                    shorts(missing.into_iter()),
                    if *alone {
                        format!("; or revokes {newest} and gives its intent a key of its own")
                    } else {
                        String::new()
                    },
                ))
            }
        }
    }

    /// Whether the key is stuck: the client signs nothing for it, though a live share of it has events left.
    pub fn stuck(&self) -> bool {
        match self {
            KeyChoice::None | KeyChoice::Signs(_) => false,
            KeyChoice::RunOut { left, .. } => !left.is_empty(),
            KeyChoice::Sheds { .. } | KeyChoice::Split { .. } => true,
        }
    }
}

/// What a new share for a key, carrying some checks on its path, leaves beside it ([`State::beside`], P413).
#[derive(Clone, Debug, Default)]
pub struct Beside {
    /// The key's live shares with events left carrying checks the new one wouldn't, with those checks: each
    /// refuses it.
    pub blocks: Vec<(KeyShare, BTreeSet<Digest>)>,
    /// The key's live shares with events left carrying no check the new one won't, the same checks or fewer:
    /// each stays live, and the client won't sign under it once the new one is the newest, as where an
    /// intent is made ready again (P399, P436).
    pub stays: Vec<KeyShare>,
    /// The key's live shares with events left under other seats than the new one's: the new one supersedes
    /// none of them, so while any is live the key is split by seat, unless the machine that runs it names
    /// the seat it speaks for (P439).
    pub others: Vec<KeyShare>,
    /// Each of the key's newest shares, of all it has held, that has run out or was cut, by an `unshare`, a
    /// charter's `ended/` entry or a block ending, carrying checks the new one wouldn't, with those checks, by
    /// id: the key's work goes under the new one from now on and carries none of them (P413, P421). Its
    /// `live` says which: live, it ran out; one both cut and run out was cut.
    pub gone: Vec<(KeyShare, BTreeSet<Digest>)>,
}

/// What an `unshare` the client signs honors on the chains under the share (P420, P423). A cut drops every
/// event under its grant, or under any grant below it, that it doesn't honor, and honoring an event honors
/// those before it on its chain and the shares on its path (blocks §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Honor {
    /// The last event of each chain under the share and under every share below it: what was signed stands,
    /// and nothing signed after counts. The default; refused where the body would be past 64 KiB.
    All,
    /// The last event of the share's own chain alone: what the share's key signed stands, the shares it made
    /// among it, and every event signed under a share below it is dropped, as for a misused key.
    Own,
    /// Nothing: every event signed under the share or below it is dropped, as for a stolen key.
    None,
}

impl Honor {
    /// `all`, `own` or `none`.
    pub fn parse(text: &str) -> Result<Honor> {
        match text {
            "all" => Ok(Honor::All),
            "own" => Ok(Honor::Own),
            "none" => Ok(Honor::None),
            other => Err(Error::new(format!(
                "--honor takes all, own or none, not `{other}`"
            ))),
        }
    }
}

/// What some of a key's shares name of one another, read once ([`State::reach`], P418, P456). The shares are
/// read in groups, one key's shares a group ([`State::reach_in`], P445): a share's names are read only among
/// its own group's. What is kept is linear in the shares and their ancestry: for each share, whether another
/// of its group under its seat names it, and whether another of its group does, so each key's newest are read
/// off a bit a share; and each event of the ancestry of groups of two shares or more, with its references
/// among it. What a share names, its row, is never kept for every share: a refusal, a keep or a plan reads
/// the rows of the shares it asks of, in walks of at most [`BATCH`] shares at a time, each holding a bit for
/// each of them an event it walks, and [`Reach::names`] keeps the last row it read.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    /// Each share read, by its bit; a group's bits are one run.
    bit: BTreeMap<Digest, usize>,
    /// Each bit's share.
    at: Vec<Member>,
    /// The ancestry walked, at or after the lowest share of a group of two or more, in admission order: where
    /// each event's references among it start in `to`, one more than its count.
    from: Vec<u32>,
    /// Each event's references among the ancestry, by place there.
    to: Vec<u32>,
    /// For each bit: 1 where another share of its group under its seat names it, 2 where another of its group
    /// does, under any seat.
    named: Vec<u8>,
    /// The last row [`Reach::names`] read: a bit, and the bits of its group it names, from the group's first.
    row: std::cell::RefCell<Option<(usize, Vec<u64>)>>,
}

/// A share a reach read.
#[derive(Clone, Copy, Debug)]
struct Member {
    /// Its id.
    id: Digest,
    /// Its group's first bit, and how many its group has.
    first: usize,
    len: usize,
    /// Where it is in the ancestry walked; none where its group is one share, which names no other.
    place: Option<usize>,
    /// Its seat, as its grant reads it.
    seat: Option<Digest>,
}

/// How many shares, or sets of shares, one walk of a reach reads at once: what the walk holds is at most this
/// many bits for each event it walks (P456).
const BATCH: usize = 512;

/// How many of a plan's newest shares' rows are read in one walk, the next it would revoke, cheapest first.
const ROWS_AHEAD: usize = 64;

/// What a member revokes first where a key's newest live shares under a seat are more than the 64 a share can
/// name (formats §3, P429), so that a new share can then be signed: a plan, tried as P435 tries a remedy
/// ([`Reach::room`], P442). Revoking a newest share brings up each older share only it names, as newest
/// beside the rest, so each is revoked with it; the plan takes, one at a time, the newest share whose
/// revoking costs fewest, itself and the older ones only it names then, until at most 64 are left. Empty
/// where none is past 64.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// The shares to revoke, each newest share followed by the older ones only it names.
    pub revoke: Vec<Digest>,
    /// How many of them are newest.
    pub newest: usize,
}

impl Room {
    /// The plan, said after "revokes": how many, how many of them newest, and their ids in the plan's order,
    /// each newest share as the plan takes it followed by the older ones only it names; past 16, the first
    /// 16, the rest said by [`Room::rest`] at the end of the message, so every id is named and revoking
    /// exactly them frees the key in one pass (P451).
    pub fn words(&self) -> String {
        let n = self.revoke.len();
        let older = n.saturating_sub(self.newest);
        let mut ids = shorts(self.revoke.iter().take(PLAN_INLINE));
        if n > PLAN_INLINE {
            ids.push_str(&format!(
                ", and the {} listed after this message",
                n.saturating_sub(PLAN_INLINE)
            ));
        }
        format!(
            "{n} of them first with `ratchet unshare`, {} of the newest{}: {ids}",
            self.newest,
            if older == 0 {
                String::new()
            } else {
                format!(
                    " and {older} older share(s) only they name, which would otherwise come up as newest \
                     beside the rest"
                )
            },
        )
    }

    /// The plan's ids past the first 16, after the message they end: a line saying what they are, then one
    /// id a line, in the plan's order. Empty where the plan is 16 or fewer.
    pub fn rest(&self) -> String {
        let more: Vec<String> = self
            .revoke
            .iter()
            .skip(PLAN_INLINE)
            .map(|id| format!("\n  {}", hex::short(id)))
            .collect();
        if more.is_empty() {
            return String::new();
        }
        format!(
            "\nthe plan's other {} share(s) to revoke, in its order:{}",
            more.len(),
            more.concat()
        )
    }
}

/// How many of a plan's ids a refusal names in its sentence; the rest go on lines of their own (P451).
const PLAN_INLINE: usize = 16;

/// The tips kept, said after "keeping" (P435, P451): each the client would sign under were the rest revoked,
/// with the share it then signs under where that is not the tip but an older share only the revoked tips
/// named, which comes up as newest above it.
fn kept_words(tips: usize, signs: &[(Digest, Digest)]) -> String {
    let older = |(k, o): &(Digest, Digest)| {
        format!(
            "{}; the client then signs under {}, the older share only the revoked tips named",
            hex::short(k),
            hex::short(o)
        )
    };
    let all_self = signs.iter().all(|(k, o)| k == o);
    match signs {
        [] => String::new(),
        [one] if one.0 == one.1 => format!("{}, which is then its newest to sign under", hex::short(&one.0)),
        [one] => older(one),
        _ if all_self && signs.len() == tips => "any one, which is then its newest to sign under".to_string(),
        _ if all_self => format!(
            "one of {}, which is then its newest to sign under",
            shorts(signs.iter().map(|(k, _)| k))
        ),
        _ => format!(
            "one of {}",
            signs
                .iter()
                .map(|(k, o)| if k == o {
                    hex::short(k)
                } else {
                    format!(
                        "{} (the client then signs under {}, the older share only the revoked tips named)",
                        hex::short(k),
                        hex::short(o)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Sets bit `n` of a bit set.
fn set(bits: &mut [u64], n: usize) {
    if let Some(word) = bits.get_mut(n / 64) {
        *word |= 1u64.wrapping_shl((n % 64) as u32);
    }
}

/// Whether bit `n` of a bit set is set.
fn has(bits: &[u64], n: usize) -> bool {
    bits.get(n / 64)
        .is_some_and(|word| word & 1u64.wrapping_shl((n % 64) as u32) != 0)
}

/// The bits set in a bit set, lowest first.
fn ones(bits: &[u64]) -> impl Iterator<Item = usize> + '_ {
    bits.iter().enumerate().flat_map(|(w, word)| {
        let mut x = *word;
        std::iter::from_fn(move || {
            if x == 0 {
                return None;
            }
            let low = x.trailing_zeros() as usize;
            x &= x.wrapping_sub(1);
            Some(w.saturating_mul(64).saturating_add(low))
        })
    })
}

impl Reach {
    /// The references of the event at a place in the ancestry walked, by place there.
    fn refs_of(&self, j: usize) -> impl Iterator<Item = usize> + '_ {
        let start = self.from.get(j).map_or(0, |x| *x as usize);
        let end = self
            .from
            .get(j.saturating_add(1))
            .map_or(0, |x| *x as usize);
        self.to
            .get(start..end)
            .unwrap_or_default()
            .iter()
            .map(|r| *r as usize)
    }

    /// The bits of a bit's group.
    fn group(&self, n: usize) -> std::ops::Range<usize> {
        self.at
            .get(n)
            .map_or(0..0, |m| m.first..m.first.saturating_add(m.len))
    }

    /// One walk down from `seeds`, each a place in the ancestry and a label below `words` x 64, sorted by
    /// place, through their ancestry at or after `floor`: `found` is told, for each of `targets` (places,
    /// ascending) the walk reaches, its index there and the labels of the seeds that reach it, never its own.
    /// It holds `words` words for each event of the span walked.
    fn sweep(
        &self,
        floor: usize,
        seeds: &[(usize, usize)],
        words: usize,
        targets: &[usize],
        found: &mut dyn FnMut(usize, &[u64]),
    ) {
        let Some(top) = seeds.iter().map(|s| s.0).filter(|j| *j >= floor).max() else {
            return;
        };
        let span = top.saturating_sub(floor).saturating_add(1);
        let mut seen = vec![0u64; span.div_ceil(64)];
        let mut stack: Vec<usize> = seeds.iter().map(|s| s.0).filter(|j| *j >= floor).collect();
        while let Some(j) = stack.pop() {
            let k = j.saturating_sub(floor);
            if has(&seen, k) {
                continue;
            }
            set(&mut seen, k);
            stack.extend(self.refs_of(j).filter(|r| *r >= floor));
        }
        let mut acc = vec![0u64; span.saturating_mul(words)];
        let mut out = vec![0u64; words];
        let mut t = targets.partition_point(|x| *x <= top);
        let mut s = seeds.partition_point(|x| x.0 <= top);
        for k in (0..span).rev() {
            if !has(&seen, k) {
                continue;
            }
            let j = floor.saturating_add(k);
            let at = k.saturating_mul(words);
            out.fill(0);
            {
                let cur = acc.get(at..at.saturating_add(words)).unwrap_or_default();
                while let Some(i) = t.checked_sub(1)
                    && targets.get(i).is_some_and(|x| *x >= j)
                {
                    if targets.get(i) == Some(&j) {
                        found(i, cur);
                    }
                    t = i;
                }
                for (x, y) in out.iter_mut().zip(cur) {
                    *x = *y;
                }
            }
            while let Some(i) = s.checked_sub(1)
                && let Some(&(place, label)) = seeds.get(i)
                && place >= j
            {
                if place == j {
                    set(&mut out, label);
                }
                s = i;
            }
            if out.iter().all(|w| *w == 0) {
                continue;
            }
            for r in self.refs_of(j).filter(|r| *r >= floor) {
                let at = r.saturating_sub(floor).saturating_mul(words);
                if let Some(dst) = acc.get_mut(at..at.saturating_add(words)) {
                    for (x, y) in dst.iter_mut().zip(&out) {
                        *x |= *y;
                    }
                }
            }
        }
    }

    /// For each of these sets of shares, by bit, which of its shares another of the same set names, directly
    /// or through what it names: one walk ([`Reach::sweep`]) for every [`BATCH`] sets, each set a label.
    fn named_within(&self, sets: &[Vec<usize>]) -> Vec<Vec<bool>> {
        let mut out: Vec<Vec<bool>> = sets.iter().map(|s| vec![false; s.len()]).collect();
        for (n, batch) in sets.chunks(BATCH).enumerate() {
            let base = n.saturating_mul(BATCH);
            // Each member, by place: its set in the batch and where it is in the set.
            let mut members: Vec<(usize, usize, usize)> = Vec::new();
            for (s, set) in batch.iter().enumerate() {
                for (pos, b) in set.iter().enumerate() {
                    if let Some(place) = self.at.get(*b).and_then(|m| m.place) {
                        members.push((place, s, pos));
                    }
                }
            }
            members.sort_unstable();
            let seeds: Vec<(usize, usize)> = members.iter().map(|(p, s, _)| (*p, *s)).collect();
            let targets: Vec<usize> = members.iter().map(|m| m.0).collect();
            let floor = targets.first().copied().unwrap_or(0);
            self.sweep(
                floor,
                &seeds,
                batch.len().div_ceil(64),
                &targets,
                &mut |i, bits| {
                    if let Some(&(_, s, pos)) = members.get(i)
                        && has(bits, s)
                        && let Some(x) = out
                            .get_mut(base.saturating_add(s))
                            .and_then(|v| v.get_mut(pos))
                    {
                        *x = true;
                    }
                },
            );
        }
        out
    }

    /// What each of these shares, by bit, names of its own group's, directly or through what it names: `found`
    /// is told each one's index here and each bit it names. One walk for every [`BATCH`] of them; no row is
    /// kept here.
    fn rows(&self, sources: &[usize], found: &mut dyn FnMut(usize, usize)) {
        for (n, chunk) in sources.chunks(BATCH).enumerate() {
            let base = n.saturating_mul(BATCH);
            let mut seeds: Vec<(usize, usize)> = Vec::new();
            let mut groups: BTreeSet<usize> = BTreeSet::new();
            for (i, b) in chunk.iter().enumerate() {
                if let Some(m) = self.at.get(*b)
                    && let Some(place) = m.place
                {
                    seeds.push((place, i));
                    groups.insert(m.first);
                }
            }
            seeds.sort_unstable();
            let mut targets: Vec<(usize, usize)> = groups
                .iter()
                .flat_map(|first| self.group(*first))
                .filter_map(|b| self.at.get(b).and_then(|m| m.place).map(|p| (p, b)))
                .collect();
            targets.sort_unstable();
            let places: Vec<usize> = targets.iter().map(|t| t.0).collect();
            let floor = places.first().copied().unwrap_or(0);
            self.sweep(
                floor,
                &seeds,
                chunk.len().div_ceil(64),
                &places,
                &mut |i, bits| {
                    let Some(&(_, named)) = targets.get(i) else {
                        return;
                    };
                    let mine = self.group(named);
                    for l in ones(bits) {
                        if chunk.get(l).is_some_and(|src| mine.contains(src)) {
                            found(base.saturating_add(l), named);
                        }
                    }
                },
            );
        }
    }

    /// Whether `later` names `earlier`, directly or through what it names; false for either not read, and for
    /// two of different groups, as two keys' shares, whose names of one another are never read (P445). The
    /// row it reads is kept until another is asked for, so asking of one share against many walks once.
    pub fn names(&self, later: &Digest, earlier: &Digest) -> bool {
        let (Some(&l), Some(&e)) = (self.bit.get(later), self.bit.get(earlier)) else {
            return false;
        };
        let mine = self.group(l);
        if l == e || !mine.contains(&e) {
            return false;
        }
        let mut row = self.row.borrow_mut();
        if row.as_ref().is_none_or(|(b, _)| *b != l) {
            let mut bits = vec![0u64; mine.len().div_ceil(64)];
            self.rows(&[l], &mut |_, named| {
                set(&mut bits, named.saturating_sub(mine.start));
            });
            *row = Some((l, bits));
        }
        row.as_ref()
            .is_some_and(|(_, bits)| has(bits, e.saturating_sub(mine.start)))
    }

    /// The shares of `earlier`'s group that name it, directly or through what they name: one walk up from it
    /// through the ancestry, a bit an event.
    pub fn namers(&self, earlier: &Digest) -> BTreeSet<Digest> {
        let Some(e) = self.bit.get(earlier).copied() else {
            return BTreeSet::new();
        };
        let Some(low) = self.at.get(e).and_then(|m| m.place) else {
            return BTreeSet::new();
        };
        let members: Vec<(usize, Digest)> = self
            .group(e)
            .filter_map(|b| self.at.get(b))
            .filter_map(|m| m.place.map(|p| (p, m.id)))
            .filter(|(p, _)| *p > low)
            .collect();
        let top = members.iter().map(|m| m.0).max().unwrap_or(low);
        let span = top.saturating_sub(low).saturating_add(1);
        let mut reached = vec![0u64; span.div_ceil(64)];
        set(&mut reached, 0);
        for k in 1..span {
            let j = low.saturating_add(k);
            if self
                .refs_of(j)
                .any(|r| r >= low && has(&reached, r.saturating_sub(low)))
            {
                set(&mut reached, k);
            }
        }
        members
            .into_iter()
            .filter(|(p, _)| has(&reached, p.saturating_sub(low)))
            .map(|(_, id)| id)
            .collect()
    }

    /// Of these shares, those no other of them under the same seat names, in the order given (P418, P439): a
    /// share under one seat never supersedes another seat's by naming it, so each seat's newest are among
    /// them, whichever names which.
    pub fn newest_by_seat(&self, shares: &[KeyShare]) -> Vec<KeyShare> {
        let refs: Vec<&KeyShare> = shares.iter().collect();
        self.newest_of(&refs).into_iter().cloned().collect()
    }

    /// What a member revokes first where these shares' newest under a seat are past 64 ([`Room`], P442):
    /// for each such seat, one newest share at a time, the one whose revoking costs fewest, itself and the
    /// older shares only it names of the newest left, the lower id of equal costs, until 64 are left. So
    /// revoking every share named frees the key from the cap, where revoking as many newest as were past 64
    /// brought up the older ones only they named (R8-3 of K1's eighth round).
    pub fn room(&self, shares: &[KeyShare]) -> Room {
        let refs: Vec<&KeyShare> = shares.iter().collect();
        self.room_of(&refs)
    }

    /// [`Reach::room`] over shares held elsewhere. For each older share it keeps how many newest left name it
    /// and the sum of their indexes, so the one newest naming an older share alone is known without its row;
    /// the rows of the newest are read in walks of [`BATCH`] to count, and then of the next [`ROWS_AHEAD`]
    /// to revoke, so what it holds is linear in the shares (P456).
    fn room_of(&self, shares: &[&KeyShare]) -> Room {
        let mut out = Room::default();
        let seats: BTreeSet<Digest> = shares.iter().map(|s| s.seat).collect();
        for seat in seats {
            let mine: Vec<&KeyShare> = shares.iter().copied().filter(|s| s.seat == seat).collect();
            let tips = self.newest_of(&mine);
            let over = tips.len().saturating_sub(MAX_SEEN);
            if over == 0 {
                continue;
            }
            let tip_ids: BTreeSet<Digest> = tips.iter().map(|s| s.id).collect();
            let older: Vec<&KeyShare> = mine
                .iter()
                .copied()
                .filter(|s| !tip_ids.contains(&s.id))
                .collect();
            let older_at: BTreeMap<usize, usize> = older
                .iter()
                .enumerate()
                .filter_map(|(i, o)| self.bit.get(&o.id).map(|b| (*b, i)))
                .collect();
            // Each newest share's bit, by its index among the newest.
            let tip_bits: Vec<(usize, usize)> = tips
                .iter()
                .enumerate()
                .filter_map(|(t, s)| self.bit.get(&s.id).map(|b| (t, *b)))
                .collect();
            let sources: Vec<usize> = tip_bits.iter().map(|x| x.1).collect();
            // For each older one, how many newest left name it, and the sum of their indexes.
            let mut count: Vec<usize> = vec![0; older.len()];
            let mut sum: Vec<usize> = vec![0; older.len()];
            self.rows(&sources, &mut |i, named| {
                if let (Some(&(t, _)), Some(&o)) = (tip_bits.get(i), older_at.get(&named))
                    && let (Some(c), Some(x)) = (count.get_mut(o), sum.get_mut(o))
                {
                    *c = c.saturating_add(1);
                    *x = x.saturating_add(t);
                }
            });
            // For each newest, how many older ones it alone names.
            let mut only: Vec<usize> = vec![0; tips.len()];
            for (c, x) in count.iter().zip(&sum) {
                if *c == 1
                    && let Some(n) = only.get_mut(*x)
                {
                    *n = n.saturating_add(1);
                }
            }
            // Costs only rise as newest shares go, so one popped at its cost is the cheapest.
            let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(usize, Digest, usize)>> =
                tips.iter()
                    .enumerate()
                    .map(|(t, s)| {
                        std::cmp::Reverse((
                            only.get(t).copied().unwrap_or(0).saturating_add(1),
                            s.id,
                            t,
                        ))
                    })
                    .collect();
            // The rows read ahead: for a newest share, the older ones it names, a bit each.
            let mut ahead: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
            let mut done = 0usize;
            while done < over
                && let Some(std::cmp::Reverse((cost, id, t))) = heap.pop()
            {
                let now = only.get(t).copied().unwrap_or(0).saturating_add(1);
                if now > cost {
                    heap.push(std::cmp::Reverse((now, id, t)));
                    continue;
                }
                if !ahead.contains_key(&t) {
                    // This one and the next the plan would take, cheapest first, read in one walk.
                    let mut next: Vec<(usize, Digest, usize)> = heap.iter().map(|r| r.0).collect();
                    next.sort_unstable();
                    let mut want: Vec<usize> = vec![t];
                    want.extend(
                        next.iter()
                            .map(|x| x.2)
                            .filter(|x| !ahead.contains_key(x))
                            .take(ROWS_AHEAD.saturating_sub(1)),
                    );
                    let want_bits: Vec<(usize, usize)> = want
                        .iter()
                        .filter_map(|x| {
                            tips.get(*x)
                                .and_then(|s| self.bit.get(&s.id))
                                .map(|b| (*x, *b))
                        })
                        .collect();
                    let bits: Vec<usize> = want_bits.iter().map(|w| w.1).collect();
                    let mut rows: Vec<Vec<u64>> =
                        vec![vec![0; older.len().div_ceil(64)]; bits.len()];
                    self.rows(&bits, &mut |i, named| {
                        if let Some(&o) = older_at.get(&named)
                            && let Some(row) = rows.get_mut(i)
                        {
                            set(row, o);
                        }
                    });
                    for x in &want {
                        ahead.insert(*x, Vec::new());
                    }
                    for ((x, _), row) in want_bits.into_iter().zip(rows) {
                        ahead.insert(x, row);
                    }
                }
                let named: Vec<usize> = ahead
                    .remove(&t)
                    .map(|r| ones(&r).collect())
                    .unwrap_or_default();
                out.revoke.push(id);
                out.newest = out.newest.saturating_add(1);
                done = done.saturating_add(1);
                let mut gone: Vec<usize> = named
                    .iter()
                    .copied()
                    .filter(|o| count.get(*o) == Some(&1))
                    .collect();
                for o in &named {
                    if let (Some(c), Some(x)) = (count.get_mut(*o), sum.get_mut(*o)) {
                        *c = c.saturating_sub(1);
                        *x = x.saturating_sub(t);
                        if *c == 1
                            && let Some(n) = only.get_mut(*x)
                        {
                            *n = n.saturating_add(1);
                        }
                    }
                }
                gone.sort_by_key(|i| older.get(*i).map(|s| s.id));
                out.revoke
                    .extend(gone.iter().filter_map(|i| older.get(*i)).map(|s| s.id));
            }
        }
        out
    }

    /// [`Reach::newest_by_seat`] over shares held elsewhere.
    fn newest_of<'s>(&self, shares: &[&'s KeyShare]) -> Vec<&'s KeyShare> {
        self.unnamed(shares, true)
    }

    /// Of these shares, those no other of them names, in the order given, whatever their seats (P418).
    pub fn newest(&self, shares: &[KeyShare]) -> Vec<KeyShare> {
        let refs: Vec<&KeyShare> = shares.iter().collect();
        self.unnamed(&refs, false).into_iter().cloned().collect()
    }

    /// Of these shares, those no other of them names, under the same seat where `by_seat`, in the order
    /// given. Where they are every share of a group, under the seats read, it is the bit kept for each; of
    /// some of a group, one walk for every [`BATCH`] of their sets ([`Reach::named_within`]).
    fn unnamed<'s>(&self, shares: &[&'s KeyShare], by_seat: bool) -> Vec<&'s KeyShare> {
        let mut by_group: BTreeMap<usize, BTreeMap<usize, Option<Digest>>> = BTreeMap::new();
        for s in shares {
            if let Some(&b) = self.bit.get(&s.id)
                && let Some(m) = self.at.get(b)
            {
                by_group
                    .entry(m.first)
                    .or_default()
                    .insert(b, by_seat.then_some(s.seat));
            }
        }
        let mut named: BTreeSet<usize> = BTreeSet::new();
        let mut sets: Vec<Vec<usize>> = Vec::new();
        let flag = if by_seat { 1u8 } else { 2u8 };
        for (first, bits) in &by_group {
            let whole = bits.len() == self.group(*first).len()
                && bits
                    .iter()
                    .all(|(b, side)| !by_seat || self.at.get(*b).is_some_and(|m| m.seat == *side));
            if whole {
                named.extend(
                    bits.keys()
                        .filter(|b| self.named.get(**b).is_some_and(|f| f & flag != 0)),
                );
                continue;
            }
            let mut sides: BTreeMap<Option<Digest>, Vec<usize>> = BTreeMap::new();
            for (b, side) in bits {
                sides.entry(*side).or_default().push(*b);
            }
            sets.extend(sides.into_values().filter(|v| v.len() > 1));
        }
        for (set, flags) in sets.iter().zip(self.named_within(&sets)) {
            named.extend(set.iter().zip(flags).filter(|(_, f)| *f).map(|(b, _)| *b));
        }
        shares
            .iter()
            .copied()
            .filter(|s| !self.bit.get(&s.id).is_some_and(|b| named.contains(b)))
            .collect()
    }
}

/// How a refusal names a new share's remedy where the key holds `wide` newest live shares: a share names
/// at most 64 (formats §3), so past that a member revokes some first, as `room` plans, each cut one never
/// counting (P419, P429, P442). Before "makes the key a new share".
fn first_revoke(wide: usize, room: &Room) -> String {
    // The plan's ids past 16 go after the message, by `Room::rest` (P451).
    if wide > MAX_SEEN && !room.revoke.is_empty() {
        format!(
            "With {wide} newest, more than the {MAX_SEEN} a share can name (formats §3), a member revokes {}, \
             then ",
            room.words()
        )
    } else {
        "A member ".to_string()
    }
}

/// The same, after "or" in a list of remedies: what comes first past 64.
fn once_named(wide: usize, room: &Room) -> String {
    if wide > MAX_SEEN && !room.revoke.is_empty() {
        format!(
            "once a member revokes {}, the {wide} newest being more than the {MAX_SEEN} a share can name \
             (formats §3), ",
            room.words()
        )
    } else {
        String::new()
    }
}

/// What one choice among a key's shares reads once ([`State::key_choice`]): the key's shares, the reach that
/// read them, and the records of an intent naming each, read at the first comparison that needs them.
struct Among<'s> {
    all: &'s [&'s KeyShare],
    reach: &'s Reach,
    records: std::cell::OnceCell<BTreeMap<Digest, BTreeSet<(String, String)>>>,
}

/// Every check these shares with events left carry.
fn left_union<'s>(shares: impl Iterator<Item = &'s KeyShare>) -> BTreeSet<Digest> {
    shares
        .filter(|s| s.left())
        .flat_map(|s| s.carries.iter().copied())
        .collect()
}

/// Phrases joined as a sentence lists them: `a`, `a and b`, `a, b and c`.
fn and_list(parts: &[&str]) -> String {
    match parts.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// Short ids, joined.
fn shorts<'a>(ids: impl Iterator<Item = &'a Digest>) -> String {
    ids.map(hex::short).collect::<Vec<_>>().join(", ")
}

/// One event, as read.
pub struct Loaded {
    /// Its id.
    pub id: Digest,
    /// The event.
    pub event: Event,
    /// Its claimed time, in milliseconds; never read by the kernel.
    pub time: i64,
}

/// A block on a commons' chain, with the manifest it gives and the revision it names.
#[derive(Clone)]
pub struct BlockInfo {
    /// Its id.
    pub id: Digest,
    /// Its height; genesis is 0.
    pub height: usize,
    /// A valid report of it, the lowest id; for genesis, the ledger id.
    pub event: Digest,
    /// The report.
    pub report: Option<Report>,
    /// The manifest after it.
    pub manifest: Manifest,
    /// The outside id: a revision in the domain.
    pub revision: Option<String>,
}

/// Everything held, admitted.
pub struct State {
    /// The local version read.
    pub head: Option<String>,
    /// Its listing.
    pub listing: Listing,
    /// Genesis.
    pub genesis: Genesis,
    /// What genesis says.
    pub charter: Charter,
    /// The kernel.
    pub ledger: Ledger,
    /// Every event, in admission order.
    pub events: Vec<Loaded>,
    index: BTreeMap<Digest, usize>,
    /// Content kept by digest.
    pub details: BTreeMap<Digest, Vec<u8>>,
    /// Stored bytes that aren't events here, with why.
    pub unadmitted: Vec<(String, String)>,
}

/// Why stored bytes wait: what they name isn't in the store.
const LACKS: &str = "held: it refers to events this store lacks";
/// Why stored bytes that name the ledger id as an event never will be one here.
const NEVER_HELD: &str = "held: it refers to the ledger id as an event, which no event is";

/// The kernel's refusal, said.
pub(crate) fn refusal(r: &Refused) -> String {
    match r {
        Refused::NotAnEvent(why) => format!("not an event: {why:?}"),
        Refused::Held(v) => format!("held for kernel version {v}"),
        Refused::Missing(_) => LACKS.into(),
    }
}

/// Offers stored events, sorted by claimed time and path, to the kernel, which keeps what waits for what it
/// refers to and admits it once that is held (formats §3, Waiting); what is never admitted goes to
/// `unadmitted` with its reason. Everything offered is in memory already, so nothing bounds what waits. With
/// `checks`, read for this many events, each event offered with a record of its signature's check (formats
/// §3, Kept checks), which gives the answers and the order offering it alone gives, and a record kept of each
/// admitted whose signature the kernel checked: one that had none, or whose record didn't stand. What it
/// admitted, with each one's claimed time, in the order the kernel took them.
fn admit_all(
    ledger: &mut Ledger,
    pending: Vec<(String, Vec<u8>, i64)>,
    unadmitted: &mut Vec<(String, String)>,
    checks: Option<&Checks>,
) -> Vec<(Digest, i64)> {
    ledger.set_bounds(Bounds::NONE);
    if let Some(c) = checks {
        c.load(&ledger.genesis().id, pending.len());
    }
    let mut admitted: Vec<Digest> = Vec::new();
    let mut times: BTreeMap<Digest, i64> = BTreeMap::new();
    for (path, wire, time) in pending {
        let id = Event::open(&wire).map(|(body, _)| Digest::of(kernel::id::EVENT, &body));
        if let Some(id) = id {
            times.insert(id, time);
        }
        let given = id.zip(checks).and_then(|(id, c)| c.given(&id));
        let offered = match &given {
            Some(v) => ledger.offer_verified(&wire, b"", 0, v),
            None => ledger.offer(&wire, b"", 0),
        };
        match offered {
            Offered::Admitted(id) => admitted.push(id),
            Offered::Waiting(_) => {}
            Offered::Unkept(..) => unadmitted.push((path, NEVER_HELD.into())),
            Offered::Refused(r) => unadmitted.push((path, refusal(&r))),
        }
    }
    let drained = ledger.drain();
    admitted.extend(drained.admitted);
    for (copy, r) in drained.refused {
        unadmitted.push((store::event_path(&copy.id), refusal(&r)));
    }
    for copy in ledger.release(|_| false) {
        unadmitted.push((store::event_path(&copy.id), LACKS.into()));
    }
    if let Some(c) = checks {
        c.keep(ledger, &admitted);
    }
    admitted
        .into_iter()
        .map(|id| (id, times.get(&id).copied().unwrap_or(0)))
        .collect()
}

fn claimed_time(body: &[u8]) -> i64 {
    match cbor::decode(body) {
        Ok(Value::Map(mut m)) => match m.take(7) {
            Some(Value::Int(t)) => t,
            _ => 0,
        },
        _ => 0,
    }
}

impl State {
    /// Loads a version of the store (the local one if none), and admits everything in it.
    pub fn load(store: &dyn Store, at: Option<&str>) -> Result<State> {
        let head = match at {
            Some(c) => Some(c.to_string()),
            None => store.local()?,
        };
        let version = head.clone().ok_or_else(|| {
            Error::new(
                "no ratchet ledger here: run `ratchet init`, or `ratchet sync` to fetch the team's",
            )
        })?;
        let listing = store.listing(&version)?;
        let genesis_id = listing
            .get(store::GENESIS)
            .ok_or_else(|| Error::new("the store has no genesis"))?;
        let event_paths: Vec<(&String, &String)> = listing
            .iter()
            .filter(|(p, _)| p.starts_with("events/"))
            .collect();
        let detail_paths: Vec<(&String, &String)> = listing
            .iter()
            .filter(|(p, _)| p.starts_with("details/"))
            .collect();
        let mut ids = vec![genesis_id.clone()];
        ids.extend(event_paths.iter().map(|(_, o)| (*o).clone()));
        ids.extend(detail_paths.iter().map(|(_, o)| (*o).clone()));
        let mut blobs = store.read(&ids)?.into_iter();
        let genesis_bytes = blobs.next().ok_or_else(|| Error::new("no genesis"))?;
        let genesis = Genesis::read(&genesis_bytes)
            .ok_or_else(|| Error::new("the stored genesis isn't a ledger this kernel reads"))?;
        let charter = Charter::read(&genesis)?;
        let mut ledger = Ledger::new(genesis.clone());
        let mut pending: Vec<(String, Vec<u8>, i64)> = Vec::new();
        let mut unadmitted_paths: Vec<(String, String)> = Vec::new();
        for (path, _) in &event_paths {
            let wire = blobs
                .next()
                .ok_or_else(|| Error::new("the store ended early"))?;
            // Only at its own path: the same event under another spelling would be a second copy.
            let canonical = Event::open(&wire).is_some_and(|(body, _)| {
                store::event_path(&Digest::of(kernel::id::EVENT, &body)) == **path
            });
            if !canonical {
                unadmitted_paths.push(((*path).clone(), "not at its own path".to_string()));
                continue;
            }
            let time = Event::open(&wire).map_or(0, |(body, _)| claimed_time(&body));
            pending.push(((*path).clone(), wire, time));
        }
        let mut details = BTreeMap::new();
        for (path, _) in &detail_paths {
            let bytes = blobs
                .next()
                .ok_or_else(|| Error::new("the store ended early"))?;
            if let Some(d) = path.strip_prefix("details/").and_then(hex::parse_digest)
                && store::detail_path(&d) == **path
            {
                details.insert(d, bytes);
            }
        }
        pending.sort_by_key(|(p, _, t)| (*t, p.clone()));
        let mut unadmitted = unadmitted_paths;
        let admitted = admit_all(&mut ledger, pending, &mut unadmitted, store.checks());
        // In the order passes over them, sorted by claimed time and path, would admit them: each in the pass
        // where the last of what it names is in, which readers that take the first of something see.
        let admitted: Vec<Loaded> = admitted
            .into_iter()
            .filter_map(|(id, time)| {
                let event = ledger.event(&id)?.clone();
                Some(Loaded { id, event, time })
            })
            .collect();
        let mut events = Vec::new();
        let mut index = BTreeMap::new();
        for (_, l) in advance::order(&ledger, &[], &[], &BTreeMap::new(), admitted) {
            index.insert(l.id, events.len());
            events.push(l);
        }
        Ok(State {
            head,
            listing,
            genesis,
            charter,
            ledger,
            events,
            index,
            details,
            unadmitted,
        })
    }

    /// The ledger's id.
    pub fn lid(&self) -> Digest {
        self.genesis.id
    }

    /// Everything judged on the ledger's one line.
    pub fn view(&self) -> Result<View<'_>> {
        let lines = self.ledger.lines();
        let [tip] = lines.as_slice() else {
            return Err(Error::new(format!(
                "the charter has forked into {} lines; this trial follows one. See docs/blocks.md §2",
                lines.len()
            )));
        };
        self.ledger
            .line(tip)
            .ok_or_else(|| Error::new("the ledger's line can't be read"))
    }

    /// An event by id.
    pub fn event(&self, id: &Digest) -> Option<&Loaded> {
        self.index.get(id).and_then(|at| self.events.get(*at))
    }

    /// The seat a grant is, or is under: its voice's seat.
    pub fn seat_of(&self, grant: &Digest) -> Option<Digest> {
        if self.charter.seat(grant).is_some() {
            return Some(*grant);
        }
        let l = self.event(grant)?;
        matches!(l.event.body, Body::Share(_))
            .then_some(l.event.under)
            .and_then(|up| self.seat_of(&up))
    }

    /// The seat a grant is or is under, by name.
    pub fn who(&self, grant: &Digest) -> String {
        self.seat_of(grant)
            .and_then(|s| self.charter.seat_name(&s).map(str::to_string))
            .unwrap_or_else(|| format!("grant {}", hex::short(grant)))
    }

    /// Whether a grant is a share.
    pub fn is_share(&self, grant: &Digest) -> bool {
        self.event(grant)
            .is_some_and(|l| matches!(l.event.body, Body::Share(_)))
    }

    /// Where an event is in the order this client admits what it holds ([`State::events`]): each event after
    /// everything it names, in the passes a load makes over the events sorted by claimed time and id, and
    /// the same whether the state was loaded or advanced.
    pub fn admitted_at(&self, id: &Digest) -> Option<usize> {
        self.index.get(id).copied()
    }

    /// The live shares made for a key on a view's line, in admission order: each full there and live as the
    /// kernel reads it ([`View::live`]: sound, and no grant on its path cut or ended, by a revocation, a charter
    /// block ending its seat, an `ended/` entry or a block ending), with what it carries and how many events it
    /// signed. A share that is cut, or under a grant that is, is neither signed under nor in the way (P411).
    /// Which is newest is read from what each names ([`State::newest`]), never from this order, which claimed
    /// time sorts where neither names the other (P418).
    pub fn key_shares(&self, view: &View, key: &kernel::PublicKey) -> Vec<KeyShare> {
        let mut out = self.key_shares_ever(view, key);
        out.retain(|s| s.live);
        out
    }

    /// Every share a key has held, live or cut, each sound and fully admitted, in admission order: what
    /// [`State::key_shares`] gives, and those since cut by an `unshare`, a charter's `ended/` entry or a
    /// block ending (P421).
    pub fn key_shares_ever(&self, view: &View, key: &kernel::PublicKey) -> Vec<KeyShare> {
        self.shares_ever_of(view, std::slice::from_ref(key))
            .pop()
            .unwrap_or_default()
    }

    /// [`State::key_shares_ever`] for each of these keys, in the order given, read together: one pass over
    /// the events finds every key's shares, and one more counts the events each signed, so a sync reading
    /// every share key reads the events twice, never once per share (R8-1 of K1's eighth round, P440).
    pub fn shares_ever_of(&self, view: &View, keys: &[kernel::PublicKey]) -> Vec<Vec<KeyShare>> {
        let at: BTreeMap<Vec<u8>, usize> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| (cbor::encode(&k.value()), i))
            .collect();
        let mut out: Vec<Vec<KeyShare>> = vec![Vec::new(); keys.len()];
        let mut place: BTreeMap<Digest, (usize, usize)> = BTreeMap::new();
        for l in &self.events {
            if let Body::Share(s) = &l.event.body
                && let Some(&k) = at.get(&cbor::encode(&s.key.value()))
                && view.level(&l.id) == Some(kernel::Level::Full)
                && let Some(g) = self.ledger.grant(&l.id).filter(|g| g.sound)
                && let Some(list) = out.get_mut(k)
            {
                place.insert(l.id, (k, list.len()));
                list.push(KeyShare {
                    id: l.id,
                    used: 0,
                    max: s.max_events(),
                    carries: g.obligations.iter().map(|o| o.id).collect(),
                    live: view.live(&l.id),
                    seat: g.seat,
                });
            }
        }
        for l in &self.events {
            if let Some(&(k, i)) = place.get(&l.event.under)
                && let Some(s) = out.get_mut(k).and_then(|list| list.get_mut(i))
            {
                s.used = s.used.saturating_add(1);
            }
        }
        out
    }

    /// The ids of the obligations a proposal under a grant carries: those every share on its path lists, from
    /// the seat down, as the kernel reads them (judging §2, P409). None for a seat.
    pub fn carries(&self, grant: &Digest) -> BTreeSet<Digest> {
        self.ledger
            .grant(grant)
            .map(|g| g.obligations.iter().map(|o| o.id).collect())
            .unwrap_or_default()
    }

    /// What these events, a key's shares, name of one another (P418, P432, P456): [`State::reach_in`] with the
    /// shares one group.
    pub fn reach(&self, ids: &[Digest]) -> Reach {
        self.reach_in(&[ids])
    }

    /// What shares name of one another, read in groups, each key's shares a group, as a sync reads every key's
    /// at once (P440, P445, P456). It keeps, for each share, whether another of its group under its seat names
    /// it, directly or through what it names, and whether another of its group does, and the ancestry of the
    /// groups of two shares or more at or after the lowest of them, each event with its references among it:
    /// so it holds about a bit a share and a few words an event of that ancestry, whatever the shape, and a
    /// group of one share, as each key's of R9-1's shape, reads nothing. The bits are read in walks down that
    /// ancestry, one for every [`BATCH`] sets of a group's shares under a seat, each walk holding at most a bit
    /// for each set it reads and each event of the span it walks, never a bit set per share of every share
    /// (R9-1 of K1's ninth round, R10-1 of its tenth). Events are in admission order, each after everything it
    /// names, so nothing below a walk's lowest share is walked, and nothing that none of its shares names
    /// (R7-3 of K1's seventh round). Every event held here is walked through, a cut one, one under a share that
    /// isn't sound, or one of a kind that is no share; a seat names nothing. What a share names of the others
    /// is read only where asked ([`Reach::names`], [`Reach::room`]). A share in two groups is read in the
    /// first.
    pub fn reach_in(&self, groups: &[&[Digest]]) -> Reach {
        let mut bit: BTreeMap<Digest, usize> = BTreeMap::new();
        let mut at: Vec<Member> = Vec::new();
        for ids in groups {
            let first = bit.len();
            for d in *ids {
                if self.admitted_at(d).is_some() && !bit.contains_key(d) {
                    bit.insert(*d, bit.len());
                    at.push(Member {
                        id: *d,
                        first,
                        len: 0,
                        place: None,
                        seat: self.ledger.grant(d).map(|g| g.seat),
                    });
                }
            }
            let len = bit.len().saturating_sub(first);
            for m in at.iter_mut().skip(first) {
                m.len = len;
            }
        }
        // The shares of groups of two or more, by admission place: only they can name another of their group.
        let wide: Vec<(usize, usize)> = at
            .iter()
            .enumerate()
            .filter(|(_, m)| m.len > 1)
            .filter_map(|(n, m)| self.admitted_at(&m.id).map(|j| (j, n)))
            .collect();
        let (Some(floor), Some(top)) = (
            wide.iter().map(|w| w.0).min(),
            wide.iter().map(|w| w.0).max(),
        ) else {
            return Reach {
                bit,
                named: vec![0; at.len()],
                at,
                ..Reach::default()
            };
        };
        // Their ancestry at or after the lowest, a bit a place of the span.
        let span = top.saturating_sub(floor).saturating_add(1);
        let mut in_it = vec![0u64; span.div_ceil(64)];
        let mut stack: Vec<usize> = wide.iter().map(|w| w.0).collect();
        while let Some(j) = stack.pop() {
            let k = j.saturating_sub(floor);
            if j < floor || has(&in_it, k) {
                continue;
            }
            set(&mut in_it, k);
            if let Some(l) = self.events.get(j) {
                stack.extend(l.event.refs().iter().filter_map(|r| self.admitted_at(r)));
            }
        }
        let held: Vec<usize> = ones(&in_it).map(|k| floor.saturating_add(k)).collect();
        let place = |j: usize| held.binary_search(&j).ok();
        let mut from: Vec<u32> = Vec::with_capacity(held.len().saturating_add(1));
        let mut to: Vec<u32> = Vec::new();
        for j in &held {
            from.push(u32::try_from(to.len()).unwrap_or(u32::MAX));
            if let Some(l) = self.events.get(*j) {
                to.extend(
                    l.event
                        .refs()
                        .iter()
                        .filter_map(|r| self.admitted_at(r))
                        .filter_map(place)
                        .map(|k| u32::try_from(k).unwrap_or(u32::MAX)),
                );
            }
        }
        from.push(u32::try_from(to.len()).unwrap_or(u32::MAX));
        for (j, n) in &wide {
            if let Some(m) = at.get_mut(*n) {
                m.place = place(*j);
            }
        }
        let mut reach = Reach {
            bit,
            at,
            from,
            to,
            named: Vec::new(),
            row: std::cell::RefCell::new(None),
        };
        // Each group's sets: its shares under each seat holding two or more, and all of them where they are
        // under two seats or more.
        let mut sets: Vec<Vec<usize>> = Vec::new();
        let mut kinds: Vec<u8> = Vec::new();
        let mut first = 0usize;
        while first < reach.at.len() {
            let range = reach.group(first);
            let next = range.end.max(first.saturating_add(1));
            if range.len() > 1 {
                let mut seats: BTreeMap<Option<Digest>, Vec<usize>> = BTreeMap::new();
                for b in range.clone() {
                    if let Some(m) = reach.at.get(b) {
                        seats.entry(m.seat).or_default().push(b);
                    }
                }
                let several = seats.len() > 1;
                for set in seats.into_values().filter(|v| v.len() > 1) {
                    sets.push(set);
                    kinds.push(if several { 1 } else { 3 });
                }
                if several {
                    sets.push(range.collect());
                    kinds.push(2);
                }
            }
            first = next;
        }
        let mut named = vec![0u8; reach.at.len()];
        for ((set, flags), kind) in sets.iter().zip(reach.named_within(&sets)).zip(kinds) {
            for (b, f) in set.iter().zip(flags) {
                if f && let Some(x) = named.get_mut(*b) {
                    *x |= kind;
                }
            }
        }
        reach.named = named;
        reach
    }

    /// Whether `later` names `earlier`, directly or through what it names: so it was made after it, by a
    /// signer that held it, whatever either claims (P418). One walk; a caller asking of many pairs reads one
    /// [`State::reach`] of them all.
    pub fn names_back(&self, later: &Digest, earlier: &Digest) -> bool {
        self.reach(&[*later, *earlier]).names(later, earlier)
    }

    /// Of a key's shares, the newest: those no other of them under the same seat names, directly or through
    /// what it names, in the order given (P418, P439). Each of the rest is named by one of these under its
    /// seat. One walk.
    pub fn newest(&self, shares: &[KeyShare]) -> Vec<KeyShare> {
        let ids: Vec<Digest> = shares.iter().map(|s| s.id).collect();
        self.reach(&ids).newest_by_seat(shares)
    }

    /// The seat a key's seat setting names (P439): a seat of this ledger by name, from genesis or, for one
    /// a charter block made, read off the grant of a share under it. None where no seat has the name.
    pub fn seat_named(&self, name: &str) -> Option<Digest> {
        if let Some(s) = self.charter.seats.iter().find(|s| s.name == name) {
            return Some(s.id);
        }
        self.events
            .iter()
            .filter(|l| matches!(l.event.body, Body::Share(_)))
            .filter_map(|l| self.ledger.grant(&l.id))
            .find(|g| g.seat_name == name.as_bytes())
            .map(|g| g.seat)
    }

    /// A seat's name, as a share under it reads it.
    fn seat_text(&self, seat: &Digest) -> String {
        self.charter.seat_name(seat).map_or_else(
            || {
                self.ledger.grant(seat).map_or_else(
                    || format!("grant {}", hex::short(seat)),
                    |g| String::from_utf8_lossy(&g.seat_name).into_owned(),
                )
            },
            str::to_string,
        )
    }

    /// Which of a key's shares the client signs under (P412, P418, P425): its newest live share, the one no
    /// other live share of the key names. Of several such, none naming another, it refuses, in this order:
    /// where every one has run out, as run out, naming the lowest id; where one has run out carrying a check
    /// none of those with events left carries, as run out, naming it, the lowest id of such, since signing
    /// under another would fall back from it; where none with events left carries every check the others with
    /// events left carry, as split, naming what each lacks; where those with events left are under different
    /// seats, as split, whatever they carry, naming the seat and what each lacks (P437); and where several
    /// carry them, carrying the same checks, and differ in another respect ([`State::shares_differ`]), as
    /// split, naming what differs. Otherwise it takes
    /// the one carrying them, the lowest id of several that are the same share in every respect. Then, where
    /// that one has run out it signs under none, never an older one; and where another live share with
    /// events left carries a check it doesn't, under none either, since the key's work under it would carry
    /// none of it. No value a signer chooses, a claimed time or an id, decides. A share is newer only than
    /// the shares under its own seat it names, so several seats' newest are each among the key's newest,
    /// whichever names which (P439). This is the choice where the key names no seat it speaks for.
    pub fn key_choice(&self, view: &View, key: &kernel::PublicKey) -> KeyChoice {
        self.key_choice_as(view, key, None)
    }

    /// [`State::key_choice`] where the key's local config names the seat it speaks for (P439): among that
    /// seat's live shares alone, every other seat's passed over, never signed under nor in the way. With
    /// none, among every live share of the key.
    pub fn key_choice_as(
        &self,
        view: &View,
        key: &kernel::PublicKey,
        seat: Option<&Digest>,
    ) -> KeyChoice {
        self.key_choices(view, &[(*key, seat.copied())])
            .pop()
            .unwrap_or(KeyChoice::None)
    }

    /// [`State::key_choice_as`] for each of these keys, each with the seat it speaks for or none, in the order
    /// given, read together, as a sync reads every share key: their shares in one pass over the events
    /// ([`State::shares_ever_of`]), and what they all name in one [`State::reach_in`], each key's shares a
    /// group, so what a share names of another key's is never kept. So a sync costs about one reach, never one
    /// per key, where each key's share a client signs names the frontier and so reaches the whole ledger above
    /// the key's oldest (R8-1 of K1's eighth round, P440), and holds about a bit a share and a few words an
    /// event of their ancestry, whatever the shape (R9-1 and R10-1 of its ninth and tenth rounds, P445, P456).
    pub fn key_choices(
        &self,
        view: &View,
        keys: &[(kernel::PublicKey, Option<Digest>)],
    ) -> Vec<KeyChoice> {
        let publics: Vec<kernel::PublicKey> = keys.iter().map(|(k, _)| *k).collect();
        let live: Vec<Vec<KeyShare>> = self
            .shares_ever_of(view, &publics)
            .into_iter()
            .zip(keys)
            .map(|(mut shares, (_, seat))| {
                shares.retain(|s| s.live && seat.is_none_or(|x| s.seat == x));
                shares
            })
            .collect();
        let ids: Vec<Vec<Digest>> = live
            .iter()
            .map(|shares| shares.iter().map(|s| s.id).collect())
            .collect();
        let groups: Vec<&[Digest]> = ids.iter().map(Vec::as_slice).collect();
        let reach = self.reach_in(&groups);
        live.into_iter()
            .map(|shares| self.choice_among(shares, &reach, true))
            .collect()
    }

    /// [`State::key_choice`] among these live shares of one key, by a reach that read them all. Its refusal's
    /// remedies of revoking are each tried, by the same choice among the shares they would leave, so it names
    /// only those that free the key (P435); each try is read off that reach, never a reach of its own (P441).
    fn choice_among(&self, shares: Vec<KeyShare>, reach: &Reach, remedies: bool) -> KeyChoice {
        let all: Vec<&KeyShare> = shares.iter().collect();
        let among = Among {
            all: &all,
            reach,
            records: std::cell::OnceCell::new(),
        };
        let tips = reach.newest_of(&all);
        let left = left_union(all.iter().copied());
        self.choose(&among, remedies.then_some(all.as_slice()), tips, &left)
    }

    /// The choice among some of a key's live shares, `tips` their newest and `left` every check those with
    /// events left carry, as [`State::key_choice`] says. With `shares`, the shares themselves, the refusal is
    /// built whole, each remedy tried (P435); without, only whether the client signs is read, as a try of a
    /// remedy reads it, so nothing is listed and no remedy tried: a try costs about what its newest number,
    /// never what the key's shares do (R8-2 of K1's eighth round, P441).
    fn choose(
        &self,
        among: &Among<'_>,
        shares: Option<&[&KeyShare]>,
        tips: Vec<&KeyShare>,
        left: &BTreeSet<Digest>,
    ) -> KeyChoice {
        let listed = |pick: &dyn Fn(&KeyShare) -> bool| -> Vec<KeyShare> {
            shares
                .unwrap_or_default()
                .iter()
                .filter(|s| pick(s))
                .map(|s| (*s).clone())
                .collect()
        };
        let seat_names = |tips: &[&KeyShare]| {
            if shares.is_some() {
                self.seat_names(tips.iter().map(|s| &s.seat))
            } else {
                Vec::new()
            }
        };
        let wide = tips.len();
        let room = || {
            if shares.is_some() && wide > MAX_SEEN {
                among.reach.room_of(among.all)
            } else {
                Room::default()
            }
        };
        let newest: &KeyShare = match tips.as_slice() {
            [] => return KeyChoice::None,
            [one] => one,
            _ => {
                let with: Vec<&KeyShare> = tips.iter().copied().filter(|s| s.left()).collect();
                let union = left_union(with.iter().copied());
                if with.is_empty() {
                    match tips.iter().copied().min_by_key(|s| s.id) {
                        Some(s) => s,
                        None => return KeyChoice::None,
                    }
                } else if let Some(out) = tips
                    .iter()
                    .copied()
                    .filter(|s| !s.left() && !s.carries.is_subset(&union))
                    .min_by_key(|s| s.id)
                {
                    // A newest share run out, carrying a check no newest share with events left does: the key's
                    // work under any other would carry none of it (R6-3 of K1's sixth round).
                    return KeyChoice::RunOut {
                        newest: out.clone(),
                        left: listed(&|s| s.id != out.id && s.left()),
                        wide,
                        room: room(),
                        seats: seat_names(tips.as_slice()),
                    };
                } else {
                    let full: Vec<&KeyShare> = with
                        .iter()
                        .copied()
                        .filter(|s| s.carries == union)
                        .collect();
                    let split = |tips: Vec<(KeyShare, BTreeSet<Digest>)>,
                                 differs: Vec<&'static str>,
                                 seats: Vec<String>| {
                        let mut tips = tips;
                        tips.sort_by_key(|(s, _)| s.id);
                        let signs = match shares {
                            Some(all) => {
                                let list: Vec<&KeyShare> = tips.iter().map(|(s, _)| s).collect();
                                self.keeping(among, all, &list)
                            }
                            None => Vec::new(),
                        };
                        KeyChoice::Split {
                            tips,
                            differs,
                            wide,
                            room: room(),
                            keep: signs.iter().map(|(k, _)| *k).collect(),
                            signs,
                            seats,
                        }
                    };
                    let lacking = |of: &[&KeyShare]| -> Vec<(KeyShare, BTreeSet<Digest>)> {
                        if shares.is_none() {
                            return Vec::new();
                        }
                        of.iter()
                            .map(|s| {
                                (
                                    (*s).clone(),
                                    union.difference(&s.carries).copied().collect(),
                                )
                            })
                            .collect()
                    };
                    // Newest shares under different seats, whatever they carry: the one signed under decides
                    // whose voice the key's work is, so none is taken over another, as one carrying more
                    // would take a key from the seat that made it (D24 of K1's seventh round, P437).
                    let seats: BTreeSet<&Digest> = with.iter().map(|s| &s.seat).collect();
                    if seats.len() > 1 && !full.is_empty() {
                        let differs = if shares.is_some() {
                            let ids: Vec<Digest> = with.iter().map(|s| s.id).collect();
                            self.differ_among(among, &ids)
                        } else {
                            Vec::new()
                        };
                        return split(lacking(&with), differs, seat_names(with.as_slice()));
                    }
                    if full.is_empty() {
                        return split(lacking(&with), Vec::new(), seat_names(with.as_slice()));
                    }
                    let ids: Vec<Digest> = full.iter().map(|s| s.id).collect();
                    let differs = self.differ_among(among, &ids);
                    if !differs.is_empty() {
                        // The same checks, and another respect the one signed under would decide (R6-4).
                        let same = if shares.is_some() {
                            full.iter()
                                .map(|s| ((*s).clone(), BTreeSet::new()))
                                .collect()
                        } else {
                            Vec::new()
                        };
                        return split(same, differs, Vec::new());
                    }
                    match full.into_iter().min_by_key(|s| s.id) {
                        Some(s) => s,
                        None => return KeyChoice::None,
                    }
                }
            }
        };
        if !newest.left() {
            return KeyChoice::RunOut {
                newest: newest.clone(),
                left: listed(&|s| s.id != newest.id && s.left()),
                wide,
                room: room(),
                seats: seat_names(tips.as_slice()),
            };
        }
        // No other share with events left carries a check the newest doesn't: every check they carry, its own
        // among them, is one it carries.
        if left.is_subset(&newest.carries) {
            return KeyChoice::Signs(newest.clone());
        }
        let Some(all) = shares else {
            return KeyChoice::Sheds {
                newest: newest.clone(),
                beside: Vec::new(),
                alone: false,
            };
        };
        let beside: Vec<(KeyShare, BTreeSet<Digest>)> = all
            .iter()
            .filter(|s| s.id != newest.id && s.left())
            .filter_map(|s| {
                let missing: BTreeSet<Digest> =
                    s.carries.difference(&newest.carries).copied().collect();
                (!missing.is_empty()).then(|| ((*s).clone(), missing))
            })
            .collect();
        // Revoking the newest: what is left, its newest read off the same reach.
        let rest: Vec<&KeyShare> = all.iter().copied().filter(|s| s.id != newest.id).collect();
        let alone = matches!(
            self.choose(
                among,
                None,
                among.reach.newest_of(&rest),
                &left_union(rest.iter().copied()),
            ),
            KeyChoice::Signs(_)
        );
        KeyChoice::Sheds {
            newest: newest.clone(),
            beside,
            alone,
        }
    }

    /// Of `list`, newest shares of a split key, those the client would sign under were the rest of the list
    /// revoked (P435). Once they are, a share is newest where no share left under its seat names it: the tip
    /// kept, and of the shares not in the list, those none of the others under its seat names, unless the tip
    /// kept, under that seat, names it. So each try is read off one reach and one OR of what the shares not in
    /// the list name, never a reach of its own, and the list is looked up in a set (R8-2 of K1's eighth round,
    /// P441). Each with the share the client then signs under: the tip, or an older share only the rest of
    /// the list named (P451). What each tip of the list names is read in walks of [`BATCH`] tips, never kept
    /// for them all (P456).
    fn keeping(
        &self,
        among: &Among<'_>,
        all: &[&KeyShare],
        list: &[&KeyShare],
    ) -> Vec<(Digest, Digest)> {
        let listed: BTreeSet<Digest> = list.iter().map(|s| s.id).collect();
        let rest: Vec<&KeyShare> = all
            .iter()
            .copied()
            .filter(|s| !listed.contains(&s.id))
            .collect();
        let up = among.reach.newest_of(&rest);
        let rest_left = left_union(rest.iter().copied());
        let up_at: BTreeMap<usize, usize> = up
            .iter()
            .enumerate()
            .filter_map(|(i, c)| among.reach.bit.get(&c.id).map(|b| (*b, i)))
            .collect();
        let mut out = Vec::new();
        // What each tip of the list names of `up`, read for BATCH tips at a time (P456).
        for chunk in list.chunks(BATCH) {
            let bits: Vec<(usize, usize)> = chunk
                .iter()
                .enumerate()
                .filter_map(|(i, k)| among.reach.bit.get(&k.id).map(|b| (i, *b)))
                .collect();
            let sources: Vec<usize> = bits.iter().map(|x| x.1).collect();
            let mut names: Vec<Vec<u64>> = vec![vec![0; up.len().div_ceil(64)]; chunk.len()];
            among.reach.rows(&sources, &mut |i, named| {
                if let Some(&c) = up_at.get(&named)
                    && let Some(row) = bits.get(i).and_then(|(k, _)| names.get_mut(*k))
                {
                    set(row, c);
                }
            });
            for (k, row) in chunk.iter().copied().zip(&names) {
                let mut tips: Vec<&KeyShare> = vec![k];
                tips.extend(
                    up.iter()
                        .enumerate()
                        .filter(|(i, c)| !(c.seat == k.seat && has(row, *i)))
                        .map(|(_, c)| *c),
                );
                let mut left = rest_left.clone();
                if k.left() {
                    left.extend(k.carries.iter().copied());
                }
                if let KeyChoice::Signs(s) = self.choose(among, None, tips, &left) {
                    out.push((k.id, s.id));
                }
            }
        }
        out
    }

    /// The names of these seats, where they are several; none where they are one.
    fn seat_names<'d>(&self, seats: impl Iterator<Item = &'d Digest>) -> Vec<String> {
        let seats: BTreeSet<&Digest> = seats.collect();
        if seats.len() < 2 {
            return Vec::new();
        }
        let mut names: Vec<String> = seats.into_iter().map(|s| self.seat_text(s)).collect();
        names.sort();
        names
    }

    /// What differs between shares carrying the same checks, each a phrase, none where they are the same
    /// share in every respect but their ids and paths (P425): their capabilities, as a set, their order and
    /// repeats left out (P433), their `max-events` or block
    /// endings, whether they may share, the seat whose voice they are, and the intents their makers recorded
    /// for them, each an event of a kind in [`INTENTS`] whose body's `share` names the share, read with the
    /// share's own id left out (P431).
    pub fn shares_differ(&self, shares: &[Digest]) -> Vec<&'static str> {
        let wanted: BTreeSet<Digest> = shares.iter().copied().collect();
        self.differ_with(shares, &self.records_of(&wanted))
    }

    /// [`State::shares_differ`] in a choice, the records of every share of the key read once, at the first
    /// comparison that needs them (P441).
    fn differ_among(&self, among: &Among<'_>, shares: &[Digest]) -> Vec<&'static str> {
        let records = among.records.get_or_init(|| {
            let ids: BTreeSet<Digest> = among.all.iter().map(|s| s.id).collect();
            self.records_of(&ids)
        });
        self.differ_with(shares, records)
    }

    /// [`State::shares_differ`], with each share's records.
    fn differ_with(
        &self,
        shares: &[Digest],
        records: &BTreeMap<Digest, BTreeSet<(String, String)>>,
    ) -> Vec<&'static str> {
        let grants: Vec<Granted> = shares.iter().filter_map(|d| self.ledger.grant(d)).collect();
        let none = BTreeSet::new();
        let records: Vec<&BTreeSet<(String, String)>> = shares
            .iter()
            .map(|d| records.get(d).unwrap_or(&none))
            .collect();
        let apart = |same: &dyn Fn(&Granted, &Granted) -> bool| {
            grants
                .split_first()
                .is_some_and(|(first, rest)| rest.iter().any(|g| !same(first, g)))
        };
        let mut out = Vec::new();
        // Capabilities as a set: their order and repeats grant nothing more (P433).
        let within = |x: &Granted, y: &Granted| x.caps.iter().all(|c| y.caps.contains(c));
        if apart(&|a, b| within(a, b) && within(b, a)) {
            out.push("their capabilities");
        }
        if apart(&|a, b| a.max_events == b.max_events) {
            out.push("their `max-events` endings");
        }
        if apart(&|a, b| a.at_blocks == b.at_blocks) {
            out.push("their block endings");
        }
        if apart(&|a, b| a.may_share == b.may_share) {
            out.push("whether they may share");
        }
        if apart(&|a, b| a.seat == b.seat) {
            out.push("the seat whose voice they are");
        }
        if records
            .split_first()
            .is_some_and(|(first, rest)| rest.iter().any(|r| r != first))
        {
            out.push("what their makers recorded naming them, as an intent");
        }
        out
    }

    /// The records of an intent that each share's maker signed naming it: events of a kind that records one
    /// ([`INTENTS`]) whose body's `share` is the share's id, never an event that names it only by its
    /// references, as the maker's next event does through `prev`. Each kind and body, its text with the
    /// share's id written `$share` (P425, P431).
    /// For each of these shares, read in one pass over the events.
    fn records_of(
        &self,
        shares: &BTreeSet<Digest>,
    ) -> BTreeMap<Digest, BTreeSet<(String, String)>> {
        let by_text: BTreeMap<String, (Digest, Digest)> = shares
            .iter()
            .filter_map(|d| self.event(d).map(|l| (hex::digest(d), (*d, l.event.under))))
            .collect();
        let mut out: BTreeMap<Digest, BTreeSet<(String, String)>> = BTreeMap::new();
        if by_text.is_empty() {
            return out;
        }
        for l in &self.events {
            if !INTENTS.contains(&l.event.kind.as_str()) {
                continue;
            }
            let Body::Unknown(v) = &l.event.body else {
                continue;
            };
            let body = json::to_json(v);
            if let Some(id) = body.get("share").and_then(Json::as_str)
                && let Some((share, maker)) = by_text.get(id)
                && l.event.under == *maker
            {
                out.entry(*share)
                    .or_default()
                    .insert((l.event.kind.clone(), body.to_string().replace(id, "$share")));
            }
        }
        out
    }

    /// What a new share for a key under a seat would leave beside it, carrying these checks on its path
    /// (P413). The client names every live share of its key under that seat in a share it signs, and the
    /// newest that were cut (P419, P426), so it is after each one its signer holds, and its seat's newest where
    /// none is made beside it; a share under another seat it supersedes by naming nothing (P439), so only the
    /// seat's own shares refuse it or stay live beside it, and the others' live ones with events left are
    /// noted. What the key's work leaves behind is read from the newest of every share it has held, under every
    /// seat, so each newest share that was cut is noted as one run out is (P421).
    pub fn beside(
        &self,
        view: &View,
        key: &kernel::PublicKey,
        carries: &BTreeSet<Digest>,
        seat: &Digest,
    ) -> Beside {
        let ever = self.key_shares_ever(view, key);
        let mut out = Beside::default();
        // Every seat's newest that ran out or was cut, by what anything names, as the client names each cut
        // one: what the key's work leaves behind, whichever seat's share it was (P421, P426). Read across seats,
        // unlike a summary's (P462): once a share names another seat's cut one, the draft has noted it, and no
        // later draft notes it again (B58).
        let ids: Vec<Digest> = ever.iter().map(|s| s.id).collect();
        for newest in self
            .reach(&ids)
            .newest(&ever)
            .into_iter()
            .filter(|s| !s.live || !s.left())
        {
            let missing: BTreeSet<Digest> = newest.carries.difference(carries).copied().collect();
            if !missing.is_empty() {
                out.gone.push((newest, missing));
            }
        }
        out.gone.sort_by_key(|(s, _)| s.id);
        for s in ever.into_iter().filter(|s| s.live && s.left()) {
            if s.seat != *seat {
                out.others.push(s);
                continue;
            }
            let missing: BTreeSet<Digest> = s.carries.difference(carries).copied().collect();
            if missing.is_empty() {
                out.stays.push(s);
            } else {
                out.blocks.push((s, missing));
            }
        }
        out
    }

    /// An `unshare` of a share by a grant honoring every chain under it ([`Honor::All`]), as this client signs
    /// one by default (P420): [`State::unshare_honoring`].
    pub fn unshare(&self, by: &Digest, share: &Digest) -> Result<(Value, usize)> {
        self.unshare_honoring(by, share, Honor::All)
    }

    /// An `unshare` of a share by a grant, as this client signs one (P420, P423), and how many chains it
    /// honors. It is refused exactly where the kernel would admit it and end nothing (formats §4, P393): where
    /// the event isn't a share here, where the share isn't sound, and where `by` isn't above it, on its path
    /// from its seat to it, the share itself not included. With [`Honor::All`] it honors the last event of
    /// each chain under the share and under every share below it, so what was signed there stands and nothing
    /// signed after it counts; where that body would be past the 64 KiB the kernel reads of one (formats §3),
    /// the kernel would refuse it and cut nothing, so it is refused, naming [`Honor::Own`], which honors the
    /// share's own chain alone, and [`Honor::None`], which honors nothing; each always fits.
    pub fn unshare_honoring(
        &self,
        by: &Digest,
        share: &Digest,
        honor: Honor,
    ) -> Result<(Value, usize)> {
        let short = hex::short(share);
        let above = self.above(share)?;
        if !above.contains(by) {
            return Err(Error::new(format!(
                "{} isn't above share {short}: only a grant on its path, the seat that made it or a share \
                 between, may revoke it, and an `unshare` by any other would be admitted and end nothing \
                 (formats §4, decisions P393, P420)",
                self.who(by)
            )));
        }
        // The share and every share below it, each after its parent in admission order; or the share alone,
        // or nothing.
        let mut below: BTreeSet<Digest> = BTreeSet::new();
        if honor != Honor::None {
            below.insert(*share);
        }
        if honor == Honor::All {
            for l in &self.events {
                if matches!(l.event.body, Body::Share(_)) && below.contains(&l.event.under) {
                    below.insert(l.id);
                }
            }
        }
        // The last event of each chain; of two at its top, the lower id.
        let mut last: BTreeMap<Digest, (u64, Digest)> = BTreeMap::new();
        for l in self
            .events
            .iter()
            .filter(|l| below.contains(&l.event.under))
        {
            let top = last.entry(l.event.under).or_insert((l.event.seq, l.id));
            if l.event.seq > top.0 || (l.event.seq == top.0 && l.id < top.1) {
                *top = (l.event.seq, l.id);
            }
        }
        let mut honor = cbor::Map::new();
        for (chain, (_, event)) in &last {
            honor.insert(chain.value(), event.value());
        }
        let body = crate::constitution::fields([(0, share.value()), (1, Value::Map(honor))]);
        let size = cbor::encode(&body).len();
        if size > kernel::event::MAX_BODY {
            return Err(Error::new(format!(
                "an `unshare` of share {short} honoring the last event of each of the {} chains under it and \
                 below it is {size} bytes, past the {} bytes the kernel reads of a body (formats §3): the kernel would \
                 refuse it and cut nothing, so nothing is signed. Honor less: `ratchet unshare {short} --honor \
                 own` honors the share's own chain alone, so what was signed under the shares below it is \
                 dropped, and `--honor none` honors nothing, dropping what was signed under the share too \
                 (decisions P420, P423)",
                last.len(),
                kernel::event::MAX_BODY,
            )));
        }
        Ok((body, last.len()))
    }

    /// The grants above a share, on its path from its seat to it, the share itself left out, seat first: those
    /// whose `unshare` of it the kernel reads as a cut (formats §4). Refused where none could be: where the
    /// event isn't a share here, an `unshare` of it being admitted and ending nothing (P393); and where the
    /// share isn't sound, so it is no valid share and nothing under it is covered (formats §4, blocks §4), as
    /// the kernel reads no grant above it (P420, O126).
    pub fn above(&self, share: &Digest) -> Result<Vec<Digest>> {
        let short = hex::short(share);
        if !self.is_share(share) {
            return Err(Error::new(format!(
                "{short} isn't a share here: an `unshare` of it would be admitted and end nothing (formats §4, \
                 decisions P393, P420)"
            )));
        }
        let Some(grant) = self.ledger.grant(share).filter(|g| g.sound) else {
            return Err(Error::new(format!(
                "share {short} isn't sound, so it is no valid share, nothing under it is covered, and an \
                 `unshare` of it would end nothing (formats §4, blocks §4, decisions P420)"
            )));
        };
        Ok(grant
            .path
            .split_last()
            .map_or_else(Vec::new, |(_, above)| above.to_vec()))
    }

    /// The live grants a key holds above a share, its seat or shares made for it on the share's path, seat
    /// first: the grants its holder may revoke the share under (P420, P427). Refused as [`State::above`] is.
    pub fn grants_above(
        &self,
        view: &View,
        key: &kernel::PublicKey,
        share: &Digest,
    ) -> Result<Vec<Digest>> {
        Ok(self
            .above(share)?
            .into_iter()
            .filter(|g| self.ledger.grant(g).is_some_and(|x| x.key == *key) && view.live(g))
            .collect())
    }

    /// [`State::grants_above`] where the key speaks for a seat (P439): only its grants under that seat, so a
    /// key never revokes under another seat's share.
    pub fn grants_above_as(
        &self,
        view: &View,
        key: &kernel::PublicKey,
        share: &Digest,
        seat: Option<&Digest>,
    ) -> Result<Vec<Digest>> {
        let mut out = self.grants_above(view, key, share)?;
        if let Some(seat) = seat {
            out.retain(|g| self.ledger.grant(g).is_some_and(|x| x.seat == *seat));
        }
        Ok(out)
    }

    /// The keys holding a share and no seat, as agents' keys do, each once.
    pub fn share_keys(&self) -> Vec<kernel::PublicKey> {
        let mut out: Vec<kernel::PublicKey> = Vec::new();
        let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
        for l in &self.events {
            if let Body::Share(s) = &l.event.body
                && seen.insert(cbor::encode(&s.key.value()))
                && self.charter.seat_by_key(&s.key).is_empty()
            {
                out.push(s.key);
            }
        }
        out
    }

    /// Content kept by digest.
    pub fn detail(&self, d: &Digest) -> Option<Vec<u8>> {
        self.details.get(d).cloned()
    }

    /// The events no other event refers to: what a new event should say it has seen.
    pub fn frontier(&self) -> Vec<Digest> {
        let mut cited: BTreeSet<Digest> = BTreeSet::new();
        for l in &self.events {
            cited.extend(l.event.refs());
        }
        self.events
            .iter()
            .map(|l| l.id)
            .filter(|id| !cited.contains(id))
            .collect()
    }

    /// A commons' chain, from genesis, with each block's manifest and revision.
    pub fn chain(&self, view: &View, commons: &str) -> Result<Vec<BlockInfo>> {
        let (ids, halted) = view
            .chain(commons.as_bytes())
            .ok_or_else(|| Error::new(format!("`{commons}` isn't a commons of this ledger")))?;
        if halted {
            let _ = std::io::Write::write_all(
                &mut std::io::stderr(),
                format!(
                    "warning: `{commons}` is halted: two blocks were reported at one height. A charter \
                     block must pin one (docs/blocks.md §5)\n"
                )
                .as_bytes(),
            );
        }
        let mut reports: BTreeMap<Digest, (Digest, Report)> = BTreeMap::new();
        for l in &self.events {
            if let Body::Block(r) = &l.event.body
                && let Some((block, _, _)) = self.ledger.report_of(&l.id)
            {
                let entry = reports.entry(block).or_insert((l.id, r.clone()));
                if l.id < entry.0 {
                    *entry = (l.id, r.clone());
                }
            }
        }
        let mut out = Vec::new();
        let mut manifest = Manifest::new();
        for (height, id) in ids.iter().enumerate() {
            if *id == self.lid() {
                out.push(BlockInfo {
                    id: *id,
                    height,
                    event: *id,
                    report: None,
                    manifest: manifest.clone(),
                    revision: None,
                });
                continue;
            }
            let (event, report) = reports.get(id).cloned().ok_or_else(|| {
                Error::new(format!("block {} has no report here", hex::short(id)))
            })?;
            manifest = manifest
                .apply(&report.change)
                .ok_or_else(|| Error::new("a block's change doesn't apply"))?;
            let revision = report
                .outside
                .as_ref()
                .map(|o| String::from_utf8_lossy(o).into_owned());
            out.push(BlockInfo {
                id: *id,
                height,
                event,
                report: Some(report),
                manifest: manifest.clone(),
                revision,
            });
        }
        Ok(out)
    }

    /// The kernel version in force on the line read: the charter's `kernel` entry, else the first
    /// version genesis lists (verdicts §2). A share's obligations bind only under 3 or more (P288).
    pub fn kernel_version(&self) -> Result<u64> {
        self.kernel_version_in(&self.view()?)
    }

    /// The kernel version in force on a view's line, as [`State::kernel_version`] reads the head's.
    pub fn kernel_version_in(&self, view: &View) -> Result<u64> {
        let mut charter = self.genesis.manifest().clone();
        let mut last = self.lid();
        for id in view.charter() {
            if id == last {
                continue;
            }
            last = id;
            if let Some(Body::Charter(block)) = self.event(&id).map(|l| &l.event.body) {
                charter = charter
                    .apply(&block.change)
                    .ok_or_else(|| Error::new("a charter block's change doesn't apply"))?;
            }
        }
        let versions = self.genesis.versions();
        let named = charter.get(b"kernel").and_then(|d| {
            versions.iter().copied().find(|v| {
                i64::try_from(*v).is_ok_and(|v| {
                    Digest::of(kernel::id::ENTRY, &cbor::encode(&Value::Int(v))) == d
                })
            })
        });
        Ok(named.or(versions.first().copied()).unwrap_or(0))
    }

    /// Whether a share's list binds on the line read: the version in force is one this kernel implements
    /// that reads it, 3 (P281, P288). Under a version it lacks nothing is judged at all (P323).
    pub fn shares_bind(&self) -> bool {
        self.view().is_ok_and(|v| self.shares_bind_in(&v))
    }

    /// Whether a share's list binds on a view's line, as [`State::shares_bind`] reads the head's.
    pub fn shares_bind_in(&self, view: &View) -> bool {
        self.kernel_version_in(view).is_ok_and(|v| {
            v >= kernel::ledger::SHARE_OBLIGATIONS && kernel::ledger::IMPLEMENTED.contains(&v)
        })
    }

    /// Whether a share's list binds a proposal where the states a summary shows were made (P365): where
    /// it landed with rulings, the version in its report's reach; else the head's. A version moving down
    /// after it landed changes neither its states (P352) nor the names they are shown with.
    pub fn shares_bind_on(&self, view: &View, p: &Digest) -> bool {
        match self.landed_report(view, p) {
            Some(at) => self
                .ledger
                .reach(&[at])
                .is_some_and(|v| self.shares_bind_in(&v)),
            None => self.shares_bind_in(view),
        }
    }

    /// The report that carried a proposal out with rulings on a view's line: the kernel's own, the lowest
    /// first report naming it of the first block on its commons' chain whose first reports name it, where
    /// that block is matched ([`View::landed`], P400). The block's lowest report may name another proposal
    /// for the same change, or none, and its first reports are fixed at its first pin, so nothing read off
    /// the reports alone gives it.
    fn landed_report(&self, view: &View, p: &Digest) -> Option<Digest> {
        view.landed(p)
    }

    /// Proposals on a commons: `(id, proposal, grant)`.
    pub fn proposals(&self, commons: &str) -> Vec<(Digest, &Proposal, Digest)> {
        self.events
            .iter()
            .filter_map(|l| match &l.event.body {
                Body::Proposal(p) if p.commons == commons.as_bytes() => {
                    Some((l.id, p, l.event.under))
                }
                _ => None,
            })
            .collect()
    }

    /// A proposal and its grant.
    pub fn proposal(&self, id: &Digest) -> Option<(&Proposal, Digest)> {
        let l = self.event(id)?;
        match &l.event.body {
            Body::Proposal(p) => Some((p, l.event.under)),
            _ => None,
        }
    }

    /// The block a proposal starts from, on the chain, and the manifest it proposes.
    pub fn proposed(&self, chain: &[BlockInfo], p: &Proposal) -> Option<(BlockInfo, Manifest)> {
        let base = chain
            .iter()
            .rev()
            .find(|b| b.manifest.root(Root::Full) == p.base)?;
        let proposed = base.manifest.apply(&p.change)?;
        Some((base.clone(), proposed))
    }

    /// Events of a kind the kernel doesn't know, with their bodies as JSON.
    pub fn domain(&self, kind: &str) -> Vec<(&Loaded, Json)> {
        self.events
            .iter()
            .filter(|l| l.event.kind == kind)
            .filter_map(|l| match &l.event.body {
                Body::Unknown(v) => Some((l, json::to_json(v))),
                _ => None,
            })
            .collect()
    }

    /// The revisions `ratchet.revision` events claim for a proposal, in order. Anyone may write one,
    /// so a claim counts only once its domain confirms the tree: see `confirmed`.
    pub fn revisions_of(&self, p: &Digest) -> Vec<(String, Json)> {
        let want = hex::digest(p);
        let mut out: Vec<(String, Json)> = Vec::new();
        for (_, body) in self.domain(REVISION) {
            if body.get("proposal").and_then(Json::as_str) != Some(want.as_str()) {
                continue;
            }
            if let Some(r) = body.get("revision").and_then(Json::as_str)
                && !out.iter().any(|(x, _)| x == r)
            {
                out.push((r.to_string(), body.clone()));
            }
        }
        out
    }

    /// The first revision of a proposal whose tree its domain confirms, by `root`.
    pub fn confirmed(
        &self,
        chain: &[BlockInfo],
        p: &Digest,
        root: &mut dyn FnMut(&str) -> Option<Digest>,
    ) -> Option<String> {
        let (proposal, _) = self.proposal(p)?;
        let want = self.proposed(chain, proposal)?.1.root(Root::Full);
        self.revisions_of(p)
            .into_iter()
            .map(|(r, _)| r)
            .find(|r| root(r) == Some(want))
    }

    /// Issue keys and other references the domain found around a proposal.
    pub fn issues_of(&self, p: &Digest) -> Vec<String> {
        let mut out = BTreeSet::new();
        for (_, body) in self.revisions_of(p) {
            if let Some(keys) = body.get("issues").and_then(Json::as_array) {
                out.extend(keys.iter().filter_map(Json::as_str).map(str::to_string));
            }
        }
        out.into_iter().collect()
    }

    /// What the domain said around a proposal, as its branch.
    pub fn context_of(&self, p: &Digest) -> Json {
        self.revisions_of(p)
            .into_iter()
            .next()
            .and_then(|(_, b)| b.get("context").cloned())
            .unwrap_or_else(|| json!({}))
    }

    /// The proposals whose proposed tree has a root, best first: from the chain's head, then claiming
    /// that revision, then by id.
    pub fn proposals_for_root(
        &self,
        chain: &[BlockInfo],
        commons: &str,
        root: &Digest,
        revision: Option<&str>,
    ) -> Vec<Digest> {
        let head = chain.last().map(|b| b.manifest.root(Root::Full));
        let mut found: Vec<(bool, bool, Digest)> = self
            .proposals(commons)
            .into_iter()
            .filter(|(_, p, _)| {
                self.proposed(chain, p)
                    .is_some_and(|(_, m)| m.root(Root::Full) == *root)
            })
            .map(|(id, p, _)| {
                let claims =
                    revision.is_some_and(|r| self.revisions_of(&id).iter().any(|(x, _)| x == r));
                (Some(p.base) != head, !claims, id)
            })
            .collect();
        found.sort();
        found.into_iter().map(|(_, _, id)| id).collect()
    }

    /// The block on the chain that carried a proposal out with rulings: the block of its landing report, as
    /// the kernel reads it, matched (P400).
    pub fn landing<'b>(
        &self,
        view: &View,
        chain: &'b [BlockInfo],
        p: &Digest,
    ) -> Option<&'b BlockInfo> {
        self.landed(view, chain, p).map(|(b, _, _)| b)
    }

    /// Where a proposal was carried out with rulings (P400): its block on the chain, its landing report, and
    /// the revision that report names. The block's lowest report, [`BlockInfo::event`], may name another
    /// proposal, or none, so what is read of the landing is read off the landing report itself (P416).
    pub fn landed<'b>(
        &self,
        view: &View,
        chain: &'b [BlockInfo],
        p: &Digest,
    ) -> Option<(&'b BlockInfo, Digest, Option<String>)> {
        let report = self.landed_report(view, p)?;
        let (block, _, _) = self.ledger.report_of(&report)?;
        let info = chain.iter().find(|b| b.id == block)?;
        let revision = match self.event(&report).map(|l| &l.event.body) {
            Some(Body::Block(r)) => r
                .outside
                .as_ref()
                .map(|o| String::from_utf8_lossy(o).into_owned()),
            _ => None,
        };
        Some((info, report, revision))
    }

    /// What `prove` proves a landed proposal's decision from (P416): the first charter block here that pins
    /// its landing block or one above it on the commons' chain, where one does, since a pin fixes its block
    /// and every block below, and so the landing block's first reports; else its landing report, the
    /// kernel's, which reaches the proposal and what it landed with. Never the block's lowest report, which
    /// may name another proposal and not reach this one, or reach it and read it otherwise. None where it
    /// hasn't landed.
    pub fn landed_anchor(&self, view: &View, chain: &[BlockInfo], p: &Digest) -> Option<Digest> {
        let (block, report, _) = self.landed(view, chain, p)?;
        let at = chain.iter().position(|b| b.id == block.id);
        let above: BTreeSet<Digest> = match at {
            Some(at) => chain.iter().skip(at).map(|b| b.id).collect(),
            None => [block.id].into_iter().collect(),
        };
        let pin = self.events.iter().find(|l| match &l.event.body {
            Body::Charter(cb) => {
                cb.pins.values().any(|pinned| above.contains(pinned)) && view.level(&l.id).is_some()
            }
            _ => false,
        });
        Some(pin.map_or(report, |l| l.id))
    }

    /// Rulings on a proposal: `(event, action)`.
    pub fn rulings_on(&self, p: &Digest) -> Vec<(&Loaded, String)> {
        self.events
            .iter()
            .filter_map(|l| match &l.event.body {
                Body::Ruling { action, target, .. } => {
                    let on = match target {
                        kernel::Target::Event(t) | kernel::Target::Waive(t, _) => t == p,
                        _ => false,
                    };
                    on.then(|| (l, String::from_utf8_lossy(action).into_owned()))
                }
                _ => None,
            })
            .collect()
    }

    /// Evidence made on a proposal.
    pub fn evidence_on(&self, p: &Digest) -> Vec<(&Loaded, &kernel::Evidence)> {
        self.events
            .iter()
            .filter_map(|l| match &l.event.body {
                Body::Evidence(e) if e.at.proposal == Some(*p) => Some((l, e)),
                _ => None,
            })
            .collect()
    }

    /// Obligations `obligation` events added to a proposal and still bind it, in admission order, one per
    /// definition: see [`State::adding`].
    pub fn added_on(&self, p: &Digest) -> Vec<Added> {
        let mut out: Vec<Added> = Vec::new();
        for a in self.adding(p) {
            if !out.iter().any(|o| o.obligation.id == a.obligation.id) {
                out.push(a);
            }
        }
        out
    }

    /// Every `obligation` event naming a proposal that can still bind it, in admission order: closing or
    /// full on the line read, as the kernel reads one (judging §2). One a revocation dropped binds nothing
    /// (A781), so it isn't "bound already" and a new binding signs (P366). Where the line can't be read,
    /// every one.
    fn adding(&self, p: &Digest) -> Vec<Added> {
        let view = self.view().ok();
        let binds = |id: &Digest| {
            view.as_ref()
                .is_none_or(|v| v.level(id).is_some_and(|l| l >= kernel::Level::Closing))
        };
        self.events
            .iter()
            .filter_map(|l| match &l.event.body {
                Body::Obligation {
                    proposal: Some(on),
                    obligation,
                } if on == p && binds(&l.id) => Some(Added {
                    event: l.id,
                    grant: l.event.under,
                    obligation: obligation.clone(),
                }),
                _ => None,
            })
            .collect()
    }

    /// The capabilities a grant holds: a seat's from genesis, or a share's from its event.
    pub fn caps_of(&self, grant: &Digest) -> Vec<crate::constitution::CapInfo> {
        if let Some(seat) = self.charter.seats.iter().find(|s| s.id == *grant) {
            return seat.caps.clone();
        }
        match self.event(grant).map(|l| &l.event.body) {
            Some(Body::Share(share)) => share
                .caps
                .iter()
                .map(crate::constitution::CapInfo::of)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The obligations a proposal's grant path lists, which bind it where they touch its change under
    /// kernel version 3, then those `obligation` events added to it; each definition once.
    pub fn obligations_on(&self, p: &Digest) -> Vec<kernel::Obligation> {
        let mut out: Vec<kernel::Obligation> = self
            .proposal(p)
            .and_then(|(_, grant)| self.ledger.grant(&grant))
            .map(|g| g.obligations)
            .unwrap_or_default();
        for a in self.added_on(p) {
            if !out.iter().any(|o| o.id == a.obligation.id) {
                out.push(a.obligation);
            }
        }
        out
    }

    /// The name and about line a `ratchet.name` event gives an obligation on a proposal (P324, P359): see
    /// [`State::names_on`].
    pub fn name_of(&self, p: &Digest, ob: &Digest) -> Option<(String, String)> {
        self.names_on(p).remove(ob)
    }

    /// The name and about line of every obligation a grant named on a proposal, read in one pass over the
    /// proposal's path and the name events, so a summary costs about the path's definitions and the names,
    /// never their product (P358). A name counts only for the event that wrote the definition into what
    /// binds the proposal, from that event's signer (P324, P359, P364): a `ratchet.name` whose `for` names
    /// the event. The events, in order: each share on the grant's path whose list holds the definition,
    /// nearest the seat first, where that list binds it (under 3 or later where the states shown were made,
    /// touching its change: P365); then every `obligation` event that added it, still binds and touches its
    /// change, in admission order (P366, P401). The first event with a name gives it; of one event's names,
    /// the first.
    pub fn names_on(&self, p: &Digest) -> BTreeMap<Digest, (String, String)> {
        let Some((proposal, grant)) = self.proposal(p) else {
            return BTreeMap::new();
        };
        // Each definition's events, in order, each with the grant whose names count for it.
        let mut wrote: BTreeMap<Digest, Vec<(Digest, Digest)>> = BTreeMap::new();
        let mut add = |ob: Digest, event: Digest, by: Digest| {
            wrote.entry(ob).or_default().push((event, by));
        };
        // A definition binds a proposal only where it touches its change (judging §2, P285), so one whose
        // region misses it gets no name from a share or an `obligation` event (P366, P401).
        let touches = |d: &kernel::Obligation| {
            d.region.commons == proposal.commons
                && proposal
                    .change
                    .iter()
                    .any(|(n, ..)| d.region.names.contains(n))
        };
        if self.view().is_ok_and(|v| self.shares_bind_on(&v, p)) {
            let path = self
                .ledger
                .grant(&grant)
                .map(|g| g.path)
                .unwrap_or_default();
            for share in &path {
                if let Some(l) = self.event(share)
                    && let Body::Share(s) = &l.event.body
                {
                    for d in s.obligations.iter().filter(|d| touches(d)) {
                        add(d.id, *share, l.event.under);
                    }
                }
            }
        }
        for a in self
            .adding(p)
            .into_iter()
            .filter(|a| touches(&a.obligation))
        {
            add(a.obligation.id, a.event, a.grant);
        }
        // Each name event read against the definitions, never the definitions against the names.
        let mut given: BTreeMap<(Digest, Digest), (String, String)> = BTreeMap::new();
        for (l, b) in self.domain(NAME) {
            let field = |k: &str| b.get(k).and_then(Json::as_str).unwrap_or("").to_string();
            let (Some(ob), Some(on)) = (
                hex::parse_digest(&field("obligation")),
                hex::parse_digest(&field("for")),
            ) else {
                continue;
            };
            let by = l.event.under;
            if wrote
                .get(&ob)
                .is_some_and(|w| w.iter().any(|(e, g)| *e == on && *g == by))
            {
                given
                    .entry((ob, on))
                    .or_insert_with(|| (field("name"), field("about")));
            }
        }
        wrote
            .into_iter()
            .filter_map(|(ob, events)| {
                let named = events.iter().find_map(|(e, _)| given.get(&(ob, *e)))?;
                Some((ob, named.clone()))
            })
            .collect()
    }

    /// An obligation on a proposal by name: the charter's first, then one its share path lists or an
    /// event added to it, by its `ratchet.name` or by the start of its id.
    pub fn obligation_on(&self, p: Option<&Digest>, name: &str) -> Option<kernel::Obligation> {
        if let Some((_, o)) = self.charter.obligations.iter().find(|(n, _)| n == name) {
            return Some(o.clone());
        }
        let lower = name.to_ascii_lowercase();
        let by_id = |id: &Digest| {
            (lower.len() >= 6 && hex::hash_part(id).starts_with(&lower)) || hex::digest(id) == lower
        };
        if let Some(p) = p {
            let on = self.obligations_on(p);
            let names = self.names_on(p);
            let named: Vec<&kernel::Obligation> = on
                .iter()
                .filter(|o| names.get(&o.id).is_some_and(|(n, _)| n == name))
                .collect();
            // A name two obligations share names neither: address them by id.
            if let [one] = named.as_slice() {
                return Some((*one).clone());
            }
            if let Some(o) = on.iter().find(|o| by_id(&o.id)) {
                return Some(o.clone());
            }
        }
        self.charter
            .obligations
            .iter()
            .find(|(_, o)| by_id(&o.id))
            .map(|(_, o)| o.clone())
    }

    /// Resolves a proposal by its id, short or full.
    pub fn by_id(&self, commons: &str, given: &str) -> Result<Option<Digest>> {
        let lower = given.to_ascii_lowercase();
        if lower.len() < 6 || !lower.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let found: Vec<Digest> = self
            .proposals(commons)
            .into_iter()
            .map(|(id, _, _)| id)
            .filter(|id| hex::hash_part(id).starts_with(&lower) || hex::digest(id) == lower)
            .collect();
        match found.as_slice() {
            [one] => Ok(Some(*one)),
            [] => Ok(None),
            _ => Err(Error::new(format!(
                "`{given}` names several proposals; give more digits"
            ))),
        }
    }

    /// An event of any kind by a short or full id.
    pub fn event_by_prefix(&self, given: &str) -> Result<Digest> {
        let lower = given.to_ascii_lowercase();
        let found: Vec<Digest> = self
            .events
            .iter()
            .map(|l| l.id)
            .filter(|id| hex::hash_part(id).starts_with(&lower) || hex::digest(id) == lower)
            .collect();
        match found.as_slice() {
            [one] => Ok(*one),
            _ => Err(Error::new(format!(
                "`{given}` names {} events",
                found.len()
            ))),
        }
    }

    /// Whether the genesis on the branch's `ratchet.toml` text is this ledger's.
    pub fn described_by(&self, toml: &Toml) -> bool {
        toml.genesis()
            .is_ok_and(|(bytes, _)| bytes.as_slice() == self.genesis.bytes())
    }
}

/// The change that takes one manifest to another, names rising (formats §5).
pub fn diff(from: &Manifest, to: &Manifest) -> Vec<Change> {
    let a: BTreeMap<Vec<u8>, Digest> = from.entries().into_iter().collect();
    let b: BTreeMap<Vec<u8>, Digest> = to.entries().into_iter().collect();
    let mut names: Vec<&Vec<u8>> = a.keys().chain(b.keys()).collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter_map(|n| {
            let (x, y) = (a.get(n).copied(), b.get(n).copied());
            (x != y).then(|| (n.clone(), x, y))
        })
        .collect()
}

/// Encodes a change for an event body.
pub fn rows(change: &[Change]) -> Value {
    Value::Array(
        change
            .iter()
            .map(|(name, from, to)| {
                Value::Array(vec![
                    Value::Bytes(name.clone()),
                    from.map_or(Value::Null, |d| d.value()),
                    to.map_or(Value::Null, |d| d.value()),
                ])
            })
            .collect(),
    )
}

/// A manifest from a domain's answer: `[[name-hex, digest-hex], ...]`.
pub fn manifest_of(entries: &Json) -> Result<Manifest> {
    let bad = || Error::new("a domain's manifest is a list of [name in hex, digest in hex]");
    let mut out: Vec<(Vec<u8>, Digest)> = Vec::new();
    for e in entries.as_array().ok_or_else(bad)? {
        let pair = e.as_array().ok_or_else(bad)?;
        let name = pair
            .first()
            .and_then(Json::as_str)
            .and_then(hex::decode)
            .ok_or_else(bad)?;
        let digest = pair
            .get(1)
            .and_then(Json::as_str)
            .and_then(hex::parse_digest)
            .ok_or_else(bad)?;
        if name.len() > kernel::event::MAX_NAME {
            return Err(Error::new("a name is longer than 1 KiB"));
        }
        out.push((name, digest));
    }
    Ok(out.into_iter().collect())
}

/// Short for a revision.
pub fn short_rev(c: &str) -> &str {
    c.get(..10).unwrap_or(c)
}
