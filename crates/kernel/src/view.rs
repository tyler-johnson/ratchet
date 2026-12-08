//! What everything is worth, judged on one line, inside one set of events (blocks §4 to §6).

use crate::bits::Bits;
use crate::charter::CHARTER;
use crate::event::{Body, Report};
use crate::flow::Graph;
use crate::id::Digest;
use crate::judge::{Closure, Judgment, Pass, State, Tri, Version, union};
use crate::ledger::{Ledger, Rejudged};
use crate::manifest::Root;
use crate::rule::Rule;
use crate::scope::Range;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Not;
use std::rc::Rc;
use std::sync::Arc;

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

/// A commons' standing blocks from genesis, and whether it is halted after them. Those up to the pin are
/// shared with every view under the same charter block; each block is at its depth.
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pinned: Arc<Vec<Digest>>,
    /// The blocks above the pin, from the bottom.
    above: Vec<Digest>,
    pub(crate) halted: bool,
}

impl Chain {
    pub(crate) fn new(blocks: Vec<Digest>, halted: bool) -> Self {
        Chain {
            pinned: Arc::new(blocks),
            above: Vec::new(),
            halted,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.pinned.len().saturating_add(self.above.len())
    }

    pub(crate) fn get(&self, at: usize) -> Option<&Digest> {
        match at.checked_sub(self.pinned.len()) {
            Some(above) => self.above.get(above),
            None => self.pinned.get(at),
        }
    }

    pub(crate) fn last(&self) -> Option<&Digest> {
        self.above.last().or(self.pinned.last())
    }

    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = &Digest> {
        self.pinned.iter().chain(&self.above)
    }

    pub(crate) fn starts_with(&self, blocks: &[Digest]) -> bool {
        self.len() >= blocks.len() && self.iter().zip(blocks).all(|(a, b)| a == b)
    }
}

/// A judgment's place: the proposal, the height it lands at, the voice apart as the block's maker,
/// whether it is the judged decision, with every `certified` term replaced by its rule, and whether it is
/// judged where it stands even if it landed.
pub(crate) type Place = (usize, Option<usize>, Option<Digest>, bool, bool);

/// Counts already made, by targets and the voices taken out.
type Counts = BTreeMap<(BTreeSet<Digest>, BTreeSet<Digest>), u64>;
/// Set-asides that apply by level, by their targets.
pub(crate) type Asides = Rc<BTreeMap<usize, Vec<usize>>>;

/// The verdicts a `certified` term counts, with rulings and bare: none bare where that can't be said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counted {
    /// With rulings.
    pub ruled: BTreeSet<Digest>,
    /// Bare, or none where that can't be said.
    pub bare: Option<BTreeSet<Digest>>,
}

/// A report as valid in a mode.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    pub(crate) block: Digest,
    pub(crate) matched: Tri,
    pub(crate) named: bool,
    pub(crate) held: bool,
}

/// A cut on a grant.
#[derive(Clone, Debug)]
pub(crate) struct Cut {
    honors: Bits,
    /// The events that make it.
    makers: Bits,
    firm: bool,
}

/// How a view judges (judging §4): with rulings; bare, every waiver and set-aside inert and the charter
/// line read bare; or half, rulings inert and the line as it is, against which marks are found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mode {
    Ruled,
    Bare,
    Half,
}

/// Which pass a judgment with rulings is set beside: the bare one, which is published, or the half one,
/// for marks where the line differs bare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Full,
    Half,
}

/// What follows from a set of events on a line that rulings never change: shared by the passes that read
/// the same line.
#[derive(Default)]
pub(crate) struct Facts {
    cuts: RefCell<BTreeMap<Digest, Vec<Cut>>>,
    full: RefCell<BTreeMap<(usize, bool), bool>>,
    levels: RefCell<BTreeMap<usize, Level>>,
    branches: RefCell<BTreeMap<Digest, Option<u64>>>,
    chains: RefCell<BTreeMap<Vec<u8>, Rc<Chain>>>,
    /// The voices of the live seats under a charter, by the charter.
    pub(crate) live: RefCell<BTreeMap<usize, Rc<BTreeSet<Digest>>>>,
    reaches: RefCell<BTreeMap<usize, Bits>>,
    pub(crate) graph: RefCell<Option<Rc<Graph>>>,
    pub(crate) counts: RefCell<Counts>,
    /// Roots of manifests restricted to ranges, by the manifest's root.
    pub(crate) slices: RefCell<BTreeMap<(Digest, Range, Root), Digest>>,
    /// The version each proposal is judged on, by the proposal and the height it lands at.
    pub(crate) versions: RefCell<Versions>,
    /// Obligations' states with nothing waived or set aside, which every pass shares, by the
    /// obligation, the proposal and the height it lands at.
    pub(crate) plain: RefCell<PlainStates>,
    /// Blocks' first reports.
    firsts: RefCell<BTreeMap<Digest, Rc<Vec<usize>>>>,
    /// Bare, where the line differs: the version each evidence's `at` names on the bare line.
    pub(crate) bare_versions: RefCell<BTreeMap<usize, Option<Rc<Version>>>>,
}

/// The version each proposal is judged on, by the proposal and the height it lands at.
pub(crate) type Versions = BTreeMap<(usize, Option<usize>), Option<Rc<Version>>>;

/// The closures of the blocks below judgments read, by the proposal, the height it lands at and the pass.
pub(crate) type ReadClosures = BTreeMap<(usize, Option<usize>, Kind), Closure>;

/// Obligations' states with nothing waived or set aside, and the evidence current there.
pub(crate) type PlainStates = BTreeMap<(Digest, usize, Option<usize>), (State, Vec<usize>)>;

/// Where a judgment at a pin reads the blocks below its report as final (P265): those on the chain of a
/// commons the pin settles below a height, by their statuses, first reports and marks as fixed at their
/// own first pins, which the pin's line holds. They are read in the pin's own view.
pub(crate) struct Final<'a> {
    pub(crate) commons: Vec<u8>,
    pub(crate) pin: usize,
    pub(crate) height: usize,
    view: OnceCell<View<'a>>,
}

impl Final<'_> {
    pub(crate) fn new(commons: &[u8], pin: usize, height: usize) -> Rc<Self> {
        Rc::new(Final {
            commons: commons.to_vec(),
            pin,
            height,
            view: OnceCell::new(),
        })
    }
}

