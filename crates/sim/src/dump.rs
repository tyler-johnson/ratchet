//! A canonical text of everything a kernel's public API says about a world, and the orders it is
//! admitted in.
//!
//! Everything is keyed by an id or a digest, never by when it arrived, so any two orders that should
//! agree give the same text, and so do two kernels that behave alike.

use crate::OneWay;
use crate::Rng;
use crate::world::World;
use kernel::{Body, Digest, Event, Genesis, Judgment, Ledger, Refused, View};
use std::collections::{BTreeMap, BTreeSet};

/// What was learned along the way: which parts of the kernel the world reached.
pub type Features = BTreeSet<String>;

/// Bytes offered, read once.
pub struct Offered {
    /// The bytes.
    pub wire: Vec<u8>,
    /// Their digest, which keys them.
    pub key: Digest,
    /// The event they would be, if they read as one.
    pub event: Option<Event>,
    /// The offered bytes whose events these refer to.
    pub deps: Vec<usize>,
}

/// Reads every offered wire, and what each refers to among the others.
pub fn read(world: &World) -> Vec<Offered> {
    let mut offered: Vec<Offered> = world
        .wires
        .iter()
        .map(|wire| Offered {
            wire: wire.clone(),
            key: Digest::of("wire", wire),
            event: Event::open(wire).and_then(|(bytes, _)| Event::read(&bytes)),
            deps: Vec::new(),
        })
        .collect();
    let mut by_id: BTreeMap<Digest, Vec<usize>> = BTreeMap::new();
    for (n, o) in offered.iter().enumerate() {
        if let Some(e) = &o.event {
            by_id.entry(e.id).or_default().push(n);
        }
    }
    for o in &mut offered {
        let Some(e) = &o.event else {
            continue;
        };
        let mut refs = e.refs();
        if let Body::Verdict(v) = &e.body {
            refs.insert(v.at);
        }
        o.deps = refs
            .iter()
            .filter_map(|r| by_id.get(r))
            .flatten()
            .copied()
            .collect();
    }
    offered
}

/// An order in which everything comes after what it refers to.
pub fn topological(offered: &[Offered], rng: &mut Rng) -> Vec<usize> {
    let n = offered.len();
    let mut waiting = vec![0usize; n];
    let mut users: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, o) in offered.iter().enumerate() {
        for d in &o.deps {
            if *d != i {
                waiting[i] += 1;
                users[*d].push(i);
            }
        }
    }
    let mut ready: Vec<usize> = (0..n).filter(|i| waiting[*i] == 0).collect();
    let mut out = Vec::with_capacity(n);
    while !ready.is_empty() {
        let at = rng.below(ready.len());
        let next = ready.swap_remove(at);
        out.push(next);
        for u in &users[next] {
            waiting[*u] -= 1;
            if waiting[*u] == 0 {
                ready.push(*u);
            }
        }
    }
    out
}

/// Any order at all.
pub fn shuffled(offered: &[Offered], rng: &mut Rng) -> Vec<usize> {
    let mut out: Vec<usize> = (0..offered.len()).collect();
    rng.shuffle(&mut out);
    out
}

/// A ledger, for the full kernel or one that lacks versions.
pub fn ledger(world: &World, lacking: Option<&[u64]>) -> Ledger {
    let genesis = Genesis::read(&world.genesis).expect("the world's genesis reads");
    match lacking {
        Some(versions) => Ledger::implementing(genesis, versions),
        None => Ledger::new(genesis),
    }
}

/// What an admitted event's arrival makes known: its id, and the seats a charter block sets.
fn makers(offered: &[Offered]) -> BTreeMap<Digest, Digest> {
    let mut out = BTreeMap::new();
    for o in offered {
        let Some(e) = &o.event else {
            continue;
        };
        out.insert(e.id, e.id);
        if let Body::Charter(block) = &e.body {
            for (name, _, to) in &block.change {
                if let (Some(seat), Some(_)) = (name.strip_prefix(b"seat/"), to) {
                    out.insert(kernel::genesis::seat_id(&e.id, seat), e.id);
                }
            }
        }
    }
    out
}

