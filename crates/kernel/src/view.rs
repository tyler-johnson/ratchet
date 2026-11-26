//! What everything is worth, judged on one line, inside one set of events (blocks §4 to §6).

use crate::bits::Bits;
use crate::charter::CHARTER;
use crate::event::{Body, Report};
use crate::flow::Graph;
use crate::id::Digest;
use crate::judge::Judgment;
use crate::ledger::{Ledger, Rejudged};
use crate::manifest::Root;
use crate::scope::Range;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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

/// A commons' standing blocks from genesis, and whether it is halted after them.
pub(crate) type Chain = (Vec<Digest>, bool);

/// A judgment's place: the proposal, the height it lands at, the voice apart as the block's maker, and
/// whether it is the judged decision, with every `certified` term replaced by its rule.
pub(crate) type Place = (usize, Option<usize>, Option<Digest>, bool);

/// Counts already made, by targets and the voices taken out.
type Counts = BTreeMap<(BTreeSet<Digest>, BTreeSet<Digest>), u64>;
/// Set-asides that apply by level, by their targets.
pub(crate) type Asides = Rc<BTreeMap<usize, Vec<usize>>>;

/// A cut on a grant.
#[derive(Clone, Debug)]
struct Cut {
    honors: Bits,
    /// The events that make it.
    makers: Bits,
    firm: bool,
}

/// A set of events on one line, and what follows from it. Nothing outside it matters.
pub struct View<'a> {
    pub(crate) ledger: &'a Ledger,
    pub(crate) set: Bits,
    pub(crate) line: usize,
    pub(crate) path: Vec<usize>,
    cuts: RefCell<BTreeMap<Digest, Vec<Cut>>>,
    full: RefCell<BTreeMap<(usize, bool), bool>>,
    levels: RefCell<BTreeMap<usize, Level>>,
    branches: RefCell<BTreeMap<Digest, Option<u64>>>,
    chains: RefCell<BTreeMap<Vec<u8>, Chain>>,
    /// Chains taken as given, not found: those a first pin settles where it judges a report again.
    forced: BTreeMap<Vec<u8>, Chain>,
    reaches: RefCell<BTreeMap<usize, Bits>>,
    pub(crate) graph: RefCell<Option<Rc<Graph>>>,
    pub(crate) counts: RefCell<Counts>,
    /// Judgments, by their place.
    pub(crate) judged: RefCell<BTreeMap<Place, Rc<Judgment>>>,
    pub(crate) asides: RefCell<Option<Asides>>,
    /// Roots of manifests restricted to ranges, by the manifest's root.
    pub(crate) slices: RefCell<BTreeMap<(Digest, Range, Root), Digest>>,
}

impl<'a> View<'a> {
    pub(crate) fn new(ledger: &'a Ledger, set: Bits, line: usize) -> Self {
        Self::forced(ledger, set, line, BTreeMap::new())
    }

    pub(crate) fn forced(
        ledger: &'a Ledger,
        set: Bits,
        line: usize,
        forced: BTreeMap<Vec<u8>, Chain>,
    ) -> Self {
        View {
            forced,
            ledger,
            set,
            line,
            path: ledger.path(line),
            cuts: RefCell::default(),
            full: RefCell::default(),
            levels: RefCell::default(),
            branches: RefCell::default(),
            chains: RefCell::default(),
            reaches: RefCell::default(),
            graph: RefCell::default(),
            counts: RefCell::default(),
            judged: RefCell::default(),
            asides: RefCell::default(),
            slices: RefCell::default(),
        }
    }

    /// The charter blocks of the line, from genesis.
    pub fn charter(&self) -> Vec<Digest> {
        self.path
            .iter()
            .map(|at| self.ledger.charter_id(*at))
            .collect()
    }

