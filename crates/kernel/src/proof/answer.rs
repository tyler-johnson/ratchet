//! The answer to a question in a reach (§3), the versions it needs (§6), and the prover.

use super::{Answer, Bound, First, Judgment, Question, Said, Side, Status, Unprovable, bytes};
use crate::charter::CHARTER;
use crate::event::{Body, Proposal, Report};
use crate::id::Digest;
use crate::judge::{self, At, Landing, State, Term, Tri};
use crate::ledger::{Ledger, Rejudged};
use crate::rule::Rule;
use crate::view::{Kind, Mode, Place, View};
use std::collections::{BTreeMap, BTreeSet};

type Versions = BTreeSet<u64>;

/// A certificate with rulings and bare: none bare where that can't be said.
type Certificate = (BTreeSet<Digest>, Option<BTreeSet<Digest>>);

/// The answer to a question in a view's set, which is a reach: what the kernel computes there (§3).
/// `NoSubject` where the question names nothing in it; `Held` naming the lowest version a judgment it
/// needs is under, where this kernel lacks one (§6).
pub fn answer(view: &View, question: &Question) -> Result<Answer, Unprovable> {
    let l = view.ledger;
    let said = match question {
        Question::Status { commons, block } => status(view, commons, block)?,
        Question::Decision(id) => decision(view, id)?,
        Question::Truth(id) => truth(view, id)?,
        Question::Permits(p, g) => permits(view, p, g)?,
        Question::Level(id) => {
            let level = view.level(id).ok_or(Unprovable::NoSubject)?;
            Said::Level(level, view.bare_level(id).flatten())
        }
        Question::Standing(g) => {
            if !grant_here(view, g) {
                return Err(Unprovable::NoSubject);
            }
            standing(view, g)
        }
        Question::In(id) => Said::In(here(view, id).is_some()),
    };
    Ok(Answer {
        line: l.charter_id(view.line),
        version: l.version(view.line),
        said,
        bare_version: (!l.unknown(view.line)).then(|| l.version_as(view.line, true)),
        line_marks: view.line_marks().clone(),
    })
}

/// A proof's bytes (§7): genesis, the anchors' reach less the base's as the events were found, the
/// question and its answer, and the base, if any.
pub fn prove(
    ledger: &Ledger,
    anchors: &[Digest],
    question: &Question,
    base: &[Digest],
) -> Result<Vec<u8>, Unprovable> {
    if anchors.is_empty() || anchors.len() > super::MAX_ANCHORS {
        return Err(Unprovable::Anchors);
    }
    let position = |id: &Digest| ledger.position(id).ok_or(Unprovable::NotHeld);
    let base_at: Vec<usize> = base.iter().map(position).collect::<Result<_, _>>()?;
    for a in anchors {
        position(a)?;
    }
    let view = ledger.reach(anchors).ok_or(Unprovable::TwoLines)?;
    let said = answer(&view, question)?;
    let left = ledger.closure(base_at);
    let mut events: Vec<(Digest, crate::cbor::Value)> = Vec::new();
    for at in view.set.iter().filter(|at| !left.has(*at)) {
        let record = ledger.record(at).ok_or(Unprovable::NotHeld)?;
        let wire = crate::cbor::decode(&record.wire).map_err(|_| Unprovable::NotHeld)?;
        events.push((record.event.id, wire));
    }
    events.sort_by_key(|a| a.0);
    let anchors: BTreeSet<Digest> = anchors.iter().copied().collect();
    let base: BTreeSet<Digest> = base.iter().copied().collect();
    let base = (!base.is_empty()).then_some(&base);
    Ok(bytes::write(
        ledger.genesis().bytes(),
        &anchors,
        &events,
        question,
        &said,
        base,
    ))
}

// ---- what the answer is about

/// An event in the reach.
fn here(view: &View, id: &Digest) -> Option<usize> {
    let at = view.ledger.position(id)?;
    view.set.has(at).then_some(at)
}