/// Offers bytes in an order. What is missing something waits, as a member's kernel holds it, and is
/// offered again when the event that makes what it waits for arrives.
pub fn admit(ledger: &mut Ledger, offered: &[Offered], order: &[usize]) {
    let makers = makers(offered);
    let mut parked: BTreeMap<Digest, Vec<usize>> = BTreeMap::new();
    for &first in order {
        let mut work = vec![first];
        while let Some(i) = work.pop() {
            match ledger.admit(&offered[i].wire) {
                Ok(id) => {
                    if let Some(more) = parked.remove(&id) {
                        work.extend(more);
                    }
                }
                Err(Refused::Missing(missing)) => {
                    let wait = missing.iter().find_map(|m| makers.get(m));
                    if let Some(m) = wait {
                        parked.entry(*m).or_default().push(i);
                    }
                }
                Err(_) => {}
            }
        }
    }
}

/// A digest, shortened for the text.
pub fn short(d: &Digest) -> String {
    h(d)
}

fn h(d: &Digest) -> String {
    let full = d.to_string();
    full.get(2..26).unwrap_or(&full).to_string()
}

fn set<'a>(items: impl IntoIterator<Item = &'a Digest>) -> String {
    let parts: Vec<String> = items.into_iter().map(h).collect();
    format!("[{}]", parts.join(","))
}

fn judgment(j: Option<&Judgment>, f: &mut Features) -> String {
    let Some(j) = j else {
        return "none".into();
    };
    let bare = crate::text(&j.bare);
    let mut s = format!("open={} bare={bare} mark={}", j.open, set(&j.mark));
    if j.open {
        f.insert("judged: open".into());
    }
    if crate::text(&j.open) != bare {
        f.insert("judged: decision marked".into());
    }
    for (id, st) in &j.states {
        s.push_str(&format!(
            " {}:{}/{}",
            h(id),
            st.state.label(),
            st.bare.label()
        ));
        if !st.mark.is_empty() {
            s.push_str(&format!(" m{}", set(&st.mark)));
        }
        s.push_str(&format!(" c{}", set(&st.current)));
        f.insert(format!("state: {}", st.state.label()));
        if st.state != st.bare {
            f.insert("state: marked".into());
        }
    }
    s
}

fn counted(
    c: Option<Vec<[BTreeSet<Digest>; 2]>>,
    f: &mut Features,
    all: &mut BTreeSet<Digest>,
) -> String {
    let Some(c) = c else {
        return "none".into();
    };
    let terms: Vec<String> = c
        .iter()
        .map(|[ruled, bare]| {
            all.extend(ruled.iter().chain(bare).copied());
            if !ruled.is_empty() {
                f.insert("certified: verdicts counted".into());
            }
            if ruled != bare {
                f.insert("certified: counted bare differs".into());
            }
            format!("{}/{}", set(ruled), set(bare))
        })
        .collect();
    format!("[{}]", terms.join(" "))
}

/// What the dump reads from the world, by id.
struct Index {
    events: Vec<Digest>,
    proposals: Vec<(Digest, Vec<u8>)>,
    /// Blocks, with their admitted reports.
    blocks: BTreeMap<Digest, Vec<Digest>>,
    /// Admitted reports naming a proposal: the report, its grant, the proposal and the height.
    landings: Vec<(Digest, Digest, Digest, usize)>,
    /// Admitted charter blocks naming a proposal: the block, its grant and the proposal.
    carried: Vec<(Digest, Digest, Digest)>,
}

