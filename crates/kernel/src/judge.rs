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
use crate::view::{Kind, Level, Mode, Place, View};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Not;
use std::rc::Rc;
use std::sync::Arc;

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
    /// Every fail and pass, rising: bare, whether some is unknown is asked of each.
    all: Vec<usize>,
}

impl Offered {
    /// Adds evidence made on its own version.
    pub(crate) fn add(&mut self, at: usize, evidence: &Evidence, own: &Version) {
        if evidence.outcome != Outcome::Unable {
            self.all.push(at);
        }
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

/// How evidence is counted (judging §3, §4): as it said; or, for evidence unknown bare, as a pass or as
/// a fail, whichever it would have said, or as a fail only.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Said,
    Either,
    Fail,
}

/// Bare, the parts of a version that evidence unknown bare read as the record can't hold them, which
/// match anything (judging §4): the charter always, every commons whose block it names isn't one bare,
/// and the proposed version where its own commons is among them. A proposed version in doubt is its base
/// in doubt with its change made, so it still holds what that change sets (A269).
#[derive(Default)]
struct Doubt {
    proposed: bool,
    commons: BTreeSet<Vec<u8>>,
    /// Where the proposed version is in doubt and the evidence names a proposal: each name its change
    /// sets, with the digest it sets, or `None` where it takes the name out. Empty otherwise.
    fixed: BTreeMap<Vec<u8>, Option<Digest>>,
}

impl Doubt {
    fn has(&self, of: Option<&[u8]>) -> bool {
        match of {
            None => self.proposed,
            Some(commons) => self.commons.contains(commons),
        }
    }
}

/// Whether a manifest agrees, in a range and a view, with what a proposed version in doubt fixes: in
/// full, each fixed name with the same digest or absent from both; in names, present in both or absent
/// from both (A269).
fn fits(
    manifest: &Manifest,
    fixed: &BTreeMap<Vec<u8>, Option<Digest>>,
    names: &Range,
    view: Root,
) -> bool {
    fixed
        .iter()
        .filter(|(name, _)| names.contains(name))
        .all(|(name, to)| match view {
            Root::Full => manifest.get(name) == *to,
            Root::Names => manifest.get(name).is_some() == to.is_some(),
        })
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
    /// Bare only: what the record can't say, some evidence that read what a charter ruling changed bearing
    /// on it, or whether it binds resting on a block whose bare status is unknown (judging §4).
    Unknown,
    /// Bare only: unknown, but a known fail is current, which no pass silences, so not met. Its name is
    /// `unknown` (judging §4).
    UnknownNotMet,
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
            State::Unknown | State::UnknownNotMet => "unknown",
        }
    }

    /// The same, unknown read as one value however it is known not met: what is compared for marks.
    fn unknowns_as_one(self) -> State {
        match self {
            State::UnknownNotMet => State::Unknown,
            other => other,
        }
    }
}

/// Kleene's not.
impl Not for Tri {
    type Output = Tri;

    fn not(self) -> Tri {
        match self {
            Tri::False => Tri::True,
            Tri::True => Tri::False,
            Tri::Unknown => Tri::Unknown,
        }
    }
}

/// A bare value: true, false, or unknown where the record can't say what it would have been, because it
/// rests on what a charter ruling changed (judging §4). It is never read as either; Kleene's rules combine
/// it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tri {
    /// Known not to hold.
    #[default]
    False,
    /// Known to hold.
    True,
    /// What the record can't say.
    Unknown,
}

impl Tri {
    /// A known value.
    pub fn known(value: bool) -> Self {
        if value { Tri::True } else { Tri::False }
    }

    /// Unknown if true: what could reach a count, were the unknown counted, may.
    #[must_use]
    pub(crate) fn and_unknown(self) -> Self {
        match self {
            Tri::True => Tri::Unknown,
            other => other,
        }
    }

    /// Kleene's and, in order: false at the first false, else unknown if any is, else true.
    pub fn all(values: impl IntoIterator<Item = Tri>) -> Self {
        let mut unknown = false;
        for value in values {
            match value {
                Tri::False => return Tri::False,
                Tri::Unknown => unknown = true,
                Tri::True => {}
            }
        }
        if unknown { Tri::Unknown } else { Tri::True }
    }

    /// Kleene's or, in order: true at the first true, else unknown if any is, else false.
    pub fn any(values: impl IntoIterator<Item = Tri>) -> Self {
        Tri::all(values.into_iter().map(Tri::not)).not()
    }
}

/// One obligation, judged with its rulings and without. Bare, the blocks below are read by their bare
/// statuses, so an obligation can bind only one way; its state the other way is `None` (judging §4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    /// With waivers and set-asides; `None` if it binds only bare.
    pub state: Option<State>,
    /// Without any, everywhere; `None` if it binds only with them, and `Unknown` where the record can't say.
    pub bare: Option<State>,
    /// Where the two differ: every waiver of it for the proposal, and every set-aside of evidence on it.
    /// Where it binds one way only: the marks of the blocks below that carried it in one way only.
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
    /// Whether it would be, without waivers and set-asides: true, false or unknown.
    pub bare: Tri,
    /// Where the two differ: its closure, whole (P152): the marks of every obligation whose states
    /// differ, every set-aside of a ruling on it, every own ruling of every state, changing it or not,
    /// and the closure of everything it reads; and where it was carried out one way only, the marks of
    /// the blocks below that make its change and are matched one way only.
    pub mark: BTreeSet<Digest>,
    /// Every own ruling of every state, either way, changing it or not: with rulings, each obligation's
    /// waivers and set-asides of evidence toward it that apply; bare, those put back for each obligation
    /// that binds bare. Two can cancel inside one state, and either alone changes it (judging §4, P145).
    pub(crate) own: BTreeSet<Digest>,
    /// With rulings, the set-asides of rulings on its proposal that apply.
    pub(crate) on: BTreeSet<Digest>,
    /// Where it was carried out by a block naming it, with rulings or bare: where it landed with rulings,
    /// and where it landed bare. Its closure reads both sides (P152); a side held for a version this
    /// kernel lacks has none (P355).
    pub(crate) landed: Option<(Landing, Landing)>,
}

/// A judgment's closure: every mark it gives whatever reads it, all its decision's mark would hold were
/// it to differ (judging §4, P152). Computed once where the judgment is made, and shared.
pub(crate) type Closure = Arc<BTreeSet<Digest>>;

/// One obligation in one pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OnePass {
    pub(crate) state: State,
    /// Its state with its own waivers and set-asides left out.
    pub(crate) unruled: State,
    pub(crate) current: BTreeSet<Digest>,
    /// Its own waivers, and the set-asides of evidence on it, that apply.
    pub(crate) own: BTreeSet<Digest>,
    /// Bare: its own waivers and the set-asides of evidence on it, as they apply with rulings, every one,
    /// changing it or not; a decision that differs names them all (judging §4, P136, P145).
    pub(crate) back: BTreeSet<Digest>,
    /// Whether putting those back on the bare line changes its state as if it binds: then its mark
    /// names them (P132, P136).
    pub(crate) put_back: bool,
}

/// A proposal judged once: with rulings, or, bare or half, with none (judging §4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pass {
    pub(crate) states: BTreeMap<Digest, OnePass>,
    /// The set-asides of rulings on it that apply.
    pub(crate) on: BTreeSet<Digest>,
    pub(crate) open: Tri,
}

impl Judgment {
    /// Whether its decision with rulings and its bare one differ: where the bare one is unknown, always.
    pub fn differs(&self) -> bool {
        Tri::known(self.open) != self.bare
    }

    /// The same judgment bare where nothing bare can be said: every state's bare value unknown.
    pub(crate) fn unknown(&self) -> Judgment {
        let unknown = |s: &Judged| Judged {
            state: Some(State::Unknown),
            bare: Some(State::Unknown),
            mark: BTreeSet::new(),
            current: s.current.clone(),
        };
        Judgment {
            states: self
                .states
                .iter()
                .map(|(id, s)| (*id, unknown(s)))
                .collect(),
            open: false,
            bare: Tri::Unknown,
            ..Judgment::default()
        }
    }
}

impl Pass {
    /// A bare pass where nothing can be said, on the obligations of one with rulings.
    pub(crate) fn unknown(&self) -> Pass {
        let unknown = |s: &OnePass| OnePass {
            state: State::Unknown,
            unruled: State::Unknown,
            current: s.current.clone(),
            own: BTreeSet::new(),
            back: BTreeSet::new(),
            put_back: false,
        };
        Pass {
            states: self
                .states
                .iter()
                .map(|(id, s)| (*id, unknown(s)))
                .collect(),
            on: BTreeSet::new(),
            open: Tri::Unknown,
        }
    }
}

/// Where a walk finds a proposal carried out by naming it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Landing {
    None,
    /// The event that did: its charter block, or a first report.
    At(usize),
    /// Bare, a block below whose bare status is unknown names it.
    Unknown,
    /// A block held under a version this kernel lacks names it (A240).
    Held,
}

/// Where the judgment at a landing or report is made: the proposal, the height it lands at, the line,
/// the pass it is set beside there, and what its event stored when admitted, the judgment and its
/// closures, set beside each pass.
struct LandingAt<'a> {
    p: usize,
    below: Option<usize>,
    line: usize,
    kind: Kind,
    stored: Option<(&'a Judgment, &'a [Closure; 2])>,
}

/// A judgment made at a landing: as it is stored, or made again.
pub(crate) enum Landed<'a> {
    Stored(&'a Judgment),
    Made(Rc<Judgment>),
}

impl std::ops::Deref for Landed<'_> {
    type Target = Judgment;

    fn deref(&self) -> &Judgment {
        match self {
            Landed::Stored(judged) => judged,
            Landed::Made(judged) => judged,
        }
    }
}

/// A judgment's own part of its closure, wherever it differs or not: its decision's mark, each state's,
/// and every ruling that could cancel in it, its states' own rulings and the set-asides of rulings on its
/// proposal (P145).
fn every_mark(judged: &Judgment) -> BTreeSet<Digest> {
    let states = judged.states.values().flat_map(|s| s.mark.iter());
    let cancel = judged.own.iter().chain(&judged.on);
    judged
        .mark
        .iter()
        .chain(states)
        .chain(cancel)
        .copied()
        .collect()
}

