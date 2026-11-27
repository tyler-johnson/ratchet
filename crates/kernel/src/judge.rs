//! Judging a proposal inside one set of events (judging §2 to §7): its obligations, the evidence that
//! counts toward each, the rulings that apply, the voices that count, and whether its rule holds.
//!
//! Everything is judged twice: with waivers and set-asides, and bare. Where the two differ, the result
//! is marked with the rulings that made the difference.

use crate::charter::CHARTER;
use crate::event::{self, Body, Evidence, Outcome, Proposal, Target, Verdict};
use crate::flow::Graph;
use crate::id::Digest;
use crate::ledger::{Grant, Truth};
use crate::manifest::{Manifest, Root};
use crate::rule::{Apart, Floor, Obligation, Rule, SET_ASIDE, Seats, WAIVE};
use crate::scope::{Cap, Need, Range};
use crate::view::{Level, View};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A version: the commons judged, the proposed manifest, and the current manifest of each commons.
#[derive(Clone, Debug)]
pub(crate) struct Version {
    pub(crate) commons: Vec<u8>,
    pub(crate) proposed: Manifest,
    pub(crate) current: BTreeMap<Vec<u8>, Manifest>,
}

impl Version {
    pub(crate) fn get(&self, of: Option<&[u8]>) -> Option<&Manifest> {
        match of {
            None => Some(&self.proposed),
            Some(commons) => self.current.get(commons),
        }
    }
}

/// The evidence offered toward one obligation, arranged so that judging it on a version reads only what
/// may count there (judging §3). A fail is always read. A pass is read only where it was made or carries,
/// so only on a version with its own proposed root, or one where every slice it names has its own root.
#[derive(Clone, Debug, Default)]
pub(crate) struct Offered {
    /// Every fail, rising. An unable never counts, so it is left out.
    fails: Vec<usize>,
    /// Every pass, by the root its own version proposes.
    by_root: BTreeMap<Digest, Vec<usize>>,
    /// Every pass that names slices, by those slices without their roots, then by their roots.
    by_slices: BTreeMap<Vec<Read>, BTreeMap<Vec<Digest>, Vec<usize>>>,
}

impl Offered {
    /// Adds evidence made on its own version.
    pub(crate) fn add(&mut self, at: usize, evidence: &Evidence, own: &Version) {
        match evidence.outcome {
            Outcome::Fail => self.fails.push(at),
            Outcome::Unable => {}
            Outcome::Pass => {
                let root = own.proposed.root(Root::Full);
                self.by_root.entry(root).or_default().push(at);
                if evidence.slices.is_empty() {
                    return;
                }
                let reads = evidence
                    .slices
                    .iter()
                    .map(|s| (s.of.clone(), s.names.clone(), s.view))
                    .collect();
                // The root `holds_in` takes for each: the first slice with its names.
                let roots = evidence.slices.iter().filter_map(|slice| {
                    let same = |s: &&event::Slice| {
                        s.of == slice.of && s.names == slice.names && s.view == slice.view
                    };
                    evidence.slices.iter().find(same).map(|s| s.root)
                });
                let by_roots = self.by_slices.entry(reads).or_default();
                by_roots.entry(roots.collect()).or_default().push(at);
            }
        }
    }
}

/// Evidence that counts toward an obligation, with what it is judged by, and whether it was made on the
/// version judged or carries to it.
struct Counted<'e> {
    at: usize,
    evidence: &'e Evidence,
    reads: Vec<Read>,
    made: bool,
    carries: bool,
}

/// An obligation's state on the version judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// A full waiver for this proposal and this obligation.
    Waived,
    /// Some current pass and some current fail.
    Disputed,
    /// Some current fail, and no pass.
    Refuted,
    /// Current passes from voices that count for enough.
    Met,
    /// Otherwise.
    Unmet,
}

impl State {
    /// Its name in the text.
    pub fn name(self) -> &'static str {
        match self {
            State::Waived => "waived",
            State::Disputed => "disputed",
            State::Refuted => "refuted",
            State::Met => "met",
            State::Unmet => "unmet",
        }
    }
}

/// One obligation, judged with its rulings and without.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    /// With waivers and set-asides.
    pub state: State,
    /// Without any.
    pub bare: State,
    /// Where the two differ: every waiver of it for the proposal, and every set-aside of evidence on it.
    pub mark: BTreeSet<Digest>,
    /// The evidence current on the version judged.
    pub current: BTreeSet<Digest>,
}

/// A proposal, judged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judgment {
    /// Each obligation on it, by id. Empty when its version can't be made.
    pub states: BTreeMap<Digest, Judged>,
    /// Whether its decision is open.
    pub open: bool,
    /// Whether it would be, without waivers and set-asides.
    pub bare: bool,
    /// Where the two differ: the marks of every obligation whose states differ, and every set-aside of a
    /// ruling on it.
    pub mark: BTreeSet<Digest>,
}

/// A slice that evidence is judged by, without its root.
type Read = (Option<Vec<u8>>, Range, Root);

/// Where a decision is judged: the height it lands at, and the voice of the block's maker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct At {
    pub(crate) below: Option<usize>,
    pub(crate) maker: Option<Digest>,
}

/// A `certified` term's seats and apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Term<'r> {
    pub(crate) seats: &'r Seats,
    pub(crate) apart: Apart,
}

fn named(action: &str, kind: &[u8]) -> Vec<u8> {
    [action.as_bytes(), kind].concat()
}