fn proposal_here<'a>(view: &View<'a>, id: &Digest) -> Option<(usize, &'a Proposal)> {
    let at = here(view, id)?;
    match &view.ledger.record(at)?.event.body {
        Body::Proposal(p) => Some((at, p)),
        _ => None,
    }
}

/// A grant in the reach: a seat whose charter block is in it, genesis's always, or a share whose event
/// is.
fn grant_here(view: &View, g: &Digest) -> bool {
    let l = view.ledger;
    let Some(grant) = l.grants.get(g) else {
        return false;
    };
    if grant.path.len() == 1 && grant.path.first() == Some(g) {
        let block = grant.made.and_then(|c| l.charter(c)).and_then(|c| c.at);
        return block.is_none_or(|at| view.set.has(at));
    }
    here(view, g).is_some()
}

fn report_of(l: &Ledger, at: usize) -> Option<&Report> {
    match &l.record(at)?.event.body {
        Body::Block(report) => Some(report),
        _ => None,
    }
}

// ---- versions (§6)

/// Held, naming the lowest version wanted that this kernel lacks.
fn hold(l: &Ledger, versions: &Versions) -> Result<(), Unprovable> {
    match versions.iter().find(|v| l.lacks(**v)) {
        Some(v) => Err(Unprovable::Held(*v)),
        None => Ok(()),
    }
}

/// The versions a judgment under a charter needs: with rulings, both halves; bare, the bare one.
fn both(l: &Ledger, charter: usize, bare: bool) -> Versions {
    let mut out = BTreeSet::from([l.version_as(charter, bare)]);
    if !bare && !l.unknown(charter) {
        out.insert(l.version_as(charter, true));
    }
    out
}

/// Whether a first report names a proposal of its own commons, as valid in the view's pass.
fn on_commons(view: &View, at: usize) -> bool {
    let named = view.seen(at).is_some_and(|v| v.named);
    named && report_of(view.ledger, at).is_some_and(|r| !view.ledger.names_other(r))
}

/// In the view's pass, the versions a block's status needs: each first report's naming a proposal of
/// its commons, and each judgment again at its first pin, under the charter its synced set ends at.
fn side_versions(view: &View, commons: &[u8], block: &Digest) -> Versions {
    let l = view.ledger;
    let bare = view.mode == Mode::Bare;
    let mut out = BTreeSet::new();
    let first: Vec<usize> = view
        .reports_of(block)
        .into_iter()
        .filter(|at| on_commons(view, *at))
        .collect();
    for at in &first {
        if let Some(record) = l.record(*at) {
            out.extend(both(l, record.line, bare));
        }
    }
    if let Some(pin) = view.first_pin_at(block) {
        // The pin is judged under the version in force before it (P277). A pin only closes, so where the
        // first reports alone leave the block unmatched or uncertified, that version can't change it (P350).
        if !matches!(view.status(block), "unmatched" | "uncertified") {
            let before = l.charter(pin).and_then(|c| c.up).unwrap_or(0);
            out.insert(l.version_as(before, bare));
        }
        let height = l.blocks.get(block).map_or(0, |b| b.height);
        l.rejudge_in(
            pin,
            commons,
            height,
            &first,
            view.mode,
            &mut |_, last, _| {
                out.extend(both(l, last, bare));
            },
        );
    }
    out
}

/// Where the bare line is unknown, the bare view of the first charter block on its known part that pins a
/// block's commons at its height or above: there its bare status was fixed.
fn fixed<'a>(view: &View<'a>, commons: &[u8], height: u64) -> Option<View<'a>> {
    let l = view.ledger;
    for c in view.path.iter().skip(1).copied() {
        let twin = l.bare_charter(c)?;
        let pinned = twin.pins.get(commons);
        if pinned.is_some_and(|pin| l.depth(pin) as u64 >= height) {
            return Some(View::in_mode(l, twin.reach.clone(), c, Mode::Bare));
        }
    }
    None
}

