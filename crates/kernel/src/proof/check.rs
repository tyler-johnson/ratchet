//! Checking a proof without the ledger (§8), and deltas against what a checker holds (§9).

use super::{Outcome, Refusal, Unprovable, answer, bytes};
use crate::cbor::{self, Value};
use crate::charter::{self, CHARTER};
use crate::event::{Body, Event, Target, WIRE_EVENT};
use crate::genesis::{Genesis, seat_id};
use crate::id::{Digest, EVENT, GENESIS};
use crate::ledger::{Ledger, Refused};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// An event a checker holds: its bytes as carried in the proof it was accepted from, and what they read
/// as.
#[derive(Clone, Debug)]
struct Kept {
    wire: Vec<u8>,
    event: Event,
}

/// A checker (§8): the ledger's id, the kernel versions it implements, perhaps its line and a limit on
/// size, and the events of every proof it has accepted. It keeps events, never conclusions (§9).
#[derive(Clone, Debug)]
pub struct Checker {
    ledger: Digest,
    implements: Option<Vec<u64>>,
    /// Every version judged under this one's rules, for checking against a model.
    every: Option<u64>,
    line: Option<Vec<Digest>>,
    limit: Option<usize>,
    store: BTreeMap<Digest, Kept>,
    /// The seats the charter blocks it holds set.
    seats: BTreeSet<Digest>,
}

/// Why checking stopped short of an answer.
enum Stop {
    Refused(Refusal),
    Held(u64),
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        Stop::Refused(refusal)
    }
}

/// What admission finds of each event of the reach (step 8).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Found {
    Event,
    /// It fails in its own reach.
    Failed,
    /// It cites one that isn't an event.
    Not,
    /// A charter block held for a version this kernel lacks, or something that cites one.
    Held,
}

/// The seats a charter block's bytes set, by id: each `seat/` entry it gives content.
fn seats_set(event: &Event) -> impl Iterator<Item = Digest> + '_ {
    let change = match &event.body {
        Body::Charter(block) => block.change.as_slice(),
        _ => &[],
    };
    change.iter().filter_map(|(name, _, to)| {
        let name = to.and(name.strip_prefix(b"seat/"))?;
        Some(seat_id(&event.id, name))
    })
}

/// What an event's bytes refer to (§8 step 6): its `prev`, its `seen`, its grant unless that is a seat the
/// checker can name, every event its body names, and a charter verdict's `at`. A vouch's seat is no
/// reference, nor is the ledger's id where a charter block's `prev`, evidence's base or head, or a
/// verdict's `at` names it.
fn refs(
    event: &Event,
    ledger: &Digest,
    seats: &BTreeSet<Digest>,
    charter_proposal: impl Fn(&Digest) -> bool,
) -> Vec<Digest> {
    let mut out: Vec<Digest> = event.seen.clone();
    out.extend(event.prev);
    let grant = |out: &mut Vec<Digest>, g: &Digest| {
        if !seats.contains(g) {
            out.push(*g);
        }
    };
    grant(&mut out, &event.under);
    let not_ledger = |id: &Digest| (id != ledger).then_some(*id);
    match &event.body {
        Body::Unshare(unshare) => {
            out.push(unshare.share);
            for (g, last) in &unshare.honor {
                grant(&mut out, g);
                out.push(*last);
            }
        }
        Body::Ruling { target, .. } => match target {
            Target::Event(t) | Target::Aside(t) | Target::Waive(t, _) => out.push(*t),
            Target::Region(_) => {}
        },
        Body::Proposal(proposal) => {
            for (_, ended) in charter::endings(proposal) {
                for (g, last) in &ended.honor {
                    grant(&mut out, g);
                    out.push(*last);
                }
            }
        }
        Body::Charter(block) => {
            out.extend(not_ledger(&block.prev));
            out.extend(block.proposal);
        }
        Body::Block(report) => out.extend(report.proposal),
        Body::Obligation { proposal, .. } => out.extend(*proposal),
        Body::Evidence(evidence) => {
            out.extend(evidence.at.proposal);
            out.extend(not_ledger(&evidence.at.base));
            out.extend(evidence.at.heads.values().filter_map(not_ledger));
        }
        Body::Verdict(verdict) => {
            out.push(verdict.proposal);
            if charter_proposal(&verdict.proposal) {
                out.extend(not_ledger(&verdict.at));
            }
        }
        Body::Vouch(_) | Body::Share(_) | Body::Unknown(_) | Body::UnknownDigest(_) => {}
    }
    out
}