/// Whether slices cover every slice of a floor, together. A full slice covers a names floor.
fn covered(reads: &[Read], floors: &[Floor]) -> bool {
    floors.iter().all(|floor| {
        let mut parts: Vec<&Read> = reads
            .iter()
            .filter(|(of, _, view)| {
                *of == floor.of && (*view == Root::Full || floor.view == Root::Names)
            })
            .collect();
        parts.sort_by(|a, b| a.1.from().cmp(b.1.from()));
        // How far it is covered, or none once it is covered to the end.
        let mut at: Option<Vec<u8>> = Some(floor.names.from().to_vec());
        for (_, names, _) in parts {
            let Some(upto) = at.as_ref() else {
                break;
            };
            if names.from() > upto.as_slice() {
                break;
            }
            at = names.to().map(|to| upto.as_slice().max(to).to_vec());
        }
        match (at, floor.names.to()) {
            (None, _) => true,
            (Some(at), Some(to)) => at.as_slice() >= to,
            (Some(_), None) => false,
        }
    })
}

impl<'a> View<'a> {
    // ---- voices and the graph

    /// The voice a seat belongs to: the seat that began it.
    pub(crate) fn voice(&self, seat: &Digest) -> Digest {
        self.ledger.voices.get(seat).copied().unwrap_or(*seat)
    }