/// A set of events on one line, and what follows from it. Nothing outside it matters.
pub struct View<'a> {
    pub(crate) ledger: &'a Ledger,
    pub(crate) set: Bits,
    pub(crate) line: usize,
    /// The charter blocks of the line from genesis, rising: each comes after the one before it.
    pub(crate) path: Vec<usize>,
    pub(crate) mode: Mode,
    pub(crate) facts: Rc<Facts>,
    statuses: RefCell<BTreeMap<Digest, &'static str>>,
    /// Where the bare line is unknown, the bare statuses fixed before it.
    fixed: RefCell<BTreeMap<Digest, &'static str>>,
    /// Chains taken as given, not found: those a first pin settles where it judges a report again.
    forced: BTreeMap<Vec<u8>, Chain>,
    /// Judgments with rulings, by their place and the pass set beside them.
    pub(crate) judged: RefCell<BTreeMap<(Place, Kind), Rc<Judgment>>>,
    /// Single passes, by their place.
    pub(crate) passes: RefCell<BTreeMap<Place, Rc<Pass>>>,
    pub(crate) asides: RefCell<Option<Asides>>,
    /// The same set and line judged bare, and half.
    bare_view: OnceCell<Box<View<'a>>>,
    half_view: OnceCell<Box<View<'a>>>,
    /// Bare, the same set and line judged with rulings: for an obligation's own rulings put back on the
    /// bare line as they apply with rulings (judging §4, P136). It shares the facts of the view with
    /// rulings this one is set beside, if any.
    ruled_view: OnceCell<Box<View<'a>>>,
    ruled_facts: Option<Rc<Facts>>,
    /// Judgments made at an event that carried a proposal out, by the event and pass.
    pub(crate) landings: RefCell<BTreeMap<(usize, usize, Kind), Rc<Judgment>>>,
    /// The closures of those its event didn't store, and of judged decisions there, the same way and
    /// by whether it is one.
    pub(crate) landed_closures: RefCell<BTreeMap<(usize, usize, Kind, bool), Closure>>,
    /// Judgments' closures, by their place and the pass set beside them (judging §4, P152).
    pub(crate) closures: RefCell<BTreeMap<(Place, Kind), Closure>>,
    /// The closure of the blocks below a judgment reads, by its proposal, the height it lands at, and
    /// the pass.
    pub(crate) read: RefCell<ReadClosures>,
    pub(crate) line_marks: OnceCell<BTreeSet<Digest>>,
    /// Its judgments' bare passes are unknown, as for a truth's judged decision onto a block the bare
    /// chain doesn't hold in the verdict's own reach (verdicts §4, proofs §3, A266). Only a proof's
    /// answer makes such a view.
    pub(crate) off_bare: bool,
    /// At a pin, where it reads the blocks below a report as final.
    finals: Option<Rc<Final<'a>>>,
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
        Self::make(ledger, set, line, forced, Mode::Ruled, Rc::default())
    }

    /// A view in a mode, with its own memory.
    pub(crate) fn in_mode(ledger: &'a Ledger, set: Bits, line: usize, mode: Mode) -> Self {
        Self::make(ledger, set, line, BTreeMap::new(), mode, Rc::default())
    }

    pub(crate) fn forced_in_mode(
        ledger: &'a Ledger,
        set: Bits,
        line: usize,
        forced: BTreeMap<Vec<u8>, Chain>,
        mode: Mode,
    ) -> Self {
        Self::make(ledger, set, line, forced, mode, Rc::default())
    }

    fn make(
        ledger: &'a Ledger,
        set: Bits,
        line: usize,
        forced: BTreeMap<Vec<u8>, Chain>,
        mode: Mode,
        facts: Rc<Facts>,
    ) -> Self {
        View {
            forced,
            ledger,
            set,
            line,
            path: ledger.path(line),
            mode,
            facts,
            statuses: RefCell::default(),
            fixed: RefCell::default(),
            judged: RefCell::default(),
            passes: RefCell::default(),
            asides: RefCell::default(),
            bare_view: OnceCell::new(),
            half_view: OnceCell::new(),
            ruled_view: OnceCell::new(),
            ruled_facts: None,
            landings: RefCell::default(),
            landed_closures: RefCell::default(),
            closures: RefCell::default(),
            read: RefCell::default(),
            line_marks: OnceCell::new(),
            off_bare: false,
            finals: None,
        }
    }

    /// The same view, reading the blocks below a report as final, as a pin does (P265).
    pub(crate) fn reading_final(mut self, finals: Rc<Final<'a>>) -> Self {
        self.finals = Some(finals);
        self
    }

    /// Whether it reads some blocks below as final.
    pub(crate) fn reads_final(&self) -> bool {
        self.finals.is_some()
    }

    /// The pin's own view, where a block is one this view reads as final.
    pub(crate) fn as_final(&self, block: &Digest) -> Option<&View<'a>> {
        let f = self.finals.as_ref()?;
        let l = self.ledger;
        let pin = l.charter(f.pin)?;
        let depth = l.depth(block);
        let chain = pin.chains.get(&f.commons)?;
        if depth == 0 || depth >= f.height || chain.get(depth) != Some(block) {
            return None;
        }
        Some(
            f.view
                .get_or_init(|| View::new(l, pin.reach.clone(), f.pin)),
        )
    }

    /// A view whose judgments' bare passes are unknown, with its own memory: a truth's judged decision
    /// onto a block the bare chain doesn't hold there.
    pub(crate) fn off_bare(ledger: &'a Ledger, set: Bits, line: usize) -> Self {
        let mut view = Self::new(ledger, set, line);
        view.off_bare = true;
        view
    }

    /// Whether the bare charter line differs from this one, at its last block.
    pub(crate) fn differs(&self) -> bool {
        self.ledger.differs(self.line)
    }

    /// The same set and line judged without rulings: bare, or half. Where the line doesn't differ bare
    /// the two are one, and read what this view reads but for rulings, so they share its facts.
    pub(crate) fn sibling(&self, kind: Kind) -> &View<'a> {
        let differs = self.differs();
        let (slot, mode) = match kind {
            Kind::Half if differs => (&self.half_view, Mode::Half),
            _ => (&self.bare_view, Mode::Bare),
        };
        // Half reads every report this view reads (judging §4), so it shares its facts; bare, where the
        // line differs, reads other reports and levels.
        let facts = if mode == Mode::Bare && differs {
            Rc::default()
        } else {
            self.facts.clone()
        };
        slot.get_or_init(|| {
            let (set, forced) = (self.set.clone(), self.forced.clone());
            let mut view = Self::make(self.ledger, set, self.line, forced, mode, facts);
            if self.mode == Mode::Ruled {
                view.ruled_facts = Some(self.facts.clone());
            }
            view.finals = self.finals.clone();
            Box::new(view)
        })
    }

    /// The same set and line judged with rulings: this view, or, bare or half, one like it with
    /// rulings, whose levels are those with rulings (judging §4, P136).
    pub(crate) fn ruled(&self) -> &View<'a> {
        if self.mode == Mode::Ruled {
            return self;
        }
        self.ruled_view.get_or_init(|| {
            let (set, forced) = (self.set.clone(), self.forced.clone());
            let facts = self.ruled_facts.clone().unwrap_or_default();
            let mut view = Self::make(self.ledger, set, self.line, forced, Mode::Ruled, facts);
            view.finals = self.finals.clone();
            Box::new(view)
        })
    }

    /// A charter block as this view's line reads it: bare, as the bare line does.
    pub(crate) fn ch(&self, at: usize) -> Option<&'a crate::ledger::Charter> {
        match self.mode {
            Mode::Bare => self.ledger.bare_charter(at),
            _ => self.ledger.charter(at),
        }
    }

    /// A report as valid here: with rulings, or as each pass finds it. `None` if it isn't valid so.
    pub(crate) fn seen(&self, at: usize) -> Option<Seen> {
        let l = self.ledger;
        if self.mode == Mode::Bare
            && let Some(bare) = l.bare_valid.get(&at)
        {
            return bare.as_ref().map(|v| Seen {
                block: v.block,
                matched: v.matched,
                named: v.named,
                held: v.held,
            });
        }
        l.valid.get(&at).map(|v| Seen {
            block: v.block,
            matched: match self.mode {
                Mode::Ruled => Tri::known(v.matched),
                Mode::Half => Tri::known(v.half_matched),
                Mode::Bare => v.bare_matched,
            },
            named: v.named,
            held: v.held,
        })
    }

    /// The reports valid here of a block, rising.
    pub(crate) fn valid_of(&self, block: &Digest) -> &'a [usize] {
        let l = self.ledger;
        let index = match self.mode {
            Mode::Bare => &l.bare_reports,
            // Half mode never reads the bare line: a report valid with rulings is valid with them inert.
            Mode::Half | Mode::Ruled => &l.reports,
        };
        index.get(block).map_or(&[], Vec::as_slice)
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

    /// Whether the charter line here differs bare: some charter block on it isn't in force bare, or
    /// means something else bare (judging §4).
    pub fn line_differs_bare(&self) -> bool {
        self.differs()
    }

    /// What an event is worth bare here: none inside where the bare line is unknown. `None` if it isn't
    /// here.
    pub fn bare_level(&self, id: &Digest) -> Option<Option<Level>> {
        if self.ledger.unknown(self.line) {
            return self.level(id).map(|_| None);
        }
        self.sibling(Kind::Full).level(id).map(Some)
    }

    /// What an event is worth here. `None` if it isn't here.
    pub fn level(&self, id: &Digest) -> Option<Level> {
        let at = self.ledger.position(id)?;
        self.set.has(at).then(|| self.level_at(at))
    }

    /// A commons' standing blocks from genesis, and whether it is halted there. `None` if the charter
    /// doesn't name it.
    pub fn chain(&self, commons: &[u8]) -> Option<(Vec<Digest>, bool)> {
        self.tip()?.pins.contains_key(commons).then(|| {
            let chain = self.chain_of(commons);
            (chain.iter().copied().collect(), chain.halted)
        })
    }

    /// A standing block's status: `matched`, `unmatched`, `uncertified`, or `held` where it rests on a
    /// judgment under a version this kernel lacks. Once pinned, also as its first pin judged its first
    /// reports again: unmatched first, then held (verdicts §6). In a view without rulings, as that pass
    /// finds it.
    pub fn status(&self, block: &Digest) -> &'static str {
        if let Some(pin) = self.as_final(block) {
            return match self.mode {
                Mode::Ruled => pin.status(block),
                Mode::Bare => pin.bare_status(block),
                Mode::Half => pin.sibling(Kind::Half).status(block),
            };
        }
        if let Some(found) = self.statuses.borrow().get(block) {
            return found;
        }
        let found = self.find_status(block);
        self.statuses.borrow_mut().insert(*block, found);
        found
    }

    /// A standing block's bare status: its status with every waiver and set-aside left out, everywhere,
    /// the charter line read bare (judging §4, verdicts §6), and `unknown` where the record can't say.
    /// Where the bare line is unknown, a status a charter block before it fixed stands (A243).
    pub fn bare_status(&self, block: &Digest) -> &'static str {
        if let Some(pin) = self.as_final(block) {
            return pin.bare_status(block);
        }
        if !self.ledger.unknown(self.line) {
            return self.sibling(Kind::Full).status(block);
        }
        if let Some(found) = self.fixed.borrow().get(block) {
            return found;
        }
        let found = self.fixed_status(block);
        self.fixed.borrow_mut().insert(*block, found);
        found
    }

    /// Where the bare line is unknown: the bare status as the first charter block on its known part that
    /// pins the block's commons at its height or above fixed it there, or else unknown.
    fn fixed_status(&self, block: &Digest) -> &'static str {
        self.fixed_view(block)
            .map_or("unknown", |view| view.status(block))
    }

    /// Where the bare line is unknown: the bare view of the first charter block on its known part that
    /// pins the block's commons at its height or above, if one does.
    fn fixed_view(&self, block: &Digest) -> Option<View<'a>> {
        let l = self.ledger;
        let b = l.blocks.get(block)?;
        for c in self.path.iter().skip(1).copied() {
            let twin = l.bare_charter(c)?;
            let pinned = twin.pins.get(&b.commons);
            if pinned.is_some_and(|pin| l.depth(pin) as u64 >= b.height) {
                return Some(View::in_mode(l, twin.reach.clone(), c, Mode::Bare));
            }
        }
        None
    }

    /// A standing block's status in the pass set beside this one.
    pub(crate) fn status_of(&self, block: &Digest, kind: Kind) -> &'static str {
        match kind {
            Kind::Full => self.bare_status(block),
            Kind::Half => self.sibling(kind).status(block),
        }
    }

    /// Blocks §5's status, each first report's match true, false or, bare, unknown: matched if every one
    /// is, uncertified if none names a proposal, unmatched if one isn't, and otherwise unknown. Then as
    /// its first pin judged its first reports again: unmatched where one is closed there, unknown where
    /// one may be, held where one is under a version this kernel lacks. With a report held for such a
    /// version, unmatched first, from what can be judged, then unknown, then held.
    fn find_status(&self, block: &Digest) -> &'static str {
        let found = self.find_status_judged(block);
        // At a first pin under a version this kernel lacks, what it judged closed stays closed, a pin only
        // closing; what it found matched is held, since that version's pins may judge more (P350).
        let lacks = || {
            self.first_pin_at(block)
                .is_some_and(|pin| self.ledger.pin_lacks(pin, self.mode == Mode::Bare))
        };
        if found == "matched" && lacks() {
            return "held";
        }
        found
    }

    /// The status from every judgment this kernel makes of the block: see `find_status`.
    fn find_status_judged(&self, block: &Digest) -> &'static str {
        let carried = self
            .first_pin_at(block)
            .is_some_and(|pin| self.ledger.pins_carrying(pin, self.mode == Mode::Bare));
        if carried {
            return self.find_status_carried(block);
        }
        let reports = self.reports_of(block);
        let valid = |at: &usize| self.seen(*at);
        let again = self.again(block);
        // Some re-judgment closed there: held ones count as not closed.
        let closed = Tri::any(again.iter().map(|o| o.map_or(Tri::False, Tri::not)));
        let held = again.iter().any(Option::is_none);
        if reports.iter().any(|at| valid(at).is_some_and(|v| v.held)) {
            let known: Vec<Seen> = reports
                .iter()
                .filter_map(valid)
                .filter(|v| !v.held)
                .collect();
            if closed == Tri::True || known.iter().any(|v| !v.named || v.matched == Tri::False) {
                return "unmatched";
            }
            let unknown = known.iter().any(|v| v.matched == Tri::Unknown);
            return if closed == Tri::Unknown || unknown {
                "unknown"
            } else {
                "held"
            };
        }
        if reports.is_empty() {
            return "unmatched";
        }
        let matched = Tri::all(
            reports
                .iter()
                .map(|at| valid(at).map_or(Tri::False, |v| v.matched)),
        );
        if matched != Tri::True {
            return if reports.iter().all(|at| valid(at).is_some_and(|v| !v.named)) {
                "uncertified"
            } else if matched == Tri::Unknown {
                "unknown"
            } else {
                "unmatched"
            };
        }
        match closed {
            Tri::True => "unmatched",
            Tri::Unknown => "unknown",
            Tri::False if held => "held",
            Tri::False => "matched",
        }
    }

    /// Version 2's status at a block's first pin (blocks §5, verdicts §6, P265): each first report must be
    /// open in its own reach, with the blocks below read as final where the pin judged it so, and in its
    /// synced set where the pin judged it there, so a pin only closes. Unmatched first, from whatever is
    /// known, then unknown, then held, then matched (P257, P269). Bare, each judgment by its bare result.
    fn find_status_carried(&self, block: &Digest) -> &'static str {
        let reports = self.reports_of(block);
        if reports.is_empty() {
            return "unmatched";
        }
        let seen: Vec<(usize, Option<Seen>)> =
            reports.iter().map(|at| (*at, self.seen(*at))).collect();
        if !seen.iter().any(|(_, v)| v.is_some_and(|v| v.named)) {
            return "uncertified";
        }
        let finals = self.finals_open(block);
        let held = |v: &Option<Seen>| v.is_some_and(|v| v.held);
        let own = seen.iter().filter(|(_, v)| !held(v)).map(|(at, v)| {
            let matched = v.map_or(Tri::False, |v| v.matched);
            match finals.get(at) {
                Some(open) => Tri::all([matched, *open]),
                None => matched,
            }
        });
        let matched = Tri::all(own);
        let again = self.again(block);
        let closed = Tri::any(again.iter().map(|o| o.map_or(Tri::False, Tri::not)));
        if matched == Tri::False || closed == Tri::True {
            return "unmatched";
        }
        if seen.iter().any(|(_, v)| held(v)) {
            return if closed == Tri::Unknown || matched == Tri::Unknown {
                "unknown"
            } else {
                "held"
            };
        }
        if matched == Tri::Unknown || closed == Tri::Unknown {
            "unknown"
        } else if again.iter().any(Option::is_none) {
            "held"
        } else {
            "matched"
        }
    }

    /// Whether each first report a block's first pin judged again with the blocks below read as final is
    /// open there in this pass (P265), by the report.
    fn finals_open(&self, block: &Digest) -> BTreeMap<usize, Tri> {
        let Some(pin) = self.first_pin_at(block) else {
            return BTreeMap::new();
        };
        if self.mode == Mode::Bare
            && let Some(twin) = self.ledger.twin(pin)
        {
            let opens = twin.final_opens.get(block).into_iter().flatten();
            return opens.map(|(at, open)| (*at, *open)).collect();
        }
        let finals = self.ledger.charter(pin).and_then(|c| c.finals.get(block));
        let open = |r: &Rejudged| match r {
            Rejudged::Held => None,
            Rejudged::Judged(full, half, _) => Some(match self.mode {
                Mode::Ruled => Tri::known(full.open),
                Mode::Half => half.as_ref().unwrap_or(full).bare,
                Mode::Bare => full.bare,
            }),
        };
        let finals = finals.into_iter().flatten();
        finals
            .filter_map(|(at, r)| open(r).map(|o| (*at, o)))
            .collect()
    }

    /// The first reports a block's first pin on this line judged again with the blocks below read as
    /// final (P265), each with that judgment.
    pub(crate) fn finals_of(&self, block: &Digest) -> &'a [(usize, Rejudged)] {
        let finals = self.first_pin(block).and_then(|c| c.finals.get(block));
        finals.map_or(&[], Vec::as_slice)
    }

    /// Whether each first report a block's first pin judged again is open there in this pass, or none
    /// where it was under a version this kernel lacks.
    fn again(&self, block: &Digest) -> Vec<Option<Tri>> {
        let Some(pin) = self.first_pin_at(block) else {
            return Vec::new();
        };
        if self.mode == Mode::Bare
            && let Some(twin) = self.ledger.twin(pin)
        {
            let opens = twin.opens.get(block).into_iter().flatten();
            return opens.map(|(_, open)| *open).collect();
        }
        let again = self.ledger.charter(pin).and_then(|c| c.rejudged.get(block));
        let open = |r: &Rejudged| match r {
            Rejudged::Held => None,
            Rejudged::Judged(full, half, _) => Some(match self.mode {
                Mode::Ruled => Tri::known(full.open),
                Mode::Half => half.as_ref().unwrap_or(full).bare,
                Mode::Bare => full.bare,
            }),
        };
        let again = again.into_iter().flatten();
        again.map(|(_, r)| open(r)).collect()
    }

    /// The first reports a block's first pin on this line judged again.
    pub(crate) fn rejudged_of(&self, block: &Digest) -> &'a [(usize, Rejudged)] {
        let again = self.first_pin(block).and_then(|c| c.rejudged.get(block));
        again.map_or(&[], Vec::as_slice)
    }

    /// The charter block on this line that first pinned a block, if one did.
    fn first_pin(&self, block: &Digest) -> Option<&'a crate::ledger::Charter> {
        self.first_pin_at(block).and_then(|at| self.ch(at))
    }

    pub(crate) fn first_pin_at(&self, block: &Digest) -> Option<usize> {
        let l = self.ledger;
        let pins = l.first_pins.get(block).into_iter().flatten();
        let mut on_line = pins.filter(|c| self.path.binary_search(c).is_ok());
        on_line.next().copied()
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

    /// The report that carried a proposal out with rulings here, as its judgment reads its landing (judging
    /// §7). The walk takes the blocks of the valid reports naming it, in their order on its commons' chain;
    /// passes over each that isn't matched, unknown or held, or whose first reports don't name it; and stops
    /// at the first left: there, the lowest first report naming it where that block is matched, and `None`
    /// where it is unknown or held. A block carrying out another proposal's same change isn't its landing:
    /// the proposal is judged on its base. `None` also where no block is left, and for a charter proposal,
    /// which a charter block carries out. It reads and changes nothing a judgment reads: a client finds with
    /// it where the states it shows were made (P400, P417).
    pub fn landed(&self, id: &Digest) -> Option<Digest> {
        let at = self.ledger.position(id)?;
        let Body::Proposal(proposal) = &self.ledger.record(at)?.event.body else {
            return None;
        };
        if !self.set.has(at) || proposal.commons == CHARTER {
            return None;
        }
        match self.landed_at(at, proposal) {
            crate::judge::Landing::At(report) => self.ledger.record(report).map(|r| r.event.id),
            _ => None,
        }
    }

    /// Whether a grant can still sign anything that counts here, as cuts and endings go: it is sound, its seat
    /// was made on this line, every share on its path is full here, and no grant on its path, from the seat
    /// down, has a cut here, firm or not: a charter block ending its seat, an `unshare` of it, or a block
    /// ending a report at its height has passed (blocks §4). What an event under it is worth is still read
    /// for that event, and its `max-events` are the caller's to count. It reads and changes nothing a
    /// judgment reads: a client finds with it which of a key's shares it may sign under (P411).
    pub fn live(&self, grant: &Digest) -> bool {
        let l = self.ledger;
        let Some(g) = l.grants.get(grant) else {
            return false;
        };
        let seat_here = g
            .made
            .and_then(|c| l.charter(c))
            .and_then(|c| c.at)
            .is_none_or(|at| self.set.has(at));
        let full = |s: &Digest| {
            l.position(s)
                .is_some_and(|at| self.set.has(at) && self.full(at, false))
        };
        g.sound
            && seat_here
            && g.path.iter().skip(1).all(full)
            && g.path.iter().all(|on| self.cuts(on).is_empty())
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
    /// verdicts counted, with rulings and bare, with the maker of the block an event makes apart; none
    /// counted bare where that can't be said (see `counted`).
    pub fn certified(
        &self,
        id: &Digest,
        height: Option<usize>,
        by: Option<&Digest>,
    ) -> Option<Vec<[BTreeSet<Digest>; 2]>> {
        let counted = self.counted(id, height, by)?;
        let pair = |c: Counted| [c.ruled, c.bare.unwrap_or_default()];
        Some(counted.into_iter().map(pair).collect())
    }

    /// The same, in pairs by position: the i-th holds what the i-th `certified` term of the rule in force
    /// with rulings counts with rulings, and what the i-th of the rule in force bare counts bare, none
    /// past a rule's last term (verdicts §5, P153). Bare none where the bare line is unknown, for each
    /// term of the rule with rulings, or where some verdict of the term has unknown currency bare,
    /// whatever its voice (P146).
    pub fn counted(
        &self,
        id: &Digest,
        height: Option<usize>,
        by: Option<&Digest>,
    ) -> Option<Vec<Counted>> {
        let at = self.proposal_at(id)?;
        let Some(Body::Proposal(proposal)) = self.ledger.record(at).map(|r| &r.event.body) else {
            return None;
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
        let terms = |view: &View<'a>| -> Vec<crate::judge::Term<'a>> {
            let terms = view.certified_terms(at, &proposal.commons);
            let term = |t: &'a crate::Rule| match t {
                crate::Rule::Certified { seats, apart, .. } => Some(crate::judge::Term {
                    seats,
                    apart: *apart,
                }),
                _ => None,
            };
            terms.into_iter().filter_map(term).collect()
        };
        let ruled = terms(self);
        let counts = |term: Option<&crate::judge::Term>| {
            let used = term.map(|t| self.judges(*t, at, proposal, place).used);
            ids(used.unwrap_or_default())
        };
        if self.ledger.unknown(self.line) {
            let unknown = |t| Counted {
                ruled: counts(Some(t)),
                bare: None,
            };
            return Some(ruled.iter().map(unknown).collect());
        }
        let sibling = self.sibling(Kind::Full);
        let bare = terms(sibling);
        let counts_bare = |term: Option<&crate::judge::Term>| match term {
            None => Some(BTreeSet::new()),
            Some(t) => {
                let judges = sibling.judges(*t, at, proposal, place);
                judges.unsure.is_empty().then(|| ids(judges.used))
            }
        };
        let pairs = (0..ruled.len().max(bare.len())).map(|i| Counted {
            ruled: counts(ruled.get(i)),
            bare: counts_bare(bare.get(i)),
        });
        Some(pairs.collect())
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
                    Rejudged::Judged(j, ..) => Some((**j).clone()),
                };
                Some((id(*at)?, judged))
            })
            .collect()
    }

    /// Under version 2, the first reports a block's first pin on this line judged again in their own
    /// reach with the blocks below read as final, each with that judgment (P265).
    pub fn finals(&self, block: &Digest) -> Vec<(Digest, Judgment)> {
        let id = |at: usize| self.ledger.record(at).map(|r| r.event.id);
        let finals = self.finals_of(block).iter();
        finals
            .filter_map(|(at, r)| match r {
                Rejudged::Held => None,
                Rejudged::Judged(j, ..) => Some((id(*at)?, (**j).clone())),
            })
            .collect()
    }

    /// A block's marks: over its first reports naming a proposal, the marks of each one's own judgment
    /// and, where its first pin judged it again, of that judgment (verdicts §6).
    pub fn marks(&self, block: &Digest) -> BTreeSet<Digest> {
        self.marks_of(block, Kind::Full)
    }

    /// A block's marks against a pass.
    pub(crate) fn marks_of(&self, block: &Digest, kind: Kind) -> BTreeSet<Digest> {
        // A block below read as final has its marks as fixed at its first pin (P274).
        if let Some(pin) = self.as_final(block) {
            return pin.marks_of(block, kind);
        }
        let mut out = BTreeSet::new();
        for at in self.reports_of(block) {
            if let Some(judged) = self.landing(at, kind) {
                out.extend(judged.mark.iter().copied());
            }
        }
        for (_, again) in self.rejudged_of(block).iter().chain(self.finals_of(block)) {
            if let Rejudged::Judged(full, half, _) = again {
                let judged = match (kind, half) {
                    (Kind::Half, Some(half)) => half,
                    _ => full,
                };
                out.extend(judged.mark.iter().copied());
            }
        }
        out
    }

    /// A block's closure against a pass: of each of its first reports' judgments and, where its first
    /// pin judged one again, of that judgment, every mark they give whatever reads them (judging §4,
    /// P152).
    pub(crate) fn block_closure(&self, block: &Digest, kind: Kind) -> Closure {
        if let Some(pin) = self.as_final(block) {
            return pin.block_closure(block, kind);
        }
        let mut parts = Vec::new();
        for at in self.reports_of(block) {
            parts.extend(self.landing_closure(at, kind, false));
        }
        for (_, again) in self.rejudged_of(block).iter().chain(self.finals_of(block)) {
            if let Rejudged::Judged(.., [full, half]) = again {
                parts.push(match kind {
                    Kind::Full => full.clone(),
                    Kind::Half => half.clone(),
                });
            }
        }
        union(BTreeSet::new(), parts)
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
        let chain = self.chain_of(&proposal.commons);
        let maker = self.maker(actor);
        self.judgment_as(at, Some(chain.len()), maker, false).open
    }

    /// Whether a certificate here permits an act bare (verdicts §6): the same on the bare line, onto the
    /// bare head, the actor apart; unknown where that line is, or that decision bare is.
    pub fn permits_bare(&self, id: &Digest, actor: &Digest) -> Tri {
        if self.ledger.unknown(self.line) {
            return Tri::Unknown;
        }
        let bare = self.sibling(Kind::Full);
        let Some(at) = bare.proposal_at(id) else {
            return Tri::False;
        };
        let Some(Body::Proposal(proposal)) = bare.ledger.record(at).map(|r| &r.event.body) else {
            return Tri::False;
        };
        if proposal.commons == CHARTER || !bare.could_report(actor, &proposal.commons) {
            return Tri::False;
        }
        let chain = bare.chain_of(&proposal.commons);
        let maker = bare.maker(actor);
        bare.pass((at, Some(chain.len()), maker, false, false)).open
    }

    /// Whether the next event on a grant's chain, reaching what is here, would be a valid report on a
    /// commons: it holds `order` there, within its limits; the charter block that made its seat and every
    /// share on its path are here; no share on its path ends by block; no cut here, firm or not, is on any
    /// grant of its path; every share on it is full, strictly; its chain hasn't branched; and the commons
    /// is in the charter and not halted.
    pub(crate) fn could_report(&self, actor: &Digest, commons: &[u8]) -> bool {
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
        // Bare, a seat only a ruling set has no grant.
        if self.mode == Mode::Bare && grant.path.first().is_some_and(|seat| l.phantom(seat)) {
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
        self.tip().is_some_and(|c| c.pins.contains_key(commons)) && !self.chain_of(commons).halted
    }

    fn proposal_at(&self, id: &Digest) -> Option<usize> {
        let at = self.ledger.position(id)?;
        let proposal = matches!(self.ledger.record(at)?.event.body, Body::Proposal(_));
        (proposal && self.set.has(at)).then_some(at)
    }

    /// The voice of a grant's seat.
    pub(crate) fn maker(&self, grant: &Digest) -> Option<Digest> {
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
        self.ch(self.line)
    }

    pub(crate) fn reach_of(&self, at: usize) -> Bits {
        self.reach(at)
    }

    fn reach(&self, at: usize) -> Bits {
        if let Some(found) = self.facts.reaches.borrow().get(&at) {
            return found.clone();
        }
        let found = self.ledger.closure([at]);
        self.facts.reaches.borrow_mut().insert(at, found.clone());
        found
    }

    fn sees_any(&self, at: usize, makers: &Bits, but: Option<usize>) -> bool {
        let reach = self.reach(at);
        makers.iter().any(|m| Some(m) != but && reach.has(m))
    }

    // ---- cuts

    pub(crate) fn cuts(&self, grant: &Digest) -> Vec<Cut> {
        if let Some(found) = self.facts.cuts.borrow().get(grant) {
            return found.clone();
        }
        let found = self.find_cuts(grant);
        self.facts.cuts.borrow_mut().insert(*grant, found.clone());
        found
    }

    fn find_cuts(&self, grant: &Digest) -> Vec<Cut> {
        let l = self.ledger;
        let mut out = Vec::new();
        let one = |at: usize| -> Bits { [at].into_iter().collect() };
        let on_line = self
            .endings(grant)
            .filter(|c| self.path.binary_search(c).is_ok());
        for charter in on_line.filter_map(|at| self.ch(at)) {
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

    /// The charter blocks that may end a seat or name it in `ended/`, rising: those that do with rulings.
    /// Bare, each is read again as the bare line has it, and ends or names no other seat.
    fn endings(&self, grant: &Digest) -> impl Iterator<Item = usize> + 'a {
        let ending = self.ledger.ending.get(grant);
        ending.into_iter().flatten().copied()
    }

    fn tick_cut(&self, commons: &[u8], height: u64) -> Option<Cut> {
        let l = self.ledger;
        let mut makers: Bits = self.ticks(commons, height).into_iter().collect();
        let pinned = self.first_pinning(commons, height);
        if let Some(charter) = pinned.and_then(|at| self.ch(at)) {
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
                let chain = self.tip()?.chains.get(commons)?;
                vec![*chain.get(usize::try_from(height).ok()?)?]
            }
            None => {
                let at_height = makers
                    .iter()
                    .filter_map(|at| self.seen(at))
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
        let heights = l
            .heights
            .get(commons)
            .into_iter()
            .flat_map(|h| h.range(height..));
        let blocks = heights.flat_map(|(_, blocks)| blocks);
        let reports = blocks.flat_map(|b| self.valid_of(b));
        let mut found: Vec<usize> = reports.copied().collect();
        found.sort_unstable();
        found.retain(|a| self.set.has(*a));
        found.into_iter().filter(|a| !self.firmly(*a)).collect()
    }

    /// The first charter block on the line that pins a commons at a height or above.
    fn first_pinning(&self, commons: &[u8], height: u64) -> Option<usize> {
        let l = self.ledger;
        self.path.iter().skip(1).copied().find(|at| {
            let pin = l.charter(*at).and_then(|c| c.pins.get(commons));
            pin.is_some_and(|pin| l.depth(pin) as u64 >= height)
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

    /// Whether every covered event done under a grant is full here: no grant on its path has a cut here
    /// or has branched here, and every share on its path is covered.
    pub(crate) fn clean(&self, grant: &Digest) -> bool {
        let l = self.ledger;
        let Some(path) = l.grants.get(grant).map(|g| &g.path) else {
            return false;
        };
        path.iter().all(|g| {
            let share = l.position(g).and_then(|at| l.record(at));
            share.is_none_or(|s| s.covered) && self.cuts(g).is_empty() && self.branch(g).is_none()
        })
    }

    /// The first place in a grant's chain where two events here that no firm cut drops both are.
    pub(crate) fn branch(&self, under: &Digest) -> Option<u64> {
        if let Some(found) = self.facts.branches.borrow().get(under) {
            return *found;
        }
        let l = self.ledger;
        let forks = l.forks.get(under).into_iter().flatten().copied();
        let first = forks.into_iter().find(|seq| {
            let there = l.places.get(&(*under, *seq)).into_iter().flatten();
            let standing = there.filter(|at| self.set.has(**at) && !self.firmly(**at));
            standing.count() > 1
        });
        self.facts.branches.borrow_mut().insert(*under, first);
        first
    }

    pub(crate) fn full(&self, at: usize, weak: bool) -> bool {
        if let Some(found) = self.facts.full.borrow().get(&(at, weak)) {
            return *found;
        }
        let found = self.find_full(at, weak);
        self.facts.full.borrow_mut().insert((at, weak), found);
        found
    }

    fn find_full(&self, at: usize, weak: bool) -> bool {
        let l = self.ledger;
        let Some(record) = l.record(at) else {
            return false;
        };
        if !record.covered || self.phantom(at) {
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

    /// Bare, whether an event is under a seat that doesn't exist bare, or a share of one: it counts for
    /// nothing (judging §4).
    pub(crate) fn phantom(&self, at: usize) -> bool {
        let l = self.ledger;
        self.mode == Mode::Bare
            && self
                .grant_of(at)
                .and_then(|g| g.path.first())
                .is_some_and(|seat| l.phantom(seat))
    }

    pub(crate) fn level_at(&self, at: usize) -> Level {
        if let Some(found) = self.facts.levels.borrow().get(&at) {
            return *found;
        }
        let found = self.find_level(at);
        self.facts.levels.borrow_mut().insert(at, found);
        found
    }

    fn find_level(&self, at: usize) -> Level {
        let l = self.ledger;
        if self.full(at, false) {
            return Level::Full;
        }
        if !l.record(at).is_some_and(|r| r.covered) || self.phantom(at) {
            return Level::None;
        }
        // It closed where a charter block on the line reached it.
        let charters = self.path.iter().skip(1).filter_map(|c| self.ch(*c));
        if charters
            .filter(|c| c.closing.has(at))
            .any(|c| c.reach != self.set)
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

    pub(crate) fn chain_of(&self, commons: &[u8]) -> Rc<Chain> {
        if let Some(found) = self.forced.get(commons) {
            return Rc::new(found.clone());
        }
        if let Some(found) = self.facts.chains.borrow().get(commons) {
            return found.clone();
        }
        let found = Rc::new(self.find_chain(commons));
        self.facts
            .chains
            .borrow_mut()
            .insert(commons.to_vec(), found.clone());
        found
    }

    fn find_chain(&self, commons: &[u8]) -> Chain {
        let l = self.ledger;
        let tip = self.tip();
        let (Some(pin), Some(pinned)) = (
            tip.and_then(|c| c.pins.get(commons)),
            tip.and_then(|c| c.chains.get(commons)),
        ) else {
            return Chain::new(vec![l.genesis().id], true);
        };
        let mut chain = Chain {
            pinned: pinned.clone(),
            above: Vec::new(),
            halted: false,
        };
        let backed = self.backed(commons, pin, false);
        let rivals = self.backed(commons, pin, true);
        while let Some(head) = chain.last().copied() {
            let next = self.above(commons, &head);
            if next.iter().filter(|b| rivals.contains(*b)).count() > 1 {
                chain.halted = true;
                break;
            }
            match next.iter().filter(|b| backed.contains(*b)).min() {
                Some(next) => chain.above.push(*next),
                None => break,
            }
        }
        chain
    }

    /// Whether a block of a commons has a valid report here.
    fn here(&self, commons: &[u8], block: &Digest) -> bool {
        let l = self.ledger;
        let mut reports = self.valid_of(block).iter();
        l.blocks.get(block).is_some_and(|b| b.commons == commons)
            && reports.any(|at| self.set.has(*at))
    }

    /// The blocks of a commons with valid reports here that are directly on a block.
    fn above(&self, commons: &[u8], block: &Digest) -> Vec<Digest> {
        let next = self.ledger.children.get(block).into_iter().flatten();
        next.filter(|b| self.here(commons, b)).copied().collect()
    }

    /// Of a block and the blocks with valid reports here above it, those backed: with valid reports here
    /// themselves, and some full event here for them or for a block above them, through blocks with
    /// valid reports here.
    fn backed(&self, commons: &[u8], from: &Digest, weak: bool) -> BTreeSet<Digest> {
        // Every block here above, each after the one it is on.
        let mut order = vec![*from];
        let mut at = 0;
        while let Some(block) = order.get(at).copied() {
            order.extend(self.above(commons, &block));
            at = at.saturating_add(1);
        }
        let mut out = BTreeSet::new();
        for block in order.iter().rev() {
            let mut reports = self.valid_of(block).iter();
            let full = reports.any(|at| self.set.has(*at) && self.full(*at, weak));
            let next = || self.above(commons, block).iter().any(|b| out.contains(b));
            if self.here(commons, block) && (full || next()) {
                out.insert(*block);
            }
        }
        out
    }

    /// Where a block is on a chain. Each block on one is at its depth.
    pub(crate) fn place(&self, chain: &Chain, block: &Digest) -> Option<usize> {
        let depth = self.ledger.depth(block);
        (chain.get(depth) == Some(block)).then_some(depth)
    }

    /// A block's first reports: as they stood where it was first pinned, or else here.
    pub(crate) fn reports_of(&self, block: &Digest) -> Vec<usize> {
        // Read as final, where its status is: at the pin, and bare where the bare line is unknown there,
        // at the charter block that fixed its bare status, or else here (P273).
        if let Some(pin) = self.as_final(block) {
            if self.mode != Mode::Bare {
                return pin.reports_of(block);
            }
            if !self.ledger.unknown(pin.line) {
                return pin.sibling(Kind::Full).reports_of(block);
            }
            if let Some(view) = pin.fixed_view(block) {
                return view.reports_of(block);
            }
        }
        if let Some(found) = self.first_pin(block).and_then(|c| c.reports.get(block)) {
            return found.clone();
        }
        if let Some(found) = self.facts.firsts.borrow().get(block) {
            return (**found).clone();
        }
        let found = self.reports_unpinned(block);
        let shared = Rc::new(found.clone());
        self.facts.firsts.borrow_mut().insert(*block, shared);
        found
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
            Some(View::in_mode(l, set, charter.up?, self.mode))
        });
        match pinning {
            Some(view) => view.reports_here(block),
            None => self.reports_here(block),
        }
    }

    /// A block's first reports here.
    fn reports_here(&self, block: &Digest) -> Vec<usize> {
        let reports = self.valid_of(block).iter().copied();
        let full: Vec<usize> = reports
            .filter(|at| self.set.has(*at) && self.full(*at, true))
            .collect();
        let first = |at: &usize| !full.iter().any(|o| o != at && self.reach(*at).has(*o));
        full.iter().copied().filter(first).collect()
    }

    pub(crate) fn may_pin(&self, commons: &[u8], pin: &Digest, last: &Digest) -> bool {
        if pin == last {
            return true;
        }
        if !self.backed(commons, pin, false).contains(pin) {
            return false;
        }
        let mut at = *pin;
        while self.here(commons, &at)
            && let Some(below) = self.ledger.blocks.get(&at).map(|b| b.prev)
        {
            if below == *last {
                return true;
            }
            at = below;
        }
        false
    }

    /// Whether a report is valid in this view, its own reach with itself left out; and if so, its block,
    /// and the proposal it names, if it names one, with whether that proposal is of its commons for
    /// exactly its change. Matched is that and the proposal open, judged at its height, its maker apart.
    pub(crate) fn judge_report(&self, report: &Report) -> Option<(Digest, Option<(usize, bool)>)> {
        let l = self.ledger;
        self.tip()?.pins.get(&report.commons)?;
        let chain = self.chain_of(&report.commons);
        let block = report.id();
        let height = usize::try_from(report.height).ok()?;
        if height > chain.len() || chain.get(height.checked_sub(1)?) != Some(&report.prev) {
            return None;
        }
        if height == chain.len() {
            if chain.halted {
                return None;
            }
        } else if chain.get(height) != Some(&block) {
            return None;
        }
        let after = l.manifest_of(&report.prev)?.apply(&report.change)?;
        if after.root(crate::Root::Full) != report.root {
            return None;
        }
        let named = report.proposal.and_then(|p| l.position(&p)).and_then(|p| {
            match &l.record(p).map(|r| &r.event.body) {
                Some(Body::Proposal(proposal)) => Some((
                    p,
                    proposal.commons == report.commons && proposal.change == report.change,
                )),
                _ => None,
            }
        });
        Some((block, named))
    }

    // ---- decisions

    pub(crate) fn open(&self, at: usize) -> bool {
        self.judgment(at, None).open
    }

    /// The rule entries of a proposal's commons that its decision holds here, each once, in order: under
    /// version 2, every one in force on its span, from the charter block in force where it was made to
    /// this line's last (judging §7, P251); under version 1, the one in force here. `None` where one is
    /// absent, so nothing opens (P259). Bare, on the bare line.
    pub(crate) fn rules_on(&self, p: usize, commons: &[u8]) -> Option<Vec<&'a Rule>> {
        let rule = |at: usize| self.ch(at)?.text.rules.get(commons);
        if !self.ledger.carries(self.line, self.mode == Mode::Bare) {
            return rule(self.line).map(|r| vec![r]);
        }
        let made = self.ledger.record(p).map(|r| r.line);
        let from = self.path.iter().position(|c| Some(*c) == made);
        let mut out: Vec<&'a Rule> = Vec::new();
        for c in self.path.get(from.unwrap_or(0)..).unwrap_or_default() {
            let r = rule(*c)?;
            if !out.contains(&r) {
                out.push(r);
            }
        }
        Some(out)
    }

    /// The `certified` terms of every rule a proposal's decision holds here, in order, each before those
    /// inside it.
    pub(crate) fn certified_terms(&self, p: usize, commons: &[u8]) -> Vec<&'a Rule> {
        let rules = self.rules_on(p, commons).unwrap_or_default();
        rules.into_iter().flat_map(Rule::certified_terms).collect()
    }

    /// Whether a change was carried out on this line: by a matched block the proposal hadn't seen
    /// reported, or one whose first report names it. Bare, by a block matched bare on the bare line, and
    /// on the charter by a block in force bare (judging §4).
    pub(crate) fn done(
        &self,
        at: usize,
        commons: &[u8],
        change: &[crate::event::Change],
        below: Option<usize>,
    ) -> Tri {
        let l = self.ledger;
        if commons == CHARTER {
            let seen = self.reach(at);
            let made = self.path.iter().skip(1).filter_map(|c| self.ch(*c));
            let made = made.filter(|c| c.in_force);
            return Tri::known(made.filter_map(|c| c.at).any(|c| {
                let same = matches!(&l.record(c).map(|r| &r.event.body), Some(Body::Charter(b)) if b.change == change);
                same && !seen.has(c)
            }));
        }
        if self.tip().is_none_or(|c| !c.pins.contains_key(commons)) {
            return Tri::False;
        }
        let chain = self.chain_of(commons);
        let end = below.unwrap_or(chain.len()).min(chain.len());
        let same = l.changes.get(change).into_iter().flatten();
        let below_end = |b: &&Digest| self.place(&chain, b).is_some_and(|at| at >= 1 && at < end);
        Tri::any(same.filter(below_end).map(|block| {
            let matched = match self.status(block) {
                "matched" => Tri::True,
                "unknown" => Tri::Unknown,
                _ => return Tri::False,
            };
            let reported = || {
                let seen = self.reach(at);
                let mut reports = self.valid_of(block).iter();
                reports.any(|r| self.set.has(*r) && seen.has(*r))
            };
            let id = l.record(at).map(|r| r.event.id);
            let named = || {
                self.reports_of(block).iter().any(|r| {
                    matches!(l.record(*r).map(|r| &r.event.body), Some(Body::Block(b)) if b.proposal.is_some() && b.proposal == id)
                })
            };
            // Naming it is cheaper to see than what it had seen, which takes its whole reach.
            Tri::all([matched, Tri::known(named() || !reported())])
        }))
    }
}

impl Bits {
    fn extend_one(&mut self, at: Option<usize>) {
        if let Some(at) = at {
            self.add(at);
        }
    }
}