/// The versions a block's status needs, either way: with rulings, each first report's own judgment and
/// each judgment again at its pin, both halves; bare, the bare line's, or where it is unknown, those fixed
/// before it.
fn status_versions(view: &View, commons: &[u8], block: &Digest) -> Versions {
    let l = view.ledger;
    if !l.lacks_some() {
        return BTreeSet::new();
    }
    let mut out = side_versions(view, commons, block);
    if !l.unknown(view.line) {
        out.extend(side_versions(view.sibling(Kind::Full), commons, block));
    } else {
        let height = l.blocks.get(block).map_or(0, |b| b.height);
        if let Some(bare) = fixed(view, commons, height) {
            out.extend(side_versions(&bare, commons, block));
        }
    }
    out
}

/// In the view's pass, the blocks on the chain from the first up to the first matched (or, bare,
/// unknown) one whose first reports name a proposal, those whose first reports name it.
fn chain_needs(view: &View, id: &Digest, proposal: &Proposal) -> Vec<Digest> {
    let l = view.ledger;
    let commons = proposal.commons.as_slice();
    if commons == CHARTER || view.tip().is_none_or(|c| !c.pins.contains_key(commons)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for block in view.chain_of(commons).iter().skip(1) {
        let names = view
            .reports_of(block)
            .into_iter()
            .any(|r| report_of(l, r).is_some_and(|report| report.proposal == Some(*id)));
        if !names {
            continue;
        }
        out.push(*block);
        if matches!(view.status(block), "matched" | "unknown") {
            break;
        }
    }
    out
}

/// The versions finding where a proposal landed needs: the status, both ways, of each block the walk
/// with rulings reads, and of each the bare walk reads, on the bare line, or where it is unknown, on its
/// known part for a landing fixed there (A218).
fn chain_versions(view: &View, id: &Digest, p: usize, proposal: &Proposal) -> Versions {
    let l = view.ledger;
    if !l.lacks_some() {
        return BTreeSet::new();
    }
    let mut blocks = chain_needs(view, id, proposal);
    if !l.unknown(view.line) {
        blocks.extend(chain_needs(view.sibling(Kind::Full), id, proposal));
    } else if view.bare_landed(p, proposal) != Landing::Unknown {
        let known = view
            .path
            .iter()
            .copied()
            .take_while(|c| !l.unknown(*c))
            .last();
        if let Some((c, charter)) = known.and_then(|c| Some((c, l.charter(c)?))) {
            let bare = View::in_mode(l, charter.reach.clone(), c, Mode::Bare);
            blocks.extend(chain_needs(&bare, id, proposal));
        }
    }
    let mut out = BTreeSet::new();
    for block in &blocks {
        out.extend(status_versions(view, &proposal.commons, block));
    }
    out
}

// ---- judgments as answers show them

fn code(state: Option<State>) -> Option<u8> {
    state.map(|s| match s {
        State::Unmet => 0,
        State::Met => 1,
        State::Refuted => 2,
        State::Disputed => 3,
        State::Waived => 4,
        State::Unknown | State::UnknownNotMet => 5,
    })
}

fn tri(value: Tri) -> Option<bool> {
    match value {
        Tri::True => Some(true),
        Tri::False => Some(false),
        Tri::Unknown => None,
    }
}

fn shown(judged: &judge::Judgment, (certificate, bare_certificate): Certificate) -> Judgment {
    let bound = |s: &judge::Judged| Bound {
        state: code(s.state),
        bare: code(s.bare),
        mark: s.mark.clone(),
    };
    Judgment {
        open: judged.open,
        bare: tri(judged.bare),
        mark: judged.mark.clone(),
        obligations: judged
            .states
            .iter()
            .map(|(id, s)| (*id, bound(s)))
            .collect(),
        certificate,
        bare_certificate,
    }
}

/// A judgment's certificate (§3, verdicts §5) where it is made, in a view and at a place: with rulings,
/// every current verdict of every `certified` term of the rule in force; bare, of every term of the bare
/// rule, none where the bare line is unknown or any verdict of a term has unknown currency (P146, P153);
/// empty where the version can't be judged there (Q109).
fn certificate<'a>(view: &View<'a>, p: usize, at: At) -> Certificate {
    let l = view.ledger;
    let Some(Body::Proposal(proposal)) = l.record(p).map(|r| &r.event.body) else {
        return (BTreeSet::new(), Some(BTreeSet::new()));
    };
    let terms = |v: &View<'a>| -> Vec<Term<'a>> {
        let terms = v.certified_terms(p, &proposal.commons);
        let term = |t: &'a Rule| match t {
            Rule::Certified { seats, apart, .. } => Some(Term {
                seats,
                apart: *apart,
            }),
            _ => None,
        };
        terms.into_iter().filter_map(term).collect()
    };
    let ids = |used: BTreeSet<usize>| -> BTreeSet<Digest> {
        used.into_iter()
            .filter_map(|k| l.record(k).map(|r| r.event.id))
            .collect()
    };
    let mut ruled = BTreeSet::new();
    if l.judges_under(view.line) {
        for term in terms(view) {
            ruled.extend(ids(view.judges(term, p, proposal, at).used));
        }
    }
    if l.unknown(view.line) {
        return (ruled, None);
    }
    let mut bare = BTreeSet::new();
    if l.judges_under_as(view.line, true) {
        let sibling = view.sibling(Kind::Full);
        for term in terms(sibling) {
            let judges = sibling.judges(term, p, proposal, at);
            if !judges.unsure.is_empty() {
                return (ruled, None);
            }
            bare.extend(ids(judges.used));
        }
    }
    (ruled, Some(bare))
}