    pub(crate) fn grant_of(&self, at: usize) -> Option<&'a Grant> {
        let record = self.ledger.record(at)?;
        self.ledger.grants.get(&record.event.under)
    }

    /// The seat an event was done under, and its name.
    fn seat_of(&self, at: usize) -> Option<(Digest, &'a [u8])> {
        let grant = self.grant_of(at)?;
        Some((*grant.path.first()?, grant.seat_name.as_slice()))
    }

    fn name_of(&self, seat: &Digest) -> &'a [u8] {
        self.ledger
            .grants
            .get(seat)
            .map_or(&[][..], |g| g.seat_name.as_slice())
    }

    fn live_voices(&self, charter: usize) -> Rc<BTreeSet<Digest>> {
        if let Some(found) = self.live.borrow().get(&charter) {
            return found.clone();
        }
        let live = self.ledger.charter(charter).map(|c| c.live.values());
        let found: Rc<BTreeSet<Digest>> =
            Rc::new(live.into_iter().flatten().map(|s| self.voice(s)).collect());
        self.live.borrow_mut().insert(charter, found.clone());
        found
    }

    pub(crate) fn roots_at(&self, charter: usize) -> BTreeSet<Digest> {
        let Some(c) = self.ledger.charter(charter) else {
            return BTreeSet::new();
        };
        let rooted = c
            .live
            .iter()
            .filter(|(name, _)| c.text.roots.contains(*name));
        rooted.map(|(_, seat)| self.voice(seat)).collect()
    }

    /// Every voice's sponsors on the line, the full vouches here, and the live voices with `root/` entries.
    pub(crate) fn graph(&self) -> Rc<Graph> {
        if let Some(found) = self.graph.borrow().as_ref() {
            return found.clone();
        }
        let l = self.ledger;
        let mut edges = BTreeSet::new();
        for charter in self.path.iter().filter_map(|c| l.charter(*c)) {
            for (seat, sponsors) in &charter.sponsors {
                edges.extend(sponsors.iter().map(|a| (*a, *seat)));
            }
        }
        for at in l.vouches.iter().filter(|at| self.set.has(**at)) {
            let Some(Body::Vouch(seat)) = l.record(*at).map(|r| &r.event.body) else {
                continue;
            };
            if let Some((by, _)) = self.seat_of(*at)
                && self.level_at(*at) == Level::Full
            {
                edges.insert((self.voice(&by), self.voice(seat)));
            }
        }
        let graph = Rc::new(Graph {
            edges,
            roots: self.roots_at(self.line),
        });
        *self.graph.borrow_mut() = Some(graph.clone());
        graph
    }

    fn count(&self, targets: &BTreeSet<Digest>, gone: &BTreeSet<Digest>) -> u64 {
        let key = (targets.clone(), gone.clone());
        if let Some(found) = self.counts.borrow().get(&key) {
            return *found;
        }
        let found = self.graph().count(&BTreeSet::new(), targets, gone);
        self.counts.borrow_mut().insert(key, found);
        found
    }

    /// A voice's sponsors at admission. Later vouches add paths, never sponsors.
    fn admitted(&self, voice: &Digest) -> BTreeSet<Digest> {
        let l = self.ledger;
        let sponsors = self
            .path
            .iter()
            .filter_map(|c| l.charter(*c)?.sponsors.get(voice));
        sponsors.flatten().copied().collect()
    }

    fn apart(&self, apart: Apart, p: usize, proposal: &Proposal) -> BTreeSet<Digest> {
        let mut out = BTreeSet::new();
        if let Some((author, _)) = self.seat_of(p) {
            let author = self.voice(&author);
            if apart.author() {
                out.insert(author);
            }
            if apart.sponsors() {
                out.extend(self.admitted(&author));
            }
        }
        if apart.subjects() && proposal.commons == CHARTER {
            let made = self.ledger.record(p).map_or(0, |r| r.line);
            for (name, ..) in &proposal.change {
                let Some(seat) = name.strip_prefix(b"seat/") else {
                    continue;
                };
                for charter in [self.line, made]
                    .iter()
                    .filter_map(|c| self.ledger.charter(*c))
                {
                    out.extend(charter.live.get(seat).map(|s| self.voice(s)));
                }
            }
        }
        out
    }

    /// Rulings here that target a proposal, as positions, with their action.
    fn rulings_on(&self, p: usize) -> Vec<(usize, &'a [u8], &'a Target)> {
        let l = self.ledger;
        let Some(id) = l.record(p).map(|r| r.event.id) else {
            return Vec::new();
        };
        let on = |w: &usize| {
            let record = l.record(*w)?;
            let Body::Ruling { action, target, .. } = &record.event.body else {
                return None;
            };
            let aimed = match target {
                Target::Event(t) | Target::Waive(t, _) => *t == id,
                _ => false,
            };
            (aimed && self.set.has(*w)).then_some((*w, action.as_slice(), target))
        };
        l.cited_by
            .get(p)
            .into_iter()
            .flatten()
            .filter_map(on)
            .collect()
    }

    pub(crate) fn yes_of(&self, p: usize, action: &[u8]) -> BTreeSet<Digest> {
        self.yes(p, action)
    }

    /// The voices with a full ruling of an action on a proposal, live where it was made and still.
    fn yes(&self, p: usize, action: &[u8]) -> BTreeSet<Digest> {
        let made = self.ledger.record(p).map_or(0, |r| r.line);
        let live: BTreeSet<Digest> = self
            .live_voices(made)
            .intersection(&self.live_voices(self.line))
            .copied()
            .collect();
        let mut out = BTreeSet::new();
        for (w, act, target) in self.rulings_on(p) {
            if act != action || !matches!(target, Target::Event(_)) {
                continue;
            }
            if let Some((seat, _)) = self.seat_of(w) {
                let voice = self.voice(&seat);
                if live.contains(&voice) && self.level_at(w) == Level::Full {
                    out.insert(voice);
                }
            }
        }
        out
    }

    // ---- obligations

    /// Every obligation on a proposal, by id: whatever applied anywhere from where it was made to here.
    /// At a landing, standing ones from proposals carried out come only from the blocks below it.
    fn obligations(
        &self,
        p: usize,
        proposal: &'a Proposal,
        below: Option<usize>,
    ) -> BTreeMap<Digest, &'a Obligation> {
        let l = self.ledger;
        let commons = proposal.commons.as_slice();
        let touch = |d: &Obligation| {
            d.region.commons == commons
                && proposal
                    .change
                    .iter()
                    .any(|(n, ..)| d.region.names.contains(n))
        };
        let made = l.record(p).map_or(0, |r| r.line);
        let from = self.path.iter().position(|c| *c == made).unwrap_or(0);
        let span: Vec<usize> = self.path.iter().skip(from).copied().collect();
        // Freed only if lifted in every charter of the span.
        let stand = |d: &Obligation| {
            touch(d)
                && span
                    .iter()
                    .filter_map(|c| l.charter(*c))
                    .any(|c| !c.text.lifted.contains(&d.id))
        };
        let mut out = BTreeMap::new();
        for charter in span.iter().filter_map(|c| l.charter(*c)) {
            for d in charter.text.obliges.values().filter(|d| touch(d)) {
                out.insert(d.id, d);
            }
        }
        for d in &proposal.obligations {
            out.insert(d.id, d);
        }
        if commons == CHARTER {
            return out;
        }
        let id = l.record(p).map(|r| r.event.id);
        for at in l.obligation_events.iter().filter(|at| self.set.has(**at)) {
            let Some(Body::Obligation {
                proposal: named,
                obligation: d,
            }) = l.record(*at).map(|r| &r.event.body)
            else {
                continue;
            };
            let binds = match named {
                Some(named) => Some(*named) == id && touch(d),
                None => stand(d),
            };
            if binds && self.level_at(*at) >= Level::Closing {
                out.insert(d.id, d);
            }
        }
        for q in self.carried(commons, below) {
            if let Some(Body::Proposal(carried)) = l.record(q).map(|r| &r.event.body) {
                for d in carried
                    .obligations
                    .iter()
                    .filter(|d| d.standing && stand(d))
                {
                    out.insert(d.id, d);
                }
            }
        }
        out
    }

    /// The proposals with standing obligations that the first reports of matched blocks on a commons'
    /// chain name, at a landing at a height only those below it. Those without any add nothing, so only
    /// these are looked for.
    fn carried(&self, commons: &[u8], below: Option<usize>) -> Vec<usize> {
        let l = self.ledger;
        if self.tip().is_none_or(|c| !c.pins.contains_key(commons)) {
            return Vec::new();
        }
        let chain = self.chain_of(commons);
        let end = below.unwrap_or(chain.len()).min(chain.len());
        let on_chain = |b: &Digest| self.place(&chain, b).is_some_and(|at| at >= 1 && at < end);
        let named = |q: usize| {
            let id = l.record(q).map(|r| r.event.id);
            l.cited_by.get(q).into_iter().flatten().any(|r| {
                let names = matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == id);
                let Some(valid) = l.valid.get(r).filter(|_| names && self.set.has(*r)) else {
                    return false;
                };
                on_chain(&valid.block)
                    && self.status(&valid.block) == "matched"
                    && self.reports_of(&valid.block).contains(r)
            })
        };
        l.standing
            .iter()
            .copied()
            .filter(|q| self.set.has(*q))
            .filter(|q| matches!(l.record(*q).map(|r| &r.event.body), Some(Body::Proposal(p)) if p.commons == commons))
            .filter(|q| named(*q))
            .collect()
    }

    // ---- evidence

    /// The version a proposal is judged on: the charter in force, or at landing the block before, or
    /// the highest block on the chain with its base's root. Other commons at their heads.
    fn version(&self, proposal: &Proposal, below: Option<usize>) -> Option<Version> {
        let l = self.ledger;
        let tip = self.tip()?;
        let commons = proposal.commons.as_slice();
        let base = if commons == CHARTER {
            tip.text.manifest.clone()
        } else {
            tip.pins.get(commons)?;
            let chain = self.chain_of(commons);
            match below {
                Some(height) => l.manifest_of(chain.get(height.checked_sub(1)?)?)?,
                None => chain.iter().rev().find_map(|block| {
                    let m = l.manifest_of(block)?;
                    (m.root(Root::Full) == proposal.base).then_some(m)
                })?,
            }
        };
        let proposed = base.apply(&proposal.change)?;
        let mut current = BTreeMap::new();
        current.insert(commons.to_vec(), base);
        if commons != CHARTER {
            current.insert(CHARTER.to_vec(), tip.text.manifest.clone());
        }
        for other in tip.pins.keys().filter(|c| c.as_slice() != commons) {
            let chain = self.chain_of(other);
            if let Some(head) = chain.last().and_then(|b| l.manifest_of(b)) {
                current.insert(other.clone(), head);
            }
        }
        Some(Version {
            commons: commons.to_vec(),
            proposed,
            current,
        })
    }

    fn evidence(&self, at: usize) -> Option<&'a Evidence> {
        match &self.ledger.record(at)?.event.body {
            Body::Evidence(evidence) => Some(evidence),
            _ => None,
        }
    }

    /// The slices evidence is judged by: its own, under a grant to narrow on the obligation's region,
    /// if it names any; otherwise everything the obligation reads.
    fn judged_by(&self, at: usize, evidence: &Evidence, d: &Obligation) -> Vec<Read> {
        let narrow = self
            .grant_of(at)
            .is_some_and(|g| g.may(&named("narrow/", &evidence.kind), &d.region));
        if narrow && !evidence.slices.is_empty() {
            return evidence
                .slices
                .iter()
                .map(|s| (s.of.clone(), s.names.clone(), s.view))
                .collect();
        }
        let all = |of: Option<Vec<u8>>| (of, Range::all(), Root::Full);
        let mut out = vec![all(None)];
        out.extend(d.reads.iter().cloned().map(|c| all(Some(c))));
        out
    }

    /// Whether evidence counts on an obligation for a proposal, judged by what it is judged by.
    fn countable(
        &self,
        at: usize,
        evidence: &Evidence,
        d: &Obligation,
        gone: &BTreeSet<Digest>,
        reads: &[Read],
    ) -> Option<()> {
        let version = self.ledger.versions.get(&at)?;
        let (seat, name) = self.seat_of(at)?;
        let voice = self.voice(&seat);
        let fits = evidence.obligation == d.id
            && d.kinds.contains(&evidence.kind)
            && version.commons == d.region.commons
            && d.by.contains(name)
            && !gone.contains(&voice);
        if !fits {
            return None;
        }
        let may = self.grant_of(at)?;
        if !may.may(&named("evidence/", &evidence.kind), &d.region) {
            return None;
        }
        let heard = match evidence.outcome {
            Outcome::Pass => {
                self.level_at(at) == Level::Full && self.live_voices(self.line).contains(&voice)
            }
            Outcome::Fail => self.level_at(at) >= Level::Closing && self.heard(at, voice, gone),
            Outcome::Unable => false,
        };
        if !heard {
            return None;
        }
        let present = reads
            .iter()
            .all(|(of, ..)| version.get(of.as_deref()).is_some());
        (present && covered(reads, &d.floors)).then_some(())
    }

    /// Whether a fail's voice could count, alone and with the obligation's apart out: here, or under the
    /// charter before the first charter block on the line that reached it.
    fn heard(&self, at: usize, voice: Digest, gone: &BTreeSet<Digest>) -> bool {
        let one: BTreeSet<Digest> = [voice].into_iter().collect();
        if self.count(&one, gone) >= 1 {
            return true;
        }
        let l = self.ledger;
        let first = self.path.iter().skip(1).filter_map(|c| l.charter(*c));
        let first = first.into_iter().find(|c| c.reach.has(at));
        first.is_some_and(|c| c.before.count(&BTreeSet::new(), &one, gone) >= 1)
    }

    /// The root of a manifest restricted to a range, in a view.
    fn sliced(&self, manifest: &Manifest, names: &Range, view: Root) -> Digest {
        if names.is_all() {
            return manifest.root(view);
        }
        let key = (manifest.root(Root::Full), names.clone(), view);
        if let Some(found) = self.slices.borrow().get(&key) {
            return *found;
        }
        let found = manifest.restrict(names).root(view);
        self.slices.borrow_mut().insert(key, found);
        found
    }

    /// Whether every slice evidence is judged by has the same root in another version. Its own root for a
    /// slice it named is the one it gave, which was checked when it was admitted.
    fn holds_in(&self, at: usize, reads: &[Read], other: &Version) -> bool {
        let Some(own) = self.ledger.versions.get(&at) else {
            return false;
        };
        let given = self.evidence(at).map_or(&[][..], |e| e.slices.as_slice());
        reads.iter().all(|(of, names, view)| {
            let Some(there) = other.get(of.as_deref()) else {
                return false;
            };
            let named = given
                .iter()
                .find(|s| s.of == *of && s.names == *names && s.view == *view);
            let mine = match named {
                Some(slice) => slice.root,
                None => match own.get(of.as_deref()) {
                    Some(m) => self.sliced(m, names, *view),
                    None => return false,
                },
            };
            mine == self.sliced(there, names, *view)
        })
    }

    /// Whether evidence was made on a version: its proposed root, and the root of every commons it names.
    fn made_on(&self, at: usize, other: &Version) -> bool {
        let Some(own) = self.ledger.versions.get(&at) else {
            return false;
        };
        let same = |a: &Manifest, b: &Manifest| a.root(Root::Full) == b.root(Root::Full);
        own.commons == other.commons
            && same(&own.proposed, &other.proposed)
            && own
                .current
                .iter()
                .all(|(c, m)| other.current.get(c).is_some_and(|o| same(m, o)))
    }

    /// Set-asides that apply here by their level, by what they target: full ones, and closing ones of a
    /// pass, which can only close.
    fn asides(&self) -> Rc<BTreeMap<usize, Vec<usize>>> {
        if let Some(found) = self.asides.borrow().as_ref() {
            return found.clone();
        }
        let l = self.ledger;
        let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for at in l.asides.iter().filter(|at| self.set.has(**at)) {
            let Some(Body::Ruling {
                target: Target::Aside(target),
                ..
            }) = l.record(*at).map(|r| &r.event.body)
            else {
                continue;
            };
            let Some(t) = l.position(target) else {
                continue;
            };
            let pass = self.evidence(t).is_some_and(|e| e.outcome == Outcome::Pass);
            let level = self.level_at(*at);
            if level == Level::Full || level == Level::Closing && pass {
                out.entry(t).or_default().push(*at);
            }
        }
        let out = Rc::new(out);
        *self.asides.borrow_mut() = Some(out.clone());
        out
    }

    /// The set-asides of evidence on an obligation that apply: their grants hold `rule/set-aside` on its
    /// region, checked when counted.
    fn asides_of(&self, d: &Obligation) -> BTreeMap<usize, Vec<usize>> {
        let all = self.asides();
        let mut out = BTreeMap::new();
        for (target, rulings) in all.iter() {
            if self.evidence(*target).is_none_or(|e| e.obligation != d.id) {
                continue;
            }
            let may = |w: &&usize| {
                self.grant_of(**w)
                    .is_some_and(|g| g.may(&named("rule/", SET_ASIDE), &d.region))
            };
            let applying: Vec<usize> = rulings.iter().filter(may).copied().collect();
            if !applying.is_empty() {
                out.insert(*target, applying);
            }
        }
        out
    }

    /// The evidence on an obligation that may count on a version: every fail, and every pass made on a
    /// version with its proposed root or whose slices all have their roots here. Any other pass neither
    /// was made on the version nor carries to it.
    fn offered(&self, d: &Obligation, version: &Version) -> BTreeSet<usize> {
        let Some(offered) = self.ledger.evidence.get(&d.id) else {
            return BTreeSet::new();
        };
        let mut out: BTreeSet<usize> = offered.fails.iter().copied().collect();
        let root = version.proposed.root(Root::Full);
        out.extend(offered.by_root.get(&root).into_iter().flatten());
        for (reads, by_roots) in &offered.by_slices {
            let roots: Option<Vec<Digest>> = reads
                .iter()
                .map(|(of, names, view)| {
                    Some(self.sliced(version.get(of.as_deref())?, names, *view))
                })
                .collect();
            out.extend(roots.and_then(|r| by_roots.get(&r)).into_iter().flatten());
        }
        out
    }

    /// An obligation's state on a version, and the evidence current there.
    fn state(
        &self,
        d: &Obligation,
        p: usize,
        proposal: &Proposal,
        version: &Version,
        aside: &BTreeMap<usize, Vec<usize>>,
        waived: bool,
    ) -> (State, Vec<usize>) {
        let l = self.ledger;
        let gone = self.apart(d.apart, p, proposal);
        let mut counted: Vec<Counted> = Vec::new();
        for at in &self.offered(d, version) {
            if !self.set.has(*at) || aside.contains_key(at) {
                continue;
            }
            let Some(evidence) = self.evidence(*at) else {
                continue;
            };
            // A pass matters only where it was made or carries, since only fails contradict: so the
            // cheap test of its roots comes before its level.
            let reads = self.judged_by(*at, evidence, d);
            let made = self.made_on(*at, version);
            let carries = !evidence.unpinned && self.holds_in(*at, &reads, version);
            if evidence.outcome == Outcome::Pass && !carries && !made {
                continue;
            }
            if self.countable(*at, evidence, d, &gone, &reads).is_some() {
                counted.push(Counted {
                    at: *at,
                    evidence,
                    reads,
                    made,
                    carries,
                });
            }
        }
        let carries = |one: &Counted, other: &Version| {
            !one.evidence.unpinned && self.holds_in(one.at, &one.reads, other)
        };
        let own = |at: usize| l.versions.get(&at);
        // Only a pass is silenced: by a counting fail where either would carry to the other's version.
        let contradicted = |one: &Counted| {
            one.evidence.outcome == Outcome::Pass
                && counted.iter().any(|other| {
                    other.evidence.outcome == Outcome::Fail
                        && (own(other.at).is_some_and(|v| carries(one, v))
                            || own(one.at).is_some_and(|v| carries(other, v)))
                })
        };
        let current: Vec<&Counted> = counted
            .iter()
            .filter(|one| one.made || one.carries && !contradicted(one))
            .collect();
        let outcomes = |o: Outcome| current.iter().filter(move |c| c.evidence.outcome == o);
        let passes: BTreeSet<Digest> = outcomes(Outcome::Pass)
            .filter_map(|c| self.seat_of(c.at).map(|(s, _)| self.voice(&s)))
            .collect();
        let fails = outcomes(Outcome::Fail).count() > 0;
        let at: Vec<usize> = current.iter().map(|c| c.at).collect();
        let state = if waived {
            State::Waived
        } else if !passes.is_empty() && fails {
            State::Disputed
        } else if fails {
            State::Refuted
        } else if self.count(&passes, &gone) >= d.at_least {
            State::Met
        } else {
            State::Unmet
        };
        (state, at)
    }

    // ---- decisions

    fn ids(&self, at: impl IntoIterator<Item = usize>) -> BTreeSet<Digest> {
        let id = |a: usize| self.ledger.record(a).map(|r| r.event.id);
        at.into_iter().filter_map(id).collect()
    }

    /// A proposal, judged here: at landing at a height, or else on its base or as it landed.
    pub(crate) fn judgment(&self, p: usize, below: Option<usize>) -> Rc<Judgment> {
        self.judgment_as(p, below, None, false)
    }

    /// The same, with a voice apart from every `certified` term as the maker of the block judged; or the
    /// judged decision, which verdicts sign, with every `certified` term replaced by its rule.
    pub(crate) fn judgment_as(
        &self,
        p: usize,
        below: Option<usize>,
        maker: Option<Digest>,
        decided: bool,
    ) -> Rc<Judgment> {
        let place = (p, below, maker, decided);
        if let Some(found) = self.judged.borrow().get(&place) {
            return found.clone();
        }
        let found = Rc::new(self.judge_now(place));
        self.judged.borrow_mut().insert(place, found.clone());
        found
    }

    fn judge_now(&self, (p, below, maker, decided): crate::view::Place) -> Judgment {
        let l = self.ledger;
        let Some(Body::Proposal(proposal)) = l.record(p).map(|r| &r.event.body) else {
            return Judgment::default();
        };
        // Under a version this kernel lacks, no decision is judged.
        if !l.judges_under(self.line) {
            return Judgment::default();
        }
        if below.is_none()
            && let Some(landed) = self.landed(p, proposal)
        {
            return Judgment {
                open: false,
                bare: false,
                mark: BTreeSet::new(),
                ..landed
            };
        }
        let mut out = Judgment::default();
        let Some(version) = self.version(proposal, below) else {
            return out;
        };
        let rulings = self.rulings_on(p);
        for (id, d) in self.obligations(p, proposal, below) {
            let waivers: Vec<usize> = rulings
                .iter()
                .filter(|(w, _, target)| {
                    matches!(target, Target::Waive(_, o) if *o == id)
                        && self.level_at(*w) == Level::Full
                        && self
                            .grant_of(*w)
                            .is_some_and(|g| g.may(&named("rule/", WAIVE), &d.region))
                })
                .map(|(w, ..)| *w)
                .collect();
            let aside = self.asides_of(d);
            let (state, current) =
                self.state(d, p, proposal, &version, &aside, !waivers.is_empty());
            // Bare, it is judged the same way with nothing waived or set aside.
            let bare = if aside.is_empty() && waivers.is_empty() {
                state
            } else {
                let (bare, _) = self.state(d, p, proposal, &version, &BTreeMap::new(), false);
                bare
            };
            let mark = if state == bare {
                BTreeSet::new()
            } else {
                self.ids(waivers.into_iter().chain(aside.into_values().flatten()))
            };
            let current = self.ids(current);
            out.states.insert(
                id,
                Judged {
                    state,
                    bare,
                    mark,
                    current,
                },
            );
        }
        let Some(rule) = self.tip().and_then(|c| c.text.rules.get(&proposal.commons)) else {
            return out;
        };
        if self.level_at(p) != Level::Full
            || self.done(p, &proposal.commons, &proposal.change, below)
        {
            return out;
        }
        let judged;
        let rule = if decided {
            judged = rule.judged();
            &judged
        } else {
            rule
        };
        let asides = self.asides();
        let at = At { below, maker };
        out.open = self.holds(rule, p, proposal, &out, Some(&asides), at);
        out.bare = self.holds(rule, p, proposal, &out, None, at);
        if out.open != out.bare {
            let mut mark: BTreeSet<Digest> = out
                .states
                .values()
                .flat_map(|s| s.mark.iter().copied())
                .collect();
            for (w, ..) in &rulings {
                mark.extend(self.ids(asides.get(w).into_iter().flatten().copied()));
            }
            out.mark = mark;
        }
        out
    }

    /// Where a proposal carried out by a block naming it was judged: the charter block's reach, or that of
    /// its block's first report naming it with the lowest id.
    fn landed(&self, p: usize, proposal: &Proposal) -> Option<Judgment> {
        let l = self.ledger;
        let id = l.record(p)?.event.id;
        if proposal.commons == CHARTER {
            for charter in self.path.iter().skip(1).filter_map(|c| l.charter(*c)) {
                let block = charter.at.and_then(|at| l.record(at));
                if let Some(Body::Charter(b)) = block.map(|r| &r.event.body)
                    && b.proposal == Some(id)
                {
                    return charter.judgment.clone();
                }
            }
            return None;
        }
        self.tip()?.pins.get(&proposal.commons)?;
        let chain = self.chain_of(&proposal.commons);
        // Only a block with a report naming it can be one whose first report names it: so the blocks of
        // valid reports that name it, in their order on the chain.
        let naming = l.cited_by.get(p).into_iter().flatten().filter(|r| {
            matches!(l.record(**r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == Some(id))
        });
        let blocks = naming.filter_map(|r| l.valid.get(r).map(|v| v.block));
        let placed =
            blocks.filter_map(|b| Some((self.place(&chain, &b).filter(|at| *at >= 1)?, b)));
        let placed: BTreeSet<(usize, Digest)> = placed.collect();
        for (_, block) in &placed {
            if self.status(block) != "matched" {
                continue;
            }
            let naming = self.reports_of(block).into_iter().filter(|r| {
                matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == Some(id))
            });
            let lowest = naming.min_by_key(|r| l.record(*r).map(|r| r.event.id));
            if let Some(report) = lowest {
                return l.valid.get(&report).and_then(|v| v.judgment.clone());
            }
        }
        None
    }

    /// Whether a rule holds: with the rulings that apply, or bare.
    fn holds(
        &self,
        rule: &Rule,
        p: usize,
        proposal: &Proposal,
        judged: &Judgment,
        asides: Option<&BTreeMap<usize, Vec<usize>>>,
        at: At,
    ) -> bool {
        let ruled = asides.is_some();
        let again = |r: &Rule| self.holds(r, p, proposal, judged, asides, at);
        let subjects = || self.apart(Apart::only_subjects(), p, proposal);
        let inside = |seats: &Seats, voice: &Digest, subjects: &BTreeSet<Digest>| match seats {
            Seats::Subjects => subjects.contains(&self.voice(voice)),
            Seats::Range(range) => range.contains(self.name_of(voice)),
        };
        let counted = |action: &[u8], seats: &Seats, apart: Apart| {
            let subjects = subjects();
            let yes: BTreeSet<Digest> = self
                .yes(p, action)
                .into_iter()
                .filter(|v| inside(seats, v, &subjects))
                .collect();
            let gone = self.apart(apart, p, proposal);
            (self.count(&yes, &gone), subjects, gone)
        };
        match rule {
            Rule::All(rules) => rules.iter().all(again),
            Rule::Any(rules) => rules.iter().any(again),
            Rule::Met => judged.states.values().all(|s| {
                let state = if ruled { s.state } else { s.bare };
                matches!(state, State::Met | State::Waived)
            }),
            Rule::Changes { names, rule } => {
                !proposal.change.iter().any(|(n, ..)| names.contains(n)) || again(rule)
            }
            Rule::By { seat, action } => self
                .tip()
                .and_then(|c| c.live.get(seat))
                .is_some_and(|s| self.yes(p, action).contains(&self.voice(s))),
            Rule::None {
                action,
                seats,
                apart,
            } => {
                let subjects = subjects();
                let gone = self.apart(*apart, p, proposal);
                !self.rulings_on(p).into_iter().any(|(w, act, target)| {
                    let aside = asides.is_some_and(|a| a.contains_key(&w));
                    let seat = self.seat_of(w).map(|(s, _)| s);
                    act == action.as_slice()
                        && matches!(target, Target::Event(_))
                        && !aside
                        && seat.is_some_and(|s| {
                            inside(seats, &s, &subjects) && !gone.contains(&self.voice(&s))
                        })
                        && self.level_at(w) >= Level::Closing
                })
            }
            Rule::Count {
                action,
                seats,
                at_least,
                apart,
            } => counted(action, seats, *apart).0 >= *at_least,
            Rule::ShareOf {
                action,
                seats,
                num,
                den,
                apart,
            } => {
                let (yes, subjects, gone) = counted(action, seats, *apart);
                let made = self.ledger.record(p).map_or(0, |r| r.line);
                let regions = event::changed(&proposal.commons, &proposal.change);
                let needs: Vec<Need> = regions
                    .into_iter()
                    .map(|region| Need {
                        action: named("rule/", action),
                        region,
                    })
                    .collect();
                let mut electorate = BTreeSet::new();
                for charter in [made, self.line]
                    .iter()
                    .filter_map(|c| self.ledger.charter(*c))
                {
                    for seat in charter.live.values() {
                        let may = self.ledger.grants.get(seat).is_some_and(|g| g.has(&needs));
                        if may && inside(seats, seat, &subjects) {
                            electorate.insert(self.voice(seat));
                        }
                    }
                }
                let all = self.graph().count(&self.roots_at(made), &electorate, &gone);
                let side = |a: u64, b: u64| u128::from(a).saturating_mul(u128::from(b));
                yes >= 1 && side(yes, *den) >= side(*num, all)
            }
            Rule::Certified {
                seats,
                at_least,
                rule,
                apart,
            } => {
                again(rule) && {
                    let term = Term {
                        seats,
                        apart: *apart,
                    };
                    let (voices, gone, _) = self.judges(term, p, proposal, at, ruled);
                    self.count(&voices, &gone) >= *at_least
                }
            }
        }
    }

    // ---- verdicts

    /// The block a judgment puts a proposal's change onto: for the charter its last change, at a landing
    /// the block before, and otherwise the highest block on the chain with the proposal's base root.
    fn onto(&self, proposal: &Proposal, below: Option<usize>) -> Option<Digest> {
        let l = self.ledger;
        if proposal.commons == CHARTER {
            return Some(l.charter_id(l.last_change(self.line)));
        }
        self.tip()?.pins.get(&proposal.commons)?;
        let chain = self.chain_of(&proposal.commons);
        match below {
            Some(height) => chain.get(height.checked_sub(1)?).copied(),
            None => chain.iter().rev().copied().find(|block| {
                l.manifest_of(block)
                    .is_some_and(|m| m.root(Root::Full) == proposal.base)
            }),
        }
    }

    /// The digest of a commons' rule entry under a charter, of its content alone.
    fn rule_digest(&self, charter: usize, commons: &[u8]) -> Option<Digest> {
        let text = &self.ledger.charter(charter)?.text;
        text.manifest.get(&[b"rule/", commons].concat())
    }

    /// For a `certified` term: the voices with a current verdict on a proposal, those taken out, and the
    /// verdicts. Current: full here, its voice live where the proposal was made and here, in the term's
    /// seats, not set apart and not the maker's; true; naming the block judged here; with the rule and
    /// version it signed in force at every charter block from its own to this one; and, with rulings,
    /// signing `open`, or, bare, the judged decision open bare in its own reach. Here the judged
    /// decision must be open, with rulings or bare (verdicts §4).
    pub(crate) fn judges(
        &self,
        term: Term,
        p: usize,
        proposal: &Proposal,
        at: At,
        ruled: bool,
    ) -> (BTreeSet<Digest>, BTreeSet<Digest>, BTreeSet<usize>) {
        let l = self.ledger;
        let mut gone = self.apart(term.apart, p, proposal);
        gone.extend(at.maker);
        let (mut voices, mut used) = (BTreeSet::new(), BTreeSet::new());
        let decided = self.judgment_as(p, at.below, None, true);
        if !(if ruled { decided.open } else { decided.bare }) {
            return (voices, gone, used);
        }
        let onto = self.onto(proposal, at.below);
        let subjects = match term.seats {
            Seats::Subjects => self.apart(Apart::only_subjects(), p, proposal),
            Seats::Range(_) => BTreeSet::new(),
        };
        let inside = |voice: &Digest| match term.seats {
            Seats::Subjects => subjects.contains(voice),
            Seats::Range(range) => range.contains(self.name_of(voice)),
        };
        let made = l.record(p).map_or(0, |r| r.line);
        let live: BTreeSet<Digest> = self
            .live_voices(made)
            .intersection(&self.live_voices(self.line))
            .copied()
            .collect();
        for k in l.verdicts.get(&p).into_iter().flatten().copied() {
            if !self.set.has(k) {
                continue;
            }
            let (Some(record), Some(truth)) = (l.record(k), l.truths.get(&k)) else {
                continue;
            };
            let Body::Verdict(verdict) = &record.event.body else {
                continue;
            };
            let Some((seat, _)) = self.seat_of(k) else {
                continue;
            };
            let voice = self.voice(&seat);
            if gone.contains(&voice) || !live.contains(&voice) || !inside(&voice) {
                continue;
            }
            if self.level_at(k) != Level::Full || Some(verdict.at) != onto {
                continue;
            }
            let signed = if ruled { verdict.open } else { truth.bare };
            if truth.truth != Some(true) || !signed {
                continue;
            }
            // The whole span: from the charter in force in its own reach to the one here.
            let from = self.path.iter().position(|c| *c == record.line);
            let span = from.map_or(&[][..], |from| self.path.get(from..).unwrap_or_default());
            let stood = span.iter().all(|c| {
                self.rule_digest(*c, &proposal.commons) == verdict.rule
                    && l.version(*c) == verdict.kernel
            });
            if stood && from.is_some() {
                voices.insert(voice);
                used.insert(k);
            }
        }
        (voices, gone, used)
    }

    /// Whether a verdict says what the kernel computes in its own reach, which is this view: the judged
    /// decision with the change put onto the block it names, and the rule and version in force here.
    /// Also whether the judged decision is open bare here, which nobody signs.
    pub(crate) fn truth_of(&self, verdict: &Verdict) -> Truth {
        let l = self.ledger;
        let unknown = Truth {
            truth: None,
            bare: false,
        };
        let falsely = Truth {
            truth: Some(false),
            bare: false,
        };
        if !l.judges_under(self.line) {
            return unknown;
        }
        let Some(p) = l.position(&verdict.proposal) else {
            return falsely;
        };
        let Some(Body::Proposal(proposal)) = l.record(p).map(|r| &r.event.body) else {
            return falsely;
        };
        let below = if proposal.commons == CHARTER {
            if verdict.at != l.charter_id(l.last_change(self.line)) {
                return falsely;
            }
            None
        } else {
            if self
                .tip()
                .is_none_or(|c| !c.pins.contains_key(&proposal.commons))
            {
                return falsely;
            }
            let chain = self.chain_of(&proposal.commons);
            match chain.iter().position(|b| *b == verdict.at) {
                Some(at) => Some(at.saturating_add(1)),
                None => return falsely,
            }
        };
        let decided = self.judgment_as(p, below, None, true);
        let says = (verdict.rule, verdict.kernel, verdict.open);
        let is = (
            self.rule_digest(self.line, &proposal.commons),
            l.version(self.line),
            decided.open,
        );
        Truth {
            truth: Some(says == is),
            bare: decided.bare,
        }
    }

    // ---- citing

    /// A definition with this id in an event's reach: a charter entry on its line, a proposal's own list,
    /// or an obligation event.
    pub(crate) fn defined_for(&self, w: usize, id: &Digest) -> Option<&'a Obligation> {
        let l = self.ledger;
        let line = l.record(w)?.line;
        for charter in l.path(line).iter().filter_map(|c| l.charter(*c)) {
            if let Some(d) = charter.text.obliges.values().find(|d| d.id == *id) {
                return Some(d);
            }
        }
        let reach = self.reach_of(w);
        for at in l.definitions.get(id).into_iter().flatten() {
            if !reach.has(*at) {
                continue;
            }
            let found = match &l.record(*at)?.event.body {
                Body::Proposal(p) => p.obligations.iter().find(|d| d.id == *id),
                Body::Obligation { obligation, .. } => Some(obligation),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// For evidence, a waiver or a set-aside of evidence: whether a citer's grant could have done it.
    /// The region is the obligation's, as some definition in the citer's reach says. A citer that holds
    /// none can't cite evidence or a waiver; for a set-aside, it must hold the action everywhere.
    pub(crate) fn could_on_obligation(&self, w: usize, done: &Body, grant: &Grant) -> Option<bool> {
        let l = self.ledger;
        let (action, id, need_definition) = match done {
            Body::Evidence(e) => (named("evidence/", &e.kind), e.obligation, true),
            Body::Ruling {
                target: Target::Waive(_, id),
                ..
            } => (named("rule/", WAIVE), *id, true),
            Body::Ruling {
                target: Target::Aside(t),
                ..
            } => match &l.event(t)?.body {
                Body::Evidence(e) => (named("rule/", SET_ASIDE), e.obligation, false),
                _ => return None,
            },
            _ => return None,
        };
        Some(match self.defined_for(w, &id) {
            Some(d) => grant.may(&action, &d.region),
            None if need_definition => false,
            None => {
                let everywhere = Cap {
                    actions: Range::only(&action),
                    commons: None,
                    names: Range::all(),
                };
                grant.caps.iter().any(|c| c.covers(&everywhere))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Read, covered};
    use crate::manifest::Root;
    use crate::rule::Floor;
    use crate::scope::Range;

    fn r(from: &str, to: Option<&str>) -> Range {
        Range::new(from.into(), to.map(Into::into)).unwrap_or_else(Range::all)
    }

    #[test]
    fn floors_are_covered_together() {
        let floor = |view| Floor {
            of: None,
            names: r("a", Some("d")),
            view,
        };
        let read = |from, to, view| -> Read { (None, r(from, to), view) };
        let gap = [
            read("a", Some("b"), Root::Full),
            read("c", Some("d"), Root::Full),
        ];
        assert!(!covered(&gap, &[floor(Root::Full)]));
        let whole = [
            read("a", Some("b"), Root::Full),
            read("b", Some("c"), Root::Full),
            read("c", Some("e"), Root::Full),
        ];
        assert!(covered(&whole, &[floor(Root::Full)]));
        let names = [read("a", None, Root::Names)];
        assert!(covered(&names, &[floor(Root::Names)]));
        assert!(!covered(&names, &[floor(Root::Full)]));
        assert!(covered(
            &[read("", None, Root::Full)],
            &[floor(Root::Names)]
        ));
        let open = Floor {
            of: None,
            names: r("a", None),
            view: Root::Full,
        };
        assert!(!covered(&whole, std::slice::from_ref(&open)));
        assert!(covered(&[read("a", None, Root::Full)], &[open]));
    }
}
