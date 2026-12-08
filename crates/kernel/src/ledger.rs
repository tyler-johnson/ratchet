//! The set of events, the lines of charter blocks, and what is fixed about each event when it arrives (§3,
//! blocks §2, §3, §5).

use crate::adopt::{self, Elector, Electorate};
use crate::bits::Bits;
use crate::charter::{self, CHARTER, Seat, Text};
use crate::event::{self, Body, CharterBlock, Event, Evidence, Report, Share, Target, Verdict};
use crate::flow::Graph;
use crate::genesis::{Genesis, seat_id};
use crate::id::{Digest, EVENT};
use crate::judge::{Closure, Judgment, Offered, Tri, Version, union};
use crate::key::PublicKey;
use crate::manifest::Manifest;
use crate::rule::{Obligation, Rule, SET_ASIDE, WAIVE};
use crate::scope::{self, Cap, Need, Range, Region};
use crate::verified::{Record as Kept, Secret, Verified};
use crate::view::{Chain, Final, Kind, Mode, View};
use crate::waiting::{
    Bounds, COPY_CHARGE, Drained, Entry, Offered as Offer, Pool, REFERENCE_CHARGE, Unkept, Waiting,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A path from a seat may hold this many shares.
pub const MAX_PATH: usize = 16;

/// The kernel versions this kernel implements (verdicts §2, P323): 1; 2, which carries rules forward; and
/// 3, which adds a share's obligations. It holds under any other.
pub const IMPLEMENTED: [u64; 3] = [1, 2, 3];

/// The first version under which a share's obligations bind, and the least a genesis lists for a share to
/// carry them (P281, P289).
pub const SHARE_OBLIGATIONS: u64 = 3;

/// Why bytes weren't admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// These aren't known here. With them, it may be an event.
    Missing(Vec<Digest>),
    /// It isn't an event, and nothing that comes later can make it one.
    NotAnEvent(Why),
    /// A charter block whose validity needs a judgment under this kernel version, which this kernel
    /// doesn't implement. A kernel that does may admit it (verdicts §2).
    Held(u64),
}

/// Why bytes can never be an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The bytes aren't the one encoding of an event.
    Bytes,
    /// It is in another ledger.
    Ledger,
    /// What it is done under isn't a grant.
    Grant,
    /// Its chain is broken: a gap, a wrong start, or another grant's chain.
    Chain,
    /// The grant's key didn't sign it.
    Signature,
    /// It reaches two lines of charter blocks.
    Lines,
    /// It is the first under a seat, and doesn't reach the block that made the seat.
    Seat,
    /// A revocation names an event that isn't on the chain it names it for.
    Honor,
    /// A charter block that isn't valid.
    Charter,
    /// A ruling, obligation or vouch names the wrong kind of thing: a ruling's proposal isn't one, a
    /// set-aside's target is neither evidence nor an ordinary ruling, or a vouch's seat isn't a seat on
    /// its line.
    Target,
    /// Evidence names a version that can't be made, or a slice whose root isn't that version's.
    Version,
}

/// A grant: a seat, or a share.
#[derive(Clone, Debug)]
pub(crate) struct Grant {
    pub(crate) key: PublicKey,
    pub(crate) caps: Vec<Cap>,
    pub(crate) may_share: bool,
    pub(crate) max_events: Option<u64>,
    pub(crate) at_blocks: Vec<(Vec<u8>, u64)>,
    /// The seat and then each share down to this one.
    pub(crate) path: Vec<Digest>,
    /// Whether every grant on the path was made within the one above it.
    pub(crate) sound: bool,
    /// Where the seat was made: the charter block, or none for genesis.
    pub(crate) made: Option<usize>,
    /// The seat's name.
    pub(crate) seat_name: Vec<u8>,
}

impl Grant {
    /// Whether it may make shares: it may share, has no `max-events` ending, and is fewer than 16 shares
    /// from its seat (formats §4).
    pub(crate) fn shares_further(&self) -> bool {
        self.may_share && self.max_events.is_none() && self.path.len() <= MAX_PATH
    }

    pub(crate) fn within(&self, seq: u64) -> bool {
        self.sound && self.max_events.is_none_or(|max| seq < max)
    }

    pub(crate) fn has(&self, needs: &[Need]) -> bool {
        needs.iter().all(|n| self.may(&n.action, &n.region))
    }

    /// Whether one capability holds an action on a region.
    pub(crate) fn may(&self, action: &[u8], region: &Region) -> bool {
        self.caps.iter().any(|cap| cap.holds(action, region))
    }

    /// Whether some capability holds an action on some names of a commons. The rest of an act whose
    /// region is the obligation's is checked when it is counted.
    pub(crate) fn may_somewhere(&self, action: &[u8], commons: &[u8]) -> bool {
        self.caps.iter().any(|cap| {
            cap.actions.contains(action) && cap.commons.as_ref().is_none_or(|c| c == commons)
        })
    }

    /// Whether some share on its path, or it, ends by block.
    pub(crate) fn ends_by_block(&self, ledger: &Ledger) -> bool {
        self.path.iter().any(|id| {
            ledger
                .grants
                .get(id)
                .is_some_and(|g| !g.at_blocks.is_empty())
        })
    }
}

/// An event with what is fixed about it when it is admitted.
#[derive(Clone, Debug)]
pub(crate) struct Record {
    pub(crate) event: Event,
    /// Its bytes as they came, with the signature it was found with: what a proof carries (proofs §7).
    pub(crate) wire: Vec<u8>,
    /// Whether its grant, as granted, covers it.
    pub(crate) covered: bool,
    pub(crate) refs: Vec<usize>,
    pub(crate) prev: Option<usize>,
    /// The last charter block in its reach.
    pub(crate) line: usize,
}

/// A charter block, or genesis, with what it means.
#[derive(Clone, Debug)]
pub(crate) struct Charter {
    /// Its event, or none for genesis.
    pub(crate) at: Option<usize>,
    pub(crate) up: Option<usize>,
    pub(crate) height: usize,
    pub(crate) text: Text,
    /// Live seats, by name.
    pub(crate) live: BTreeMap<Vec<u8>, Digest>,
    /// Seats it ended.
    pub(crate) ends: BTreeSet<Digest>,
    /// Its `ended/` entries.
    pub(crate) named: Vec<charter::Ended>,
    /// Whether it changed an entry, or is genesis: the charter's last change, if last on the line.
    pub(crate) changes: bool,
    pub(crate) pins: BTreeMap<Vec<u8>, Digest>,
    /// For each commons it pins, the blocks from genesis to the pin: `back` of the pin, from the bottom.
    pub(crate) chains: BTreeMap<Vec<u8>, Arc<Vec<Digest>>>,
    pub(crate) reach: Bits,
    /// What was closing or full in its own reach.
    pub(crate) closing: Bits,
    /// The first reports of blocks it first pinned, as they stood in its reach.
    pub(crate) reports: BTreeMap<Digest, Vec<usize>>,
    /// For blocks it first pinned, the first reports it judged again (verdicts §6).
    pub(crate) rejudged: BTreeMap<Digest, Vec<(usize, Rejudged)>>,
    /// Under version 2, for blocks it first pinned, the first reports it judged again in their own reach
    /// with the blocks below read as final, where one reads otherwise there (P265).
    pub(crate) finals: BTreeMap<Digest, Vec<(usize, Rejudged)>>,
    /// For each commons and height it first pinned, the reports that end shares there.
    pub(crate) ticks: BTreeMap<(Vec<u8>, u64), Vec<usize>>,
    /// Each seat it began a voice with, and that voice's sponsors.
    pub(crate) sponsors: BTreeMap<Digest, BTreeSet<Digest>>,
    /// The judgment its proposal was carried out with.
    pub(crate) judgment: Option<Judgment>,
    /// That judgment's closure, set beside the bare pass and the half one: everything that decides
    /// whether it is a charter block (judging §4, P152).
    pub(crate) closures: [Closure; 2],
    /// The closure of every charter block on the line up to it, in force bare or not: the one before
    /// it's and its own (P142, P152).
    pub(crate) line_closure: Closure,
    /// The graph in its own reach, itself left out, under the charter before it.
    pub(crate) before: Graph,
    /// Each seat it set where one was live, and the voice it continues.
    pub(crate) rotations: BTreeMap<Digest, Digest>,
    /// Whether it is in force: always, with rulings; bare, as the bare charter line reads it (judging §4).
    pub(crate) in_force: bool,
    /// Bare, where the line differs: for blocks it first pinned, the first reports it judged again bare,
    /// each open bare there, or none where held.
    pub(crate) opens: BTreeMap<Digest, Vec<(usize, Option<Tri>)>>,
    /// Bare, where the line differs, under version 2: for blocks it first pinned, the first reports it
    /// judged again bare with the blocks below read as final, each open bare there (P265).
    pub(crate) final_opens: BTreeMap<Digest, Vec<(usize, Tri)>>,
}

/// A block on a commons other than the charter.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    pub(crate) commons: Vec<u8>,
    pub(crate) height: u64,
    pub(crate) prev: Digest,
    pub(crate) manifest: Manifest,
    /// How many blocks are below it: `back` of it holds one more than this.
    pub(crate) depth: usize,
}

/// A report that is valid in its own reach.
#[derive(Clone, Debug)]
pub(crate) struct Valid {
    pub(crate) block: Digest,
    pub(crate) matched: bool,
    /// Matched with rulings inert, the line as it is, and bare: it names a proposal of its commons for
    /// exactly its change, open in that pass in its own reach (judging §4). Where its line doesn't differ
    /// bare, the two are one.
    pub(crate) half_matched: bool,
    pub(crate) bare_matched: Tri,
    pub(crate) named: bool,
    /// For a report naming a proposal, the judgment it made of it, its maker apart: for one with
    /// exactly its change, what it landed it with.
    pub(crate) judgment: Option<Judgment>,
    /// That judgment's closure, set beside the bare pass and the half one (judging §4, P152).
    pub(crate) closures: [Closure; 2],
    /// It names a proposal, and the version in force in its reach is one this kernel lacks.
    pub(crate) held: bool,
}

/// A charter block as the bare charter line reads it (judging §4).
#[derive(Clone, Debug)]
pub(crate) enum Twin {
    /// Itself: it and every block before it are in force bare, as they are.
    Same,
    /// Read otherwise: in force bare with the line before it read bare, or a checkpoint at its place.
    Read(Box<Charter>),
    /// Unknown: its bare decision, or one before it, rests on what a charter ruling changed, so the bare
    /// line is unknown from here.
    Unknown,
}

/// A report as the bare line finds it, where its own line differs bare: valid bare and matched bare as
/// admission would find it there (judging §4).
#[derive(Clone, Debug)]
pub(crate) struct BareValid {
    pub(crate) block: Digest,
    pub(crate) matched: Tri,
    pub(crate) named: bool,
    pub(crate) held: bool,
}

/// A first report judged again at its block's first pin.
#[derive(Clone, Debug)]
pub(crate) enum Rejudged {
    /// Under a version this kernel lacks.
    Held,
    /// As if its maker had synced with the charter line up to the pin; and, where that line differs
    /// bare, judged so again against the line as it is with rulings inert, for marks. With the closure
    /// of each, made in the pin's own view of the chains it settles (P152); the half one's is the
    /// first's where there is none.
    Judged(Box<Judgment>, Option<Box<Judgment>>, [Closure; 2]),
}

/// What is done with each first report a pin judges again: the charter block its synced set ends at, and
/// the view it is judged in and its place there, or none where held.
pub(crate) type Again<'f> = dyn FnMut(usize, usize, Option<(&View, crate::view::Place)>) + 'f;

/// What a verdict says, judged once it is an event (verdicts §2).
#[derive(Clone, Debug, Default)]
pub(crate) struct Truth {
    /// Whether it is true; `None` under a version this kernel lacks.
    pub(crate) truth: Option<bool>,
    /// Whether it is true but for its result: its block, rule and version those of its own reach, so
    /// that only what it signed of the outcome can make it false (verdicts §4, P137).
    pub(crate) but_result: bool,
    /// The same on the bare line in its own reach: its rule and version those of the bare charter
    /// there, and its block the bare line's last change there, or on the bare chain there; unknown
    /// where the bare line there is. One false with rulings by its block, rule or version is known not
    /// to count bare only where this is false too (verdicts §4, P141).
    pub(crate) bare_but_result: Tri,
    /// Whether its judged decision was open with rulings in its own reach, where it names a block
    /// judged there.
    pub(crate) open: bool,
    /// Whether the judged decision was open bare in its own reach, which nobody signs: unknown onto a
    /// block that isn't on the bare chain there.
    pub(crate) bare: Tri,
    /// Whether it was open with rulings inert and the line as it is in its own reach: what marks are
    /// found against (verdicts §4). Known; where the line doesn't differ bare there, `bare`.
    pub(crate) half: Tri,
    /// For a proposal on another commons than the charter, whether the block it names is on the bare
    /// chain in its own reach: genesis always is (verdicts §4).
    pub(crate) on_bare_chain: bool,
    /// The closure of its judged decision in its own reach, every mark it gives whatever reads it: that
    /// judgment's, set beside the bare pass, and the half one's. A judgment takes those of the same
    /// kind, and set beside the bare pass the half one's too (verdicts §4, A268, P142, P152). Empty
    /// where it names no block judged there.
    pub(crate) marks: [Closure; 2],
}