/// A judgment's own part joined with the closures it reads: one of them, shared, where it adds nothing.
pub(crate) fn union(own: BTreeSet<Digest>, parts: impl IntoIterator<Item = Closure>) -> Closure {
    let mut parts: Vec<Closure> = parts.into_iter().filter(|c| !c.is_empty()).collect();
    parts.dedup_by(|a, b| Arc::ptr_eq(a, b));
    if own.is_empty()
        && parts.len() == 1
        && let Some(only) = parts.pop()
    {
        return only;
    }
    let mut out = own;
    for part in &parts {
        out.extend(part.iter().copied());
    }
    Arc::new(out)
}

/// A slice that evidence is judged by, without its root.
type Read = (Option<Vec<u8>>, Range, Root);

/// Where a decision is judged: the height it lands at, and the voice of the block's maker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct At {
    pub(crate) below: Option<usize>,
    pub(crate) maker: Option<Digest>,
}

/// What a `certified` term counts in one pass (verdicts §4).
#[derive(Clone, Debug, Default)]
pub(crate) struct Judges {
    /// The voices with a current verdict.
    pub(crate) voices: BTreeSet<Digest>,
    /// Those taken out.
    pub(crate) gone: BTreeSet<Digest>,
    /// The current verdicts.
    pub(crate) used: BTreeSet<usize>,
    /// Bare, the voices of verdicts whose currency is unknown, but for those with a current one.
    pub(crate) unknown: BTreeSet<Digest>,
    /// Bare, every verdict whose currency is unknown, whatever its voice: the bare certificate can't be
    /// said where there is one (verdicts §5, P146).
    pub(crate) unsure: BTreeSet<usize>,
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

    /// The voice a seat belongs to: the seat that began it. Bare, as the bare line has it: a seat set by
    /// a charter block that doesn't mean bare what it means with rulings continues only the voice a
    /// rotation in force bare gave it (judging §4).
    pub(crate) fn voice(&self, seat: &Digest) -> Digest {
        self.ledger.voice_as(seat, self.mode == Mode::Bare)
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
        if let Some(found) = self.facts.live.borrow().get(&charter) {
            return found.clone();
        }
        let live = self.ch(charter).map(|c| c.live.values());
        let found: Rc<BTreeSet<Digest>> =
            Rc::new(live.into_iter().flatten().map(|s| self.voice(s)).collect());
        self.facts.live.borrow_mut().insert(charter, found.clone());
        found
    }

    pub(crate) fn roots_at(&self, charter: usize) -> BTreeSet<Digest> {
        let Some(c) = self.ch(charter) else {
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
        if let Some(found) = self.facts.graph.borrow().as_ref() {
            return found.clone();
        }
        let l = self.ledger;
        let mut edges = BTreeSet::new();
        for charter in self.path.iter().filter_map(|c| self.ch(*c)) {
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
        *self.facts.graph.borrow_mut() = Some(graph.clone());
        graph
    }

    fn count(&self, targets: &BTreeSet<Digest>, gone: &BTreeSet<Digest>) -> u64 {
        let key = (targets.clone(), gone.clone());
        if let Some(found) = self.facts.counts.borrow().get(&key) {
            return *found;
        }
        let found = self.graph().count(&BTreeSet::new(), targets, gone);
        self.facts.counts.borrow_mut().insert(key, found);
        found
    }

    /// A voice's sponsors at admission. Later vouches add paths, never sponsors.
    fn admitted(&self, voice: &Digest) -> BTreeSet<Digest> {
        let sponsors = self
            .path
            .iter()
            .filter_map(|c| self.ch(*c)?.sponsors.get(voice));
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
                for charter in [self.line, made].iter().filter_map(|c| self.ch(*c)) {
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
    /// At a landing, standing ones from proposals carried out come only from the blocks below it. Bare,
    /// those are the blocks matched bare, and the charter's entries the bare line's (judging §4); and
    /// those that bind only through a block below whose bare status is unknown, whether they bind
    /// unknown, by id.
    fn obligations(
        &self,
        p: usize,
        proposal: &'a Proposal,
        below: Option<usize>,
    ) -> (BTreeMap<Digest, &'a Obligation>, BTreeSet<Digest>) {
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
                    .filter_map(|c| self.ch(*c))
                    .any(|c| !c.text.lifted.contains(&d.id))
        };
        let mut out = BTreeMap::new();
        for charter in span.iter().filter_map(|c| self.ch(*c)) {
            for d in charter.text.obliges.values().filter(|d| touch(d)) {
                out.insert(d.id, d);
            }
        }
        for d in &proposal.obligations {
            out.insert(d.id, d);
        }
        // Under version 3, those of every share on its grant's path that touch its change, from admission
        // (judging §2, P281 to P288).
        if l.binds_shares(self.line, self.mode == Mode::Bare)
            && let Some(record) = l.record(p)
        {
            for (id, d) in l.chain_obligations(&record.event.under) {
                if touch(d) {
                    out.insert(id, d);
                }
            }
        }
        if commons == CHARTER {
            return (out, BTreeSet::new());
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
        let (carried, unsure) = self.carried(commons, below);
        let standing = |q: usize| match l.record(q).map(|r| &r.event.body) {
            Some(Body::Proposal(carried)) => carried.obligations.as_slice(),
            _ => &[],
        };
        for q in carried {
            for d in standing(q).iter().filter(|d| d.standing && stand(d)) {
                out.insert(d.id, d);
            }
        }
        let mut unknown = BTreeSet::new();
        for q in unsure {
            for d in standing(q).iter().filter(|d| d.standing && stand(d)) {
                if let Entry::Vacant(e) = out.entry(d.id) {
                    e.insert(d);
                    unknown.insert(d.id);
                }
            }
        }
        (out, unknown)
    }

    /// The proposals with standing obligations that the first reports of matched blocks on a commons'
    /// chain name, at a landing at a height only those below it; and, bare, those named by such a block
    /// whose bare status is unknown and by no matched one. Those without any add nothing, so only these
    /// are looked for.
    fn carried(&self, commons: &[u8], below: Option<usize>) -> (Vec<usize>, Vec<usize>) {
        let l = self.ledger;
        if self.tip().is_none_or(|c| !c.pins.contains_key(commons)) {
            return (Vec::new(), Vec::new());
        }
        let chain = self.chain_of(commons);
        let end = below.unwrap_or(chain.len()).min(chain.len());
        let on_chain = |b: &Digest| self.place(&chain, b).is_some_and(|at| at >= 1 && at < end);
        // The statuses of the blocks below whose first reports name it.
        let named = |q: usize| {
            let id = l.record(q).map(|r| r.event.id);
            let mut found = (false, false);
            for r in l.cited_by.get(q).into_iter().flatten() {
                let names = matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == id);
                // A block below read as final has its first reports as fixed at its pin, which this
                // set may not hold (P265).
                let held = |b: &Digest| self.set.has(*r) || self.as_final(b).is_some();
                let Some(valid) = self.seen(*r).filter(|v| names && held(&v.block)) else {
                    continue;
                };
                if !on_chain(&valid.block) || !self.reports_of(&valid.block).contains(r) {
                    continue;
                }
                match self.status(&valid.block) {
                    "matched" => found.0 = true,
                    "unknown" => found.1 = true,
                    _ => {}
                }
            }
            found
        };
        let (mut carried, mut unsure) = (Vec::new(), Vec::new());
        let finals = self.reads_final();
        for q in l
            .standing
            .iter()
            .copied()
            .filter(|q| finals || self.set.has(*q))
        {
            if !matches!(l.record(q).map(|r| &r.event.body), Some(Body::Proposal(p)) if p.commons == commons)
            {
                continue;
            }
            match named(q) {
                (true, _) => carried.push(q),
                (false, true) => unsure.push(q),
                _ => {}
            }
        }
        (carried, unsure)
    }

    /// The marks of the blocks on a commons' chain, at a landing at a height only those below it, whose
    /// status and status in the pass of a kind differ, of those given.
    fn differing<'b>(
        &self,
        commons: &[u8],
        below: Option<usize>,
        blocks: impl IntoIterator<Item = &'b Digest>,
        kind: Kind,
    ) -> BTreeSet<Digest> {
        // A commons the charter doesn't pin, the charter's own included, has no block above genesis.
        let mut out = BTreeSet::new();
        let chain = self.chain_of(commons);
        let end = below.unwrap_or(chain.len()).min(chain.len());
        let on_chain = |b: &Digest| self.place(&chain, b).is_some_and(|at| at >= 1 && at < end);
        for block in blocks {
            if on_chain(block) && self.status(block) != self.status_of(block, kind) {
                out.extend(self.marks_of(block, kind));
            }
        }
        out
    }

    /// The first reports here, of blocks on the chain, that name a proposal listing an obligation.
    fn naming_listing(&self, id: &Digest) -> Vec<Digest> {
        let l = self.ledger;
        let mut blocks = Vec::new();
        for q in l.definitions.get(id).into_iter().flatten().copied() {
            // Each proposal indexed under it lists it.
            if !matches!(l.record(q).map(|r| &r.event.body), Some(Body::Proposal(_))) {
                continue;
            }
            let named = l.record(q).map(|r| r.event.id);
            for r in l.cited_by.get(q).into_iter().flatten() {
                let names = matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == named);
                if let Some(valid) = self.seen(*r).filter(|_| names)
                    && self.reports_of(&valid.block).contains(r)
                {
                    blocks.push(valid.block);
                }
            }
        }
        blocks
    }

    /// For an obligation that binds only one way: the marks of the blocks below whose two statuses differ
    /// and some first report of which names a proposal listing it (judging §4).
    fn brought(
        &self,
        id: &Digest,
        commons: &[u8],
        below: Option<usize>,
        kind: Kind,
    ) -> BTreeSet<Digest> {
        self.differing(commons, below, &self.naming_listing(id), kind)
    }

    /// The closure of the blocks below that a judgment reads, one that makes its change or one whose
    /// first reports name a proposal with a standing obligation that would bind it: what binds and what
    /// lands. Two rulings below can cancel in a block's status, bare and not, at any depth, and each
    /// still decides it (A204, P152).
    fn read_marks(
        &self,
        p: usize,
        proposal: &Proposal,
        below: Option<usize>,
        kind: Kind,
    ) -> Closure {
        let key = (p, below, kind);
        if let Some(found) = self.read.borrow().get(&key) {
            return found.clone();
        }
        let found = self.find_read_marks(proposal, below, kind);
        self.read.borrow_mut().insert(key, found.clone());
        found
    }

    fn find_read_marks(&self, proposal: &Proposal, below: Option<usize>, kind: Kind) -> Closure {
        let l = self.ledger;
        let commons = proposal.commons.as_slice();
        // A commons the charter doesn't pin, the charter's own included, has no block above genesis.
        let chain = self.chain_of(commons);
        let end = below.unwrap_or(chain.len()).min(chain.len());
        let on_chain = |b: &Digest| self.place(&chain, b).is_some_and(|at| at >= 1 && at < end);
        let mut blocks: BTreeSet<Digest> = l
            .changes
            .get(&proposal.change)
            .into_iter()
            .flatten()
            .filter(|b| on_chain(b))
            .copied()
            .collect();
        let binds = |d: &Obligation| {
            d.standing
                && d.region.commons == commons
                && proposal
                    .change
                    .iter()
                    .any(|(n, ..)| d.region.names.contains(n))
        };
        let finals = self.reads_final();
        for q in l
            .standing
            .iter()
            .copied()
            .filter(|q| finals || self.set.has(*q))
        {
            let Some(Body::Proposal(listing)) = l.record(q).map(|r| &r.event.body) else {
                continue;
            };
            if !listing.obligations.iter().any(binds) {
                continue;
            }
            let named = l.record(q).map(|r| r.event.id);
            for r in l.cited_by.get(q).into_iter().flatten() {
                let names = matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == named);
                if let Some(valid) = self.seen(*r).filter(|_| names)
                    && on_chain(&valid.block)
                    && self.reports_of(&valid.block).contains(r)
                {
                    blocks.insert(valid.block);
                }
            }
        }
        let parts = blocks.iter().map(|block| self.block_closure(block, kind));
        union(BTreeSet::new(), parts)
    }