fn at_place((_, below, maker, _, _): Place) -> At {
    At { below, maker }
}

/// The judgment made at a landing or report, as its event stored it, and its certificate made where it
/// was: in the event's reach without itself, its maker apart.
fn landed(view: &View, ev: usize) -> Option<Judgment> {
    let judged = view.landing(ev, Kind::Full)?;
    let (there, place) = view.landing_place(ev)?;
    Some(shown(
        &judged,
        certificate(&there, place.0, at_place(place)),
    ))
}

/// Whether a block of a commons at a height is settled on the view's line: a charter block on it pins the
/// commons at that height or above (§4).
fn settled(view: &View, commons: &[u8], height: u64) -> bool {
    let l = view.ledger;
    view.path.iter().skip(1).any(|c| {
        let pin = l.charter(*c).and_then(|c| c.pins.get(commons));
        pin.is_some_and(|pin| l.depth(pin) as u64 >= height)
    })
}

fn status_code(found: &str) -> Option<Status> {
    match found {
        "matched" => Some(Status::Matched),
        "unmatched" => Some(Status::Unmatched),
        "uncertified" => Some(Status::Uncertified),
        _ => None,
    }
}

// ---- each answer

fn status(view: &View, commons: &[u8], block: &Digest) -> Result<Said, Unprovable> {
    let l = view.ledger;
    let pinned = view.tip().is_some_and(|c| c.pins.contains_key(commons));
    let of_commons = l.blocks.get(block).is_some_and(|b| b.commons == commons);
    let reported = l.reports.get(block).into_iter().flatten();
    let reported = reported.into_iter().any(|at| view.set.has(*at));
    if commons == CHARTER || !pinned || !of_commons || !reported {
        return Err(Unprovable::NoSubject);
    }
    hold(l, &status_versions(view, commons, block))?;
    let height = l.blocks.get(block).map_or(0, |b| b.height);
    let first = view.reports_of(block);
    // The first pin's judgments again, each with its certificate made in the view it is judged in.
    let mut again: BTreeMap<usize, Judgment> = BTreeMap::new();
    let rejudged = view.rejudged_of(block);
    if let Some(pin) = view.first_pin_at(block).filter(|_| !rejudged.is_empty()) {
        l.rejudge_in(
            pin,
            commons,
            height,
            &first,
            Mode::Ruled,
            &mut |j, _, there| {
                let stored = rejudged.iter().find(|(r, _)| *r == j).map(|(_, r)| r);
                if let (Some((there, place)), Some(Rejudged::Judged(full, ..))) = (there, stored) {
                    let cert = certificate(there, place.0, at_place(place));
                    again.insert(j, shown(full, cert));
                }
            },
        );
    }
    // And its judgments with the blocks below read as final, the same way (P265).
    let mut last: BTreeMap<usize, Judgment> = BTreeMap::new();
    if let Some(pin) = view.first_pin_at(block) {
        let mut differs = BTreeMap::new();
        for (j, stored) in view.finals_of(block) {
            let there = l.final_view(pin, commons, height, *j, Mode::Ruled, &mut differs);
            if let (Some((there, place)), Rejudged::Judged(full, ..)) = (there, stored) {
                let cert = certificate(&there, place.0, at_place(place));
                last.insert(*j, shown(full, cert));
            }
        }
    }
    let mut reports = BTreeMap::new();
    for at in first {
        let (Some(record), Some(report)) = (l.record(at), report_of(l, at)) else {
            continue;
        };
        let named = l.valid.get(&at).is_some_and(|v| v.named);
        let row = if !named {
            First {
                proposal: None,
                own: None,
                again: None,
                last: None,
            }
        } else if l.names_other(report) {
            First {
                proposal: report.proposal,
                own: None,
                again: None,
                last: None,
            }
        } else {
            First {
                proposal: report.proposal,
                own: landed(view, at),
                again: again.remove(&at),
                last: last.remove(&at),
            }
        };
        reports.insert(record.event.id, row);
    }
    let found = view.status(block);
    let status = status_code(found).ok_or(Unprovable::Held(l.version(view.line)))?;
    Ok(Said::Status {
        status,
        bare: status_code(view.bare_status(block)),
        settled: settled(view, commons, height),
        on_chain: view.chain_of(commons).iter().any(|b| b == block),
        reports,
        marks: view.marks(block),
    })
}