/// Every event held, and nothing that isn't one. Events are admitted only after all they refer to, so any
/// reach is complete.
#[derive(Clone, Debug)]
pub struct Ledger {
    genesis: Genesis,
    pub(crate) records: Vec<Record>,
    index: BTreeMap<Digest, usize>,
    pub(crate) grants: BTreeMap<Digest, Grant>,
    pub(crate) charters: Vec<Charter>,
    /// Charter blocks by the seats they end or name in `ended/`: for each seat, exactly the charters whose
    /// `ends` or `named` hold it, rising.
    pub(crate) ending: BTreeMap<Digest, Vec<usize>>,
    /// Charter blocks by the blocks they first pinned: for each block, exactly the charters whose
    /// `reports` hold it, rising.
    pub(crate) first_pins: BTreeMap<Digest, Vec<usize>>,
    charter_of: BTreeMap<usize, usize>,
    pub(crate) blocks: BTreeMap<Digest, Block>,
    /// Blocks, by the block before: for each, exactly the blocks in `blocks` whose `prev` it is, in the
    /// order they came.
    pub(crate) children: BTreeMap<Digest, Vec<Digest>>,
    /// Blocks, by their change: exactly those in `blocks`.
    pub(crate) changes: BTreeMap<Vec<event::Change>, Vec<Digest>>,
    /// Blocks, by commons and then height: exactly those in `blocks`.
    pub(crate) heights: BTreeMap<Vec<u8>, BTreeMap<u64, Vec<Digest>>>,
    pub(crate) valid: BTreeMap<usize, Valid>,
    /// Valid reports, by their block: for each block, exactly the positions in `valid` that are for it,
    /// rising.
    pub(crate) reports: BTreeMap<Digest, Vec<usize>>,
    /// Events by the event that names them, the other way round.
    pub(crate) cited_by: Vec<Vec<usize>>,
    pub(crate) under: BTreeMap<Digest, Vec<usize>>,
    /// Events by their grant and place in its chain: every event, rising.
    pub(crate) places: BTreeMap<(Digest, u64), Vec<usize>>,
    /// For each grant, exactly the places in its chain that hold two events or more.
    pub(crate) forks: BTreeMap<Digest, BTreeSet<u64>>,
    pub(crate) revokes: BTreeMap<Digest, Vec<usize>>,
    /// The voice each rotated seat continues.
    pub(crate) voices: BTreeMap<Digest, Digest>,
    /// The version each piece of evidence was made on.
    pub(crate) versions: BTreeMap<usize, Version>,
    /// Events that carry a definition, by its id: proposals, shares and obligation events.
    pub(crate) definitions: BTreeMap<Digest, Vec<usize>>,
    /// Evidence, by the obligation it is offered toward.
    pub(crate) evidence: BTreeMap<Digest, Offered>,
    pub(crate) obligation_events: Vec<usize>,
    /// Proposals whose own list has a standing obligation.
    pub(crate) standing: Vec<usize>,
    pub(crate) vouches: Vec<usize>,
    pub(crate) asides: Vec<usize>,
    /// Every kernel version the ledger may name, from genesis.
    pub(crate) kernels: Vec<u64>,
    /// The versions this kernel judges under, or `None` for every one.
    implements: Option<BTreeSet<u64>>,
    /// Every version judged under this one's rules, as a model that knows one set of rules judges them.
    every: Option<u64>,
    /// Each verdict's truth.
    pub(crate) truths: BTreeMap<usize, Truth>,
    /// Verdicts, by the proposal they judge.
    pub(crate) verdicts: BTreeMap<usize, Vec<usize>>,
    /// Each charter block as the bare charter line reads it, where the line differs bare there: none where
    /// it and every block before it are in force bare (judging §4).
    pub(crate) bare_charters: Vec<Twin>,
    /// Reports whose own line differs bare, as the bare line finds them: none where not valid bare.
    pub(crate) bare_valid: BTreeMap<usize, Option<BareValid>>,
    /// Reports valid bare, by their block, rising.
    pub(crate) bare_reports: BTreeMap<Digest, Vec<usize>>,
    /// Evidence whose own line differs bare: the commons other than the charter whose block, not
    /// genesis, its `at` names isn't one bare in its own reach (judging §4).
    pub(crate) unbare: BTreeMap<usize, BTreeSet<Vec<u8>>>,
    /// Copies that wait for what they refer to (§3, Waiting). Nothing in it is an event, or changes what is.
    pool: Pool,
    /// For each event, by position, whether it was admitted on a record, its signature unchecked: of those
    /// the ledger gives no check, since their admission trusted the record's secret (§3, Kept checks). Last,
    /// with what waits, since it changes no answer.
    on_record: Vec<bool>,
}

/// A grant as the kernel reads it: a seat, or a share (§4, §9 Reading grants).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Granted {
    /// The key that signs under it.
    pub key: PublicKey,
    /// What it may do, as granted.
    pub caps: Vec<Cap>,
    /// Whether it may make shares.
    pub may_share: bool,
    /// A share's `max-events` ending.
    pub max_events: Option<u64>,
    /// A share's block endings: a commons and a height.
    pub at_blocks: Vec<(Vec<u8>, u64)>,
    /// The seat it is or is under.
    pub seat: Digest,
    /// That seat's name.
    pub seat_name: Vec<u8>,
    /// The seat, then each share down to this one.
    pub path: Vec<Digest>,
    /// Whether each share on the path lies within the grant above it.
    pub sound: bool,
    /// The obligations of every share on the path, rising by id, each once: what a proposal made under it
    /// carries where they touch its change, under kernel version 3 (§4, judging §2).
    pub obligations: Vec<Obligation>,
}

impl Ledger {
    /// An empty ledger, for this kernel, which implements versions 1, 2 and 3: version 1's rules, version
    /// 2's, which carry rules forward (decisions P250 to P274), and version 3's, which add a share's
    /// obligations (P281 to P289). Under any other version genesis lists it holds, as a kernel that lacks
    /// it does (verdicts §2, P323).
    pub fn new(genesis: Genesis) -> Self {
        Self::make(genesis, None)
    }

    /// An empty ledger, for a kernel that implements only some versions. Under the others it holds what
    /// needs a judgment, judges no decision, and leaves a verdict's truth unknown (verdicts §2).
    pub fn implementing(genesis: Genesis, versions: &[u64]) -> Self {
        Self::make(genesis, Some(versions.iter().copied().collect()))
    }

    /// An empty ledger that judges under every version genesis lists, or those given, each by one
    /// version's rules: what a model that knows one set of rules judges, against which the kernel is
    /// checked. Never a ledger in use.
    pub fn judging_every_as(genesis: Genesis, versions: Option<&[u64]>, rules: u64) -> Self {
        let mut ledger = Self::make(genesis, versions.map(|v| v.iter().copied().collect()));
        ledger.every = Some(rules);
        ledger
    }

    /// The rules a version is judged under: its own, or those every version is judged under.
    pub(crate) fn rules_of(&self, version: u64) -> u64 {
        self.every.unwrap_or(version)
    }

    /// Whether a judgment on a charter line, or bare on the bare line, is made under version 2's rules,
    /// which carry rules forward: the version in force there is read where it judges, never carried (P252,
    /// P276).
    pub(crate) fn carries(&self, charter: usize, bare: bool) -> bool {
        self.rules_of(self.version_as(charter, bare)) >= 2
    }

    /// Whether a block's first pin judges its first reports under version 2's rules: those of the version
    /// in force before the pin, as a charter block is judged (A119, P277).
    pub(crate) fn pins_carrying(&self, pin: usize, bare: bool) -> bool {
        let before = self.charter(pin).and_then(|c| c.up).unwrap_or(0);
        self.carries(before, bare)
    }

    /// Whether a pin is judged under a version this kernel lacks, the version in force before it. It still
    /// makes, as version 2's pins do, each judgment it can, each under the version of its own set (P277),
    /// and a block they find closed is unmatched, since a pin only closes; but that version's pins may judge
    /// more, so a block they leave matched is held there (verdicts §2, P350).
    pub(crate) fn pin_lacks(&self, pin: usize, bare: bool) -> bool {
        let before = self.charter(pin).and_then(|c| c.up).unwrap_or(0);
        !self.judges_under_as(before, bare)
    }

    fn make(genesis: Genesis, implements: Option<BTreeSet<u64>>) -> Self {
        let mut ledger = Ledger {
            records: Vec::new(),
            index: BTreeMap::new(),
            grants: BTreeMap::new(),
            charters: Vec::new(),
            ending: BTreeMap::new(),
            first_pins: BTreeMap::new(),
            charter_of: BTreeMap::new(),
            blocks: BTreeMap::new(),
            children: BTreeMap::new(),
            heights: BTreeMap::new(),
            changes: BTreeMap::new(),
            valid: BTreeMap::new(),
            reports: BTreeMap::new(),
            cited_by: Vec::new(),
            under: BTreeMap::new(),
            places: BTreeMap::new(),
            forks: BTreeMap::new(),
            revokes: BTreeMap::new(),
            voices: BTreeMap::new(),
            versions: BTreeMap::new(),
            definitions: BTreeMap::new(),
            evidence: BTreeMap::new(),
            obligation_events: Vec::new(),
            standing: Vec::new(),
            vouches: Vec::new(),
            asides: Vec::new(),
            kernels: genesis.versions.clone(),
            implements,
            every: None,
            truths: BTreeMap::new(),
            verdicts: BTreeMap::new(),
            bare_charters: vec![Twin::Same],
            bare_valid: BTreeMap::new(),
            bare_reports: BTreeMap::new(),
            unbare: BTreeMap::new(),
            pool: Pool::new(Bounds::default()),
            on_record: Vec::new(),
            genesis: genesis.clone(),
        };
        let mut first = Charter {
            at: None,
            up: None,
            height: 0,
            text: genesis.text.clone(),
            live: BTreeMap::new(),
            ends: BTreeSet::new(),
            named: Vec::new(),
            changes: true,
            pins: genesis
                .text
                .commons
                .iter()
                .map(|c| (c.clone(), genesis.id))
                .collect(),
            chains: genesis
                .text
                .commons
                .iter()
                .map(|c| (c.clone(), Arc::new(vec![genesis.id])))
                .collect(),
            reach: Bits::default(),
            closing: Bits::default(),
            reports: BTreeMap::new(),
            rejudged: BTreeMap::new(),
            finals: BTreeMap::new(),
            ticks: BTreeMap::new(),
            sponsors: BTreeMap::new(),
            judgment: None,
            closures: Default::default(),
            line_closure: Closure::default(),
            before: Graph::default(),
            rotations: BTreeMap::new(),
            in_force: true,
            opens: BTreeMap::new(),
            final_opens: BTreeMap::new(),
        };
        for (name, seat) in &genesis.text.seats {
            let id = seat_id(&genesis.id, name);
            first.live.insert(name.clone(), id);
            ledger.grants.insert(id, seat_grant(seat, id, None, name));
        }
        ledger.charters.push(first);
        ledger
    }

    /// The genesis it starts from.
    pub fn genesis(&self) -> &Genesis {
        &self.genesis
    }

    /// The event with an id.
    pub fn event(&self, id: &Digest) -> Option<&Event> {
        self.position(id)
            .and_then(|at| self.records.get(at))
            .map(|r| &r.event)
    }

