//! The set of events, the lines of charter blocks, and what is fixed about each event when it arrives (§3,
//! blocks §2, §3, §5).

use crate::adopt::{self, Elector, Electorate};
use crate::bits::Bits;
use crate::charter::{self, CHARTER, Seat, Text};
use crate::event::{self, Body, CharterBlock, Event, Evidence, Report, Share, Target};
use crate::flow::Graph;
use crate::genesis::{Genesis, seat_id};
use crate::id::{Digest, EVENT};
use crate::judge::{Judgment, Version};
use crate::key::PublicKey;
use crate::manifest::Manifest;
use crate::rule::{SET_ASIDE, WAIVE};
use crate::scope::{self, Cap, Need, Range, Region};
use crate::view::View;
use std::collections::{BTreeMap, BTreeSet};

/// A path from a seat may hold this many shares.
pub const MAX_PATH: usize = 16;

/// Why bytes weren't admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// These aren't known here. With them, it may be an event.
    Missing(Vec<Digest>),
    /// It isn't an event, and nothing that comes later can make it one.
    NotAnEvent(Why),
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
    pub(crate) fn within(&self, seq: u64) -> bool {
        self.sound && self.max_events.is_none_or(|max| seq < max)
    }

    pub(crate) fn has(&self, needs: &[Need]) -> bool {
        let wanted: Vec<Cap> = needs.iter().cloned().map(Cap::from).collect();
        scope::all_inside(&wanted, &self.caps)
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
    pub(crate) pins: BTreeMap<Vec<u8>, Digest>,
    pub(crate) reach: Bits,
    /// What was closing or full in its own reach.
    pub(crate) closing: Bits,
    /// The first reports of blocks it first pinned, as they stood in its reach.
    pub(crate) reports: BTreeMap<Digest, Vec<usize>>,
    /// For each commons and height it first pinned, the reports that end shares there.
    pub(crate) ticks: BTreeMap<(Vec<u8>, u64), Vec<usize>>,
    /// Each seat it began a voice with, and that voice's sponsors.
    pub(crate) sponsors: BTreeMap<Digest, BTreeSet<Digest>>,
    /// The judgment its proposal was carried out with.
    pub(crate) judgment: Option<Judgment>,
    /// The graph in its own reach, itself left out, under the charter before it.
    pub(crate) before: Graph,
    /// Each seat it set where one was live, and the voice it continues.
    pub(crate) rotations: BTreeMap<Digest, Digest>,
}

/// A block on a commons other than the charter.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    pub(crate) commons: Vec<u8>,
    pub(crate) height: u64,
    pub(crate) prev: Digest,
    pub(crate) manifest: Manifest,
    pub(crate) change: Vec<event::Change>,
}

/// A report that is valid in its own reach.
#[derive(Clone, Debug)]
pub(crate) struct Valid {
    pub(crate) block: Digest,
    pub(crate) matched: bool,
    pub(crate) named: bool,
    /// For a report naming a proposal with exactly its change, the judgment it landed it with.
    pub(crate) judgment: Option<Judgment>,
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
    charter_of: BTreeMap<usize, usize>,
    pub(crate) blocks: BTreeMap<Digest, Block>,
    pub(crate) valid: BTreeMap<usize, Valid>,
    /// Events by the event that names them, the other way round.
    pub(crate) cited_by: Vec<Vec<usize>>,
    pub(crate) under: BTreeMap<Digest, Vec<usize>>,
    pub(crate) revokes: BTreeMap<Digest, Vec<usize>>,
    /// The voice each rotated seat continues.
    pub(crate) voices: BTreeMap<Digest, Digest>,
    /// The version each piece of evidence was made on.
    pub(crate) versions: BTreeMap<usize, Version>,
    /// Events that carry a definition, by its id: proposals and obligation events.
    pub(crate) definitions: BTreeMap<Digest, Vec<usize>>,
    /// Evidence, by the obligation it is offered toward.
    pub(crate) evidence: BTreeMap<Digest, Vec<usize>>,
    pub(crate) obligation_events: Vec<usize>,
    /// Proposals whose own list has a standing obligation.
    pub(crate) standing: Vec<usize>,
    pub(crate) vouches: Vec<usize>,
    pub(crate) asides: Vec<usize>,
}