fn decision(view: &View, id: &Digest) -> Result<Said, Unprovable> {
    let l = view.ledger;
    let (p, proposal) = proposal_here(view, id).ok_or(Unprovable::NoSubject)?;
    let mut versions = chain_versions(view, id, p, proposal);
    let ruled = view.landed_at(p, proposal);
    let bare = view.bare_landed(p, proposal);
    for side in [ruled, bare] {
        let charter = match side {
            Landing::Unknown | Landing::Held => continue,
            Landing::None => view.line,
            Landing::At(ev) => match view.landing_place(ev) {
                Some((there, _)) => there.line,
                None => continue,
            },
        };
        versions.extend(both(l, charter, false));
    }
    hold(l, &versions)?;
    let side = |landing: Landing| -> Option<Side> {
        match landing {
            Landing::Unknown | Landing::Held => None,
            Landing::None => {
                let place = (p, None, None, false, true);
                let judged = view.judged_kind(place, Kind::Full);
                Some(Side::Stands(shown(
                    &judged,
                    certificate(view, p, at_place(place)),
                )))
            }
            Landing::At(ev) => {
                let record = l.record(ev)?;
                let settled = match &record.event.body {
                    Body::Block(report) => settled(view, &proposal.commons, report.height),
                    _ => true,
                };
                Some(Side::Landed {
                    by: record.event.id,
                    settled: proposal.commons == CHARTER || settled,
                    judgment: landed(view, ev)?,
                })
            }
        }
    };
    let marks = if ruled == bare {
        BTreeSet::new()
    } else {
        view.landing_marks(proposal, Kind::Full)
    };
    Ok(Said::Decision {
        ruled: Box::new(side(ruled).ok_or(Unprovable::Held(l.version(view.line)))?),
        bare: side(bare).map(Box::new),
        marks,
    })
}