    /// How many events it holds.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub(crate) fn position(&self, id: &Digest) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub(crate) fn record(&self, at: usize) -> Option<&Record> {
        self.records.get(at)
    }

    /// Whether a report names a proposal of another commons: it is unmatched and judged nowhere, in its
    /// own reach or at its pin, so it adds no marks and is never held; it still names a proposal, so its
    /// block isn't `uncertified` (verdicts §6).
    pub(crate) fn names_other(&self, report: &Report) -> bool {
        let named = report.proposal.and_then(|p| self.event(&p));
        matches!(named.map(|e| &e.body), Some(Body::Proposal(p)) if p.commons != report.commons)
    }

    pub(crate) fn charter(&self, at: usize) -> Option<&Charter> {
        self.charters.get(at)
    }

    /// Whether this kernel may lack a version: it implements only some, or genesis lists one past those
    /// this kernel knows. A model's set of rules lacks none.
    pub(crate) fn lacks_some(&self) -> bool {
        self.implements.is_some()
            || self.every.is_none() && self.kernels.iter().any(|v| !IMPLEMENTED.contains(v))
    }

    /// Whether this kernel lacks a version: one it doesn't judge under. Without a set given, every version
    /// but those it implements, unless it judges every version under one set of rules, as a model does.
    pub(crate) fn lacks(&self, version: u64) -> bool {
        match (&self.implements, self.every) {
            (Some(v), _) => !v.contains(&version),
            (None, Some(_)) => false,
            (None, None) => !IMPLEMENTED.contains(&version),
        }
    }

    /// Whether a judgment on a charter line, or bare on the bare line, reads a share's obligations: under
    /// version 3's rules (P281, P288). The version is read where it judges, never carried.
    pub(crate) fn binds_shares(&self, charter: usize, bare: bool) -> bool {
        self.rules_of(self.version_as(charter, bare)) >= SHARE_OBLIGATIONS
    }

    /// The version in force under a charter: its `kernel` entry, or genesis's first.
    pub(crate) fn version(&self, charter: usize) -> u64 {
        self.version_as(charter, false)
    }

    /// The version in force under a charter, or bare the version in force bare (verdicts §2).
    pub(crate) fn version_as(&self, charter: usize, bare: bool) -> u64 {
        let c = if bare {
            self.bare_charter(charter)
        } else {
            self.charter(charter)
        };
        let entry = c.and_then(|c| c.text.kernel);
        entry.or(self.kernels.first().copied()).unwrap_or(0)
    }

    /// A charter block as the bare charter line reads it.
    pub(crate) fn bare_charter(&self, at: usize) -> Option<&Charter> {
        match self.bare_charters.get(at) {
            Some(Twin::Read(twin)) => Some(twin),
            Some(Twin::Unknown) => None,
            _ => self.charter(at),
        }
    }

    /// A charter block's twin, where it is read otherwise bare.
    pub(crate) fn twin(&self, at: usize) -> Option<&Charter> {
        match self.bare_charters.get(at) {
            Some(Twin::Read(twin)) => Some(twin),
            _ => None,
        }
    }

    /// Whether the bare charter line is unknown at a charter block.
    pub(crate) fn unknown(&self, at: usize) -> bool {
        matches!(self.bare_charters.get(at), Some(Twin::Unknown))
    }

    /// Whether a charter block is in force bare: true, false, or unknown where the line is.
    pub(crate) fn in_force(&self, at: usize) -> Tri {
        match self.bare_charters.get(at) {
            Some(Twin::Read(twin)) => Tri::known(twin.in_force),
            Some(Twin::Unknown) => Tri::Unknown,
            _ => Tri::True,
        }
    }

    /// Whether the bare charter line differs at a charter block: it, or one before it, isn't in force
    /// bare, or doesn't mean there what it means with rulings.
    pub(crate) fn differs(&self, at: usize) -> bool {
        !matches!(self.bare_charters.get(at), Some(Twin::Same) | None)
    }

    /// Bare, whether a seat doesn't exist: one a charter block that isn't in force bare set, so that every
    /// event under it, or under a share of it, counts for nothing bare (judging §4).
    pub(crate) fn phantom(&self, seat: &Digest) -> bool {
        let made = self.grants.get(seat).and_then(|g| g.made);
        // A seat an unknown block set is never in a reach a bare view reads.
        made.is_some_and(|m| self.twin(m).is_some_and(|t| !t.changes))
    }

    /// Whether this kernel judges under the version in force under a charter.
    pub(crate) fn judges_under(&self, charter: usize) -> bool {
        self.judges_under_as(charter, false)
    }

    /// The same, or bare under the version in force bare.
    pub(crate) fn judges_under_as(&self, charter: usize, bare: bool) -> bool {
        !self.lacks(self.version_as(charter, bare))
    }

    /// The charter block, or genesis, that last changed an entry on the line ending at one.
    pub(crate) fn last_change(&self, at: usize) -> usize {
        self.last_change_as(at, false)
    }

    /// The same, or bare on the bare charter line.
    pub(crate) fn last_change_as(&self, mut at: usize, bare: bool) -> usize {
        let charter = |at| {
            if bare {
                self.bare_charter(at)
            } else {
                self.charter(at)
            }
        };
        while let Some(c) = charter(at) {
            match c.up {
                Some(up) if !c.changes => at = up,
                _ => break,
            }
        }
        at
    }

    /// A verdict's truth, fixed once it is an event: `None` if it isn't a verdict here, and `Some(None)`
    /// if this kernel lacks the version it was judged under.
    pub fn truth(&self, id: &Digest) -> Option<Option<bool>> {
        self.truths.get(&self.position(id)?).map(|t| t.truth)
    }

    /// A report valid in its own reach: its block, whether it is matched there, and whether it is held
    /// for a version this kernel lacks. `None` if it isn't one.
    pub fn report_of(&self, id: &Digest) -> Option<(Digest, bool, bool)> {
        let valid = self.valid.get(&self.position(id)?)?;
        Some((valid.block, valid.matched, valid.held))
    }

    /// The charter blocks from genesis to this one.
    pub(crate) fn path(&self, mut at: usize) -> Vec<usize> {
        let mut out = vec![at];
        while let Some(up) = self.charter(at).and_then(|c| c.up) {
            out.push(up);
            at = up;
        }
        out.reverse();
        out
    }

    /// Whether one charter block is the other or before it.
    pub(crate) fn below(&self, low: usize, high: usize) -> bool {
        let height = |at| self.charter(at).map_or(0, |c| c.height);
        let mut at = high;
        while height(at) > height(low) {
            match self.charter(at).and_then(|c| c.up) {
                Some(up) => at = up,
                None => return false,
            }
        }
        at == low
    }

    /// Checks 1 to 6 of §3 (Trying bytes): the event and its references, once nothing held refuses it and
    /// every reference is held.
    /// A check given ([`Verified`]) stands in for checking the signature where it is of these bytes and the
    /// grant's key; it changes no answer. With the event, whether a record stood for its signature.
    fn early(
        &self,
        wire: &[u8],
        verified: Option<&Verified>,
    ) -> Result<(Event, BTreeSet<Digest>, bool), Refused> {
        let never = |why| Err(Refused::NotAnEvent(why));
        let Some((bytes, signature)) = Event::open(wire) else {
            return never(Why::Bytes);
        };
        let Some(event) = Event::read(&bytes) else {
            return never(Why::Bytes);
        };
        // A share's obligations read only on a ledger whose genesis lists version 3 or more (§4, P289).
        if matches!(&event.body, Body::Share(share) if !share.obligations.is_empty())
            && !self.kernels.iter().any(|v| *v >= SHARE_OBLIGATIONS)
        {
            return never(Why::Bytes);
        }
        if event.ledger != self.genesis.id {
            return never(Why::Ledger);
        }
        let mut names = event.refs();
        // A charter verdict's `at` is a reference.
        if let Body::Verdict(verdict) = &event.body
            && matches!(self.event(&verdict.proposal).map(|e| &e.body), Some(Body::Proposal(p)) if p.commons == CHARTER)
        {
            names.insert(verdict.at);
        }
        // The ledger id is no reference where an `at`, a base or a charter block's `prev` names it. Anywhere
        // else it names no event, so it is missing.
        if !names_ledger_elsewhere(&event, &self.genesis.id) {
            names.remove(&self.genesis.id);
        }
        // Checks 3 to 5: as far as `under` and `prev` are held, before anything is called missing.
        let known = |id: &Digest| self.index.contains_key(id) || self.grants.contains_key(id);
        let grant = self.grants.get(&event.under);
        if grant.is_none() && self.index.contains_key(&event.under) {
            return never(Why::Grant);
        }
        if event.prev.is_none() != (event.seq == 0) {
            return never(Why::Chain);
        }
        let prev = event.prev.and_then(|id| self.position(&id));
        if event.prev.as_ref().is_some_and(known) && !self.follows(&event, prev) {
            return never(Why::Chain);
        }
        let stood =
            grant.and_then(|grant| verified.filter(|v| v.holds(&grant.key, &event.id, &signature)));
        let on_record = stood.is_some_and(Verified::is_record);
        if grant
            .is_some_and(|grant| stood.is_none() && !grant.key.verify(EVENT, &bytes, &signature))
        {
            return never(Why::Signature);
        }
        let missing: Vec<Digest> = names.iter().filter(|id| !known(id)).copied().collect();
        if !missing.is_empty() {
            return Err(Refused::Missing(missing));
        }
        Ok((event, names, on_record))
    }

    /// Checks 1 to 6 of §3 without admitting anything: complete, the id, once nothing so far refuses the bytes
    /// and every reference is held, which isn't to say they are an event, since checks 7 to 13 still run; or
    /// not an event, or missing, as trying would answer. For a caller that
    /// wants to know whether bytes are worth keeping before it keeps them.
    pub fn precheck(&self, wire: &[u8]) -> Result<Digest, Refused> {
        self.early(wire, None).map(|(event, ..)| event.id)
    }

    /// Admits an event from the wire. Admitting one twice changes nothing.
    ///
    /// Whether bytes are an event depends only on them and on what they refer to, never on what else is
    /// held or when they came. The checks run in §3's order (Trying bytes), so what the bytes, their grant
    /// and their `prev` show is said before anything is called missing, and the answer depends only on the
    /// bytes and which of their references are held. It keeps nothing that is missing: see [`Ledger::offer`].
    pub fn admit(&mut self, wire: &[u8]) -> Result<Digest, Refused> {
        self.admit_with(wire, None)
    }

    /// Admits as [`Ledger::admit`] does, taking a check of the signature made apart, or a keyed record of
    /// one, in place of checking it, where it is of these bytes and their grant's key; otherwise the signature
    /// is checked (§3, Kept checks). Every answer is the one `admit` gives, and so is the ledger after it.
    pub fn admit_verified(&mut self, wire: &[u8], verified: &Verified) -> Result<Digest, Refused> {
        self.admit_with(wire, Some(verified))
    }

    /// A check of the signature of an event admitted: its grant's key signed it, so the kernel found when
    /// it admitted it. A caller keeps it as a record ([`Verified::record`]) to admit the event again in
    /// another run without checking the signature. None for an event admitted on a record, whose signature
    /// the kernel never checked: that admission trusted the record's secret, and a check trusts nothing, so
    /// it would carry the secret's trust to another ledger or secret (§3, Kept checks). So a caller learns
    /// which records stood: an event admitted with one has a check here only where it didn't.
    pub fn verified(&self, id: &Digest) -> Option<Verified> {
        let at = self.position(id)?;
        if self.on_record.get(at).copied().unwrap_or(true) {
            return None;
        }
        let record = self.record(at)?;
        let key = self.grants.get(&record.event.under)?.key;
        let (_, signature) = Event::open(&record.wire)?;
        Some(Verified::checked(key, *id, signature))
    }

    /// A keyed record of the check of an event admitted, under a caller's secret: [`Ledger::verified`]'s,
    /// recorded; none where that is none.
    pub fn record_of(&self, id: &Digest, secret: &Secret) -> Option<Kept> {
        self.verified(id)?.record(secret)
    }

    fn admit_with(&mut self, wire: &[u8], verified: Option<&Verified>) -> Result<Digest, Refused> {
        let never = |why| Err(Refused::NotAnEvent(why));
        let (event, names, on_record) = self.early(wire, verified)?;
        let prev = event.prev.and_then(|id| self.position(&id));
        // `under` is a reference, so it is held: a grant, by check 3.
        let Some(grant) = self.grants.get(&event.under) else {
            return never(Why::Grant);
        };
        let id = event.id;
        if self.index.contains_key(&id) {
            return Ok(id);
        }
        let refs: Vec<usize> = names.iter().filter_map(|id| self.position(id)).collect();
        let Some(line) = self.line_of(
            refs.iter()
                .filter_map(|at| self.record(*at).map(|r| r.line)),
        ) else {
            return never(Why::Lines);
        };
        // An event reaches itself, so a charter block is on its reach's line only where its `prev` is the
        // line's last block: otherwise it and that block don't follow one another. Its `prev` is a reference,
        // so it is on the line, at or below its end. Where `prev` is neither genesis nor a charter block, the
        // block follows nothing, and two lines meet only if another block is in its reach.
        if let Body::Charter(block) = &event.body {
            let own = if block.prev == self.genesis.id {
                Some(0)
            } else {
                self.position(&block.prev)
                    .and_then(|at| self.charter_of.get(&at).copied())
            };
            if own.map_or(line != 0, |own| own != line) {
                return never(Why::Lines);
            }
        }
        if grant.made.is_some_and(|made| !self.below(made, line)) {
            return never(Why::Seat);
        }
        if let Body::Unshare(unshare) = &event.body {
            let on =
                |(grant, at): (&Digest, &Digest)| self.event(at).is_some_and(|e| e.under == *grant);
            if !unshare.honor.iter().all(on) {
                return never(Why::Honor);
            }
        }
        if !self.aims_right(&event, line) {
            return never(Why::Target);
        }
        let version = match &event.body {
            Body::Evidence(evidence) => match self.version_of(evidence) {
                Some(version) => Some(version),
                None => return never(Why::Version),
            },
            _ => None,
        };
        let covered = self.covers(grant, &event);
        let at = self.records.len();
        let shared = match &event.body {
            Body::Share(share) => Some(made_by_share(grant, id, share, covered)),
            _ => None,
        };
        self.records.push(Record {
            event,
            wire: wire.to_vec(),
            covered,
            refs,
            prev,
            line,
        });
        self.cited_by.push(Vec::new());
        let charter = match &self.records.get(at).map(|r| r.event.body.clone()) {
            Some(Body::Charter(block)) => match self.charter_block(at, block, line) {
                Ok(charter) => Some(charter),
                Err(held) => {
                    self.records.pop();
                    self.cited_by.pop();
                    return match held {
                        Some(version) => Err(Refused::Held(version)),
                        None => never(Why::Charter),
                    };
                }
            },
            _ => None,
        };
        self.index.insert(id, at);
        self.on_record.resize(at, false);
        self.on_record.push(on_record);
        for r in self
            .records
            .get(at)
            .map(|r| r.refs.clone())
            .unwrap_or_default()
        {
            if let Some(list) = self.cited_by.get_mut(r) {
                list.push(at);
            }
        }
        let Some(record) = self.records.get(at) else {
            return Ok(id);
        };
        self.under.entry(record.event.under).or_default().push(at);
        let place = (record.event.under, record.event.seq);
        let there = self.places.entry(place).or_default();
        there.push(at);
        if there.len() > 1 {
            self.forks.entry(place.0).or_default().insert(place.1);
        }
        match &record.event.body {
            Body::Proposal(proposal) => {
                for d in &proposal.obligations {
                    self.definitions.entry(d.id).or_default().push(at);
                }
                if proposal.obligations.iter().any(|d| d.standing) {
                    self.standing.push(at);
                }
            }
            Body::Obligation { obligation, .. } => {
                self.definitions.entry(obligation.id).or_default().push(at);
                self.obligation_events.push(at);
            }
            Body::Share(share) => {
                for d in &share.obligations {
                    self.definitions.entry(d.id).or_default().push(at);
                }
            }
            Body::Evidence(evidence) => {
                if let Some(own) = &version {
                    let offered = self.evidence.entry(evidence.obligation).or_default();
                    offered.add(at, evidence, own);
                    if self.differs(record.line) {
                        let unbare = self.unbare_of(at, evidence, &own.commons, record.line);
                        self.unbare.insert(at, unbare);
                    }
                }
            }
            Body::Vouch(_) => self.vouches.push(at),
            Body::Ruling {
                target: Target::Aside(_),
                ..
            } => self.asides.push(at),
            _ => {}
        }
        self.versions.extend(version.map(|v| (at, v)));
        if let Body::Unshare(unshare) = &record.event.body
            && record.covered
        {
            self.revokes.entry(unshare.share).or_default().push(at);
        }
        self.grants.extend(shared.map(|grant| (id, grant)));
        if let Some(charter) = charter {
            let index = self.charters.len();
            if let Some(r) = self.records.get_mut(at) {
                r.line = index;
            }
            for (name, seat) in charter_seats(self, &charter, at) {
                self.grants.insert(
                    seat_id(&id, &name),
                    seat_grant(&seat, seat_id(&id, &name), Some(index), &name),
                );
            }
            self.voices
                .extend(charter.rotations.iter().map(|(a, b)| (*a, *b)));
            self.charter_of.insert(at, index);
            let named = charter.named.iter().map(|e| e.seat);
            let ended: BTreeSet<Digest> = charter.ends.iter().copied().chain(named).collect();
            for seat in ended {
                self.ending.entry(seat).or_default().push(index);
            }
            self.charters.push(charter);
            self.settle_charter(index);
            self.make_twin(index);
            self.settle_pins(index);
        }
        match self.records.get(at).map(|r| r.event.body.clone()) {
            Some(Body::Block(report)) => self.report(at, &report),
            Some(Body::Verdict(verdict)) => self.verdict(at, &verdict),
            _ => {}
        }
        self.wake(at);
        Ok(id)
    }

    /// Offers bytes (§3, Waiting): tries them, and keeps a copy that is missing something, for an account
    /// the caller names and with a stamp the kernel never reads. It doesn't drain.
    pub fn offer(&mut self, wire: &[u8], account: &[u8], stamp: u64) -> Offer {
        self.offer_with(wire, account, stamp, None)
    }

    /// Offers as [`Ledger::offer`] does, with a check of the signature as [`Ledger::admit_verified`] takes
    /// one. A copy that waits keeps it, so the drain that tries it takes it too; the same bytes waiting
    /// already take it if they have none. Every answer, and what waits, is what `offer` gives.
    pub fn offer_verified(
        &mut self,
        wire: &[u8],
        account: &[u8],
        stamp: u64,
        verified: &Verified,
    ) -> Offer {
        self.offer_with(wire, account, stamp, Some(verified))
    }

    fn offer_with(
        &mut self,
        wire: &[u8],
        account: &[u8],
        stamp: u64,
        verified: Option<&Verified>,
    ) -> Offer {
        let opened = Event::open(wire);
        let event = opened.as_ref().and_then(|(body, _)| Event::read(body));
        let same = match (&opened, &event) {
            (Some((_, signature)), Some(event)) => self.pool.same(&event.id, signature),
            _ => None,
        };
        let answer = self.admit_with(wire, verified);
        let (Err(Refused::Missing(list)), Some((_, signature)), Some(event)) =
            (&answer, opened, event)
        else {
            if let Some(a) = same {
                self.pool.take(a);
            }
            return match answer {
                Ok(id) => Offer::Admitted(id),
                Err(refused) => Offer::Refused(refused),
            };
        };
        let list = list.clone();
        let signed = self.grants.contains_key(&event.under);
        if let Some(mut entry) = same.and_then(|a| self.pool.take(a)) {
            if entry.verified.is_none() {
                entry.verified = verified.cloned().map(Box::new);
            }
            self.pool.again(entry, list.clone(), signed);
            return Offer::Waiting(list);
        }
        if list.contains(&self.genesis.id) {
            return Offer::Unkept(Unkept::Ledger, list);
        }
        let charge = list
            .len()
            .saturating_mul(REFERENCE_CHARGE)
            .saturating_add(COPY_CHARGE)
            .saturating_add(wire.len())
            .saturating_add(account.len());
        if let Some(bound) = self.pool.full(&event.id, account, charge) {
            return Offer::Unkept(bound, list);
        }
        let mut triggers: Vec<Digest> = vec![event.under];
        triggers.extend(event.prev);
        if let Body::Verdict(verdict) = &event.body {
            triggers.push(verdict.proposal);
        }
        let copy = Waiting {
            id: event.id,
            wire: wire.to_vec(),
            account: account.to_vec(),
            stamp,
            arrival: 0,
            list: list.iter().copied().collect(),
            signed,
            charge,
        };
        self.pool.put(Entry {
            copy,
            signature,
            triggers,
            verified: verified.cloned().map(Box::new),
        });
        Offer::Waiting(list)
    }

    /// Admits what waits and can be, and refuses what now can be (§3, Waiting). A reference held since a
    /// list named it leaves every list; a copy whose `under`, `prev` or verdict's proposal is held now, or
    /// whose list is empty, may answer otherwise, and of those the one of lowest arrival is tried, again and
    /// again. Each copy is tried at most a few times in all, so a drain costs about what its copies'
    /// references and the events it admits add up to.
    pub fn drain(&mut self) -> Drained {
        let mut out = Drained::default();
        let mut ready: BTreeSet<u64> = BTreeSet::new();
        loop {
            while let Some(held) = self.pool.woken.pop_first() {
                ready.extend(self.pool.held(&held));
            }
            let Some(arrival) = ready.pop_first() else {
                break;
            };
            let Some(entry) = self.pool.take(arrival) else {
                continue;
            };
            let was = self.index.contains_key(&entry.copy.id);
            match self.admit_with(&entry.copy.wire, entry.verified.as_deref()) {
                Ok(id) => {
                    if !was {
                        out.admitted.push(id);
                    }
                }
                Err(Refused::Missing(list)) => {
                    let signed = entry
                        .triggers
                        .first()
                        .is_some_and(|g| self.grants.contains_key(g));
                    self.pool.again(entry, list, signed);
                }
                Err(refused) => out.refused.push((entry.copy, refused)),
            }
        }
        out
    }

    /// Marks what admitting the event at a place made held, where some list waits for it: it, and the
    /// seats a charter block set.
    fn wake(&mut self, at: usize) {
        let Some(record) = self.record(at) else {
            return;
        };
        let id = record.event.id;
        let mut held = vec![id];
        if let Some(charter) = self.charter_of.get(&at).and_then(|c| self.charter(*c)) {
            held.extend(
                charter_seats(self, charter, at)
                    .into_iter()
                    .map(|(name, _)| seat_id(&id, &name)),
            );
        }
        for d in held {
            if self.pool.listed(&d) {
                self.pool.woken.insert(d);
            }
        }
    }

    /// Takes out every copy that waits for which `keep` is false, and gives them back, by arrival.
    pub fn release(&mut self, mut keep: impl FnMut(&Waiting) -> bool) -> Vec<Waiting> {
        let out: Vec<u64> = self
            .pool
            .arrivals()
            .into_iter()
            .filter(|a| self.pool.get(*a).is_some_and(|w| !keep(w)))
            .collect();
        out.into_iter()
            .filter_map(|a| self.pool.take(a).map(|e| e.copy))
            .collect()
    }

    /// Moves every copy that waits in another ledger of the same genesis here, in its arrival order, with
    /// its account, stamp, charge and list, checking no bound: for a caller that rebuilt its ledger (§3,
    /// Move). A copy whose bytes wait here already isn't moved. Where none waits here, each keeps its
    /// arrival, and the next is the larger of the two ledgers' next; otherwise they are numbered on from
    /// this ledger's. The other ledger's next arrival stays as it was. What is held here and some list waits
    /// for is taken out of lists at the next drain. False, moving nothing, if the genesis differs or this
    /// ledger lacks an event the other holds.
    pub fn take_waiting(&mut self, from: &mut Ledger) -> bool {
        if from.genesis.id != self.genesis.id {
            return false;
        }
        // This ledger holds everything the other does, as one rebuilt from a store holding it does: else a
        // list would lack what is held there and missing here.
        if !from
            .records
            .iter()
            .all(|r| self.index.contains_key(&r.event.id))
        {
            return false;
        }
        let emptied = from.pool.emptied();
        let pool = std::mem::replace(&mut from.pool, emptied);
        self.pool.absorb(pool);
        for r in self.pool.references() {
            if self.index.contains_key(&r) || self.grants.contains_key(&r) {
                self.pool.woken.insert(r);
            }
        }
        true
    }

    /// Whether some waiting copy's list names a reference that has been held since it named it (§3, Drain):
    /// then a drain takes that reference out of the list, and may admit or refuse what waits; otherwise a drain
    /// does nothing. For a caller offering a batch that wants each item to find what came before it admitted,
    /// as one that drains after an offer that admits.
    pub fn drain_due(&self) -> bool {
        self.pool.woken.iter().any(|r| self.pool.listed(r))
    }

    /// The copies that wait, by arrival.
    pub fn waiting(&self) -> impl Iterator<Item = &Waiting> {
        self.pool.iter()
    }

    /// The copies of one id that wait.
    pub fn waiting_of(&self, id: &Digest) -> impl Iterator<Item = &Waiting> {
        self.pool.of(id)
    }

    /// The charge of every copy that waits: their bytes, and [`REFERENCE_CHARGE`] for each reference.
    pub fn waiting_bytes(&self) -> usize {
        self.pool.charge()
    }

    /// The bounds on what waits.
    pub fn bounds(&self) -> Bounds {
        self.pool.bounds
    }

    /// Sets the bounds on what waits. Lowering one puts nothing out.
    pub fn set_bounds(&mut self, bounds: Bounds) {
        self.pool.bounds = bounds;
    }

    /// A grant this ledger holds, a seat or a share, as the kernel reads it.
    pub fn grant(&self, id: &Digest) -> Option<Granted> {
        let grant = self.grants.get(id)?;
        Some(Granted {
            key: grant.key,
            caps: grant.caps.clone(),
            may_share: grant.may_share,
            max_events: grant.max_events,
            at_blocks: grant.at_blocks.clone(),
            seat: grant.path.first().copied().unwrap_or(*id),
            seat_name: grant.seat_name.clone(),
            path: grant.path.clone(),
            sound: grant.sound,
            obligations: self.chain_obligations(id).into_values().cloned().collect(),
        })
    }

    /// Whether a grant may make shares, as admission reads it: it may share, has no `max-events` ending, and
    /// is fewer than 16 shares from its seat (formats §4); a share it makes otherwise isn't covered, and the
    /// grant it makes isn't sound. It reads and changes nothing a judgment reads: a client checks a share
    /// draft's signer with it (P415).
    pub fn may_make_shares(&self, grant: &Digest) -> bool {
        self.grants.get(grant).is_some_and(Grant::shares_further)
    }

    /// The obligations of every share on a grant's path, from the seat down, by id (judging §2, P283): a share
    /// below adds to its parent's and can't shed them.
    pub(crate) fn chain_obligations(&self, grant: &Digest) -> BTreeMap<Digest, &Obligation> {
        let mut out = BTreeMap::new();
        let Some(path) = self.grants.get(grant).map(|g| &g.path) else {
            return out;
        };
        for share in path {
            if let Some(Body::Share(s)) = self.event(share).map(|e| &e.body) {
                for d in &s.obligations {
                    out.entry(d.id).or_insert(d);
                }
            }
        }
        out
    }

    /// An event's bytes as admitted, with the signature it was found with.
    pub fn wire(&self, id: &Digest) -> Option<&[u8]> {
        self.position(id)
            .and_then(|at| self.records.get(at))
            .map(|r| r.wire.as_slice())
    }

    /// Whether an event is next after the one it names in its own chain, or starts it.
    fn follows(&self, event: &Event, prev: Option<usize>) -> bool {
        match prev.and_then(|at| self.records.get(at)) {
            Some(prev) => {
                let next = prev.event.seq.checked_add(1) == Some(event.seq);
                next && prev.event.under == event.under
            }
            // All it names is known, so a `prev` that isn't an event is a seat.
            None => event.prev.is_none() && event.seq == 0,
        }
    }

    /// The last charter block of one line holding all of these, or `None` if they are on two.
    fn line_of(&self, lines: impl Iterator<Item = usize>) -> Option<usize> {
        let mut top = 0;
        for line in lines {
            if self.below(top, line) {
                top = line;
            } else if !self.below(line, top) {
                return None;
            }
        }
        Some(top)
    }

    fn covers(&self, grant: &Grant, event: &Event) -> bool {
        if !grant.within(event.seq) {
            return false;
        }
        if let Some((action, commons)) = self.on_obligation(event) {
            return grant.may_somewhere(&action, &commons);
        }
        match &event.body {
            Body::Share(share) => self.may_make(grant, share),
            Body::Unshare(unshare) => self.above(&event.under, &unshare.share),
            _ => self.needs(event).is_some_and(|needs| grant.has(&needs)),
        }
    }

    /// For evidence, a waiver or a set-aside of evidence, which need an action on an obligation's region
    /// that is known only when it is counted: that action, and the commons.
    pub(crate) fn on_obligation(&self, event: &Event) -> Option<(Vec<u8>, Vec<u8>)> {
        match &event.body {
            Body::Evidence(evidence) => {
                let commons = self.evidence_commons(evidence)?;
                Some(([b"evidence/", evidence.kind.as_slice()].concat(), commons))
            }
            Body::Ruling {
                target: Target::Waive(p, _),
                ..
            } => match &self.event(p)?.body {
                Body::Proposal(p) => Some(([b"rule/", WAIVE].concat(), p.commons.clone())),
                _ => None,
            },
            Body::Ruling {
                target: Target::Aside(t),
                ..
            } => match &self.event(t)?.body {
                Body::Evidence(e) => {
                    Some(([b"rule/", SET_ASIDE].concat(), self.evidence_commons(e)?))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn evidence_commons(&self, evidence: &Evidence) -> Option<Vec<u8>> {
        match evidence.at.proposal {
            Some(p) => match &self.event(&p)?.body {
                Body::Proposal(p) => Some(p.commons.clone()),
                _ => None,
            },
            None => evidence.at.commons.clone(),
        }
    }

    /// Whether what a ruling, an obligation or a vouch names is of the right kind.
    fn aims_right(&self, event: &Event, line: usize) -> bool {
        let is_proposal =
            |id: &Digest| matches!(self.event(id).map(|e| &e.body), Some(Body::Proposal(_)));
        match &event.body {
            Body::Ruling { target, .. } => match target {
                Target::Event(p) | Target::Waive(p, _) => is_proposal(p),
                Target::Region(_) => true,
                Target::Aside(t) => match self.event(t).map(|e| &e.body) {
                    Some(Body::Evidence(_)) => true,
                    Some(Body::Ruling { action, .. }) => action != WAIVE && action != SET_ASIDE,
                    _ => false,
                },
            },
            Body::Obligation {
                proposal: Some(p), ..
            } => is_proposal(p),
            Body::Vouch(seat) => self.grants.get(seat).is_some_and(|g| {
                g.path.len() == 1 && g.made.is_none_or(|made| self.below(made, line))
            }),
            Body::Verdict(verdict) => is_proposal(&verdict.proposal),
            _ => true,
        }
    }

    /// Bare, the commons other than the charter whose block, not genesis, evidence's `at` names isn't one
    /// bare in its own reach: the block the event named reports, by its id, is one where it is on the bare
    /// chain there, unless the bare line is unknown there, or some report of it there is valid bare.
    fn unbare_of(
        &self,
        at: usize,
        evidence: &Evidence,
        commons: &[u8],
        line: usize,
    ) -> BTreeSet<Vec<u8>> {
        let reach = self.closure([at]);
        let view =
            (!self.unknown(line)).then(|| View::in_mode(self, reach.clone(), line, Mode::Bare));
        let named = std::iter::once((commons, &evidence.at.base))
            .chain(evidence.at.heads.iter().map(|(c, b)| (c.as_slice(), b)));
        let mut out = BTreeSet::new();
        for (of, named) in named {
            if of == CHARTER || *named == self.genesis.id {
                continue;
            }
            let block = self
                .position(named)
                .and_then(|p| self.valid.get(&p))
                .map(|v| v.block);
            let bare = block.is_some_and(|block| {
                let chain = view.as_ref().map(|v| v.chain_of(of));
                let on = chain.is_some_and(|c| c.iter().any(|b| *b == block));
                let reports = self.bare_reports.get(&block).into_iter().flatten();
                on || reports.into_iter().any(|r| reach.has(*r))
            });
            if !bare {
                out.insert(of.to_vec());
            }
        }
        out
    }

    /// The version evidence was made on, if it can be made and every slice's root is its own.
    fn version_of(&self, evidence: &Evidence) -> Option<Version> {
        let at = &evidence.at;
        let proposal = match at.proposal {
            Some(p) => match &self.event(&p)?.body {
                Body::Proposal(p) => Some(p),
                _ => return None,
            },
            None => None,
        };
        let commons = self.evidence_commons(evidence)?;
        let base = self.base_manifest(&at.base, &commons)?;
        let proposed = match proposal {
            Some(p) => base.apply(&p.change)?,
            None => base.clone(),
        };
        let mut current = BTreeMap::new();
        current.insert(commons.clone(), base);
        for (other, block) in &at.heads {
            if *other == commons {
                return None;
            }
            current.insert(other.clone(), self.base_manifest(block, other)?);
        }
        let version = Version {
            commons,
            proposed,
            current,
        };
        let right = |slice: &event::Slice| {
            version
                .get(slice.of.as_deref())
                .is_some_and(|m| m.restrict(&slice.names).root(slice.view) == slice.root)
        };
        evidence.slices.iter().all(right).then_some(version)
    }

    /// The manifest of a base: a charter block or genesis for the charter, and for another commons a
    /// valid block event of it, or genesis.
    fn base_manifest(&self, base: &Digest, commons: &[u8]) -> Option<Manifest> {
        if commons == CHARTER {
            let at = self.charter_index(base)?;
            return self.charter(at).map(|c| c.text.manifest.clone());
        }
        if *base == self.genesis.id {
            return Some(Manifest::new());
        }
        let valid = self.valid.get(&self.position(base)?)?;
        let block = self.blocks.get(&valid.block)?;
        (block.commons == commons).then(|| block.manifest.clone())
    }

    pub(crate) fn may_make(&self, grant: &Grant, share: &Share) -> bool {
        grant.shares_further() && scope::all_inside(&share.caps, &grant.caps)
    }

    /// What an act needs. `None` if that can't be said.
    pub(crate) fn needs(&self, event: &Event) -> Option<Vec<Need>> {
        let (action, regions) = match &event.body {
            Body::Proposal(p) => (b"propose".to_vec(), event::changed(&p.commons, &p.change)),
            Body::Ruling { action, target, .. } => (
                [b"rule/", action.as_slice()].concat(),
                self.regions(target)?,
            ),
            Body::Charter(_) => return Some(vec![charter::everywhere(b"order", CHARTER)]),
            Body::Block(r) => return Some(vec![charter::everywhere(b"order", &r.commons)]),
            Body::Obligation { obligation, .. } => {
                (b"oblige".to_vec(), vec![obligation.region.clone()])
            }
            Body::Vouch(seat) => {
                let name = &self.grants.get(seat)?.seat_name;
                let region = Region {
                    commons: CHARTER.to_vec(),
                    names: Range::only(&[b"seat/", name.as_slice()].concat()),
                };
                (b"vouch".to_vec(), vec![region])
            }
            Body::Verdict(verdict) => match &self.event(&verdict.proposal)?.body {
                Body::Proposal(p) => (b"verdict".to_vec(), event::changed(&p.commons, &p.change)),
                _ => return None,
            },
            _ => return None,
        };
        let need = |region| Need {
            action: action.clone(),
            region,
        };
        Some(regions.into_iter().map(need).collect())
    }

    fn regions(&self, target: &Target) -> Option<Vec<Region>> {
        match target {
            Target::Region(region) => Some(vec![region.clone()]),
            Target::Event(id) => match &self.event(id)?.body {
                Body::Proposal(p) => Some(event::changed(&p.commons, &p.change)),
                _ => None,
            },
            // A set-aside of a ruling: the names of what that ruling targets.
            Target::Aside(id) => match &self.event(id)?.body {
                Body::Ruling { target, .. } => self.regions(target),
                _ => None,
            },
            Target::Waive(..) => None,
        }
    }

    /// Whether a grant is above a share, on the share's own path.
    pub(crate) fn above(&self, grant: &Digest, share: &Digest) -> bool {
        self.grants.get(share).is_some_and(|share| {
            let above = share.path.split_last().map_or(&[][..], |(_, above)| above);
            share.sound && above.contains(grant)
        })
    }

    /// Everything these events refer to, directly or through others, and themselves. `None` if one isn't
    /// held. A charter block's reach is held already, so it is taken whole.
    pub(crate) fn closure(&self, start: impl IntoIterator<Item = usize>) -> Bits {
        let mut found = Bits::default();
        let mut waiting: Vec<usize> = start.into_iter().collect();
        while let Some(at) = waiting.pop() {
            if found.has(at) {
                continue;
            }
            if let Some(charter) = self.charter_of.get(&at).and_then(|c| self.charter(*c)) {
                found.join(&charter.reach);
                continue;
            }
            found.add(at);
            if let Some(record) = self.records.get(at) {
                waiting.extend(&record.refs);
            }
        }
        found
    }

    /// The events on a line: those whose reach holds only its blocks.
    pub(crate) fn on(&self, line: usize) -> Bits {
        let lines: BTreeSet<usize> = self.path(line).into_iter().collect();
        let on = |(at, r): (usize, &Record)| lines.contains(&r.line).then_some(at);
        self.records.iter().enumerate().filter_map(on).collect()
    }

    /// For debugging: reports that are valid in their own reach, and their blocks.
    #[doc(hidden)]
    pub fn valid_reports(&self) -> Vec<(Digest, Digest)> {
        let event = |at: &usize| self.record(*at).map(|r| r.event.id);
        self.valid
            .iter()
            .filter_map(|(at, v)| Some((event(at)?, v.block)))
            .collect()
    }

    /// Every line's last charter block, by its event's id, or the ledger's id for genesis.
    pub fn lines(&self) -> Vec<Digest> {
        let ups: BTreeSet<usize> = self.charters.iter().filter_map(|c| c.up).collect();
        let tips = (0..self.charters.len()).filter(|at| !ups.contains(at));
        tips.map(|at| self.charter_id(at)).collect()
    }

    pub(crate) fn charter_id(&self, at: usize) -> Digest {
        let event = self
            .charter(at)
            .and_then(|c| c.at)
            .and_then(|e| self.record(e));
        event.map_or(self.genesis.id, |r| r.event.id)
    }

    /// Everything judged on the line that ends at a charter block.
    pub fn line(&self, tip: &Digest) -> Option<View<'_>> {
        let at = self.charter_index(tip)?;
        Some(View::new(self, self.on(at), at))
    }

    pub(crate) fn charter_index(&self, id: &Digest) -> Option<usize> {
        if *id == self.genesis.id {
            return Some(0);
        }
        self.charter_of.get(&self.position(id)?).copied()
    }

    /// Everything an event reaches but itself, judged on the line it was made on: where a charter block,
    /// or a report, judged what it carried out.
    pub fn before(&self, id: &Digest) -> Option<View<'_>> {
        let at = self.position(id)?;
        let mut reach = self.closure([at]);
        reach.remove(at);
        let line = match self.charter_of.get(&at) {
            Some(index) => self.charter(*index)?.up?,
            None => self.record(at)?.line,
        };
        Some(View::new(self, reach, line))
    }

    /// The ids of everything these events reach, themselves included (§3), whatever lines they hold.
    /// `None` if one isn't held.
    pub fn reach_ids(&self, heads: &[Digest]) -> Option<Vec<Digest>> {
        let start: Option<Vec<usize>> = heads.iter().map(|id| self.position(id)).collect();
        let reach = self.closure(start?);
        let id = |at: usize| self.record(at).map(|r| r.event.id);
        Some(reach.iter().filter_map(id).collect())
    }

    /// Everything these events reach. `None` if one isn't held.
    pub fn reach(&self, heads: &[Digest]) -> Option<View<'_>> {
        let start: Option<Vec<usize>> = heads.iter().map(|id| self.position(id)).collect();
        let start = start?;
        let line = self.line_of(
            start
                .iter()
                .filter_map(|at| self.record(*at).map(|r| r.line)),
        )?;
        Some(View::new(self, self.closure(start), line))
    }

    /// Whether a charter block, judged in its own reach, is valid, and what it means. `Err(Some(v))` if
    /// it would be valid but for a judgment under version `v`, which this kernel lacks: it is held.
    fn charter_block(
        &self,
        at: usize,
        block: &CharterBlock,
        line: usize,
    ) -> Result<Charter, Option<u64>> {
        self.make_charter(at, block, line).ok_or(None)?
    }

    fn make_charter(
        &self,
        at: usize,
        block: &CharterBlock,
        line: usize,
    ) -> Option<Result<Charter, Option<u64>>> {
        let record = self.record(at)?;
        let before = self.charter(line)?;
        if block.prev != self.charter_id(line) || !record.covered {
            return None;
        }
        let grant = self.grants.get(&record.event.under)?;
        let mut reach = self.closure([at]);
        let mut own = reach.clone();
        own.remove(at);
        let view = View::new(self, own.clone(), line);
        if grant.ends_by_block(self) || View::new(self, reach.clone(), line).dropped_at(at) {
            return None;
        }
        // The maker's voice is apart from every `certified` term (verdicts §5).
        let maker = grant.path.first().map(|seat| view.voice(seat));
        let lacks = !self.judges_under(line);
        let (mut judgment, mut closures) = (None, <[Closure; 2]>::default());
        let mut proposed = None;
        let (change, contents) = match block.proposal {
            None => (Vec::new(), Vec::new()),
            Some(id) => {
                let p = self.position(&id)?;
                let Body::Proposal(proposal) = &self.record(p)?.event.body else {
                    return None;
                };
                if proposal.commons != CHARTER {
                    return None;
                }
                // Under a version this kernel lacks, its decision isn't judged, and the block is held
                // once nothing else refuses it.
                if !lacks {
                    let judged = view.judgment_as(p, None, maker, false);
                    if !judged.open {
                        return None;
                    }
                    judgment = Some((*judged).clone());
                    let place = (p, None, maker, false, false);
                    closures = [Kind::Full, Kind::Half].map(|kind| view.closure(place, kind));
                }
                proposed = Some(p);
                (proposal.change.clone(), proposal.contents.clone())
            }
        };
        if change != block.change || block.proposal.is_some() == change.is_empty() {
            return None;
        }
        let text = before.text.with(&change, &contents)?;
        if text.manifest.root(crate::Root::Full) != block.root {
            return None;
        }
        // A `kernel` entry names a version genesis lists.
        text.version(&self.kernels)?;
        if !change.is_empty() && !text.can_follow(Some(&before.text), &change) {
            return None;
        }
        let mut live = before.live.clone();
        let mut ends = BTreeSet::new();
        for (name, ..) in &change {
            if let Some(seat) = name.strip_prefix(b"seat/") {
                ends.extend(live.remove(seat));
            }
        }
        let gone: BTreeSet<Digest> = self
            .path(line)
            .iter()
            .filter_map(|c| self.charter(*c))
            .flat_map(|c| c.ends.iter().copied())
            .chain(ends.iter().copied())
            .collect();
        let mut named = Vec::new();
        for (name, ended) in endings_in(&change, &contents) {
            let right =
                gone.contains(&ended.seat) && self.seat_name(&ended.seat) == Some(name.clone());
            let on = |(grant, event): (&Digest, &Digest)| {
                self.event(event).is_some_and(|e| e.under == *grant)
            };
            if !right || !ended.honor.iter().all(on) {
                return None;
            }
            named.push(ended);
        }
        // Some `ended/` entries that don't read are caught by reading the text. Those that read but were
        // set without meaning are refused here.
        let set_ended = change
            .iter()
            .filter(|(n, _, to)| n.starts_with(b"ended/") && to.is_some())
            .count();
        if set_ended != named.len() {
            return None;
        }
        // A seat set where none is live begins a voice, sponsored by those whose counted rulings on the
        // proposal could vote. One set where a seat is live continues that seat's voice.
        let mut counted = Vec::new();
        if let Some(rule) = before.text.rules.get(CHARTER) {
            rule.counted(&mut counted);
        }
        let sponsors: BTreeSet<Digest> = match proposed {
            Some(p) => counted.iter().flat_map(|a| view.yes_of(p, a)).collect(),
            None => BTreeSet::new(),
        };
        let mut rotations = BTreeMap::new();
        let mut begun = BTreeMap::new();
        for (name, from, _) in &change {
            if let Some(seat) = name.strip_prefix(b"seat/")
                && text.seats.contains_key(seat)
            {
                let new = seat_id(&record.event.id, seat);
                match before.live.get(seat).filter(|_| from.is_some()) {
                    Some(old) => {
                        rotations.insert(new, self.voices.get(old).copied().unwrap_or(*old));
                    }
                    None => {
                        begun.insert(new, sponsors.clone());
                    }
                }
                live.insert(seat.to_vec(), new);
            }
        }
        if !change.is_empty() && !text.sealed {
            let electorate = self.electorate(&text, &live, line, &begun, &rotations);
            if !adopt::could_open(&text, &electorate) {
                return None;
            }
        }
        let mut pins = BTreeMap::new();
        for commons in &text.commons {
            let pin = *block.pins.get(commons)?;
            let ok = match before.pins.get(commons) {
                None => pin == self.genesis.id,
                Some(last) => view.may_pin(commons, &pin, last),
            };
            if !ok {
                return None;
            }
            pins.insert(commons.clone(), pin);
        }
        if pins.len() != block.pins.len() {
            return None;
        }
        if lacks && proposed.is_some() {
            return Some(Err(Some(self.version(line))));
        }
        let mut chains = BTreeMap::new();
        for (commons, pin) in &pins {
            let kept = before.pins.get(commons) == Some(pin);
            let chain = match before.chains.get(commons).filter(|_| kept) {
                Some(chain) => chain.clone(),
                None => {
                    let mut chain = self.back(pin);
                    chain.reverse();
                    Arc::new(chain)
                }
            };
            chains.insert(commons.clone(), chain);
        }
        reach.add(at);
        Some(Ok(Charter {
            at: Some(at),
            up: Some(line),
            height: before.height.saturating_add(1),
            changes: !change.is_empty(),
            text,
            live,
            ends,
            named,
            pins,
            chains,
            reach,
            closing: Bits::default(),
            reports: BTreeMap::new(),
            rejudged: BTreeMap::new(),
            finals: BTreeMap::new(),
            ticks: BTreeMap::new(),
            sponsors: begun,
            judgment,
            line_closure: union(
                BTreeSet::new(),
                [before.line_closure.clone(), closures[0].clone()],
            ),
            closures,
            before: Graph::default(),
            rotations,
            in_force: true,
            opens: BTreeMap::new(),
            final_opens: BTreeMap::new(),
        }))
    }

    /// A charter's live seats and its graph on sponsorship at admission, for adoption: the line's
    /// sponsors and rotations so far, and those of the block being judged.
    fn electorate(
        &self,
        text: &Text,
        live: &BTreeMap<Vec<u8>, Digest>,
        line: usize,
        begun: &BTreeMap<Digest, BTreeSet<Digest>>,
        rotations: &BTreeMap<Digest, Digest>,
    ) -> Electorate {
        self.electorate_as(text, live, line, begun, rotations, false)
    }

    /// The same, or bare on the bare line.
    fn electorate_as(
        &self,
        text: &Text,
        live: &BTreeMap<Vec<u8>, Digest>,
        line: usize,
        begun: &BTreeMap<Digest, BTreeSet<Digest>>,
        rotations: &BTreeMap<Digest, Digest>,
        bare: bool,
    ) -> Electorate {
        let voice = |seat: &Digest| {
            rotations
                .get(seat)
                .copied()
                .unwrap_or_else(|| self.voice_as(seat, bare))
        };
        let mut electorate = Electorate::default();
        let sponsored = self
            .path(line)
            .into_iter()
            .filter_map(|c| {
                if bare {
                    self.bare_charter(c)
                } else {
                    self.charter(c)
                }
            })
            .flat_map(|c| c.sponsors.iter())
            .chain(begun.iter());
        for (seat, sponsors) in sponsored {
            electorate
                .graph
                .edges
                .extend(sponsors.iter().map(|a| (*a, *seat)));
            electorate
                .admitted
                .entry(*seat)
                .or_default()
                .extend(sponsors.iter().copied());
        }
        for (name, seat) in live {
            let caps = text
                .seats
                .get(name)
                .map(|s| s.caps.clone())
                .unwrap_or_default();
            if text.roots.contains(name) {
                electorate.graph.roots.insert(voice(seat));
            }
            electorate.seats.push(Elector {
                name: name.clone(),
                voice: voice(seat),
                caps,
            });
        }
        electorate
    }

    pub(crate) fn seat_name(&self, seat: &Digest) -> Option<Vec<u8>> {
        let grant = self.grants.get(seat)?;
        let made = grant.made.map_or(self.genesis.id, |c| self.charter_id(c));
        let holds = |name: &Vec<u8>| seat_id(&made, name) == *seat;
        let mut names = self.charters.iter().flat_map(|c| c.live.keys());
        names.find(|name| holds(name)).cloned().or_else(|| {
            let changed = self.charters.iter().filter_map(|c| c.at).filter_map(|at| {
                match &self.record(at)?.event.body {
                    Body::Charter(block) => Some(block.change.clone()),
                    _ => None,
                }
            });
            changed
                .flatten()
                .filter_map(|(n, ..)| n.strip_prefix(b"seat/").map(<[u8]>::to_vec))
                .find(holds)
        })
    }

    /// What is fixed about a charter block once it's admitted: what closed in its reach, and the first
    /// reports and ticks of what it first pinned.
    fn settle_charter(&mut self, index: usize) {
        let Some(charter) = self.charter(index) else {
            return;
        };
        let (reach, up) = (charter.reach.clone(), charter.up.unwrap_or(0));
        let mut own = reach.clone();
        if let Some(at) = charter.at {
            own.remove(at);
        }
        let mut reports = BTreeMap::new();
        let mut rejudged = BTreeMap::new();
        let mut ticks = BTreeMap::new();
        let mut before = Graph::default();
        {
            let view = View::new(self, own.clone(), up);
            if charter.at.is_some() {
                before = (*view.graph()).clone();
            }
            for commons in charter.pins.keys() {
                let last = self
                    .charter(up)
                    .and_then(|c| c.pins.get(commons))
                    .copied()
                    .unwrap_or(self.genesis.id);
                let pinned = charter.chains.get(commons).map(|c| c.as_slice());
                for block in pinned.unwrap_or_default().iter().rev().copied() {
                    if block == last {
                        break;
                    }
                    let height = self.blocks.get(&block).map_or(0, |b| b.height);
                    let first = view.reports_of(&block);
                    // Under version 2 a pin judges again from the bottom, once every block below is
                    // fixed (settle_pins).
                    let again = if self.pins_carrying(index, false) {
                        Vec::new()
                    } else {
                        self.rejudge(index, commons, height, &first)
                    };
                    if !again.is_empty() {
                        rejudged.insert(block, again);
                    }
                    reports.insert(block, first);
                    ticks.insert((commons.clone(), height), view.ticks(commons, height));
                }
            }
        }
        for block in reports.keys() {
            self.first_pins.entry(*block).or_default().push(index);
        }
        if let Some(charter) = self.charters.get_mut(index) {
            charter.reports = reports;
            charter.rejudged = rejudged;
            charter.ticks = ticks;
            charter.before = before;
        }
        let closing: Bits = {
            let view = View::new(self, reach.clone(), index);
            let mut closing = Bits::default();
            // Under a clean grant, an event is full if covered and else worth nothing.
            for (grant, events) in &self.under {
                let clean = view.clean(grant);
                for at in events.iter().copied().filter(|at| reach.has(*at)) {
                    let worth = if clean {
                        self.record(at).is_some_and(|r| r.covered)
                    } else {
                        view.level_at(at) > crate::Level::None
                    };
                    if worth {
                        closing.add(at);
                    }
                }
            }
            closing
        };
        if let Some(charter) = self.charters.get_mut(index) {
            charter.closing = closing;
        }
    }

    /// The charter block as the bare charter line reads it, kept only where that line differs there
    /// (judging §4): in force bare if, with the line before it read bare, it would be a charter block, all
    /// but its root, `prev` and pins, which stand; otherwise read as a checkpoint at its place.
    fn make_twin(&mut self, index: usize) {
        // Bare, a block ends or names only seats it does with rulings: its change applies bare only where
        // the bare charter has the same entries, so the same seats, under the names it changes.
        let twin = self.find_twin(index);
        let read = matches!(twin, Twin::Read(_));
        self.bare_charters.push(twin);
        if read {
            self.settle_twin(index);
        }
    }

    fn find_twin(&self, index: usize) -> Twin {
        let Some(charter) = self.charter(index) else {
            return Twin::Same;
        };
        let (Some(at), Some(up)) = (charter.at, charter.up) else {
            return Twin::Same;
        };
        let Some(Body::Charter(block)) = self.record(at).map(|r| &r.event.body) else {
            return Twin::Same;
        };
        // Unknown from the first block that is.
        if self.unknown(up) {
            return Twin::Unknown;
        }
        let changes = !block.change.is_empty();
        // Where the line before it is as it is, in force bare as its decision is open bare there.
        if !self.differs(up) {
            let open = match &charter.judgment {
                Some(judged) if changes => judged.bare,
                _ => Tri::known(!changes),
            };
            match open {
                Tri::Unknown => return Twin::Unknown,
                Tri::True => return Twin::Same,
                Tri::False => {}
            }
        }
        let twin = if changes {
            self.bare_block(index, block)
        } else {
            None
        };
        let mut twin = match twin {
            Some(Twin::Read(twin)) => *twin,
            Some(other) => return other,
            None => match self.checkpoint(index, !changes) {
                Some(twin) => twin,
                None => return Twin::Same,
            },
        };
        // Its pins stand, of the commons the bare charter has (A227).
        let text = &twin.text;
        twin.pins
            .retain(|commons, _| text.commons.contains(commons));
        twin.chains
            .retain(|commons, _| text.commons.contains(commons));
        Twin::Read(Box::new(twin))
    }

    /// A charter block read bare as a checkpoint: its place, reach and pins, and the bare charter before
    /// it. In force bare only if it names no proposal.
    fn checkpoint(&self, index: usize, in_force: bool) -> Option<Charter> {
        let charter = self.charter(index)?;
        let before = charter
            .up
            .and_then(|up| self.bare_charter(up))
            .unwrap_or(charter);
        Some(Charter {
            at: charter.at,
            up: charter.up,
            height: charter.height,
            text: before.text.clone(),
            live: before.live.clone(),
            ends: BTreeSet::new(),
            named: Vec::new(),
            changes: false,
            pins: charter.pins.clone(),
            chains: charter.chains.clone(),
            reach: charter.reach.clone(),
            closing: Bits::default(),
            reports: BTreeMap::new(),
            rejudged: BTreeMap::new(),
            finals: BTreeMap::new(),
            ticks: BTreeMap::new(),
            sponsors: BTreeMap::new(),
            judgment: None,
            closures: Default::default(),
            line_closure: Closure::default(),
            before: Graph::default(),
            rotations: BTreeMap::new(),
            in_force,
            opens: BTreeMap::new(),
            final_opens: BTreeMap::new(),
        })
    }

    /// Whether, with the line before it read bare, a charter block would be one: its maker's grant full
    /// bare, its decision open bare in its reach without itself, its change applying to the bare charter,
    /// its `ended/` entries naming seats ended there, and its charter adopted. Its root, `prev` and pins
    /// stand. If so, what it means bare.
    fn bare_block(&self, index: usize, block: &CharterBlock) -> Option<Twin> {
        let charter = self.charter(index)?;
        let (at, line) = (charter.at?, charter.up?);
        let record = self.record(at)?;
        let before = self.bare_charter(line)?;
        // Its grant is covered and ends by no block, as with rulings; bare, its seat must exist.
        let grant = self.grants.get(&record.event.under)?;
        let seat = grant.path.first()?;
        if self.phantom(seat) {
            return None;
        }
        let reach = charter.reach.clone();
        let mut own = reach.clone();
        own.remove(at);
        if View::in_mode(self, reach.clone(), line, Mode::Bare).dropped_at(at) {
            return None;
        }
        let view = View::in_mode(self, own, line, Mode::Bare);
        let maker = view.voice(seat);
        let p = self.position(&block.proposal?)?;
        let Body::Proposal(proposal) = &self.record(p)?.event.body else {
            return None;
        };
        // Admitted, the block's line is one this kernel judges under bare too (verdicts §2).
        if !self.judges_under_as(line, true) {
            return None;
        }
        // Unknown, it is unknown unless something else refuses it.
        let open = view.pass((p, None, Some(maker), false, false)).open;
        if open == Tri::False {
            return None;
        }
        let (change, contents) = (&proposal.change, &proposal.contents);
        let text = before.text.with(change, contents)?;
        text.version(&self.kernels)?;
        if !text.can_follow(Some(&before.text), change) {
            return None;
        }
        let mut live = before.live.clone();
        let mut ends = BTreeSet::new();
        for (name, ..) in change {
            if let Some(seat) = name.strip_prefix(b"seat/") {
                ends.extend(live.remove(seat));
            }
        }
        let gone: BTreeSet<Digest> = self
            .path(line)
            .iter()
            .filter_map(|c| self.bare_charter(*c))
            .flat_map(|c| c.ends.iter().copied())
            .chain(ends.iter().copied())
            .collect();
        let mut named = Vec::new();
        // Each `ended/` entry reads, under its seat's name, as with rulings; bare, the seat it names
        // must have ended on the bare line.
        for (_, ended) in endings_in(change, contents) {
            if !gone.contains(&ended.seat) {
                return None;
            }
            named.push(ended);
        }
        let mut counted = Vec::new();
        if let Some(rule) = before.text.rules.get(CHARTER) {
            rule.counted(&mut counted);
        }
        let sponsors: BTreeSet<Digest> = counted.iter().flat_map(|a| view.yes_of(p, a)).collect();
        let mut rotations = BTreeMap::new();
        let mut begun = BTreeMap::new();
        for (name, from, _) in change {
            if let Some(seat) = name.strip_prefix(b"seat/")
                && text.seats.contains_key(seat)
            {
                let new = seat_id(&record.event.id, seat);
                match before.live.get(seat).filter(|_| from.is_some()) {
                    Some(old) => {
                        rotations.insert(new, view.voice(old));
                    }
                    None => {
                        begun.insert(new, sponsors.clone());
                    }
                }
                live.insert(seat.to_vec(), new);
            }
        }
        if !text.sealed {
            let electorate = self.electorate_as(&text, &live, line, &begun, &rotations, true);
            if !adopt::could_open(&text, &electorate) {
                return None;
            }
        }
        // Its decision unknown bare, all else holding: unknown.
        if open == Tri::Unknown {
            return Some(Twin::Unknown);
        }
        Some(Twin::Read(Box::new(Charter {
            at: Some(at),
            up: Some(line),
            height: charter.height,
            changes: true,
            text,
            live,
            ends,
            named,
            pins: charter.pins.clone(),
            chains: charter.chains.clone(),
            reach,
            closing: Bits::default(),
            reports: BTreeMap::new(),
            rejudged: BTreeMap::new(),
            finals: BTreeMap::new(),
            ticks: BTreeMap::new(),
            sponsors: begun,
            judgment: None,
            closures: Default::default(),
            line_closure: Closure::default(),
            before: Graph::default(),
            rotations,
            in_force: true,
            opens: BTreeMap::new(),
            final_opens: BTreeMap::new(),
        })))
    }

    /// What is fixed about a charter block bare, once the bare line differs there: what closed in its
    /// reach bare, the first reports and ticks of what it first pinned as the bare line finds them, and
    /// its bare re-judgments.
    fn settle_twin(&mut self, index: usize) {
        let (Some(charter), Some(twin)) = (self.charter(index), self.bare_charter(index)) else {
            return;
        };
        let (reach, up) = (twin.reach.clone(), twin.up.unwrap_or(0));
        let mut own = reach.clone();
        if let Some(at) = twin.at {
            own.remove(at);
        }
        let mut reports = BTreeMap::new();
        let mut opens = BTreeMap::new();
        let mut ticks = BTreeMap::new();
        let before;
        {
            let view = View::in_mode(self, own, up, Mode::Bare);
            before = (*view.graph()).clone();
            for block in charter.reports.keys() {
                let height = self.blocks.get(block).map_or(0, |b| b.height);
                let Some(commons) = self.blocks.get(block).map(|b| b.commons.clone()) else {
                    continue;
                };
                let first = view.reports_of(block);
                let again = if self.pins_carrying(index, true) {
                    Vec::new()
                } else {
                    self.rejudge_bare(index, &commons, height, &first)
                };
                if !again.is_empty() {
                    opens.insert(*block, again);
                }
                reports.insert(*block, first);
                ticks.insert((commons.clone(), height), view.ticks(&commons, height));
            }
        }
        if let Some(Twin::Read(twin)) = self.bare_charters.get_mut(index) {
            twin.reports = reports;
            twin.opens = opens;
            twin.ticks = ticks;
            twin.before = before;
        }
        let closing: Bits = {
            let view = View::in_mode(self, reach.clone(), index, Mode::Bare);
            let mut closing = Bits::default();
            for (grant, events) in &self.under {
                let clean = view.clean(grant);
                for at in events.iter().copied().filter(|at| reach.has(*at)) {
                    let worth = if clean {
                        self.record(at).is_some_and(|r| r.covered) && !view.phantom(at)
                    } else {
                        view.level_at(at) > crate::Level::None
                    };
                    if worth {
                        closing.add(at);
                    }
                }
            }
            closing
        };
        if let Some(Twin::Read(twin)) = self.bare_charters.get_mut(index) {
            twin.closing = closing;
        }
    }

    /// The voice a seat belongs to, or bare as the bare line has it (judging §4).
    pub(crate) fn voice_as(&self, seat: &Digest, bare: bool) -> Digest {
        if bare && let Some(made) = self.grants.get(seat).and_then(|g| g.made) {
            // A seat an unknown block set is never in a reach a bare view reads.
            if let Some(twin) = self.twin(made) {
                return twin.rotations.get(seat).copied().unwrap_or(*seat);
            }
        }
        self.voices.get(seat).copied().unwrap_or(*seat)
    }

    /// How many blocks are below a block: none below genesis, or anything else that isn't a block.
    pub(crate) fn depth(&self, block: &Digest) -> usize {
        self.blocks.get(block).map_or(0, |b| b.depth)
    }

    /// A block and those below it, from the top.
    pub(crate) fn back(&self, block: &Digest) -> Vec<Digest> {
        let mut out = vec![*block];
        let mut at = *block;
        while let Some(b) = self.blocks.get(&at) {
            out.push(b.prev);
            at = b.prev;
        }
        out
    }

    /// Under version 2, what a pin judges again, block by block from the bottom of each commons it pins,
    /// so that every block below one is fixed there before it is read as final (P265, P258): each first
    /// report in its synced set, and in its own reach with the blocks below read as final; and the same
    /// bare, where the bare line differs there.
    fn settle_pins(&mut self, index: usize) {
        let ruled = self.pins_carrying(index, false);
        let bare = matches!(self.bare_charters.get(index), Some(Twin::Read(_)))
            && self.pins_carrying(index, true);
        if !ruled && !bare {
            return;
        }
        let Some(charter) = self.charter(index) else {
            return;
        };
        let mut blocks: Vec<(Vec<u8>, usize, Digest)> = charter
            .reports
            .keys()
            .filter_map(|b| self.blocks.get(b).map(|x| (x.commons.clone(), x.depth, *b)))
            .collect();
        blocks.sort();
        for (commons, _, block) in blocks {
            let height = self.blocks.get(&block).map_or(0, |b| b.height);
            let mut differs = BTreeMap::new();
            if ruled {
                let first = self
                    .charter(index)
                    .and_then(|c| c.reports.get(&block))
                    .cloned()
                    .unwrap_or_default();
                let again = self.rejudge(index, &commons, height, &first);
                let mut finals = Vec::new();
                for j in first.iter().copied() {
                    if let Some((view, place)) =
                        self.final_view(index, &commons, height, j, Mode::Ruled, &mut differs)
                    {
                        let full = Box::new((*view.judged_kind(place, Kind::Full)).clone());
                        let half = view
                            .differs()
                            .then(|| Box::new((*view.judged_kind(place, Kind::Half)).clone()));
                        let closures =
                            [Kind::Full, Kind::Half].map(|kind| view.closure(place, kind));
                        finals.push((j, Rejudged::Judged(full, half, closures)));
                    }
                }
                if let Some(charter) = self.charters.get_mut(index) {
                    if !again.is_empty() {
                        charter.rejudged.insert(block, again);
                    }
                    if !finals.is_empty() {
                        charter.finals.insert(block, finals);
                    }
                }
            }
            if bare {
                let first = self
                    .twin(index)
                    .and_then(|c| c.reports.get(&block))
                    .cloned()
                    .unwrap_or_default();
                let again = self.rejudge_bare(index, &commons, height, &first);
                let mut finals = Vec::new();
                for j in first.iter().copied() {
                    if let Some((view, place)) =
                        self.final_view(index, &commons, height, j, Mode::Bare, &mut differs)
                    {
                        finals.push((j, view.pass(place).open));
                    }
                }
                if let Some(Twin::Read(twin)) = self.bare_charters.get_mut(index) {
                    if !again.is_empty() {
                        twin.opens.insert(block, again);
                    }
                    if !finals.is_empty() {
                        twin.final_opens.insert(block, finals);
                    }
                }
            }
        }
    }

    /// Under version 2, at a block's first pin, a first report to judge again in its own reach, as of the
    /// block before, its maker apart, with the blocks below read as final (P265): the view and its place
    /// there. Only where one reads otherwise there than in its own reach, which only one above its
    /// commons' last pin on the report's own line can (P271). `None` where it names no proposal of the
    /// commons, where this kernel lacks the version in force in its reach, whose judgment is held, or
    /// where nothing below reads otherwise.
    pub(crate) fn final_view(
        &self,
        pin: usize,
        commons: &[u8],
        height: u64,
        j: usize,
        mode: Mode,
        differs: &mut BTreeMap<usize, bool>,
    ) -> Option<(View<'_>, crate::view::Place)> {
        let record = self.record(j)?;
        let Body::Block(report) = &record.event.body else {
            return None;
        };
        let p = report.proposal.and_then(|p| self.position(&p))?;
        let proposal = matches!(
            self.record(p).map(|r| &r.event.body),
            Some(Body::Proposal(_))
        );
        if !proposal || self.names_other(report) {
            return None;
        }
        if !self.judges_under_as(record.line, mode == Mode::Bare) {
            return None;
        }
        let h = usize::try_from(height).ok()?;
        let found = match differs.get(&j) {
            Some(found) => *found,
            None => {
                let found = self.below_differs(pin, commons, h, j);
                differs.insert(j, found);
                found
            }
        };
        if !found {
            return None;
        }
        let mut set = self.closure([j]);
        set.remove(j);
        let finals = Final::new(commons, pin, h);
        let view = View::in_mode(self, set, record.line, mode).reading_final(finals);
        let seat = self.grants.get(&record.event.under)?.path.first()?;
        let maker = Some(view.voice(seat));
        Some((view, (p, Some(h), maker, false, false)))
    }

    /// Whether some block below a first report, on the chain its first pin settles, reads otherwise in
    /// the report's own reach than as final: its status, its first reports, or its bare status, on the
    /// bare line or with the line as it is (P265, P273). Only those above its commons' last pin on the
    /// report's own line are compared, where that line is on the pin's: below it each is fixed at a first
    /// pin both lines hold (P271).
    fn below_differs(&self, pin: usize, commons: &[u8], h: usize, j: usize) -> bool {
        let Some(record) = self.record(j) else {
            return false;
        };
        let (Some(at_pin), Some(own_line)) = (self.charter(pin), self.charter(record.line)) else {
            return false;
        };
        let Some(chain) = at_pin.chains.get(commons) else {
            return false;
        };
        let low = match own_line.pins.get(commons) {
            Some(pinned) if self.below(record.line, pin) => self.depth(pinned).saturating_add(1),
            _ => 1,
        };
        let mut set = self.closure([j]);
        set.remove(j);
        let own = View::new(self, set, record.line);
        let fin = View::new(self, at_pin.reach.clone(), pin);
        let firsts = |view: &View, x: &Digest| -> BTreeSet<usize> {
            view.reports_of(x).into_iter().collect()
        };
        (low..h).filter_map(|k| chain.get(k)).any(|x| {
            own.status(x) != fin.status(x)
                || firsts(&own, x) != firsts(&fin, x)
                || [Kind::Full, Kind::Half]
                    .iter()
                    .any(|kind| own.status_of(x, *kind) != fin.status_of(x, *kind))
        })
    }

    /// At a block's first pin, each first report that names a proposal judged again, when it left out a
    /// charter block that changed an entry and a `certified` term is in the rule in force at it or at any
    /// block it left out (verdicts §6); under version 2 whatever the rule, with the blocks below read as
    /// final (P250, P265). Left out, for each report alone: a charter block on the line, after the one
    /// in force in its reach and before the pin, that doesn't reach it. It is judged as if its maker had
    /// also cited the last left-out block that changed an entry, as of the block before, its maker apart,
    /// on the chains the pin settles where that set's own don't hold them.
    fn rejudge(
        &self,
        pin: usize,
        commons: &[u8],
        height: u64,
        first: &[usize],
    ) -> Vec<(usize, Rejudged)> {
        let mut out = Vec::new();
        self.rejudge_in(
            pin,
            commons,
            height,
            first,
            Mode::Ruled,
            &mut |j, _, again| {
                let judged = match again {
                    None => Rejudged::Held,
                    Some((view, place)) => {
                        let full = Box::new((*view.judged_kind(place, Kind::Full)).clone());
                        let half = view
                            .differs()
                            .then(|| Box::new((*view.judged_kind(place, Kind::Half)).clone()));
                        let closures =
                            [Kind::Full, Kind::Half].map(|kind| view.closure(place, kind));
                        Rejudged::Judged(full, half, closures)
                    }
                };
                out.push((j, judged));
            },
        );
        out
    }

    /// The same bare, on the bare line: whether each first report it judges again is open bare there, or
    /// none where held.
    fn rejudge_bare(
        &self,
        pin: usize,
        commons: &[u8],
        height: u64,
        first: &[usize],
    ) -> Vec<(usize, Option<Tri>)> {
        let mut out = Vec::new();
        self.rejudge_in(
            pin,
            commons,
            height,
            first,
            Mode::Bare,
            &mut |j, _, again| {
                out.push((j, again.map(|(view, place)| view.pass(place).open)));
            },
        );
        out
    }

    /// Each first report a pin judges again, in a mode, with the charter block its synced set ends at, and
    /// the view it is judged in and its place there, or none where the version it is judged under is one
    /// this kernel lacks.
    pub(crate) fn rejudge_in(
        &self,
        pin: usize,
        commons: &[u8],
        height: u64,
        first: &[usize],
        mode: Mode,
        each: &mut Again<'_>,
    ) {
        let bare = mode == Mode::Bare;
        let charter = |c: usize| {
            if bare {
                self.bare_charter(c)
            } else {
                self.charter(c)
            }
        };
        let Some(at_pin) = charter(pin) else {
            return;
        };
        let path = self.path(pin);
        let Some(h) = usize::try_from(height).ok() else {
            return;
        };
        let certified = |c: usize| {
            let rule = charter(c).and_then(|c| c.text.rules.get(commons));
            rule.is_some_and(Rule::is_certified)
        };
        let reports = if bare {
            &self.bare_reports
        } else {
            &self.reports
        };
        for j in first.iter().copied() {
            let Some(record) = self.record(j) else {
                continue;
            };
            let Body::Block(report) = &record.event.body else {
                continue;
            };
            let Some(p) = report.proposal.and_then(|p| self.position(&p)) else {
                continue;
            };
            // Another commons' proposal: judged nowhere.
            if !matches!(
                self.record(p).map(|r| &r.event.body),
                Some(Body::Proposal(_))
            ) || self.names_other(report)
            {
                continue;
            }
            let Some(from) = path.iter().position(|c| *c == record.line) else {
                continue;
            };
            let between = path.get(from.saturating_add(1)..path.len().saturating_sub(1));
            let left: Vec<usize> = between
                .unwrap_or_default()
                .iter()
                .copied()
                .filter(|c| charter(*c).is_some_and(|c| !c.reach.has(j)))
                .collect();
            // Bare, a change in force only through a ruling changed nothing.
            let mut changed = left
                .iter()
                .copied()
                .filter(|c| charter(*c).is_some_and(|c| c.changes));
            let Some(last) = changed.next_back() else {
                continue;
            };
            let carrying = self.pins_carrying(pin, bare);
            if !carrying && !certified(record.line) && !left.iter().any(|c| certified(*c)) {
                continue;
            }
            if !self.judges_under_as(last, bare) {
                each(j, last, None);
                continue;
            }
            let mut set = self.closure([j]);
            set.remove(j);
            if let Some(c) = charter(last) {
                set.join(&c.reach);
            }
            let synced = View::in_mode(self, set.clone(), last, mode);
            let mut forced = BTreeMap::new();
            let Some(tip) = charter(last) else {
                continue;
            };
            for (other, pinned) in &at_pin.pins {
                if !tip.pins.contains_key(other) {
                    continue;
                }
                let mut settled = self.back(pinned);
                settled.reverse();
                let chain = synced.chain_of(other);
                if other.as_slice() == commons {
                    // Below the report, where the set's chain doesn't hold the block before.
                    let holds = h.checked_sub(1).and_then(|b| chain.get(b)) == Some(&report.prev);
                    if !holds {
                        settled.truncate(h);
                        forced.insert(other.clone(), Chain::new(settled, false));
                    }
                    continue;
                }
                if chain.starts_with(&settled) {
                    continue;
                }
                // Up to the highest block the set holds a report of.
                let reported = |b: &Digest| {
                    let mut held = reports.get(b).into_iter().flatten();
                    *b == self.genesis.id || held.any(|r| set.has(*r))
                };
                let top = settled.iter().rposition(reported).unwrap_or(0);
                settled.truncate(top.saturating_add(1));
                forced.insert(other.clone(), Chain::new(settled, false));
            }
            let maker = self
                .grants
                .get(&record.event.under)
                .and_then(|g| g.path.first())
                .map(|seat| synced.voice(seat));
            let mut view = View::forced_in_mode(self, set, last, forced, mode);
            if carrying {
                view = view.reading_final(Final::new(commons, pin, h));
            }
            each(j, last, Some((&view, (p, Some(h), maker, false, false))));
        }
    }

    /// Judges a verdict in its own reach, once.
    fn verdict(&mut self, at: usize, verdict: &Verdict) {
        let Some(record) = self.record(at) else {
            return;
        };
        let mut own = self.closure([at]);
        own.remove(at);
        let truth = View::new(self, own, record.line).truth_of(verdict);
        self.truths.insert(at, truth);
        if let Some(p) = self.position(&verdict.proposal) {
            self.verdicts.entry(p).or_default().push(at);
        }
    }

    /// Judges a report in its own reach.
    fn report(&mut self, at: usize, report: &Report) {
        let Some(record) = self.record(at) else {
            return;
        };
        let line = record.line;
        let Some(grant) = self.grants.get(&record.event.under) else {
            return;
        };
        let Ok(height) = usize::try_from(report.height) else {
            return;
        };
        let mut own = self.closure([at]);
        let full_reach = own.clone();
        own.remove(at);
        let named = report
            .proposal
            .and_then(|p| self.event(&p))
            .is_some_and(|e| matches!(e.body, Body::Proposal(_)));
        // One naming another commons' proposal is judged nowhere, so it is never held.
        let other = self.names_other(report);
        let ends = grant.ends_by_block(self);
        let ruled = (!ends)
            .then(|| {
                let whole = View::new(self, full_reach.clone(), line);
                if whole.level_at(at) != crate::Level::Full {
                    return None;
                }
                let view = View::new(self, own.clone(), line);
                let maker = grant.path.first().map(|seat| view.voice(seat));
                let (block, naming) = view.judge_report(report)?;
                let mut valid = Valid {
                    block,
                    matched: false,
                    half_matched: false,
                    bare_matched: Tri::False,
                    named,
                    judgment: None,
                    closures: Default::default(),
                    held: named && !other && !self.judges_under(line),
                };
                if let Some((p, same)) = naming
                    && !other
                {
                    let place = (p, Some(height), maker, false, false);
                    let judged = (*view.judged_kind(place, Kind::Full)).clone();
                    valid.matched = same && judged.open;
                    let half = view.sibling(Kind::Half).pass(place).open;
                    valid.half_matched = same && half == Tri::True;
                    valid.bare_matched = if same { judged.bare } else { Tri::False };
                    valid.judgment = Some(judged);
                    valid.closures = [Kind::Full, Kind::Half].map(|kind| view.closure(place, kind));
                }
                Some(valid)
            })
            .flatten();
        // Where its line differs bare: valid bare and matched bare as admission would find it on the
        // bare line (judging §4).
        // Where it is unknown, nothing is read bare there.
        let bare = self.differs(line).then(|| {
            if ends || self.unknown(line) {
                return None;
            }
            let whole = View::in_mode(self, full_reach, line, Mode::Bare);
            if whole.level_at(at) != crate::Level::Full {
                return None;
            }
            let view = View::in_mode(self, own, line, Mode::Bare);
            let maker = grant.path.first().map(|seat| view.voice(seat));
            let (block, naming) = view.judge_report(report)?;
            let mut valid = BareValid {
                block,
                matched: Tri::False,
                named,
                held: named && !other && !self.judges_under_as(line, true),
            };
            if let Some((p, same)) = naming
                && same
            {
                valid.matched = view.pass((p, Some(height), maker, false, false)).open;
            }
            Some(valid)
        });
        if let Some(valid) = &ruled {
            self.add_block(valid.block, report);
            self.reports.entry(valid.block).or_default().push(at);
            if bare.is_none() {
                self.bare_reports.entry(valid.block).or_default().push(at);
            }
        }
        if let Some(Some(valid)) = &bare {
            self.add_block(valid.block, report);
            self.bare_reports.entry(valid.block).or_default().push(at);
        }
        if let Some(valid) = ruled {
            self.valid.insert(at, valid);
        }
        if let Some(bare) = bare {
            self.bare_valid.insert(at, bare);
        }
    }

    /// Records a block that some report of it is valid for, with rulings or bare.
    fn add_block(&mut self, block: Digest, report: &Report) {
        if self.blocks.contains_key(&block) {
            return;
        }
        let Some(manifest) = self
            .manifest_of(&report.prev)
            .and_then(|prev| prev.apply(&report.change))
        else {
            return;
        };
        let depth = self.depth(&report.prev).saturating_add(1);
        self.blocks.insert(
            block,
            Block {
                commons: report.commons.clone(),
                height: report.height,
                prev: report.prev,
                manifest,
                depth,
            },
        );
        self.children.entry(report.prev).or_default().push(block);
        let same = self.changes.entry(report.change.clone()).or_default();
        same.push(block);
        let heights = self.heights.entry(report.commons.clone()).or_default();
        heights.entry(report.height).or_default().push(block);
    }

    pub(crate) fn manifest_of(&self, block: &Digest) -> Option<Manifest> {
        if *block == self.genesis.id {
            return Some(Manifest::new());
        }
        self.blocks.get(block).map(|b| b.manifest.clone())
    }
}