impl Ledger {
    /// An empty ledger.
    pub fn new(genesis: Genesis) -> Self {
        let mut ledger = Ledger {
            records: Vec::new(),
            index: BTreeMap::new(),
            grants: BTreeMap::new(),
            charters: Vec::new(),
            charter_of: BTreeMap::new(),
            blocks: BTreeMap::new(),
            valid: BTreeMap::new(),
            cited_by: Vec::new(),
            under: BTreeMap::new(),
            revokes: BTreeMap::new(),
            voices: BTreeMap::new(),
            versions: BTreeMap::new(),
            definitions: BTreeMap::new(),
            evidence: BTreeMap::new(),
            obligation_events: Vec::new(),
            standing: Vec::new(),
            vouches: Vec::new(),
            asides: Vec::new(),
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
            pins: genesis
                .text
                .commons
                .iter()
                .map(|c| (c.clone(), genesis.id))
                .collect(),
            reach: Bits::default(),
            closing: Bits::default(),
            reports: BTreeMap::new(),
            ticks: BTreeMap::new(),
            sponsors: BTreeMap::new(),
            judgment: None,
            before: Graph::default(),
            rotations: BTreeMap::new(),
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

    pub(crate) fn charter(&self, at: usize) -> Option<&Charter> {
        self.charters.get(at)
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

    /// Admits an event from the wire. Admitting one twice changes nothing.
    ///
    /// Whether bytes are an event depends only on them and on what they refer to, never on what else is
    /// held or when they came.
    pub fn admit(&mut self, wire: &[u8]) -> Result<Digest, Refused> {
        let never = |why| Err(Refused::NotAnEvent(why));
        let Some((bytes, signature)) = Event::open(wire) else {
            return never(Why::Bytes);
        };
        let Some(event) = Event::read(&bytes) else {
            return never(Why::Bytes);
        };
        if event.ledger != self.genesis.id {
            return never(Why::Ledger);
        }
        let mut names = event.refs();
        names.remove(&self.genesis.id);
        let known = |id: &Digest| self.index.contains_key(id) || self.grants.contains_key(id);
        let missing: Vec<Digest> = names.iter().filter(|id| !known(id)).copied().collect();
        if !missing.is_empty() {
            return Err(Refused::Missing(missing));
        }
        let Some(grant) = self.grants.get(&event.under) else {
            return never(Why::Grant);
        };
        let prev = event.prev.and_then(|id| self.position(&id));
        if !self.follows(&event, prev) {
            return never(Why::Chain);
        }
        if !grant.key.verify(EVENT, &bytes, &signature) {
            return never(Why::Signature);
        }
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
            covered,
            refs,
            prev,
            line,
        });
        self.cited_by.push(Vec::new());
        let charter = match &self.records.get(at).map(|r| r.event.body.clone()) {
            Some(Body::Charter(block)) => match self.charter_block(at, block, line) {
                Some(charter) => Some(charter),
                None => {
                    self.records.pop();
                    self.cited_by.pop();
                    return never(Why::Charter);
                }
            },
            _ => None,
        };
        self.index.insert(id, at);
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
            Body::Evidence(evidence) => {
                self.evidence
                    .entry(evidence.obligation)
                    .or_default()
                    .push(at);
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
            self.charters.push(charter);
            self.settle_charter(index);
        }
        if let Some(Body::Block(report)) = self.records.get(at).map(|r| r.event.body.clone()) {
            self.report(at, &report);
        }
        Ok(id)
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
            _ => true,
        }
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
        let may = grant.may_share && grant.max_events.is_none() && grant.path.len() <= MAX_PATH;
        may && scope::all_inside(&share.caps, &grant.caps)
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
    /// held.
    pub(crate) fn closure(&self, start: impl IntoIterator<Item = usize>) -> Bits {
        let mut found = Bits::default();
        let mut waiting: Vec<usize> = start.into_iter().collect();
        while let Some(at) = waiting.pop() {
            if found.add(at)
                && let Some(record) = self.records.get(at)
            {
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

    /// Whether a charter block, judged in its own reach, is valid, and what it means.
    fn charter_block(&self, at: usize, block: &CharterBlock, line: usize) -> Option<Charter> {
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
        let mut judgment = None;
        let mut proposed = None;
        let (change, contents) = match block.proposal {
            None => (Vec::new(), Vec::new()),
            Some(id) => {
                let p = self.position(&id)?;
                let Body::Proposal(proposal) = &self.record(p)?.event.body else {
                    return None;
                };
                let judged = view.judgment(p, None);
                if proposal.commons != CHARTER || !judged.open {
                    return None;
                }
                judgment = Some((*judged).clone());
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
        reach.add(at);
        Some(Charter {
            at: Some(at),
            up: Some(line),
            height: before.height.saturating_add(1),
            text,
            live,
            ends,
            named,
            pins,
            reach,
            closing: Bits::default(),
            reports: BTreeMap::new(),
            ticks: BTreeMap::new(),
            sponsors: begun,
            judgment,
            before: Graph::default(),
            rotations,
        })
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
        let voice = |seat: &Digest| {
            rotations
                .get(seat)
                .or_else(|| self.voices.get(seat))
                .copied()
                .unwrap_or(*seat)
        };
        let mut electorate = Electorate::default();
        let sponsored = self
            .path(line)
            .into_iter()
            .filter_map(|c| self.charter(c))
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
        let mut ticks = BTreeMap::new();
        let mut before = Graph::default();
        {
            let view = View::new(self, own.clone(), up);
            if charter.at.is_some() {
                before = (*view.graph()).clone();
            }
            for (commons, pin) in &charter.pins {
                let last = self
                    .charter(up)
                    .and_then(|c| c.pins.get(commons))
                    .copied()
                    .unwrap_or(self.genesis.id);
                for block in self.back(pin) {
                    if block == last {
                        break;
                    }
                    let height = self.blocks.get(&block).map_or(0, |b| b.height);
                    reports.insert(block, view.reports_of(&block));
                    ticks.insert((commons.clone(), height), view.ticks(commons, height));
                }
            }
        }
        if let Some(charter) = self.charters.get_mut(index) {
            charter.reports = reports;
            charter.ticks = ticks;
            charter.before = before;
        }
        let closing: Bits = {
            let view = View::new(self, reach.clone(), index);
            reach
                .iter()
                .filter(|at| view.level_at(*at) > crate::Level::None)
                .collect()
        };
        if let Some(charter) = self.charters.get_mut(index) {
            charter.closing = closing;
        }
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

    /// Judges a report in its own reach.
    fn report(&mut self, at: usize, report: &Report) {
        let Some(record) = self.record(at) else {
            return;
        };
        let line = record.line;
        let Some(grant) = self.grants.get(&record.event.under) else {
            return;
        };
        let mut own = self.closure([at]);
        let full_reach = own.clone();
        own.remove(at);
        let judged = {
            let whole = View::new(self, full_reach, line);
            let view = View::new(self, own, line);
            if grant.ends_by_block(self) || whole.level_at(at) != crate::Level::Full {
                return;
            }
            view.judge_report(at, report)
        };
        let Some((block, matched, judgment)) = judged else {
            return;
        };
        let named = report
            .proposal
            .and_then(|p| self.event(&p))
            .is_some_and(|e| matches!(e.body, Body::Proposal(_)));
        if !self.blocks.contains_key(&block)
            && let Some(prev) = self.manifest_of(&report.prev)
            && let Some(manifest) = prev.apply(&report.change)
        {
            self.blocks.insert(
                block,
                Block {
                    commons: report.commons.clone(),
                    height: report.height,
                    prev: report.prev,
                    manifest,
                    change: report.change.clone(),
                },
            );
        }
        self.valid.insert(
            at,
            Valid {
                block,
                matched,
                named,
                judgment,
            },
        );
    }

    pub(crate) fn manifest_of(&self, block: &Digest) -> Option<Manifest> {
        if *block == self.genesis.id {
            return Some(Manifest::new());
        }
        self.blocks.get(block).map(|b| b.manifest.clone())
    }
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