impl Checker {
    /// The same checker judging every version under one version's rules, as a model that knows one set
    /// of rules does (see [`Ledger::judging_every_as`]). Never a checker in use.
    pub fn judging_every_as(mut self, rules: u64) -> Self {
        self.every = Some(rules);
        self
    }

    /// A checker of one ledger, by its id. `implements`: the versions it judges under, or every one
    /// genesis lists. `line`: the ledger's id, then the charter blocks from genesis to one it trusts.
    /// `limit`: the most events a proof may carry.
    pub fn new(
        ledger: Digest,
        implements: Option<&[u64]>,
        line: Option<Vec<Digest>>,
        limit: Option<usize>,
    ) -> Self {
        Checker {
            ledger,
            implements: implements.map(<[u64]>::to_vec),
            every: None,
            line,
            limit,
            store: BTreeMap::new(),
            seats: BTreeSet::new(),
        }
    }

    /// Whether it holds an event.
    pub fn holds(&self, id: &Digest) -> bool {
        self.store.contains_key(id)
    }

    /// The bytes it holds for an event, as carried in the proof it was first accepted from.
    pub fn held(&self, id: &Digest) -> Option<&[u8]> {
        self.store.get(id).map(|k| k.wire.as_slice())
    }

    /// How many events it holds.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// Checks a proof (§8, in order), admitting its reach lowest id first among the events ready.
    /// Accepted keeps the events it doesn't hold; refused or held keeps nothing.
    pub fn check(&mut self, bytes: &[u8]) -> Outcome {
        self.run(bytes, None)
    }

    /// The same, admitting the reach in the order `pick` chooses: given how many events are ready, the
    /// index of the one next. Every order gives the same outcome and names the same event (A172, A190).
    pub fn check_in_order(
        &mut self,
        bytes: &[u8],
        pick: &mut dyn FnMut(usize) -> usize,
    ) -> Outcome {
        self.run(bytes, Some(pick))
    }

    fn run(&mut self, bytes: &[u8], pick: Option<&mut dyn FnMut(usize) -> usize>) -> Outcome {
        match self.steps(bytes, pick) {
            Ok((answer, kept)) => {
                for (id, k) in kept {
                    if self.store.contains_key(&id) {
                        continue;
                    }
                    self.seats.extend(seats_set(&k.event));
                    self.store.insert(id, k);
                }
                Outcome::Accepted(Box::new(answer))
            }
            Err(Stop::Refused(refusal)) => Outcome::Refused(refusal),
            Err(Stop::Held(version)) => Outcome::Held(version),
        }
    }