    /// How many events it holds.
    pub fn len(&self) -> usize {
        self.set.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    /// What an event is worth here. `None` if it isn't here.
    pub fn level(&self, id: &Digest) -> Option<Level> {
        let at = self.ledger.position(id)?;
        self.set.has(at).then(|| self.level_at(at))
    }

    /// A commons' standing blocks from genesis, and whether it is halted there. `None` if the charter
    /// doesn't name it.
    pub fn chain(&self, commons: &[u8]) -> Option<(Vec<Digest>, bool)> {
        self.tip()?
            .pins
            .contains_key(commons)
            .then(|| self.chain_of(commons))
    }

    /// A standing block's status: `matched`, `unmatched`, `uncertified`, or `held` where it rests on a
    /// judgment under a version this kernel lacks. Once pinned, also as its first pin judged its first
    /// reports again: unmatched first, then held (verdicts §6).
    pub fn status(&self, block: &Digest) -> &'static str {
        let pin = self.first_pin(block);
        let reports = match pin.and_then(|c| c.reports.get(block)) {
            Some(found) => found.clone(),
            None => self.reports_unpinned(block),
        };
        let valid = |at: &usize| self.ledger.valid.get(at);
        let again = pin
            .and_then(|c| c.rejudged.get(block))
            .map_or(&[][..], Vec::as_slice);
        let sunk = again
            .iter()
            .any(|(_, r)| matches!(r, Rejudged::Judged(j) if !j.open));
        let held = again.iter().any(|(_, r)| matches!(r, Rejudged::Held));
        if reports.iter().any(|at| valid(at).is_some_and(|v| v.held)) {
            let known = reports.iter().filter_map(valid).filter(|v| !v.held);
            return if sunk || known.into_iter().any(|v| !v.named || !v.matched) {
                "unmatched"
            } else {
                "held"
            };
        }
        if !reports.is_empty()
            && reports
                .iter()
                .all(|at| valid(at).is_some_and(|v| v.matched))
        {
            if sunk {
                "unmatched"
            } else if held {
                "held"
            } else {
                "matched"
            }
        } else if !reports.is_empty()
            && reports.iter().all(|at| valid(at).is_some_and(|v| !v.named))
        {
            "uncertified"
        } else {
            "unmatched"
        }
    }