    // ---- evidence

    /// The version a proposal is judged on: the charter in force, or at landing the block before, or
    /// the highest block on the chain with its base's root. Other commons at their heads.
    fn version_of(
        &self,
        p: usize,
        proposal: &Proposal,
        below: Option<usize>,
    ) -> Option<Rc<Version>> {
        let key = (p, below);
        if let Some(found) = self.facts.versions.borrow().get(&key) {
            return found.clone();
        }
        let found = self.version(proposal, below).map(Rc::new);
        self.facts.versions.borrow_mut().insert(key, found.clone());
        found
    }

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

    /// Whether evidence counts on an obligation for a proposal, judged by what it is judged by, read as
    /// it said or, unknown bare, as either or as a fail. An unable counts for nothing either way.
    fn countable(
        &self,
        at: usize,
        evidence: &Evidence,
        d: &Obligation,
        gone: &BTreeSet<Digest>,
        reads: &[Read],
        reading: Reading,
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
        let pass =
            || self.level_at(at) == Level::Full && self.live_voices(self.line).contains(&voice);
        let fail = || self.level_at(at) >= Level::Closing && self.heard(at, voice, gone);
        let heard = match (evidence.outcome, reading) {
            (Outcome::Unable, _) => false,
            (_, Reading::Either) => pass() || fail(),
            (_, Reading::Fail) | (Outcome::Fail, Reading::Said) => fail(),
            (Outcome::Pass, Reading::Said) => pass(),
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
        let first = self.path.iter().skip(1).filter_map(|c| self.ch(*c));
        let first = first.into_iter().find(|c| c.reach.has(at));
        first.is_some_and(|c| c.before.count(&BTreeSet::new(), &one, gone) >= 1)
    }

    /// The root of a manifest restricted to a range, in a view.
    fn sliced(&self, manifest: &Manifest, names: &Range, view: Root) -> Digest {
        if names.is_all() {
            return manifest.root(view);
        }
        let key = (manifest.root(Root::Full), names.clone(), view);
        if let Some(found) = self.facts.slices.borrow().get(&key) {
            return *found;
        }
        let found = manifest.restrict(names).root(view);
        self.facts.slices.borrow_mut().insert(key, found);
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
    fn made_on(own: &Version, other: &Version) -> bool {
        let same = |a: &Manifest, b: &Manifest| a.root(Root::Full) == b.root(Root::Full);
        own.commons == other.commons
            && same(&own.proposed, &other.proposed)
            && own
                .current
                .iter()
                .all(|(c, m)| other.current.get(c).is_some_and(|o| same(m, o)))
    }

    /// Set-asides that apply here by their level, by what they target: full ones, and closing ones of a
    /// pass, which can only close. Without rulings, none.
    fn asides(&self) -> Rc<BTreeMap<usize, Vec<usize>>> {
        if let Some(found) = self.asides.borrow().as_ref() {
            return found.clone();
        }
        let l = self.ledger;
        let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let ruled = self.mode == Mode::Ruled;
        for at in l.asides.iter().filter(|at| ruled && self.set.has(**at)) {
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

    /// Bare, where the line differs: the version known evidence is read on (judging §4), the one its
    /// `at` names on the bare line, each charter block as the bare line holds it: for a charter
    /// proposal its base and so its proposed version, and otherwise its `charter` head. `None` where
    /// there is none: its change doesn't apply to its base there, or the line is unknown there.
    fn bare_version(&self, at: usize) -> Option<Rc<Version>> {
        if let Some(found) = self.facts.bare_versions.borrow().get(&at) {
            return found.clone();
        }
        let found = self.find_bare_version(at).map(Rc::new);
        self.facts
            .bare_versions
            .borrow_mut()
            .insert(at, found.clone());
        found
    }

    fn find_bare_version(&self, at: usize) -> Option<Version> {
        let l = self.ledger;
        let own = l.versions.get(&at)?;
        let evidence = self.evidence(at)?;
        let text = |block: &Digest| {
            let index = l.charter_index(block)?;
            l.bare_charter(index).map(|c| c.text.manifest.clone())
        };
        let mut out = own.clone();
        if own.commons == CHARTER {
            let base = text(&evidence.at.base)?;
            out.proposed = match evidence.at.proposal.and_then(|p| l.event(&p)) {
                Some(event) => match &event.body {
                    Body::Proposal(proposal) => base.apply(&proposal.change)?,
                    _ => return None,
                },
                None => base.clone(),
            };
            out.current.insert(CHARTER.to_vec(), base);
        } else if let Some((_, head)) = evidence
            .at
            .heads
            .iter()
            .find(|(c, _)| c.as_slice() == CHARTER)
        {
            out.current.insert(CHARTER.to_vec(), text(head)?);
        }
        Some(out)
    }

    /// The version evidence is read on here: bare where the line differs, the one its `at` names on the
    /// bare line; otherwise the one it was made on.
    fn read_on<R>(&self, at: usize, f: impl FnOnce(&Version) -> R) -> Option<R> {
        if self.mode == Mode::Bare && self.differs() {
            return self.bare_version(at).map(|v| f(&v));
        }
        self.ledger.versions.get(&at).map(f)
    }

    /// Bare, whether a block of a commons other than the charter that evidence's `at` names is one: any
    /// but genesis as its own reach found it (`Ledger::unbare_of`); genesis unless the charter in force in the
    /// evidence's own reach has that commons with rulings and not bare, or the bare line is unknown there.
    fn block_bare(&self, at: usize, commons: &[u8], block: &Digest) -> bool {
        let l = self.ledger;
        if *block != l.genesis().id {
            return !l.unbare.get(&at).is_some_and(|c| c.contains(commons));
        }
        let Some(line) = l.record(at).map(|r| r.line) else {
            return false;
        };
        let has = |c: &crate::ledger::Charter| c.text.commons.contains(commons);
        l.bare_charter(line)
            .is_some_and(|bare| has(bare) || !l.charter(line).is_some_and(has))
    }

    /// The commons evidence's `at` names, and the block each.
    fn named_by<'e>(
        commons: &'e [u8],
        evidence: &'e Evidence,
    ) -> impl Iterator<Item = (&'e [u8], &'e Digest)> {
        std::iter::once((commons, &evidence.at.base))
            .chain(evidence.at.heads.iter().map(|(c, b)| (c.as_slice(), b)))
    }

    /// Bare, whether evidence read what a charter ruling changed, so that what it would have said can't
    /// be said (judging §4): its `at` names no version on the bare line (a block of another commons it
    /// names isn't one bare, or its change doesn't apply to its base there), or a slice it is judged by
    /// of the charter block its `at` names holds, in its range, a name that block holds otherwise bare.
    fn unknown_ev(&self, at: usize, evidence: &Evidence, reads: &[Read]) -> bool {
        let l = self.ledger;
        let genesis = l.genesis().id;
        let Some(commons) = l.versions.get(&at).map(|v| v.commons.as_slice()) else {
            return false;
        };
        let mut charter = None;
        for (of, block) in Self::named_by(commons, evidence) {
            if of == CHARTER {
                charter = Some(*block);
            } else if !self.block_bare(at, of, block) {
                return true;
            }
        }
        if self.bare_version(at).is_none() {
            return true;
        }
        let Some(block) = charter.filter(|b| *b != genesis) else {
            return false;
        };
        let Some(index) = l.charter_index(&block) else {
            return false;
        };
        let (Some(ruled), Some(bare)) = (l.charter(index), l.twin(index)) else {
            return false;
        };
        reads.iter().any(|(of, names, view)| {
            of.as_deref().unwrap_or(commons) == CHARTER
                && self.sliced(&ruled.text.manifest, names, *view)
                    != self.sliced(&bare.text.manifest, names, *view)
        })
    }

    /// Bare, the parts of evidence unknown bare that the record can't hold as made.
    fn doubt(&self, at: usize, evidence: &Evidence, own: &Version) -> Doubt {
        let mut commons: BTreeSet<Vec<u8>> = [CHARTER.to_vec()].into_iter().collect();
        for (of, block) in Self::named_by(&own.commons, evidence) {
            if of != CHARTER && !self.block_bare(at, of, block) {
                commons.insert(of.to_vec());
            }
        }
        let proposed = commons.contains(&own.commons);
        let mut fixed = BTreeMap::new();
        let named = evidence.at.proposal.and_then(|p| self.ledger.event(&p));
        if proposed && let Some(Body::Proposal(proposal)) = named.map(|e| &e.body) {
            for (name, _, to) in &proposal.change {
                fixed.insert(name.clone(), *to);
            }
        }
        Doubt {
            proposed,
            commons,
            fixed,
        }
    }

    /// Whether every slice evidence is judged by has the same root in two versions, the parts in doubt
    /// on one side matching anything they could hold, there or not: a commons or the charter anything,
    /// and a proposed version whatever agrees with what its change fixes (A269). Only one side is ever
    /// in doubt: evidence unknown bare, set beside a version judged or a pass's version (P140).
    fn carries_loosely(
        &self,
        reads: &[Read],
        from: &Version,
        to: &Version,
        from_doubt: &Doubt,
        to_doubt: &Doubt,
    ) -> bool {
        reads.iter().all(|(of, names, view)| {
            let of = of.as_deref();
            match (from_doubt.has(of), to_doubt.has(of)) {
                (false, false) => match (from.get(of), to.get(of)) {
                    (Some(a), Some(b)) => {
                        self.sliced(a, names, *view) == self.sliced(b, names, *view)
                    }
                    _ => false,
                },
                _ if of.is_some() => true,
                (true, to_proposed) => {
                    debug_assert!(!to_proposed, "both sides in doubt");
                    fits(&to.proposed, &from_doubt.fixed, names, *view)
                }
                (false, true) => fits(&from.proposed, &to_doubt.fixed, names, *view),
            }
        })
    }

    /// Bare, whether evidence unknown bare could bear on a state on a version, its parts in doubt
    /// matching anything they could hold, there or not (judging §4): made on it, or carrying to it. A
    /// proposed version in doubt is made only on one that agrees with what its change fixes (A269).
    fn bears(&self, at: usize, evidence: &Evidence, reads: &[Read], version: &Version) -> bool {
        let Some(own) = self.ledger.versions.get(&at) else {
            return false;
        };
        let doubt = self.doubt(at, evidence, own);
        let same = |a: &Manifest, b: &Manifest| a.root(Root::Full) == b.root(Root::Full);
        let proposed = if doubt.proposed {
            fits(&version.proposed, &doubt.fixed, &Range::all(), Root::Full)
        } else {
            same(&own.proposed, &version.proposed)
        };
        let made = own.commons == version.commons
            && proposed
            && own.current.iter().all(|(c, m)| {
                doubt.has(Some(c)) || version.current.get(c).is_some_and(|o| same(m, o))
            });
        made || !evidence.unpinned
            && self.carries_loosely(reads, own, version, &doubt, &Doubt::default())
    }

    /// Bare, the passes current on a version only by carrying that evidence unknown bare, as a fail,
    /// could contradict, either way round, its parts in doubt matching anything they could hold (judging
    /// §4): it carrying to the version the pass is read on, or the pass to its own.
    fn silences(
        &self,
        at: usize,
        evidence: &Evidence,
        reads: &[Read],
        carried: &[&Counted],
    ) -> BTreeSet<usize> {
        let Some(own) = self.ledger.versions.get(&at) else {
            return BTreeSet::new();
        };
        let doubt = self.doubt(at, evidence, own);
        let none = Doubt::default();
        let pinned = !evidence.unpinned;
        let silenced = |pass: &&&Counted| {
            self.read_on(pass.at, |there| {
                // A pass current only by carrying is never unpinned.
                pinned && self.carries_loosely(reads, own, there, &doubt, &none)
                    || self.carries_loosely(&pass.reads, there, own, &none, &doubt)
            }) == Some(true)
        };
        carried
            .iter()
            .filter(silenced)
            .map(|pass| pass.at)
            .collect()
    }

    /// An obligation's state on a version, and the evidence current there. Bare, where the line differs,
    /// it is computed from the evidence known bare, each read on the bare line; it is unknown where
    /// some evidence unknown bare that would count could bear on it, and then not met where a known fail
    /// is current, since no pass silences a fail (judging §4).
    fn state(
        &self,
        d: &Obligation,
        p: usize,
        proposal: &Proposal,
        version: &Version,
        aside: &BTreeMap<usize, Vec<usize>>,
        waived: bool,
    ) -> (State, Vec<usize>) {
        let gone = self.apart(d.apart, p, proposal);
        let bare = self.mode == Mode::Bare && self.differs();
        // Bare, a pass may be made on the version judged or carry there only on the bare line, so every
        // one is read.
        let offered = if bare {
            let all = self.ledger.evidence.get(&d.id).map(|o| o.all.iter());
            all.into_iter().flatten().copied().collect()
        } else {
            self.offered(d, version)
        };
        let mut counted: Vec<Counted> = Vec::new();
        let mut unknown = Vec::new();
        for at in &offered {
            if !self.set.has(*at) || aside.contains_key(at) {
                continue;
            }
            let Some(evidence) = self.evidence(*at) else {
                continue;
            };
            let reads = self.judged_by(*at, evidence, d);
            if bare && self.unknown_ev(*at, evidence, &reads) {
                unknown.push((*at, evidence, reads));
                continue;
            }
            // A pass matters only where it was made or carries, since only fails contradict: so the
            // cheap test of its roots comes before its level.
            let made = self.read_on(*at, |own| Self::made_on(own, version)) == Some(true);
            let carries = !evidence.unpinned && self.holds_in(*at, &reads, version);
            if evidence.outcome == Outcome::Pass && !carries && !made {
                continue;
            }
            if self
                .countable(*at, evidence, d, &gone, &reads, Reading::Said)
                .is_some()
            {
                counted.push(Counted {
                    at: *at,
                    evidence,
                    reads,
                    made,
                    carries,
                });
            }
        }
        let carries = |one: &Counted, other: usize| {
            !one.evidence.unpinned
                && self.read_on(other, |v| self.holds_in(one.at, &one.reads, v)) == Some(true)
        };
        // Only a pass is silenced: by a counting fail where either would carry to the other's version.
        let contradicted = |one: &Counted| {
            one.evidence.outcome == Outcome::Pass
                && counted.iter().any(|other| {
                    other.evidence.outcome == Outcome::Fail
                        && (carries(one, other.at) || carries(other, one.at))
                })
        };
        let current: Vec<&Counted> = counted
            .iter()
            .filter(|one| one.made || one.carries && !contradicted(one))
            .collect();
        let outcomes = |o: Outcome| current.iter().filter(move |c| c.evidence.outcome == o);
        let fails = outcomes(Outcome::Fail).count() > 0;
        // The state the known evidence gives, with some current passes left out.
        let known = |quiet: &BTreeSet<usize>| {
            let passes: BTreeSet<Digest> = outcomes(Outcome::Pass)
                .filter(|c| !quiet.contains(&c.at))
                .filter_map(|c| self.seat_of(c.at).map(|(s, _)| self.voice(&s)))
                .collect();
            if !passes.is_empty() && fails {
                State::Disputed
            } else if fails {
                State::Refuted
            } else if self.count(&passes, &gone) >= d.at_least {
                State::Met
            } else {
                State::Unmet
            }
        };
        let at: Vec<usize> = current.iter().map(|c| c.at).collect();
        // A waiver waives whatever the evidence, unknown or not (judging §4).
        if waived {
            return (State::Waived, at);
        }
        // Bare, what it rests on can't be said where evidence unknown bare that would count bears on it,
        // or where leaving out every pass it could silence, all at once, changes the state.
        if !unknown.is_empty() {
            let bears = unknown.iter().any(|(u, evidence, reads)| {
                self.countable(*u, evidence, d, &gone, reads, Reading::Either)
                    .is_some()
                    && self.bears(*u, evidence, reads, version)
            });
            let silenced = || {
                let carried: Vec<&Counted> = outcomes(Outcome::Pass)
                    .filter(|c| !c.made)
                    .copied()
                    .collect();
                let mut quiet = BTreeSet::new();
                for (u, evidence, reads) in &unknown {
                    let fail = self.countable(*u, evidence, d, &gone, reads, Reading::Fail);
                    if fail.is_some() {
                        quiet.extend(self.silences(*u, evidence, reads, &carried));
                    }
                }
                !quiet.is_empty() && known(&quiet) != known(&BTreeSet::new())
            };
            if bears || silenced() {
                let state = if fails {
                    State::UnknownNotMet
                } else {
                    State::Unknown
                };
                return (state, at);
            }
        }
        (known(&BTreeSet::new()), at)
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
        self.judged_kind((p, below, maker, decided, false), Kind::Full)
    }

    /// A judgment with rulings set beside a pass without: the bare one, which is published, or the half
    /// one, the line as it is, against which marks are found (judging §4). Where the line differs bare,
    /// the published one also takes the half one's marks.
    pub(crate) fn judged_kind(&self, place: Place, kind: Kind) -> Rc<Judgment> {
        let kind = if self.differs() { kind } else { Kind::Full };
        let key = (place, kind);
        if let Some(found) = self.judged.borrow().get(&key) {
            return found.clone();
        }
        let found = Rc::new(self.judge_now(place, kind));
        self.judged.borrow_mut().insert(key, found.clone());
        found
    }

    fn judge_now(&self, place: Place, kind: Kind) -> Judgment {
        let (p, below, _, _, here) = place;
        let Some(Body::Proposal(proposal)) = self.ledger.record(p).map(|r| &r.event.body) else {
            return Judgment::default();
        };
        // Carried out by a block naming it, each side keeps its own landing's judgment.
        let landed = if below.is_none() && !here {
            let bare = match kind {
                Kind::Full => self.bare_landed(p, proposal),
                Kind::Half => self.sibling(kind).landed_at(p, proposal),
            };
            (self.landed_at(p, proposal), bare)
        } else {
            (Landing::None, Landing::None)
        };
        let out = match landed {
            // A kernel lacking a version judges none (A240).
            (Landing::Held, Landing::Held) => Judgment::default(),
            (Landing::None, Landing::None) => self.combine(place, proposal, kind),
            // A side held for a version it lacks judges none there, and the other side is kept: a
            // decision with its side with rulings held has each bare state (P355, A800).
            (with, without) => Judgment {
                landed: Some((with, without)),
                ..self.landed_judgment(place, proposal, with, without, kind)
            },
        };
        if kind == Kind::Full && self.differs() {
            return self.overlay(out, place);
        }
        out
    }

    /// A judgment's closure (judging §4, P152): its own part, and the closure of everything it reads,
    /// the blocks below it reads, at any depth, the verdicts its rule reads, every charter block on its
    /// line, in force bare or not, both sides' judgments where it landed, and where the line differs
    /// bare, its judgment with the line as it is. Made once, from the closures stored where what it
    /// reads was judged, so nothing below is found again.
    pub(crate) fn closure(&self, place: Place, kind: Kind) -> Closure {
        let kind = if self.differs() { kind } else { Kind::Full };
        let key = (place, kind);
        if let Some(found) = self.closures.borrow().get(&key) {
            return found.clone();
        }
        let found = self.find_closure(place, kind);
        self.closures.borrow_mut().insert(key, found.clone());
        found
    }

    fn find_closure(&self, place: Place, kind: Kind) -> Closure {
        let judged = self.judged_kind(place, kind);
        let own = every_mark(&judged);
        let (p, below, maker, decided, _) = place;
        let Some(Body::Proposal(proposal)) = self.ledger.record(p).map(|r| &r.event.body) else {
            return Arc::new(own);
        };
        let mut parts = Vec::new();
        match judged.landed {
            // The verdicts its rule reads come through the sides.
            Some((with, without)) => {
                parts.extend(self.sides((p, maker, decided), with, without, kind))
            }
            None => parts.push(self.verdict_marks(place, proposal, kind)),
        }
        parts.push(self.read_marks(p, proposal, below, kind));
        if kind == Kind::Full {
            parts.push(self.line_closure());
            if self.differs() {
                parts.push(self.closure(place, Kind::Half));
            }
        }
        union(own, parts)
    }

    /// The judgment where neither side landed. An obligation's mark: its own waivers and set-asides where
    /// they change its state; for one that binds one way only, the blocks below that carried it in; and,
    /// where the line differs bare, the line's marks. The decision's: those, every set-aside of a ruling
    /// on it, every own ruling of every state either way, changing it or not (P145), the closure of the
    /// blocks below it reads and of the verdicts its rule reads, and the line's marks; and set beside the
    /// bare pass, the closure of every charter block on the line (P142, P152).
    fn combine(&self, place: Place, proposal: &Proposal, kind: Kind) -> Judgment {
        let (p, below, ..) = place;
        let ruled = self.pass(place);
        // Where the bare line is unknown, nothing read on it can be said; nor in a view that is off it.
        let other = if kind == Kind::Full && (self.ledger.unknown(self.line) || self.off_bare) {
            Rc::new(ruled.unknown())
        } else {
            self.sibling(kind).pass(place)
        };
        let line = match kind {
            Kind::Full => self.line_marks().clone(),
            Kind::Half => BTreeSet::new(),
        };
        // Every own ruling of every state, either way: on an unknown line, those with rulings alone.
        let ruled_own = ruled.states.values().flat_map(|s| s.own.iter());
        let bare_own = other.states.values().flat_map(|s| s.back.iter());
        let mut out = Judgment {
            open: ruled.open == Tri::True,
            bare: other.open,
            own: ruled_own.chain(bare_own).copied().collect(),
            on: ruled.on.clone(),
            ..Judgment::default()
        };
        let ids: BTreeSet<&Digest> = ruled.states.keys().chain(other.states.keys()).collect();
        for id in ids {
            let (a, b) = (ruled.states.get(id), other.states.get(id));
            let (state, bare) = (a.map(|a| a.state), b.map(|b| b.state));
            let mut mark = BTreeSet::new();
            if state != bare {
                if let Some(a) = a.filter(|a| a.state != a.unruled) {
                    mark.extend(a.own.iter().copied());
                }
                // Or where, put back on the bare line, they change its bare state (P132, P136).
                if let Some(b) = b.filter(|b| b.put_back) {
                    mark.extend(b.back.iter().copied());
                }
                // Bound one way only.
                if a.is_none() || b.is_none() {
                    mark.extend(self.brought(id, &proposal.commons, below, kind));
                }
                mark.extend(line.iter().copied());
            }
            let current = a.or(b).map(|s| s.current.clone()).unwrap_or_default();
            out.states.insert(
                *id,
                Judged {
                    state,
                    bare,
                    mark,
                    current,
                },
            );
        }
        if out.differs() {
            let mut mark: BTreeSet<Digest> = out
                .states
                .values()
                .flat_map(|s| s.mark.iter().copied())
                .collect();
            mark.extend(ruled.on.iter().copied());
            // Every own ruling of every state, changing it or not (P145).
            mark.extend(out.own.iter().copied());
            mark.extend(line.iter().copied());
            // The closure of the blocks below that it reads. Those that make its change are among them, so
            // where it was carried out one way only, the marks of the blocks that did it are too.
            mark.extend(self.read_marks(p, proposal, below, kind).iter().copied());
            mark.extend(self.verdict_marks(place, proposal, kind).iter().copied());
            if kind == Kind::Full {
                mark.extend(self.line_closure().iter().copied());
            }
            out.mark = mark;
        }
        out
    }

    /// For a judgment that isn't a judged decision: the closure of the judged decision in its own reach
    /// of every verdict on it true but for its result, or false with rulings by a block, rule or version
    /// the bare line doesn't refute, whether or not its currency differs: of the same kind, and set
    /// beside the bare pass the half one's too. None where no rule, with rulings or bare, has a
    /// `certified` term (verdicts §4, A268, P142, P152).
    fn verdict_marks(&self, place: Place, proposal: &Proposal, kind: Kind) -> Closure {
        let (p, _, _, decided, _) = place;
        let mut out = Vec::new();
        if decided {
            return Closure::default();
        }
        let l = self.ledger;
        let certified = |view: &View| !view.certified_terms(p, &proposal.commons).is_empty();
        let bare = kind == Kind::Full && (l.unknown(self.line) || certified(self.sibling(kind)));
        if !certified(self) && !bare {
            return Closure::default();
        }
        for k in l.verdicts.get(&p).into_iter().flatten().copied() {
            let Some(truth) = l.truths.get(&k).filter(|_| self.set.has(k)) else {
                continue;
            };
            if truth.truth.is_none()
                || !truth.but_result && (kind == Kind::Half || truth.bare_but_result == Tri::False)
            {
                continue;
            }
            let [full, half] = &truth.marks;
            if kind == Kind::Full {
                out.push(full.clone());
            }
            out.push(half.clone());
        }
        union(BTreeSet::new(), out)
    }

    /// Carried out by a block naming it, with rulings or bare: each side keeps the judgment of its own
    /// landing, a side that didn't land is judged where it stands, and a side whose landing is held for
    /// a version this kernel lacks judges none: no state that way, and closed (P355). A decision that
    /// differs names every own ruling of every state of both sides' judgments (P145) and both sides'
    /// closures, and set beside the bare pass the closure of every charter block on the line too (P152).
    fn landed_judgment(
        &self,
        place: Place,
        proposal: &Proposal,
        with: Landing,
        without: Landing,
        kind: Kind,
    ) -> Judgment {
        let (p, _, maker, decided, _) = place;
        let at = |ev: usize| {
            let made = || Landed::Made(Rc::default());
            self.landing(ev, kind).unwrap_or_else(made)
        };
        if let Landing::At(ev) = with
            && without == with
        {
            let Some(landed) = self.landing(ev, kind) else {
                return Judgment::default();
            };
            return Judgment {
                states: landed.states.clone(),
                own: landed.own.clone(),
                on: landed.on.clone(),
                ..Judgment::default()
            };
        }
        let here = || Landed::Made(self.judged_kind((p, None, maker, decided, true), kind));
        let none = || Landed::Made(Rc::default());
        let ruled = match with {
            Landing::At(ev) => at(ev),
            Landing::None => here(),
            Landing::Held | Landing::Unknown => none(),
        };
        // Whether it landed bare is unknown: so is everything bare of it.
        let bare = match without {
            Landing::At(ev) => at(ev),
            Landing::Unknown => Landed::Made(Rc::new(ruled.unknown())),
            Landing::Held => none(),
            Landing::None => here(),
        };
        let marks = self.landing_marks(proposal, kind);
        let mut out = Judgment {
            open: with == Landing::None && ruled.open,
            bare: match without {
                Landing::At(_) | Landing::Held => Tri::False,
                Landing::None | Landing::Unknown => bare.bare,
            },
            // Each side's judgment's own rulings: where it landed unknown bare, that side has none.
            own: ruled.own.union(&bare.own).copied().collect(),
            on: ruled.on.clone(),
            ..Judgment::default()
        };
        let ids: BTreeSet<&Digest> = ruled.states.keys().chain(bare.states.keys()).collect();
        for id in ids {
            let (a, b) = (ruled.states.get(id), bare.states.get(id));
            let state = a.and_then(|a| a.state);
            let unruled = b.and_then(|b| b.bare);
            let mark = if state == unruled {
                BTreeSet::new()
            } else {
                let own = a.into_iter().chain(b).flat_map(|s| s.mark.iter().copied());
                own.chain(marks.iter().copied()).collect()
            };
            let current = a.or(b).map(|s| s.current.clone()).unwrap_or_default();
            out.states.insert(
                *id,
                Judged {
                    state,
                    bare: unruled,
                    mark,
                    current,
                },
            );
        }
        if out.differs() {
            let mut mark = marks;
            if with == Landing::None {
                mark.extend(ruled.mark.iter().copied());
            }
            if matches!(without, Landing::None | Landing::Unknown) {
                mark.extend(bare.mark.iter().copied());
            }
            mark.extend(out.own.iter().copied());
            mark.extend(self.read_marks(p, proposal, None, kind).iter().copied());
            if kind == Kind::Full {
                mark.extend(self.line_closure().iter().copied());
            }
            for side in self.sides((p, maker, decided), with, without, kind) {
                mark.extend(side.iter().copied());
            }
            out.mark = mark;
        }
        out
    }

    /// Where it landed, each side's judgment's closure: its landing's, or the one where it stands; none
    /// where whether it landed bare is unknown, or where a side's landing is held (P152, P355). A judged
    /// decision reads the judged decision at each, which reads no verdict.
    fn sides(
        &self,
        (p, maker, decided): (usize, Option<Digest>, bool),
        with: Landing,
        without: Landing,
        kind: Kind,
    ) -> Vec<Closure> {
        let here = || Some(self.closure((p, None, maker, decided, true), kind));
        let landed = |ev: usize| self.landing_closure(ev, kind, decided);
        let side = |landing: Landing| match landing {
            Landing::At(ev) => landed(ev),
            Landing::None => here(),
            Landing::Unknown | Landing::Held => None,
        };
        let (ruled, bare) = (side(with), side(without));
        ruled.into_iter().chain(bare).collect()
    }

    /// Where a proposal's landing differs bare: the marks of the blocks that make its change whose
    /// statuses differ, and the line's.
    pub(crate) fn landing_marks(&self, proposal: &Proposal, kind: Kind) -> BTreeSet<Digest> {
        let mut out = match kind {
            Kind::Full => self.line_marks().clone(),
            Kind::Half => BTreeSet::new(),
        };
        if proposal.commons != CHARTER {
            let same = self.ledger.changes.get(&proposal.change);
            let same = same.into_iter().flatten();
            out.extend(self.differing(&proposal.commons, None, same, kind));
        }
        out
    }

    /// Where the line differs bare: the marks found against the line as it is join the published ones;
    /// where the decision differs, that judgment's closure (P152).
    fn overlay(&self, mut out: Judgment, place: Place) -> Judgment {
        let half = self.judged_kind(place, Kind::Half);
        for (id, s) in out.states.iter_mut() {
            if s.state != s.bare
                && let Some(h) = half.states.get(id)
            {
                s.mark.extend(h.mark.iter().copied());
            }
        }
        if out.differs() {
            out.mark
                .extend(self.closure(place, Kind::Half).iter().copied());
            let states: Vec<Digest> = out
                .states
                .values()
                .flat_map(|s| s.mark.iter().copied())
                .collect();
            out.mark.extend(states);
        }
        out
    }

    /// The charter line's marks, where it differs bare: of every charter block on it that isn't known
    /// to be in force bare, the closure of its own judgment, everything that decides whether it is a
    /// charter block (P152).
    pub(crate) fn line_marks(&self) -> &BTreeSet<Digest> {
        self.line_marks.get_or_init(|| {
            let l = self.ledger;
            let mut out = BTreeSet::new();
            for c in self.path.iter().skip(1).copied() {
                if let Some(charter) = l.charter(c)
                    && l.in_force(c) != Tri::True
                {
                    let [closure, _] = &charter.closures;
                    out.extend(closure.iter().copied());
                }
            }
            out
        })
    }

    /// The closure of every charter block on the line, in force bare or not: each one's decision, judged
    /// in its reach without itself, its maker apart, gives what it would name were it to differ. Two
    /// rulings can cancel in such a decision, the same both ways, and either alone decides whether the
    /// block is one, and so the charter after it (judging §4, P142, P152). Kept at each charter block,
    /// with the one before it.
    fn line_closure(&self) -> Closure {
        let tip = self.ledger.charter(self.line);
        tip.map(|c| c.line_closure.clone()).unwrap_or_default()
    }

    /// The judgment made at an event that carried a proposal out, or at a report of one: in its reach
    /// without itself, on the line it was made on, its maker apart, beside the pass of a kind.
    pub(crate) fn landing(&self, ev: usize, kind: Kind) -> Option<Landed<'a>> {
        let at = self.landing_at(ev, kind)?;
        if at.kind == Kind::Full
            && let Some((stored, _)) = at.stored
        {
            return Some(Landed::Stored(stored));
        }
        let key = (ev, at.p, at.kind);
        if let Some(found) = self.landings.borrow().get(&key) {
            return Some(Landed::Made(found.clone()));
        }
        let (view, place) = self.landing_view(ev, &at);
        let found = view.judged_kind(place, at.kind);
        self.landings.borrow_mut().insert(key, found.clone());
        Some(Landed::Made(found))
    }

    /// The closure of that judgment, or of the judged decision there: as its event stored it when
    /// admitted, or found again (P152).
    pub(crate) fn landing_closure(&self, ev: usize, kind: Kind, decided: bool) -> Option<Closure> {
        let at = self.landing_at(ev, kind)?;
        if !decided && let Some((_, [full, half])) = at.stored {
            return Some(match at.kind {
                Kind::Full => full.clone(),
                Kind::Half => half.clone(),
            });
        }
        let key = (ev, at.p, at.kind, decided);
        if let Some(found) = self.landed_closures.borrow().get(&key) {
            return Some(found.clone());
        }
        let (view, (p, below, maker, _, here)) = self.landing_view(ev, &at);
        let found = view.closure((p, below, maker, decided, here), at.kind);
        self.landed_closures.borrow_mut().insert(key, found.clone());
        Some(found)
    }

    /// Where the judgment at a landing or report is made, and what its event stored of it.
    fn landing_at(&self, ev: usize, kind: Kind) -> Option<LandingAt<'a>> {
        let l = self.ledger;
        let record = l.record(ev)?;
        let (p, below, line, stored) = match &record.event.body {
            Body::Block(report) => {
                // One naming another commons' proposal is judged nowhere (verdicts §6).
                if l.names_other(report) {
                    return None;
                }
                let p = report.proposal.and_then(|p| l.position(&p))?;
                let height = usize::try_from(report.height).ok()?;
                let valid = l.valid.get(&ev);
                let stored = valid.and_then(|v| Some((v.judgment.as_ref()?, &v.closures)));
                (p, Some(height), record.line, stored)
            }
            Body::Charter(block) => {
                let p = block.proposal.and_then(|p| l.position(&p))?;
                let c = l.charter(l.charter_index(&record.event.id)?)?;
                let stored = c.judgment.as_ref().map(|j| (j, &c.closures));
                (p, None, c.up?, stored)
            }
            _ => return None,
        };
        if !matches!(l.record(p).map(|r| &r.event.body), Some(Body::Proposal(_))) {
            return None;
        }
        let kind = if l.differs(line) { kind } else { Kind::Full };
        Some(LandingAt {
            p,
            below,
            line,
            kind,
            stored,
        })
    }

    /// The view the judgment at a landing or report is made in, and its place there: none where nothing
    /// is judged there.
    pub(crate) fn landing_place(&self, ev: usize) -> Option<(View<'a>, Place)> {
        let at = self.landing_at(ev, Kind::Full)?;
        Some(self.landing_view(ev, &at))
    }

    /// The view a landing's judgment is made in, and its place there.
    fn landing_view(&self, ev: usize, at: &LandingAt) -> (View<'a>, Place) {
        let l = self.ledger;
        let mut reach = l.closure([ev]);
        reach.remove(ev);
        let view = View::new(l, reach, at.line);
        let maker = view
            .grant_of(ev)
            .and_then(|g| g.path.first())
            .map(|s| view.voice(s));
        (view, (at.p, at.below, maker, false, false))
    }

    /// The event that carried a proposal out by naming it: its charter block, in force in this pass; or,
    /// of the first block on the chain matched here whose first reports name it, the one of those with
    /// the lowest id. Bare, a block whose bare status is unknown stops the walk, unknown; and a block held
    /// under a version this kernel lacks, held.
    pub(crate) fn landed_at(&self, p: usize, proposal: &Proposal) -> Landing {
        let l = self.ledger;
        let Some(id) = l.record(p).map(|r| r.event.id) else {
            return Landing::None;
        };
        if proposal.commons == CHARTER {
            for charter in self.path.iter().skip(1).filter_map(|c| self.ch(*c)) {
                let block = charter.at.and_then(|at| l.record(at));
                if charter.in_force
                    && let Some(Body::Charter(b)) = block.map(|r| &r.event.body)
                    && b.proposal == Some(id)
                    && let Some(at) = charter.at
                {
                    return Landing::At(at);
                }
            }
            return Landing::None;
        }
        if self
            .tip()
            .is_none_or(|c| !c.pins.contains_key(&proposal.commons))
        {
            return Landing::None;
        }
        let chain = self.chain_of(&proposal.commons);
        // Only a block with a report naming it can be one whose first report names it: so the blocks of
        // valid reports that name it, in their order on the chain.
        let naming = l.cited_by.get(p).into_iter().flatten().filter(|r| {
            matches!(l.record(**r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == Some(id))
        });
        let blocks = naming.filter_map(|r| self.seen(*r).map(|v| v.block));
        let placed =
            blocks.filter_map(|b| Some((self.place(&chain, &b).filter(|at| *at >= 1)?, b)));
        let placed: BTreeSet<(usize, Digest)> = placed.collect();
        for (_, block) in &placed {
            let status = self.status(block);
            if !matches!(status, "matched" | "unknown" | "held") {
                continue;
            }
            let naming = self.reports_of(block).into_iter().filter(|r| {
                matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal == Some(id))
            });
            let lowest = naming.min_by_key(|r| l.record(*r).map(|r| r.event.id));
            if let Some(report) = lowest {
                return match status {
                    "matched" => Landing::At(report),
                    "unknown" => Landing::Unknown,
                    _ => Landing::Held,
                };
            }
        }
        Landing::None
    }

    /// The event that carried a proposal out bare, on the bare line. Where that line is unknown, a landing
    /// fixed before it stands: on the charter by a block in force bare, and elsewhere by a report of a
    /// block a charter block before it pins; otherwise unknown (A243).
    pub(crate) fn bare_landed(&self, p: usize, proposal: &Proposal) -> Landing {
        let l = self.ledger;
        if !l.unknown(self.line) {
            return self.sibling(Kind::Full).landed_at(p, proposal);
        }
        let known = self
            .path
            .iter()
            .copied()
            .take_while(|c| !l.unknown(*c))
            .last();
        let Some(last) = known.filter(|c| l.charter(*c).is_some_and(|c| c.up.is_some())) else {
            return Landing::Unknown;
        };
        let Some(reach) = l.charter(last).map(|c| c.reach.clone()) else {
            return Landing::Unknown;
        };
        let landed = View::in_mode(l, reach, last, Mode::Bare).landed_at(p, proposal);
        let Landing::At(ev) = landed else {
            return Landing::Unknown;
        };
        if proposal.commons == CHARTER {
            return landed;
        }
        let height = match l.record(ev).map(|r| &r.event.body) {
            Some(Body::Block(report)) => report.height,
            _ => return Landing::Unknown,
        };
        let prefix = self.path.iter().skip(1).copied().take_while(|c| *c <= last);
        let pins = prefix.filter_map(|c| l.bare_charter(c));
        let fixed = pins
            .filter_map(|c| c.pins.get(&proposal.commons))
            .any(|pin| l.depth(pin) as u64 >= height);
        if fixed { landed } else { Landing::Unknown }
    }

    /// One pass: with rulings, or, in a view without them, with every waiver and set-aside inert.
    pub(crate) fn pass(&self, place: Place) -> Rc<Pass> {
        if let Some(found) = self.passes.borrow().get(&place) {
            return found.clone();
        }
        let found = Rc::new(self.pass_now(place));
        self.passes.borrow_mut().insert(place, found.clone());
        found
    }

    fn pass_now(&self, (p, below, maker, decided, here): Place) -> Pass {
        let l = self.ledger;
        let Some(Body::Proposal(proposal)) = l.record(p).map(|r| &r.event.body) else {
            return Pass::default();
        };
        // Under a version this kernel lacks, no decision is judged.
        if !l.judges_under_as(self.line, self.mode == Mode::Bare) {
            return Pass::default();
        }
        // Carried out by its own block, a pass is closed as it landed; nothing else of it is read. Bare,
        // whether it landed may be unknown; and a kernel lacking a version judges none. With rulings, a
        // judgment finds its landing itself.
        if self.mode != Mode::Ruled && below.is_none() && !here {
            match self.landed_at(p, proposal) {
                Landing::Unknown => {
                    return Pass {
                        open: Tri::Unknown,
                        ..Pass::default()
                    };
                }
                Landing::At(_) | Landing::Held => return Pass::default(),
                Landing::None => {}
            }
        }
        let mut out = Pass::default();
        let Some(version) = self.version_of(p, proposal, below) else {
            return out;
        };
        let ruled = self.mode == Mode::Ruled;
        // Bare, each obligation's own rulings are put back on the bare line, as they apply with rulings, to
        // find its mark, whether or not the line differs: one that binds one way only through a block below
        // can differ on a line that doesn't (judging §4, P132, P136).
        let put_back = self.mode == Mode::Bare;
        let rulings = if ruled || put_back {
            self.rulings_on(p)
        } else {
            Vec::new()
        };
        let (obligations, unsure) = self.obligations(p, proposal, below);
        for (id, d) in obligations {
            // Its waivers that apply, their levels read in a view.
            let waivers_of = |view: &View| -> Vec<usize> {
                rulings
                    .iter()
                    .filter(|(w, _, target)| {
                        matches!(target, Target::Waive(_, o) if *o == id)
                            && view.level_at(*w) == Level::Full
                            && self
                                .grant_of(*w)
                                .is_some_and(|g| g.may(&named("rule/", WAIVE), &d.region))
                    })
                    .map(|(w, ..)| *w)
                    .collect()
            };
            let waivers = if ruled { waivers_of(self) } else { Vec::new() };
            let aside = if ruled {
                self.asides_of(d)
            } else {
                BTreeMap::new()
            };
            // Its state with nothing waived or set aside, shared by every pass that reads this line.
            let plain = || {
                let key = (id, p, below);
                if let Some(found) = self.facts.plain.borrow().get(&key) {
                    return found.clone();
                }
                let found = self.state(d, p, proposal, &version, &BTreeMap::new(), false);
                self.facts.plain.borrow_mut().insert(key, found.clone());
                found
            };
            let ruled_here = !aside.is_empty() || !waivers.is_empty();
            let (state, current) = if ruled_here {
                self.state(d, p, proposal, &version, &aside, !waivers.is_empty())
            } else {
                plain()
            };
            // Its state with its own rulings left out.
            let mut unruled = if ruled_here { plain().0 } else { state };
            let mut state = state;
            // Its state as if it binds, where that is unsure.
            let binds = state.unknowns_as_one();
            // Bare, whether it binds rests on a block below whose bare status is unknown.
            if unsure.contains(&id) {
                (state, unruled) = (State::Unknown, State::Unknown);
            }
            // Its own rulings: its waivers, and the set-asides of evidence on it that could reach its state
            // here (P154). Every set-aside still applies to the state.
            let reaching = |aside: &BTreeMap<usize, Vec<usize>>| -> Vec<usize> {
                let reach = aside
                    .iter()
                    .filter(|(t, _)| self.touches(**t, d, p, &version));
                reach
                    .flat_map(|(_, rulings)| rulings.iter().copied())
                    .collect()
            };
            // On the bare line, its own rulings put back as they apply with rulings, whoever made them:
            // every one, and whether they change its state as if it binds.
            let (back, put_back) = if put_back {
                let with = self.ruled();
                let (aside, waivers) = (with.asides_of(d), waivers_of(with));
                let waived = !waivers.is_empty();
                let changes = || {
                    let back = self.state(d, p, proposal, &version, &aside, waived).0;
                    back.unknowns_as_one() != binds
                };
                let back = self.ids(waivers.iter().copied().chain(reaching(&aside)));
                let put_back = !back.is_empty() && changes();
                (back, put_back)
            } else {
                (BTreeSet::new(), false)
            };
            let own = self.ids(waivers.into_iter().chain(reaching(&aside)));
            let current = self.ids(current);
            out.states.insert(
                id,
                OnePass {
                    state,
                    unruled,
                    current,
                    own,
                    back,
                    put_back,
                },
            );
        }
        let Some(rules) = self.rules_on(p, &proposal.commons) else {
            return out;
        };
        if self.level_at(p) != Level::Full {
            return out;
        }
        let done = self.done(p, &proposal.commons, &proposal.change, below);
        let asides = self.asides();
        for (w, ..) in &rulings {
            out.on
                .extend(self.ids(asides.get(w).into_iter().flatten().copied()));
        }
        // Every rule on the span holds, judged as one conjunction (P251).
        let judged: Vec<Rule>;
        let rules: Vec<&Rule> = if decided {
            judged = rules.iter().map(|r| r.judged()).collect();
            judged.iter().collect()
        } else {
            rules
        };
        out.open = match done {
            Tri::True => Tri::False,
            done => {
                let at = At { below, maker };
                let holds = rules.iter().map(|r| self.holds(r, p, proposal, &out, at));
                Tri::all([done.not()].into_iter().chain(holds.collect::<Vec<_>>()))
            }
        };
        out
    }

    /// Whether evidence toward an obligation could reach its state for a proposal on the version judged
    /// in this pass, so that a set-aside of it is an own ruling of that state (judging §4, P154): it is on
    /// the proposal; or it is made on the version or could carry to it; or it is a fail that could
    /// contradict, either way round, a pass known here, not made on the version, that could carry to
    /// it; bare, evidence unknown bare that could bear there or could silence such a pass. Evidence that
    /// can't reach the proposal reaches it, if at all, only through a block the judgment reads, and is
    /// named there (P152).
    fn touches(&self, t: usize, d: &Obligation, p: usize, version: &Version) -> bool {
        let l = self.ledger;
        let Some(evidence) = self.evidence(t) else {
            return false;
        };
        if evidence.at.proposal.is_some() && evidence.at.proposal == l.record(p).map(|r| r.event.id)
        {
            return true;
        }
        let bare = self.mode == Mode::Bare && self.differs();
        // Section 3's carry, without currency: not unpinned, its slices present on the version it is
        // read on, and their roots the same on the other.
        let can = |at: usize, reads: &[Read], to: &Version| {
            let present = |own: &Version| {
                reads
                    .iter()
                    .all(|(of, ..)| own.get(of.as_deref()).is_some())
            };
            self.evidence(at).is_some_and(|e| !e.unpinned)
                && self.read_on(at, present) == Some(true)
                && self.holds_in(at, reads, to)
        };
        let made = |at: usize| self.read_on(at, |own| Self::made_on(own, version)) == Some(true);
        let all = l
            .evidence
            .get(&d.id)
            .map(|o| o.all.as_slice())
            .unwrap_or_default();
        let mut carried = Vec::new();
        for k in all.iter().copied().filter(|k| *k != t && self.set.has(*k)) {
            let Some(other) = self.evidence(k).filter(|e| e.outcome == Outcome::Pass) else {
                continue;
            };
            let reads = self.judged_by(k, other, d);
            let known =
                !(bare && self.unknown_ev(k, other, &reads)) && self.read_on(k, |_| ()).is_some();
            if known && !made(k) && can(k, &reads, version) {
                carried.push(Counted {
                    at: k,
                    evidence: other,
                    reads,
                    made: false,
                    carries: true,
                });
            }
        }
        let reads = self.judged_by(t, evidence, d);
        if bare && self.unknown_ev(t, evidence, &reads) {
            let carried: Vec<&Counted> = carried.iter().collect();
            return self.bears(t, evidence, &reads, version)
                || !self.silences(t, evidence, &reads, &carried).is_empty();
        }
        if self.read_on(t, |_| ()).is_none() {
            return false;
        }
        if made(t) || can(t, &reads, version) {
            return true;
        }
        evidence.outcome == Outcome::Fail
            && carried.iter().any(|k| {
                self.read_on(t, |own| can(k.at, &k.reads, own)) == Some(true)
                    || self.read_on(k.at, |there| can(t, &reads, there)) == Some(true)
            })
    }

    /// Whether a rule holds in this pass: with the rulings that apply, or with none.
    fn holds(&self, rule: &Rule, p: usize, proposal: &Proposal, judged: &Pass, at: At) -> Tri {
        let asides = self.asides();
        let again = |r: &Rule| self.holds(r, p, proposal, judged, at);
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
            Rule::All(rules) => Tri::all(rules.iter().map(again)),
            Rule::Any(rules) => Tri::any(rules.iter().map(again)),
            // Bare, a state may be unknown.
            Rule::Met => Tri::all(judged.states.values().map(|s| match s.state {
                State::Unknown => Tri::Unknown,
                State::Met | State::Waived => Tri::True,
                // Unknown but not met, with the rest.
                _ => Tri::False,
            })),
            Rule::Changes { names, rule } => {
                if proposal.change.iter().any(|(n, ..)| names.contains(n)) {
                    again(rule)
                } else {
                    Tri::True
                }
            }
            Rule::By { seat, action } => Tri::known(
                self.tip()
                    .and_then(|c| c.live.get(seat))
                    .is_some_and(|s| self.yes(p, action).contains(&self.voice(s))),
            ),
            Rule::None {
                action,
                seats,
                apart,
            } => {
                let subjects = subjects();
                let gone = self.apart(*apart, p, proposal);
                Tri::known(!self.rulings_on(p).into_iter().any(|(w, act, target)| {
                    let aside = asides.contains_key(&w);
                    let seat = self.seat_of(w).map(|(s, _)| s);
                    act == action.as_slice()
                        && matches!(target, Target::Event(_))
                        && !aside
                        && seat.is_some_and(|s| {
                            inside(seats, &s, &subjects) && !gone.contains(&self.voice(&s))
                        })
                        && self.level_at(w) >= Level::Closing
                }))
            }
            Rule::Count {
                action,
                seats,
                at_least,
                apart,
            } => Tri::known(counted(action, seats, *apart).0 >= *at_least),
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
                for charter in [made, self.line].iter().filter_map(|c| self.ch(*c)) {
                    for seat in charter.live.values() {
                        let may = self.ledger.grants.get(seat).is_some_and(|g| g.has(&needs));
                        if may && inside(seats, seat, &subjects) {
                            electorate.insert(self.voice(seat));
                        }
                    }
                }
                let all = self.graph().count(&self.roots_at(made), &electorate, &gone);
                let side = |a: u64, b: u64| u128::from(a).saturating_mul(u128::from(b));
                Tri::known(yes >= 1 && side(yes, *den) >= side(*num, all))
            }
            Rule::Certified {
                seats,
                at_least,
                rule,
                apart,
            } => {
                let inner = again(rule);
                if inner == Tri::False {
                    return Tri::False;
                }
                let term = Term {
                    seats,
                    apart: *apart,
                };
                let Judges {
                    voices,
                    gone,
                    unknown,
                    ..
                } = self.judges(term, p, proposal, at);
                // Bare, verdicts whose currency is unknown may make up the count.
                let counted = if self.count(&voices, &gone) >= *at_least {
                    Tri::True
                } else if !unknown.is_empty() {
                    let all: BTreeSet<Digest> = voices.union(&unknown).copied().collect();
                    Tri::known(self.count(&all, &gone) >= *at_least).and_unknown()
                } else {
                    Tri::False
                };
                Tri::all([inner, counted])
            }
        }
    }

    // ---- verdicts

    /// The block a judgment puts a proposal's change onto: for the charter its last change, at a landing
    /// the block before, and otherwise the highest block on the chain with the proposal's base root.
    fn onto(&self, proposal: &Proposal, below: Option<usize>) -> Option<Digest> {
        let l = self.ledger;
        if proposal.commons == CHARTER {
            let bare = self.mode == Mode::Bare;
            return Some(l.charter_id(l.last_change_as(self.line, bare)));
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
        let text = &self.ch(charter)?.text;
        text.manifest.get(&[b"rule/", commons].concat())
    }

    /// For a `certified` term: the voices with a current verdict on a proposal, those taken out, and the
    /// verdicts. Current: full here, its voice live where the proposal was made and here, in the term's
    /// seats, not set apart and not the maker's; true; naming the block judged here; with the rule and
    /// version it signed in force at every charter block from its own to this one; and, with rulings,
    /// signing `open`, or, bare, the judged decision open bare in its own reach. Here the judged
    /// decision must be open, with rulings or bare (verdicts §4). Bare, also the voices of verdicts whose
    /// currency is unknown, among them one false only by the result it signed where its judged decision
    /// in its own reach differs bare (P137), and one false with rulings by its block, rule or version
    /// where the bare line in its own reach doesn't make it so (P141).
    pub(crate) fn judges(&self, term: Term, p: usize, proposal: &Proposal, at: At) -> Judges {
        let l = self.ledger;
        // Bare is the mode: on the bare line, the block judged, the rule and the version are its own.
        let ruled = self.mode == Mode::Ruled;
        let bare = self.mode == Mode::Bare;
        let mut gone = self.apart(term.apart, p, proposal);
        gone.extend(at.maker);
        let (mut voices, mut used, mut unknown, mut unsure) = (
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
        );
        let open = if ruled {
            Tri::known(self.judgment_as(p, at.below, None, true).open)
        } else {
            self.pass((p, at.below, None, true, false)).open
        };
        if open == Tri::False {
            return Judges {
                gone,
                ..Judges::default()
            };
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
            if self.level_at(k) != Level::Full {
                continue;
            }
            // Under a version this kernel lacks, held.
            let Some(true_) = truth.truth else {
                continue;
            };
            // False with rulings by its block, rule or version: bare, known not to count only where
            // that holds on the bare line too; otherwise what a charter ruling made it, and nobody can
            // say what it would have signed. Read no further (P141).
            if !truth.but_result {
                if bare && truth.bare_but_result != Tri::False {
                    unknown.insert(voice);
                    unsure.insert(k);
                }
                continue;
            }
            // With rulings, a true one; bare and half, also one false only by its result.
            if ruled && !true_ {
                continue;
            }
            // Half, with the line as it is: its judged decision so in its own reach (verdicts §4).
            let signed = match self.mode {
                Mode::Ruled => Tri::known(verdict.open),
                Mode::Bare => truth.bare,
                Mode::Half => truth.half,
            };
            if signed == Tri::False {
                continue;
            }
            // False only by the result it signed: bare, it may count or not where its judged decision
            // in its own reach differs bare, since nobody can say what it would have signed; where it
            // signed `closed` onto a decision open both ways, it doesn't count, nor ever half (P137).
            if !true_ {
                if self.mode == Mode::Half || signed == Tri::True && truth.open {
                    continue;
                }
                unknown.insert(voice);
                unsure.insert(k);
                continue;
            }
            // Bare, one judged by what a charter ruling changed, or whose judged decision bare in its own
            // reach or here is unknown, may count or not, unless something known stops it.
            if !ruled
                && (signed == Tri::Unknown
                    || open == Tri::Unknown
                    || bare && self.vunknown(k, verdict, &proposal.commons))
            {
                unknown.insert(voice);
                unsure.insert(k);
                continue;
            }
            if Some(verdict.at) != onto {
                continue;
            }
            // The whole span: from the charter in force in its own reach to the one here.
            let from = self.path.iter().position(|c| *c == record.line);
            let span = from.map_or(&[][..], |from| self.path.get(from..).unwrap_or_default());
            let stood = span.iter().all(|c| {
                self.rule_digest(*c, &proposal.commons) == verdict.rule
                    && l.version_as(*c, bare) == verdict.kernel
            });
            if stood && from.is_some() {
                voices.insert(voice);
                used.insert(k);
            }
        }
        let unknown = unknown.difference(&voices).copied().collect();
        Judges {
            voices,
            gone,
            used,
            unknown,
            unsure,
        }
    }

    /// Bare, whether a verdict was judged by what a charter ruling changed, so whether it would count
    /// can't be said (verdicts §4): the bare line is unknown in its own reach; on the charter, the block
    /// its `at` names isn't known to be in force bare, or holds bare a charter that differs from its
    /// charter with rulings; otherwise the block its `at` names isn't on the bare chain in its own reach
    /// (genesis always is), or the charter in force there holds its rule entry or kernel version
    /// otherwise bare.
    fn vunknown(&self, k: usize, verdict: &Verdict, commons: &[u8]) -> bool {
        let l = self.ledger;
        let Some(line) = l.record(k).map(|r| r.line) else {
            return false;
        };
        if l.unknown(line) {
            return true;
        }
        let genesis = l.genesis().id;
        if commons == CHARTER {
            let Some(at) = l
                .charter_index(&verdict.at)
                .filter(|_| verdict.at != genesis)
            else {
                return false;
            };
            let full =
                |c: Option<&crate::ledger::Charter>| c.map(|c| c.text.manifest.root(Root::Full));
            return l.in_force(at) != Tri::True || full(l.charter(at)) != full(l.bare_charter(at));
        }
        let (ruled, twin) = (l.charter(line), l.bare_charter(line));
        let entry = |c: Option<&crate::ledger::Charter>| {
            let text = c.map(|c| &c.text);
            let rule = text.and_then(|t| t.manifest.get(&[b"rule/", commons].concat()));
            (rule, text.and_then(|t| t.kernel))
        };
        if entry(ruled) != entry(twin) {
            return true;
        }
        !l.truths.get(&k).is_some_and(|t| t.on_bare_chain)
    }

    /// Whether a verdict says what the kernel computes in its own reach, which is this view: the judged
    /// decision with the change put onto the block it names, and the rule and version in force here.
    /// Also whether the judged decision is open bare here, which nobody signs.
    pub(crate) fn truth_of(&self, verdict: &Verdict) -> Truth {
        let l = self.ledger;
        let falsely = |bare_but_result| Truth {
            truth: Some(false),
            bare_but_result,
            ..Truth::default()
        };
        if !l.judges_under(self.line) {
            return Truth::default();
        }
        let Some(p) = l.position(&verdict.proposal) else {
            return falsely(Tri::False);
        };
        let Some(Body::Proposal(proposal)) = l.record(p).map(|r| &r.event.body) else {
            return falsely(Tri::False);
        };
        // False by its block, rule or version, whether it is so bare too.
        let bare_but_result = self.bare_but_result(verdict, proposal);
        let below = if proposal.commons == CHARTER {
            if verdict.at != l.charter_id(l.last_change(self.line)) {
                return falsely(bare_but_result);
            }
            None
        } else {
            if self
                .tip()
                .is_none_or(|c| !c.pins.contains_key(&proposal.commons))
            {
                return falsely(bare_but_result);
            }
            let chain = self.chain_of(&proposal.commons);
            match chain.iter().position(|b| *b == verdict.at) {
                Some(at) => Some(at.saturating_add(1)),
                None => return falsely(bare_but_result),
            }
        };
        let decided = self.judgment_as(p, below, None, true);
        let half = self.judged_kind((p, below, None, true, false), Kind::Half);
        let says = (verdict.rule, verdict.kernel, verdict.open);
        let is = (
            self.rule_digest(self.line, &proposal.commons),
            l.version(self.line),
            decided.open,
        );
        // Onto a block the bare chain here doesn't hold, the judged decision bare is unknown.
        let on_bare_chain = verdict.at == l.genesis().id
            || !l.unknown(self.line)
                && (self.sibling(Kind::Full).chain_of(&proposal.commons))
                    .iter()
                    .any(|b| *b == verdict.at);
        let charter = proposal.commons == CHARTER;
        Truth {
            truth: Some(says == is),
            but_result: (says.0, says.1) == (is.0, is.1),
            bare_but_result,
            open: decided.open,
            bare: if charter || on_bare_chain {
                decided.bare
            } else {
                Tri::Unknown
            },
            half: half.bare,
            on_bare_chain,
            marks: [
                self.closure((p, below, None, true, false), Kind::Full),
                self.closure((p, below, None, true, false), Kind::Half),
            ],
        }
    }

    /// Bare, whether a verdict's block, rule and version are those of its own reach, which is this view,
    /// on the bare line: the bare charter's rule entry and version there, and for the charter the bare
    /// line's last change, otherwise a block on the bare chain there, the commons pinned bare; unknown
    /// where the bare line there is (verdicts §4, P141).
    fn bare_but_result(&self, verdict: &Verdict, proposal: &Proposal) -> Tri {
        let l = self.ledger;
        if l.unknown(self.line) {
            return Tri::Unknown;
        }
        let bare = self.sibling(Kind::Full);
        let commons = &proposal.commons;
        let is = (
            bare.rule_digest(self.line, commons),
            l.version_as(self.line, true),
        );
        if (verdict.rule, verdict.kernel) != is {
            return Tri::False;
        }
        if *commons == CHARTER {
            return Tri::known(verdict.at == l.charter_id(l.last_change_as(self.line, true)));
        }
        let pinned = bare.tip().is_some_and(|c| c.pins.contains_key(commons));
        Tri::known(pinned && bare.chain_of(commons).iter().any(|b| *b == verdict.at))
    }

    // ---- citing

    /// A definition with this id in an event's reach: a charter entry on its line, a proposal's own list, a
    /// share's list, or an obligation event.
    pub(crate) fn defined_for(&self, w: usize, id: &Digest) -> Option<&'a Obligation> {
        let l = self.ledger;
        let line = l.record(w)?.line;
        for charter in l.path(line).iter().filter_map(|c| self.ch(*c)) {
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
                Body::Share(s) => s.obligations.iter().find(|d| d.id == *id),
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