fn truth(view: &View, id: &Digest) -> Result<Said, Unprovable> {
    let l = view.ledger;
    let at = here(view, id).ok_or(Unprovable::NoSubject)?;
    let record = l.record(at).ok_or(Unprovable::NoSubject)?;
    let Body::Verdict(verdict) = &record.event.body else {
        return Err(Unprovable::NoSubject);
    };
    let found = l.truths.get(&at).ok_or(Unprovable::NoSubject)?;
    let Some(truth) = found.truth else {
        return Err(Unprovable::Held(l.version(record.line)));
    };
    // The judged decision it states, in its own reach, where its `at` names a block it can be judged
    // on; bare unknown onto a block of another commons the bare chain doesn't hold there (A266).
    let judged = (|| {
        let p = l.position(&verdict.proposal)?;
        let Body::Proposal(proposal) = &l.record(p)?.event.body else {
            return None;
        };
        let mut own = l.closure([at]);
        own.remove(at);
        let line = record.line;
        let view = View::new(l, own.clone(), line);
        let charter = proposal.commons == CHARTER;
        let below = if charter {
            if verdict.at != l.charter_id(l.last_change(line)) {
                return None;
            }
            None
        } else {
            view.tip()?.pins.get(&proposal.commons)?;
            let chain = view.chain_of(&proposal.commons);
            Some(
                chain
                    .iter()
                    .position(|b| *b == verdict.at)?
                    .saturating_add(1),
            )
        };
        let place = (p, below, None, true, false);
        let judged = if !charter && !found.on_bare_chain {
            View::off_bare(l, own, line).judged_kind(place, Kind::Full)
        } else {
            view.judged_kind(place, Kind::Full)
        };
        Some(shown(&judged, (BTreeSet::new(), Some(BTreeSet::new()))))
    })();
    Ok(Said::Truth(truth, judged))
}

fn permits(view: &View, id: &Digest, g: &Digest) -> Result<Said, Unprovable> {
    let l = view.ledger;
    let (p, proposal) = proposal_here(view, id).ok_or(Unprovable::NoSubject)?;
    if !grant_here(view, g) {
        return Err(Unprovable::NoSubject);
    }
    hold(l, &both(l, view.line, false))?;
    let mut judged = None;
    if proposal.commons != CHARTER && view.could_report(g, &proposal.commons) {
        let below = view.chain_of(&proposal.commons).len();
        let place = (p, Some(below), view.maker(g), false, false);
        let found = view.judged_kind(place, Kind::Full);
        judged = Some(shown(&found, certificate(view, p, at_place(place))));
    }
    Ok(Said::Permits(
        view.permits(id, g),
        judged,
        tri(view.permits_bare(id, g)),
    ))
}

/// Whether a grant's next event, reaching the view's set, would be full there so far as its grant goes
/// (§3): sound, within `max-events`, no cut on any grant of its path, every share on its path full, its
/// chain unbranched, and bare, its seat no phantom.
fn stands(view: &View, g: &Digest) -> bool {
    let l = view.ledger;
    let Some(grant) = l.grants.get(g) else {
        return false;
    };
    let mine = l.under.get(g).into_iter().flatten();
    let next = mine
        .filter(|at| view.set.has(**at))
        .filter_map(|at| l.record(*at).map(|r| r.event.seq.saturating_add(1)))
        .max()
        .unwrap_or(0);
    let uncut = grant.path.iter().all(|q| view.cuts(q).is_empty());
    let full = grant.path.iter().skip(1).all(|q| {
        l.position(q)
            .is_some_and(|at| view.set.has(at) && view.full(at, false))
    });
    let phantom = view.mode == Mode::Bare && grant.path.first().is_some_and(|s| l.phantom(s));
    grant.within(next) && uncut && full && view.branch(g).is_none() && !phantom
}

fn standing(view: &View, g: &Digest) -> Said {
    let l = view.ledger;
    let caps = l
        .grants
        .get(g)
        .filter(|grant| grant.sound)
        .map(|grant| grant.caps.clone())
        .unwrap_or_default();
    let bare = (!l.unknown(view.line)).then(|| stands(view.sibling(Kind::Full), g));
    Said::Standing(stands(view, g), caps, bare)
}