fn index(offered: &[Offered], ledger: &Ledger, f: &mut Features) -> Index {
    let mut x = Index {
        events: Vec::new(),
        proposals: Vec::new(),
        blocks: BTreeMap::new(),
        landings: Vec::new(),
        carried: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    for o in offered {
        let Some(e) = &o.event else {
            continue;
        };
        if ledger.event(&e.id).is_none() || !seen.insert(e.id) {
            continue;
        }
        x.events.push(e.id);
        let kind = match &e.body {
            Body::Share(_) => "share",
            Body::Unshare(_) => "unshare",
            Body::Proposal(p) => {
                x.proposals.push((e.id, p.commons.clone()));
                if p.commons == kernel::CHARTER {
                    "charter proposal"
                } else {
                    "proposal"
                }
            }
            Body::Ruling { action, .. } => match action.as_slice() {
                b"approve" => "approval",
                b"veto" => "veto",
                b"waive" => "waiver",
                b"set-aside" => "set-aside",
                _ => "other ruling",
            },
            Body::Charter(block) => {
                if let Some(p) = block.proposal {
                    x.carried.push((e.id, e.under, p));
                    "charter block"
                } else {
                    "checkpoint"
                }
            }
            Body::Block(report) => {
                x.blocks.entry(report.id()).or_default().push(e.id);
                if let Some(p) = report.proposal {
                    x.landings.push((e.id, e.under, p, report.height as usize));
                }
                "report"
            }
            Body::Obligation { .. } => "obligation",
            Body::Evidence(ev) => match ev.outcome {
                kernel::Outcome::Pass => "evidence: pass",
                kernel::Outcome::Fail => "evidence: fail",
                kernel::Outcome::Unable => "evidence: unable",
            },
            Body::Vouch(_) => "vouch",
            Body::Verdict(_) => "verdict",
            Body::Unknown(_) | Body::UnknownDigest(_) => "unknown kind",
        };
        f.insert(format!("admitted: {kind}"));
    }
    x.events.sort();
    x.proposals.sort();
    x.landings.sort();
    x.carried.sort();
    x
}

/// Everything a view says.
#[allow(clippy::too_many_arguments)]
fn view(
    out: &mut Vec<String>,
    label: &str,
    v: &View,
    world: &World,
    x: &Index,
    f: &mut Features,
    all: &mut BTreeSet<Digest>,
    acts: bool,
) {
    out.push(format!("{label} charter {}", set(&v.charter())));
    out.push(format!("{label} len {}", v.len()));
    let mut here = BTreeSet::new();
    for id in &x.events {
        if let Some(level) = v.level(id) {
            here.insert(*id);
            out.push(format!("{label} level {} {level:?}", h(id)));
            f.insert(format!("level: {level:?}"));
        }
    }
    let mut heights = BTreeMap::new();
    for c in &world.commons {
        let name = String::from_utf8_lossy(c);
        match v.chain(c) {
            Some((blocks, halted)) => {
                if halted {
                    f.insert("chain: halted".into());
                }
                heights.insert(c.clone(), blocks.len());
                out.push(format!(
                    "{label} chain {name} {} halted={halted}",
                    set(&blocks)
                ));
            }
            None => out.push(format!("{label} chain {name} none")),
        }
    }
    for (block, reports) in &x.blocks {
        if !reports.iter().any(|r| here.contains(r)) {
            continue;
        }
        let status = v.status(block);
        f.insert(format!("status: {status}"));
        out.push(format!("{label} status {} {status}", h(block)));
        let marks = v.marks(block);
        if !marks.is_empty() {
            f.insert("block marks".into());
        }
        out.push(format!("{label} marks {} {}", h(block), set(&marks)));
        let mut again = v.rejudged(block);
        again.sort_by_key(|(r, _)| *r);
        for (report, judged) in again {
            f.insert(
                if judged.is_some() {
                    "re-judged at a first pin"
                } else {
                    "re-judged: held"
                }
                .into(),
            );
            match &judged {
                Some(j) if !j.mark.is_empty() => {
                    f.insert("re-judged: marked".into());
                }
                None if status == "held" => {
                    f.insert("status: held by a re-judgment".into());
                }
                _ => {}
            }
            let j = judgment(judged.as_ref(), f);
            out.push(format!("{label} rejudged {} {} {j}", h(block), h(&report)));
        }
    }
    for (p, commons) in &x.proposals {
        let Some(judged) = v.judge(p) else {
            continue;
        };
        let j = judgment(Some(&judged), f);
        out.push(format!("{label} judge {} {j}", h(p)));
        out.push(format!("{label} open {} {}", h(p), v.is_open(p)));
        let d = judgment(v.decided(p, None).as_ref(), f);
        out.push(format!("{label} decided {} {d}", h(p)));
        let c = counted(v.certified(p, None, None), f, all);
        out.push(format!("{label} certified {} {c}", h(p)));
        if let Some(height) = heights.get(commons)
            && commons != kernel::CHARTER
        {
            let l = judgment(v.judge_landing(p, *height).as_ref(), f);
            out.push(format!("{label} landing {} h={height} {l}", h(p)));
        }
    }
    if acts {
        for p in &world.acts {
            if v.judge(p).is_none() {
                continue;
            }
            for g in &world.actors {
                let permits = v.permits(p, g);
                f.insert(format!("act permitted: {permits}"));
                out.push(format!("{label} permits {} {} {permits}", h(p), h(g)));
            }
        }
    }
}

/// The text for one ledger, after everything has been offered to it.
pub fn dump(world: &World, offered: &[Offered], ledger: &mut Ledger, f: &mut Features) -> String {
    let mut out = Vec::new();
    let g = ledger.genesis().clone();
    out.push(format!("genesis {} versions {:?}", h(&g.id), g.versions()));
    // Everything offered once more, now that all has arrived: how each stands.
    let before = ledger.len();
    let mut outcomes: BTreeMap<Digest, String> = BTreeMap::new();
    for o in offered {
        let id = o.event.as_ref().map_or("-".to_string(), |e| h(&e.id));
        let held = o
            .event
            .as_ref()
            .is_some_and(|e| ledger.event(&e.id).is_some());
        let result = ledger.admit(&o.wire);
        let outcome = match (&result, held) {
            (Ok(_), true) => "event".to_string(),
            (Ok(_), false) => "admitted only when offered again".to_string(),
            (Err(Refused::Missing(m)), _) => {
                let mut m = m.clone();
                m.sort();
                format!("missing {}", set(&m))
            }
            (Err(Refused::Held(v)), _) => format!("held {v}"),
            (Err(Refused::NotAnEvent(why)), _) => format!("never {why:?}"),
        };
        let class = if outcome.starts_with("never") {
            outcome.clone()
        } else {
            outcome.split(' ').next().unwrap_or_default().to_string()
        };
        f.insert(format!("outcome: {class}"));
        outcomes.insert(o.key, format!("{id} {outcome}"));
    }
    if ledger.len() != before {
        out.push(format!(
            "offering again changed the ledger: {} to {}",
            before,
            ledger.len()
        ));
    }
    let ledger: &Ledger = ledger;
    out.push(format!("events {}", ledger.len()));
    for (key, outcome) in &outcomes {
        out.push(format!("wire {} {outcome}", h(key)));
    }
    let x = index(offered, ledger, f);
    for id in &x.events {
        if let Some(truth) = ledger.truth(id) {
            f.insert(format!("verdict truth: {truth:?}"));
            out.push(format!("truth {} {truth:?}", h(id)));
        }
        if let Some((block, matched, held)) = ledger.report_of(id) {
            f.insert(format!("valid report: matched={matched} held={held}"));
            out.push(format!(
                "report {} {} matched={matched} held={held}",
                h(id),
                h(&block)
            ));
        }
    }
    let mut all = BTreeSet::new();
    let mut lines = ledger.lines();
    lines.sort();
    if lines.len() > 1 {
        f.insert("several lines".into());
    }
    out.push(format!("lines {}", set(&lines)));
    for tip in &lines {
        if let Some(v) = ledger.line(tip) {
            let label = format!("line:{}", &h(tip)[..12]);
            view(&mut out, &label, &v, world, &x, f, &mut all, true);
        }
    }
    for heads in &world.reaches {
        let label = format!(
            "reach:{}",
            &h(&Digest::of("heads", set(heads).as_bytes()))[..12]
        );
        out.push(format!("{label} heads {}", set(heads)));
        match ledger.reach(heads) {
            Some(v) => view(&mut out, &label, &v, world, &x, f, &mut all, false),
            None => out.push(format!("{label} none")),
        }
    }
    for (report, under, p, height) in &x.landings {
        let Some(v) = ledger.before(report) else {
            out.push(format!("landing {} none", h(report)));
            continue;
        };
        let made = judgment(v.judge_made(p, Some(*height), under).as_ref(), f);
        let decided = judgment(v.decided(p, Some(*height)).as_ref(), f);
        let c = counted(v.certified(p, Some(*height), Some(under)), f, &mut all);
        out.push(format!(
            "landing {} of {} h={height} made {made} decided {decided} certified {c}",
            h(report),
            h(p)
        ));
    }
    for (block, under, p) in &x.carried {
        let Some(v) = ledger.before(block) else {
            out.push(format!("carried {} none", h(block)));
            continue;
        };
        let made = judgment(v.judge_made(p, None, under).as_ref(), f);
        let decided = judgment(v.decided(p, None).as_ref(), f);
        let c = counted(v.certified(p, None, Some(under)), f, &mut all);
        out.push(format!(
            "carried {} of {} made {made} decided {decided} certified {c}",
            h(block),
            h(p)
        ));
    }
    // A true verdict that no `certified` term counts anywhere asked: stale, or not needed.
    let truths = x
        .events
        .iter()
        .filter(|id| ledger.truth(id) == Some(Some(true)));
    if truths.into_iter().any(|id| !all.contains(id)) {
        f.insert("verdict truth: Some(true), counted nowhere".into());
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}