    fn steps(
        &self,
        bytes: &[u8],
        pick: Option<&mut dyn FnMut(usize) -> usize>,
    ) -> Result<(super::Answer, Vec<(Digest, Kept)>), Stop> {
        // 1. Read.
        let read = bytes::read(bytes).ok_or(Refusal::Malformed)?;
        if self.limit.is_some_and(|limit| read.events.len() > limit) {
            return Err(Refusal::TooLarge.into());
        }
        // 2. Genesis is the ledger's, and a ledger.
        let lid = Digest::of(GENESIS, &read.genesis);
        if lid != self.ledger {
            return Err(Refusal::OtherLedger.into());
        }
        let genesis = Genesis::read(&read.genesis).ok_or(Refusal::NotALedger)?;
        // 3. Order and bodies: ids rising, none twice, each body an event's.
        let ids: Vec<Digest> = read
            .events
            .iter()
            .map(|(body, _)| Digest::of(EVENT, body))
            .collect();
        if !ids.windows(2).all(|w| matches!(w, [a, b] if a < b)) {
            return Err(Refusal::NotCanonical.into());
        }
        let mut new: BTreeMap<Digest, Kept> = BTreeMap::new();
        for (id, (body, signature)) in ids.iter().zip(&read.events) {
            let event = Event::read(body).ok_or(Refusal::NotAnEvent(*id))?;
            let wire = cbor::encode(&Value::Array(vec![
                Value::Int(WIRE_EVENT),
                Value::Bytes(body.clone()),
                Value::Bytes(signature.clone()),
            ]));
            new.insert(*id, Kept { wire, event });
        }
        // 4. Ledger.
        if new.values().any(|k| k.event.ledger != lid) {
            return Err(Refusal::OtherLedger.into());
        }
        // 5. Base. A proof with no base is read alone.
        let base = read.base.clone().unwrap_or_default();
        if base.iter().any(|b| !self.store.contains_key(b)) {
            return Err(Refusal::NoBase.into());
        }
        let delta = read.base.is_some();
        let pool = |id: &Digest| -> Option<&Kept> {
            new.get(id)
                .or_else(|| delta.then(|| self.store.get(id)).flatten())
        };
        // 6. References: a seat only from genesis and the charter blocks among the events.
        let mut seats: BTreeSet<Digest> = genesis.seats().into_iter().map(|(_, s)| s).collect();
        if delta {
            seats.extend(self.seats.iter().copied());
        }
        for k in new.values() {
            seats.extend(seats_set(&k.event));
        }
        let charter_proposal = |id: &Digest| {
            pool(id)
                .is_some_and(|k| matches!(&k.event.body, Body::Proposal(p) if p.commons == CHARTER))
        };
        let refs_of = |k: &Kept| refs(&k.event, &lid, &seats, charter_proposal);
        for k in new.values() {
            if refs_of(k).iter().any(|r| pool(r).is_none()) {
                return Err(Refusal::Missing.into());
            }
        }
        if read.anchors.iter().any(|a| pool(a).is_none()) {
            return Err(Refusal::NoAnchor.into());
        }
        // 7. Exactly the reach, less the base's.
        let mut deps: BTreeMap<Digest, Vec<Digest>> = BTreeMap::new();
        let closure = |start: &[Digest], deps: &mut BTreeMap<Digest, Vec<Digest>>| {
            let mut found = BTreeSet::new();
            let mut waiting: Vec<Digest> = start.to_vec();
            while let Some(id) = waiting.pop() {
                let Some(k) = pool(&id) else {
                    continue;
                };
                if !found.insert(id) {
                    continue;
                }
                let rs = deps.entry(id).or_insert_with(|| refs_of(k));
                waiting.extend(rs.iter().filter(|r| !found.contains(*r)));
            }
            found
        };
        let reach = closure(&read.anchors, &mut deps);
        let left = closure(&base, &mut deps);
        if new
            .keys()
            .any(|id| !reach.contains(id) || left.contains(id))
        {
            return Err(Refusal::Extra.into());
        }
        if reach
            .iter()
            .any(|id| !left.contains(id) && !new.contains_key(id))
        {
            return Err(Refusal::Missing.into());
        }
        // 8. Admission: the whole reach, each after what it refers to.
        let mut ledger = match (&self.implements, self.every) {
            (versions, Some(rules)) => {
                Ledger::judging_every_as(genesis, versions.as_deref(), rules)
            }
            (Some(versions), None) => Ledger::implementing(genesis, versions),
            (None, None) => Ledger::new(genesis),
        };
        let order = topological(&reach, &deps, pick);
        let mut found: BTreeMap<Digest, Found> = BTreeMap::new();
        let mut held = BTreeSet::new();
        for id in order {
            let rs = deps.get(&id).map(Vec::as_slice).unwrap_or_default();
            let cited: Vec<Found> = rs
                .iter()
                .map(|r| found.get(r).copied().unwrap_or(Found::Failed))
                .collect();
            let status = if cited.iter().any(|f| *f != Found::Event) {
                if cited
                    .iter()
                    .any(|f| matches!(f, Found::Not | Found::Failed))
                {
                    Found::Not
                } else {
                    Found::Held
                }
            } else {
                match pool(&id).map(|k| ledger.admit(&k.wire)) {
                    Some(Ok(_)) => Found::Event,
                    Some(Err(Refused::Held(version))) => {
                        held.insert(version);
                        Found::Held
                    }
                    _ => Found::Failed,
                }
            };
            found.insert(id, status);
        }
        if let Some((id, _)) = found.iter().find(|(_, f)| **f == Found::Failed) {
            return Err(Refusal::NotAnEvent(*id).into());
        }
        if let Some(version) = held.first() {
            return Err(Stop::Held(*version));
        }
        // 9. One line.
        let view = ledger.reach(&read.anchors).ok_or(Refusal::TwoLines)?;
        // 10. Its line.
        if let Some(line) = &self.line {
            let tip = ledger.charter_id(view.line);
            if !line.contains(&tip) {
                let last = line.last().and_then(|t| ledger.charter_index(t));
                if last.is_none_or(|t| !view.path.contains(&t)) {
                    return Err(Refusal::OffLine.into());
                }
            }
        }
        // 11. The answer, computed in the reach.
        let got = answer(&view, &read.question).map_err(|why| match why {
            Unprovable::Held(version) => Stop::Held(version),
            _ => Stop::Refused(Refusal::NoSubject),
        })?;
        // 12. The same answer, byte for byte.
        if got.encode() != read.answer {
            return Err(Refusal::Differs.into());
        }
        Ok((got, new.into_iter().collect()))
    }
}