    /// The first reports a block's first pin on this line judged again.
    pub(crate) fn rejudged_of(&self, block: &Digest) -> &'a [(usize, Rejudged)] {
        let again = self.first_pin(block).and_then(|c| c.rejudged.get(block));
        again.map_or(&[], Vec::as_slice)
    }

    /// The charter block on this line that first pinned a block, if one did.
    fn first_pin(&self, block: &Digest) -> Option<&'a crate::ledger::Charter> {
        let l = self.ledger;
        let pins = self.path.iter().skip(1).filter_map(|at| l.charter(*at));
        pins.into_iter().find(|c| c.reports.contains_key(block))
    }

    /// Whether a proposal's decision is open here.
    pub fn is_open(&self, id: &Digest) -> bool {
        self.ledger
            .position(id)
            .is_some_and(|at| self.set.has(at) && self.open(at))
    }

    /// A proposal, judged here: its obligations' states and marks, and its decision, both ways. `None`
    /// if it isn't a proposal here.
    pub fn judge(&self, id: &Digest) -> Option<Judgment> {
        let at = self.ledger.position(id)?;
        let proposal = matches!(self.ledger.record(at)?.event.body, Body::Proposal(_));
        (proposal && self.set.has(at)).then(|| (*self.judgment(at, None)).clone())
    }

    /// A proposal, judged as a report would land it at a height: on the version of the block before.
    pub fn judge_landing(&self, id: &Digest, height: usize) -> Option<Judgment> {
        let at = self.ledger.position(id)?;
        let proposal = matches!(self.ledger.record(at)?.event.body, Body::Proposal(_));
        (proposal && self.set.has(at)).then(|| (*self.judgment(at, Some(height))).clone())
    }

    /// A proposal, judged as the block an event makes would judge it: its maker's voice apart from every
    /// `certified` term, at landing at a height or else as a charter block does.
    pub fn judge_made(&self, id: &Digest, height: Option<usize>, by: &Digest) -> Option<Judgment> {
        let at = self.proposal_at(id)?;
        let maker = self.maker(by);
        Some((*self.judgment_as(at, height, maker, false)).clone())
    }

    /// A proposal's judged decision, which verdicts sign: every `certified` term replaced by its rule.
    pub fn decided(&self, id: &Digest, height: Option<usize>) -> Option<Judgment> {
        let at = self.proposal_at(id)?;
        Some((*self.judgment_as(at, height, None, true)).clone())
    }

    /// For each `certified` term of the rule in force for a proposal, each before those inside it: the
    /// verdicts counted, with rulings and bare, with the maker of the block an event makes apart.
    pub fn certified(
        &self,
        id: &Digest,
        height: Option<usize>,
        by: Option<&Digest>,
    ) -> Option<Vec<[BTreeSet<Digest>; 2]>> {
        let at = self.proposal_at(id)?;
        let Some(Body::Proposal(proposal)) = self.ledger.record(at).map(|r| &r.event.body) else {
            return None;
        };
        let Some(rule) = self.tip().and_then(|c| c.text.rules.get(&proposal.commons)) else {
            return Some(Vec::new());
        };
        let place = crate::judge::At {
            below: height,
            maker: by.and_then(|by| self.maker(by)),
        };
        let ids = |used: BTreeSet<usize>| -> BTreeSet<Digest> {
            used.into_iter()
                .filter_map(|k| self.ledger.record(k).map(|r| r.event.id))
                .collect()
        };
        let mut out = Vec::new();
        for term in rule.certified_terms() {
            let crate::Rule::Certified { seats, apart, .. } = term else {
                continue;
            };
            let term = crate::judge::Term {
                seats,
                apart: *apart,
            };
            let counted = |ruled| ids(self.judges(term, at, proposal, place, ruled).2);
            out.push([counted(true), counted(false)]);
        }
        Some(out)
    }

    /// The first reports a block's first pin on this line judged again, each with its judgment, or none
    /// where it was under a version this kernel lacks.
    pub fn rejudged(&self, block: &Digest) -> Vec<(Digest, Option<Judgment>)> {
        let id = |at: usize| self.ledger.record(at).map(|r| r.event.id);
        let again = self.rejudged_of(block).iter();
        again
            .filter_map(|(at, r)| {
                let judged = match r {
                    Rejudged::Held => None,
                    Rejudged::Judged(j) => Some(j.clone()),
                };
                Some((id(*at)?, judged))
            })
            .collect()
    }

    /// A block's marks: over its first reports naming a proposal, the marks of each one's own judgment
    /// and, where its first pin judged it again, of that judgment (verdicts §6).
    pub fn marks(&self, block: &Digest) -> BTreeSet<Digest> {
        let l = self.ledger;
        let mut out = BTreeSet::new();
        for at in self.reports_of(block) {
            let judged = l.valid.get(&at).and_then(|v| v.judgment.as_ref());
            out.extend(judged.into_iter().flat_map(|j| j.mark.iter().copied()));
        }
        for (_, again) in self.rejudged_of(block) {
            if let Rejudged::Judged(j) = again {
                out.extend(j.mark.iter().copied());
            }
        }
        out
    }

    /// Whether a certificate here permits an act (verdicts §6): the actor's next event, a report of the
    /// proposal from what is here onto the head, would be a valid report, and matched, the actor apart.
    pub fn permits(&self, id: &Digest, actor: &Digest) -> bool {
        let Some(at) = self.proposal_at(id) else {
            return false;
        };
        let Some(Body::Proposal(proposal)) = self.ledger.record(at).map(|r| &r.event.body) else {
            return false;
        };
        if proposal.commons == CHARTER || !self.could_report(actor, &proposal.commons) {
            return false;
        }
        let (chain, _) = self.chain_of(&proposal.commons);
        let maker = self.maker(actor);
        self.judgment_as(at, Some(chain.len()), maker, false).open
    }

    /// Whether the next event on a grant's chain, reaching what is here, would be a valid report on a
    /// commons: it holds `order` there, within its limits; the charter block that made its seat and every
    /// share on its path are here; no share on its path ends by block; no cut here, firm or not, is on any
    /// grant of its path; every share on it is full, strictly; its chain hasn't branched; and the commons
    /// is in the charter and not halted.
    fn could_report(&self, actor: &Digest, commons: &[u8]) -> bool {
        let l = self.ledger;
        let Some(grant) = l.grants.get(actor) else {
            return false;
        };
        let mine = l.under.get(actor).into_iter().flatten();
        let next = mine
            .filter(|at| self.set.has(**at))
            .filter_map(|at| l.record(*at).map(|r| r.event.seq.saturating_add(1)))
            .max()
            .unwrap_or(0);
        let order = [crate::charter::everywhere(b"order", commons)];
        if !grant.has(&order) || !grant.within(next) {
            return false;
        }
        let seat_here = grant
            .made
            .and_then(|c| l.charter(c))
            .and_then(|c| c.at)
            .is_none_or(|at| self.set.has(at));
        let shares: Vec<Option<usize>> = grant.path.iter().skip(1).map(|s| l.position(s)).collect();
        if !seat_here || shares.iter().any(|s| s.is_none_or(|s| !self.set.has(s))) {
            return false;
        }
        let ends = grant
            .path
            .iter()
            .skip(1)
            .any(|s| l.grants.get(s).is_some_and(|g| !g.at_blocks.is_empty()));
        if ends || grant.path.iter().any(|g| !self.cuts(g).is_empty()) {
            return false;
        }
        if !shares.iter().flatten().all(|s| self.full(*s, false)) || self.branch(actor).is_some() {
            return false;
        }
        self.tip().is_some_and(|c| c.pins.contains_key(commons)) && !self.chain_of(commons).1
    }

    fn proposal_at(&self, id: &Digest) -> Option<usize> {
        let at = self.ledger.position(id)?;
        let proposal = matches!(self.ledger.record(at)?.event.body, Body::Proposal(_));
        (proposal && self.set.has(at)).then_some(at)
    }

    /// The voice of a grant's seat.
    fn maker(&self, grant: &Digest) -> Option<Digest> {
        let seat = self.ledger.grants.get(grant)?.path.first()?;
        Some(self.voice(seat))
    }

    /// For debugging: the cuts that drop an event, as positions.
    #[doc(hidden)]
    pub fn explain(&self, id: &Digest) -> String {
        let Some(at) = self.ledger.position(id) else {
            return "not held".into();
        };
        let cuts: Vec<String> = self
            .dropped(at)
            .iter()
            .map(|(g, c)| {
                format!(
                    "{g:?} by {:?} firm {} sees {}",
                    c.makers.iter().collect::<Vec<_>>(),
                    c.firm,
                    self.sees_any(at, &c.makers, None)
                )
            })
            .collect();
        format!("at {at} full {} cuts {cuts:?}", self.full(at, false))
    }

    pub(crate) fn tip(&self) -> Option<&'a crate::ledger::Charter> {
        self.ledger.charter(self.line)
    }

    pub(crate) fn reach_of(&self, at: usize) -> Bits {
        self.reach(at)
    }

    fn reach(&self, at: usize) -> Bits {
        if let Some(found) = self.reaches.borrow().get(&at) {
            return found.clone();
        }
        let found = self.ledger.closure([at]);
        self.reaches.borrow_mut().insert(at, found.clone());
        found
    }

    fn sees_any(&self, at: usize, makers: &Bits, but: Option<usize>) -> bool {
        let reach = self.reach(at);
        makers.iter().any(|m| Some(m) != but && reach.has(m))
    }

    // ---- cuts

    fn cuts(&self, grant: &Digest) -> Vec<Cut> {
        if let Some(found) = self.cuts.borrow().get(grant) {
            return found.clone();
        }
        let found = self.find_cuts(grant);
        self.cuts.borrow_mut().insert(*grant, found.clone());
        found
    }

    fn find_cuts(&self, grant: &Digest) -> Vec<Cut> {
        let l = self.ledger;
        let mut out = Vec::new();
        let one = |at: usize| -> Bits { [at].into_iter().collect() };
        for charter in self.path.iter().skip(1).filter_map(|at| l.charter(*at)) {
            let Some(at) = charter.at else {
                continue;
            };
            if charter.ends.contains(grant) {
                out.push(Cut {
                    honors: charter.reach.clone(),
                    makers: one(at),
                    firm: true,
                });
            }
            for ended in charter.named.iter().filter(|e| e.seat == *grant) {
                let mut honors = self.named(&ended.honor);
                honors.add(at);
                out.push(Cut {
                    honors,
                    makers: one(at),
                    firm: true,
                });
            }
        }
        for at in l
            .revokes
            .get(grant)
            .into_iter()
            .flatten()
            .filter(|at| self.set.has(**at))
        {
            let Some(Body::Unshare(unshare)) = l.record(*at).map(|r| &r.event.body) else {
                continue;
            };
            out.push(Cut {
                honors: self.named(&unshare.honor),
                makers: one(*at),
                firm: !self.firmly(*at),
            });
        }
        for (commons, height) in l
            .grants
            .get(grant)
            .map(|g| g.at_blocks.clone())
            .unwrap_or_default()
        {
            out.extend(self.tick_cut(&commons, height));
        }
        out
    }

    fn tick_cut(&self, commons: &[u8], height: u64) -> Option<Cut> {
        let l = self.ledger;
        let mut makers: Bits = self.ticks(commons, height).into_iter().collect();
        let pinned = self.first_pinning(commons, height);
        if let Some(charter) = pinned.and_then(|at| l.charter(at)) {
            for at in charter
                .ticks
                .get(&(commons.to_vec(), height))
                .into_iter()
                .flatten()
            {
                makers.add(*at);
            }
        }
        if makers.is_empty() {
            return None;
        }
        let blocks: Vec<Digest> = match pinned.and_then(|at| l.charter(at)) {
            Some(_) => {
                let pin = self.tip()?.pins.get(commons)?;
                let back = l.back(pin);
                let index = back
                    .len()
                    .checked_sub(1)?
                    .checked_sub(usize::try_from(height).ok()?)?;
                back.get(index).copied().into_iter().collect()
            }
            None => {
                let at_height = makers
                    .iter()
                    .filter_map(|at| l.valid.get(&at))
                    .map(|v| v.block);
                let set: BTreeSet<Digest> = at_height
                    .filter(|b| l.blocks.get(b).is_some_and(|b| b.height == height))
                    .collect();
                set.into_iter().collect()
            }
        };
        let mut honors: Option<Bits> = None;
        for block in blocks {
            for report in self.reports_of(&block) {
                let reach = self.reach(report);
                match honors.as_mut() {
                    Some(h) => h.keep(&reach),
                    None => honors = Some(reach),
                }
            }
        }
        Some(Cut {
            honors: honors.unwrap_or_default(),
            makers,
            firm: true,
        })
    }

    /// Valid reports at a height or above that no firm cut drops.
    pub(crate) fn ticks(&self, commons: &[u8], height: u64) -> Vec<usize> {
        let l = self.ledger;
        let at = |at: &usize| {
            let block = l.valid.get(at).and_then(|v| l.blocks.get(&v.block));
            block.is_some_and(|b| b.commons == commons && b.height >= height)
        };
        let found: Vec<usize> = l
            .valid
            .keys()
            .copied()
            .filter(|a| self.set.has(*a) && at(a))
            .collect();
        found.into_iter().filter(|a| !self.firmly(*a)).collect()
    }

    /// The first charter block on the line that pins a commons at a height or above.
    fn first_pinning(&self, commons: &[u8], height: u64) -> Option<usize> {
        let l = self.ledger;
        self.path.iter().skip(1).copied().find(|at| {
            let pin = l.charter(*at).and_then(|c| c.pins.get(commons));
            pin.is_some_and(|pin| l.back(pin).len() as u64 > height)
        })
    }

    /// What a map from chains to their last good events honors: those, everything before them on their
    /// chains, and the shares they were done under.
    fn named(&self, honor: &BTreeMap<Digest, Digest>) -> Bits {
        let l = self.ledger;
        let mut found = Bits::default();
        for (grant, last) in honor {
            let mut next = l.position(last);
            while let Some(at) = next {
                let Some(record) = l.record(at) else {
                    break;
                };
                if record.event.under != *grant {
                    break;
                }
                found.add(at);
                next = record.prev;
            }
            for share in l
                .grants
                .get(grant)
                .into_iter()
                .flat_map(|g| g.path.iter().skip(1))
            {
                found.extend_one(l.position(share));
            }
        }
        found
    }

    /// The cuts that drop an event, each with its grant.
    fn dropped(&self, at: usize) -> Vec<(Digest, Cut)> {
        let l = self.ledger;
        let Some(grant) = l.record(at).and_then(|r| l.grants.get(&r.event.under)) else {
            return Vec::new();
        };
        let all = grant
            .path
            .iter()
            .flat_map(|g| self.cuts(g).into_iter().map(move |c| (*g, c)));
        all.filter(|(_, cut)| !cut.honors.has(at)).collect()
    }

    pub(crate) fn dropped_at(&self, at: usize) -> bool {
        !self.dropped(at).is_empty()
    }

    fn firmly(&self, at: usize) -> bool {
        self.dropped(at).iter().any(|(_, cut)| cut.firm)
    }

    fn branch(&self, under: &Digest) -> Option<u64> {
        if let Some(found) = self.branches.borrow().get(under) {
            return *found;
        }
        let l = self.ledger;
        let mut places = BTreeSet::new();
        let mut first: Option<u64> = None;
        for at in l
            .under
            .get(under)
            .into_iter()
            .flatten()
            .filter(|at| self.set.has(**at))
        {
            if self.firmly(*at) {
                continue;
            }
            let seq = l.record(*at).map_or(0, |r| r.event.seq);
            if !places.insert(seq) {
                first = Some(first.map_or(seq, |f| f.min(seq)));
            }
        }
        self.branches.borrow_mut().insert(*under, first);
        first
    }

    fn full(&self, at: usize, weak: bool) -> bool {
        if let Some(found) = self.full.borrow().get(&(at, weak)) {
            return *found;
        }
        let found = self.find_full(at, weak);
        self.full.borrow_mut().insert((at, weak), found);
        found
    }

    fn find_full(&self, at: usize, weak: bool) -> bool {
        let l = self.ledger;
        let Some(record) = l.record(at) else {
            return false;
        };
        if !record.covered {
            return false;
        }
        let share = l.position(&record.event.under);
        if share.is_some_and(|s| !self.full(s, weak)) {
            return false;
        }
        let dropped = if weak {
            self.firmly(at)
        } else {
            !self.dropped(at).is_empty()
        };
        !dropped
            && self
                .branch(&record.event.under)
                .is_none_or(|first| record.event.seq < first)
    }

    pub(crate) fn level_at(&self, at: usize) -> Level {
        if let Some(found) = self.levels.borrow().get(&at) {
            return *found;
        }
        let found = self.find_level(at);
        self.levels.borrow_mut().insert(at, found);
        found
    }

    fn find_level(&self, at: usize) -> Level {
        let l = self.ledger;
        if self.full(at, false) {
            return Level::Full;
        }
        if !l.record(at).is_some_and(|r| r.covered) {
            return Level::None;
        }
        // It closed where a charter block on the line reached it.
        let charters = self.path.iter().skip(1).filter_map(|c| l.charter(*c));
        if charters
            .filter(|c| c.reach != self.set)
            .any(|c| c.closing.has(at))
        {
            return Level::Closing;
        }
        for (grant, cut) in self.dropped(at) {
            if !cut.firm {
                continue;
            }
            if self.sees_any(at, &cut.makers, None) {
                return Level::None;
            }
            if !self.cited(at, &grant, &cut) {
                return Level::None;
            }
        }
        Level::Closing
    }

    fn cited(&self, at: usize, grant: &Digest, cut: &Cut) -> bool {
        let l = self.ledger;
        let mut seen = Bits::default();
        let mut waiting: Vec<usize> = l.cited_by.get(at).cloned().unwrap_or_default();
        while let Some(w) = waiting.pop() {
            if !self.set.has(w) || !seen.add(w) {
                continue;
            }
            if self.cites(w, at, grant, cut) {
                return true;
            }
            waiting.extend(l.cited_by.get(w).into_iter().flatten());
        }
        false
    }

    fn cites(&self, w: usize, at: usize, grant: &Digest, cut: &Cut) -> bool {
        let l = self.ledger;
        if self.sees_any(w, &cut.makers, Some(w)) {
            return false;
        }
        let Some(record) = l.record(w) else {
            return false;
        };
        if cut.makers.has(w) && matches!(record.event.body, Body::Charter(_)) {
            return true;
        }
        let Some(citer) = l.grants.get(&record.event.under) else {
            return false;
        };
        !citer.path.contains(grant) && self.could(w, at) && !self.firmly(w)
    }

    /// Whether the grant one event is done under could have done another.
    fn could(&self, w: usize, at: usize) -> bool {
        let l = self.ledger;
        let (Some(by), Some(done)) = (l.record(w), l.record(at)) else {
            return false;
        };
        let Some(grant) = l.grants.get(&by.event.under) else {
            return false;
        };
        if !grant.within(by.event.seq) {
            return false;
        }
        if let Some(could) = self.could_on_obligation(w, &done.event.body, grant) {
            return could;
        }
        match &done.event.body {
            Body::Share(share) => l.may_make(grant, share),
            Body::Unshare(unshare) => l.above(&by.event.under, &unshare.share),
            _ => l.needs(&done.event).is_some_and(|needs| grant.has(&needs)),
        }
    }

    // ---- other commons

    pub(crate) fn chain_of(&self, commons: &[u8]) -> (Vec<Digest>, bool) {
        if let Some(found) = self.forced.get(commons) {
            return found.clone();
        }
        if let Some(found) = self.chains.borrow().get(commons) {
            return found.clone();
        }
        let found = self.find_chain(commons);
        self.chains
            .borrow_mut()
            .insert(commons.to_vec(), found.clone());
        found
    }

    fn find_chain(&self, commons: &[u8]) -> (Vec<Digest>, bool) {
        let l = self.ledger;
        let Some(pin) = self.tip().and_then(|c| c.pins.get(commons)) else {
            return (vec![l.genesis().id], true);
        };
        let mut chain = l.back(pin);
        chain.reverse();
        let (up, backed) = self.backed(commons, false);
        let (_, rivals) = self.backed(commons, true);
        while let Some(head) = chain.last().copied() {
            if rivals.iter().filter(|b| up.get(*b) == Some(&head)).count() > 1 {
                return (chain, true);
            }
            match backed.iter().find(|b| up.get(*b) == Some(&head)) {
                Some(next) => chain.push(*next),
                None => break,
            }
        }
        (chain, false)
    }

    /// Blocks with valid events here, each with the one before; and those that some full event is for,
    /// or for a block above.
    fn backed(&self, commons: &[u8], weak: bool) -> (BTreeMap<Digest, Digest>, BTreeSet<Digest>) {
        let l = self.ledger;
        let mine = |v: &&crate::ledger::Valid| {
            l.blocks.get(&v.block).is_some_and(|b| b.commons == commons)
        };
        let here: Vec<(usize, &crate::ledger::Valid)> = l
            .valid
            .iter()
            .filter(|(at, v)| self.set.has(**at) && mine(v))
            .map(|(a, v)| (*a, v))
            .collect();
        let up: BTreeMap<Digest, Digest> = here
            .iter()
            .filter_map(|(_, v)| Some((v.block, l.blocks.get(&v.block)?.prev)))
            .collect();
        let mut out = BTreeSet::new();
        for (at, v) in &here {
            if self.full(*at, weak) {
                let mut block = v.block;
                while up.contains_key(&block) && out.insert(block) {
                    block = up.get(&block).copied().unwrap_or(block);
                }
            }
        }
        (up, out)
    }

    /// A block's first reports: as they stood where it was first pinned, or else here.
    pub(crate) fn reports_of(&self, block: &Digest) -> Vec<usize> {
        match self.first_pin(block).and_then(|c| c.reports.get(block)) {
            Some(found) => found.clone(),
            None => self.reports_unpinned(block),
        }
    }

    /// The first reports of a block no charter block on this line pinned: fixed at the first that pins a
    /// block of its commons at its height or above, on any branch, as they stood in its reach; or else
    /// here (blocks §5, verdicts §6).
    fn reports_unpinned(&self, block: &Digest) -> Vec<usize> {
        let l = self.ledger;
        let pinning = l.blocks.get(block).and_then(|b| {
            let at = self.first_pinning(&b.commons, b.height)?;
            let charter = l.charter(at)?;
            let mut set = charter.reach.clone();
            set.remove(charter.at?);
            Some(View::new(l, set, charter.up?))
        });
        match pinning {
            Some(view) => view.reports_here(block),
            None => self.reports_here(block),
        }
    }

    /// A block's first reports here.
    fn reports_here(&self, block: &Digest) -> Vec<usize> {
        let l = self.ledger;
        let full: Vec<usize> = l
            .valid
            .iter()
            .filter(|(at, v)| v.block == *block && self.set.has(**at) && self.full(**at, true))
            .map(|(at, _)| *at)
            .collect();
        let first = |at: &usize| !full.iter().any(|o| o != at && self.reach(*at).has(*o));
        full.iter().copied().filter(first).collect()
    }

    pub(crate) fn may_pin(&self, commons: &[u8], pin: &Digest, last: &Digest) -> bool {
        if pin == last {
            return true;
        }
        let (up, backed) = self.backed(commons, false);
        if !backed.contains(pin) {
            return false;
        }
        let mut at = *pin;
        while let Some(below) = up.get(&at) {
            if below == last {
                return true;
            }
            at = *below;
        }
        false
    }

    /// Whether a report is valid in this view, its own reach with itself left out; and if so, its block,
    /// whether it's matched, and the judgment it made of the proposal it names, its maker apart.
    pub(crate) fn judge_report(
        &self,
        report: &Report,
        maker: Option<Digest>,
    ) -> Option<(Digest, bool, Option<Judgment>)> {
        let l = self.ledger;
        self.tip()?.pins.get(&report.commons)?;
        let (chain, halted) = self.chain_of(&report.commons);
        let block = report.id();
        let height = usize::try_from(report.height).ok()?;
        if height > chain.len() || chain.get(height.checked_sub(1)?) != Some(&report.prev) {
            return None;
        }
        if height == chain.len() {
            if halted {
                return None;
            }
        } else if chain.get(height) != Some(&block) {
            return None;
        }
        let after = l.manifest_of(&report.prev)?.apply(&report.change)?;
        if after.root(crate::Root::Full) != report.root {
            return None;
        }
        let (judged, same) = match report.proposal.and_then(|p| l.position(&p)) {
            Some(p) => match &l.record(p).map(|r| &r.event.body) {
                Some(Body::Proposal(proposal)) => {
                    let same =
                        proposal.commons == report.commons && proposal.change == report.change;
                    let judged = (*self.judgment_as(p, Some(height), maker, false)).clone();
                    (Some(judged), same)
                }
                _ => (None, false),
            },
            None => (None, false),
        };
        let matched = same && judged.as_ref().is_some_and(|j| j.open);
        Some((block, matched, judged))
    }

    // ---- decisions

    pub(crate) fn open(&self, at: usize) -> bool {
        self.judgment(at, None).open
    }

    /// Whether a change was carried out on this line: by a matched block the proposal hadn't seen
    /// reported, or one whose first report names it.
    pub(crate) fn done(
        &self,
        at: usize,
        commons: &[u8],
        change: &[crate::event::Change],
        below: Option<usize>,
    ) -> bool {
        let l = self.ledger;
        let seen = self.reach(at);
        if commons == CHARTER {
            let made = self.path.iter().skip(1).filter_map(|c| l.charter(*c));
            return made.filter_map(|c| c.at).any(|c| {
                let same = matches!(&l.record(c).map(|r| &r.event.body), Some(Body::Charter(b)) if b.change == change);
                same && !seen.has(c)
            });
        }
        if self.tip().is_none_or(|c| !c.pins.contains_key(commons)) {
            return false;
        }
        let (chain, _) = self.chain_of(commons);
        let end = below.unwrap_or(chain.len()).min(chain.len());
        chain.iter().take(end).skip(1).any(|block| {
            let same = l.blocks.get(block).is_some_and(|b| b.change == change)
                && self.status(block) == "matched";
            let reported = l
                .valid
                .iter()
                .any(|(r, v)| v.block == *block && self.set.has(*r) && seen.has(*r));
            let id = l.record(at).map(|r| r.event.id);
            let named = || {
                self.reports_of(block).iter().any(|r| {
                    matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal.is_some() && b.proposal == id)
                })
            };
            same && (!reported || named())
        })
    }
}

impl Bits {
    fn extend_one(&mut self, at: Option<usize>) {
        if let Some(at) = at {
            self.add(at);
        }
    }
}