/// Whether an event names the ledger id anywhere but an `at`, a base or a charter block's `prev` (formats §3,
/// proofs §8 step 6): its grant, its `prev`, its `seen`, or a body's reference.
fn names_ledger_elsewhere(event: &Event, ledger: &Digest) -> bool {
    let body = match &event.body {
        Body::Charter(block) => block.proposal == Some(*ledger),
        Body::Evidence(evidence) => evidence.at.proposal == Some(*ledger),
        Body::Verdict(verdict) => verdict.proposal == *ledger,
        body => body.names().contains(ledger),
    };
    body || event.under == *ledger || event.prev == Some(*ledger) || event.seen.contains(ledger)
}

fn endings_in(change: &[event::Change], contents: &[Vec<u8>]) -> Vec<(Vec<u8>, charter::Ended)> {
    let proposal = event::Proposal {
        commons: CHARTER.to_vec(),
        base: Digest::of("", b""),
        change: change.to_vec(),
        contents: contents.to_vec(),
        obligations: Vec::new(),
    };
    charter::endings(&proposal)
}

fn charter_seats(ledger: &Ledger, charter: &Charter, at: usize) -> Vec<(Vec<u8>, Seat)> {
    let Some(Body::Charter(block)) = ledger.record(at).map(|r| &r.event.body) else {
        return Vec::new();
    };
    let set = block
        .change
        .iter()
        .filter_map(|(name, _, to)| to.and(name.strip_prefix(b"seat/")));
    set.filter_map(|name| Some((name.to_vec(), charter.text.seats.get(name)?.clone())))
        .collect()
}

fn seat_grant(seat: &Seat, id: Digest, made: Option<usize>, name: &[u8]) -> Grant {
    Grant {
        key: seat.key,
        caps: seat.caps.clone(),
        may_share: seat.may_share,
        max_events: None,
        at_blocks: Vec::new(),
        path: vec![id],
        sound: true,
        made,
        seat_name: name.to_vec(),
    }
}

/// The grant a share makes.
fn made_by_share(parent: &Grant, id: Digest, share: &Share, sound: bool) -> Grant {
    let mut path = parent.path.clone();
    path.push(id);
    Grant {
        key: share.key,
        caps: share.caps.clone(),
        may_share: share.may_share,
        max_events: share.max_events(),
        at_blocks: share.at_blocks(),
        path,
        sound: sound && parent.sound,
        made: parent.made,
        seat_name: parent.seat_name.clone(),
    }
}