/// The events of a reach, each after what it refers to: among those ready, the lowest id, or the one
/// `pick` chooses.
fn topological(
    reach: &BTreeSet<Digest>,
    deps: &BTreeMap<Digest, Vec<Digest>>,
    mut pick: Option<&mut dyn FnMut(usize) -> usize>,
) -> Vec<Digest> {
    let mut waiting: BTreeMap<Digest, usize> = BTreeMap::new();
    let mut up: BTreeMap<Digest, Vec<Digest>> = BTreeMap::new();
    for id in reach {
        let rs: BTreeSet<Digest> = deps
            .get(id)
            .into_iter()
            .flatten()
            .filter(|r| reach.contains(*r))
            .copied()
            .collect();
        for r in &rs {
            up.entry(*r).or_default().push(*id);
        }
        waiting.insert(*id, rs.len());
    }
    let start = waiting.iter().filter(|(_, n)| **n == 0).map(|(id, _)| *id);
    let mut heap: BinaryHeap<Reverse<Digest>> = BinaryHeap::new();
    let mut ready: Vec<Digest> = Vec::new();
    match pick {
        Some(_) => ready.extend(start),
        None => heap.extend(start.map(Reverse)),
    }
    let mut out = Vec::with_capacity(reach.len());
    loop {
        let next = match pick.as_mut() {
            Some(pick) if !ready.is_empty() => {
                let at = pick(ready.len()).checked_rem(ready.len()).unwrap_or(0);
                ready.remove(at)
            }
            Some(_) => break,
            None => match heap.pop() {
                Some(Reverse(id)) => id,
                None => break,
            },
        };
        out.push(next);
        for u in up.get(&next).into_iter().flatten() {
            if let Some(n) = waiting.get_mut(u) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    match pick {
                        Some(_) => ready.push(*u),
                        None => heap.push(Reverse(*u)),
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::Checker;
    use crate::cbor::{Map, Value, encode};
    use crate::id::{Digest, GENESIS};
    use crate::proof::{Outcome, Question, Refusal, VERSION};

    /// A proof of no ledger: its genesis bytes are a map `Genesis::read` refuses.
    fn proof(genesis: &[u8], events: usize) -> Vec<u8> {
        let id = Digest::of("test", b"anchor");
        let event = Value::Array(vec![
            Value::Int(1),
            Value::Bytes(b"body".to_vec()),
            Value::Bytes(vec![0; 64]),
        ]);
        let parts = [
            (0, Value::Int(VERSION)),
            (1, Value::Bytes(genesis.to_vec())),
            (2, Value::Array(vec![id.value()])),
            (3, Value::Array(vec![event; events])),
            (4, Question::In(id).value()),
            (5, Value::Array(vec![Value::Null; 5])),
        ];
        let mut map = Map::new();
        for (k, v) in parts {
            map.insert(Value::Int(k), v);
        }
        encode(&Value::Map(map))
    }

    #[test]
    fn a_genesis_whose_digest_is_the_ledgers_but_that_is_no_ledger() {
        let genesis = encode(&Value::Map(Map::new()));
        let ledger = Digest::of(GENESIS, &genesis);
        let mut checker = Checker::new(ledger, None, None, None);
        assert_eq!(
            checker.check(&proof(&genesis, 1)),
            Outcome::Refused(Refusal::NotALedger)
        );
        let mut other = Checker::new(Digest::of(GENESIS, b"other"), None, None, None);
        assert_eq!(
            other.check(&proof(&genesis, 1)),
            Outcome::Refused(Refusal::OtherLedger)
        );
        // The limit is read first, and is the checker's own.
        let mut small = Checker::new(ledger, None, None, Some(1));
        assert_eq!(
            small.check(&proof(&genesis, 2)),
            Outcome::Refused(Refusal::TooLarge)
        );
        assert_eq!(
            small.check(&proof(&genesis, 1)),
            Outcome::Refused(Refusal::NotALedger)
        );
        assert!(checker.is_empty());
    }
}
