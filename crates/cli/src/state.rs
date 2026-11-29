//! The kernel's state, rebuilt on every run by admitting every stored event, and what the CLI reads
//! off it: chains of blocks with their commits, proposals with theirs, rulings and evidence.

use crate::constitution::{Charter, Toml};
use crate::git::Git;
use crate::store::{self, Listing};
use crate::{Error, Result, hex, manifest};
use kernel::cbor::{self, Value};
use kernel::event::Change;
use kernel::{
    Body, Digest, Event, Genesis, Ledger, Manifest, Proposal, Refused, Report, Root, View,
};
use std::collections::{BTreeMap, BTreeSet};

/// Kinds the kernel doesn't know, which this domain writes. The kernel keeps them and gives them no
/// effect (formats §3): they are context, never authority.
pub(crate) const GIT_COMMIT: &str = "git.commit";
pub(crate) const LINEAR_LINK: &str = "linear.link";

/// One event, as stored and as read.
pub(crate) struct Loaded {
    pub(crate) id: Digest,
    pub(crate) event: Event,
    pub(crate) time: i64,
}

/// A block on a commons' chain, with the manifest it gives and the commit it names.
#[derive(Clone)]
pub(crate) struct BlockInfo {
    pub(crate) id: Digest,
    pub(crate) height: usize,
    /// A valid report of it, the lowest id; for genesis, the ledger id.
    pub(crate) event: Digest,
    pub(crate) report: Option<Report>,
    pub(crate) manifest: Manifest,
    /// The outside id: a git commit.
    pub(crate) commit: Option<String>,
}

pub(crate) struct State {
    pub(crate) git: Git,
    pub(crate) head: Option<String>,
    pub(crate) listing: Listing,
    pub(crate) genesis: Genesis,
    pub(crate) charter: Charter,
    pub(crate) ledger: Ledger,
    pub(crate) events: Vec<Loaded>,
    pub(crate) index: BTreeMap<Digest, usize>,
    /// Stored bytes that aren't events here, with why.
    pub(crate) unadmitted: Vec<(String, String)>,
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
    /// Loads the store at a commit (the local ref if none), and admits everything in it.
    pub(crate) fn load(git: &Git, _toml: &Toml, at: Option<&str>) -> Result<State> {
        let head = match at {
            Some(c) => Some(c.to_string()),
            None => store::head(git)?,
        };
        let head_commit = head.clone().ok_or_else(|| {
            Error::new(
                "no ratchet ledger here: run `ratchet init`, or `ratchet sync` to fetch the team's",
            )
        })?;
        let listing = store::listing(git, &head_commit)?;
        let genesis_oid = listing
            .get(store::GENESIS)
            .ok_or_else(|| Error::new("the store has no genesis"))?;
        let event_paths: Vec<(&String, &String)> = listing
            .iter()
            .filter(|(p, _)| p.starts_with("events/"))
            .collect();
        let mut oids = vec![genesis_oid.clone()];
        oids.extend(event_paths.iter().map(|(_, o)| (*o).clone()));
        let mut blobs = git.blobs(&oids)?.into_iter();
        let genesis_bytes = blobs.next().ok_or_else(|| Error::new("no genesis blob"))?;
        let genesis = Genesis::read(&genesis_bytes)
            .ok_or_else(|| Error::new("the stored genesis isn't a ledger this kernel reads"))?;
        let charter = Charter::read(&genesis)?;
        let mut ledger = Ledger::new(genesis.clone());
        let mut pending: Vec<(String, Vec<u8>, i64)> = Vec::new();
        let mut unadmitted = Vec::new();
        for ((path, _), wire) in event_paths.iter().zip(blobs) {
            let time = Event::open(&wire).map_or(0, |(body, _)| claimed_time(&body));
            pending.push(((*path).clone(), wire, time));
        }
        pending.sort_by_key(|(p, _, t)| (*t, p.clone()));
        let mut admitted: Vec<(Digest, i64)> = Vec::new();
        loop {
            let mut progress = false;
            let mut waiting = Vec::new();
            for (path, wire, time) in pending {
                match ledger.admit(&wire) {
                    Ok(id) => {
                        admitted.push((id, time));
                        progress = true;
                    }
                    Err(Refused::Missing(_)) => waiting.push((path, wire, time)),
                    Err(Refused::NotAnEvent(why)) => {
                        unadmitted.push((path, format!("not an event: {why:?}")));
                    }
                    Err(Refused::Held(v)) => {
                        unadmitted.push((path, format!("held for kernel version {v}")));
                    }
                }
            }
            pending = waiting;
            if pending.is_empty() || !progress {
                break;
            }
        }
        for (path, _, _) in pending {
            unadmitted.push((path, "held: it refers to events this store lacks".into()));
        }
        let mut events = Vec::new();
        let mut index = BTreeMap::new();
        for (id, time) in admitted {
            if let Some(event) = ledger.event(&id) {
                index.insert(id, events.len());
                events.push(Loaded {
                    id,
                    event: event.clone(),
                    time,
                });
            }
        }
        Ok(State {
            git: git.clone(),
            head,
            listing,
            genesis,
            charter,
            ledger,
            events,
            index,
            unadmitted,
        })
    }

    pub(crate) fn lid(&self) -> Digest {
        self.genesis.id
    }

    /// Everything judged on the ledger's one line.
    pub(crate) fn view(&self) -> Result<View<'_>> {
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

    pub(crate) fn event(&self, id: &Digest) -> Option<&Loaded> {
        self.index.get(id).and_then(|at| self.events.get(*at))
    }

    /// The seat a grant is or is under, by name.
    pub(crate) fn who(&self, grant: &Digest) -> String {
        if let Some(name) = self.charter.seat_name(grant) {
            return name.to_string();
        }
        match self.event(grant) {
            Some(l) => format!("{} (share)", self.who(&l.event.under)),
            None => format!("grant {}", hex::short(grant)),
        }
    }

    pub(crate) fn detail(&self, d: &Digest) -> Option<Vec<u8>> {
        let oid = self.listing.get(&store::detail_path(d))?;
        self.git
            .blobs(std::slice::from_ref(oid))
            .ok()?
            .into_iter()
            .next()
    }

    /// The events no other event refers to: what a new event should say it has seen.
    pub(crate) fn frontier(&self) -> Vec<Digest> {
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

    /// A commons' chain, from genesis, with each block's manifest and commit.
    pub(crate) fn chain(&self, view: &View, commons: &str) -> Result<Vec<BlockInfo>> {
        let (ids, halted) = view
            .chain(commons.as_bytes())
            .ok_or_else(|| Error::new(format!("`{commons}` isn't a commons of this ledger")))?;
        if halted {
            eprintln_halted(commons);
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
                    commit: None,
                });
                continue;
            }
            let (event, report) = reports.get(id).cloned().ok_or_else(|| {
                Error::new(format!("block {} has no report here", hex::short(id)))
            })?;
            manifest = manifest
                .apply(&report.change)
                .ok_or_else(|| Error::new("a block's change doesn't apply"))?;
            let commit = report
                .outside
                .as_ref()
                .map(|o| String::from_utf8_lossy(o).into_owned());
            out.push(BlockInfo {
                id: *id,
                height,
                event,
                report: Some(report),
                manifest: manifest.clone(),
                commit,
            });
        }
        Ok(out)
    }

    pub(crate) fn proposals(&self, commons: &str) -> Vec<(Digest, &Proposal, Digest)> {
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

    pub(crate) fn proposal(&self, id: &Digest) -> Option<(&Proposal, Digest)> {
        match &self.event(id)?.event.body {
            Body::Proposal(p) => Some((p, self.event(id)?.event.under)),
            _ => None,
        }
    }

    /// The block a proposal starts from, on the chain, and the manifest it proposes.
    pub(crate) fn proposed(
        &self,
        chain: &[BlockInfo],
        p: &Proposal,
    ) -> Option<(BlockInfo, Manifest)> {
        let base = chain
            .iter()
            .rev()
            .find(|b| b.manifest.root(Root::Full) == p.base)?;
        let proposed = base.manifest.apply(&p.change)?;
        Some((base.clone(), proposed))
    }

    /// Unknown-kind bodies of this domain: `(event, kind, fields)`.
    pub(crate) fn domain(&self, kind: &str) -> Vec<(&Loaded, BTreeMap<i64, Value>)> {
        self.events
            .iter()
            .filter(|l| l.event.kind == kind)
            .filter_map(|l| match &l.event.body {
                Body::Unknown(Value::Map(m)) => {
                    let fields: BTreeMap<i64, Value> = m
                        .clone()
                        .into_entries()
                        .filter_map(|(k, v)| match k {
                            Value::Int(k) => Some((k, v)),
                            _ => None,
                        })
                        .collect();
                    Some((l, fields))
                }
                _ => None,
            })
            .collect()
    }

    /// Commits that `git.commit` events link to a proposal, checked: a commit counts only if its tree's
    /// manifest is the one the proposal proposes. Unchecked where this clone lacks the commit.
    pub(crate) fn commits_of(&self, chain: &[BlockInfo], p: &Digest) -> Vec<(String, bool)> {
        let Some((proposal, _)) = self.proposal(p) else {
            return Vec::new();
        };
        let want = self
            .proposed(chain, proposal)
            .map(|(_, m)| m.root(Root::Full));
        let mut out: Vec<(String, bool)> = Vec::new();
        for (_, f) in self.domain(GIT_COMMIT) {
            let (Some(Value::Bytes(named)), Some(Value::Text(commit))) = (f.get(&0), f.get(&1))
            else {
                continue;
            };
            if named.as_slice() != p.as_bytes() || out.iter().any(|(c, _)| c == commit) {
                continue;
            }
            match self.git.has_object(commit) {
                Ok(true) => {
                    if let (Ok(m), Some(w)) = (manifest::of_commit(&self.git, commit), want)
                        && m.root(Root::Full) == w
                    {
                        out.push((commit.clone(), true));
                    }
                }
                _ => out.push((commit.clone(), false)),
            }
        }
        out.sort_by_key(|(_, checked)| !checked);
        out
    }

    /// Linear issue keys linked to a proposal, by `git.commit` and `linear.link` events.
    pub(crate) fn issues_of(&self, p: &Digest) -> Vec<String> {
        let mut out = BTreeSet::new();
        for (_, f) in self.domain(GIT_COMMIT) {
            if matches!(f.get(&0), Some(Value::Bytes(b)) if b.as_slice() == p.as_bytes())
                && let Some(Value::Array(keys)) = f.get(&3)
            {
                for k in keys {
                    if let Value::Text(k) = k {
                        out.insert(k.clone());
                    }
                }
            }
        }
        for (_, f) in self.domain(LINEAR_LINK) {
            if matches!(f.get(&0), Some(Value::Bytes(b)) if b.as_slice() == p.as_bytes())
                && let Some(Value::Text(k)) = f.get(&1)
            {
                out.insert(k.clone());
            }
        }
        out.into_iter().collect()
    }

    /// The branch named when a proposal was made, if any.
    pub(crate) fn branch_of(&self, p: &Digest) -> Option<String> {
        self.domain(GIT_COMMIT)
            .into_iter()
            .find_map(|(_, f)| match (f.get(&0), f.get(&2)) {
                (Some(Value::Bytes(b)), Some(Value::Text(branch)))
                    if b.as_slice() == p.as_bytes() =>
                {
                    Some(branch.clone())
                }
                _ => None,
            })
    }

    /// The proposals whose proposed tree is a commit's, best first: from the chain's head, then linked
    /// to that commit, then by id.
    pub(crate) fn proposals_for_commit(
        &self,
        chain: &[BlockInfo],
        commons: &str,
        commit: &str,
    ) -> Result<Vec<Digest>> {
        let root = manifest::of_commit(&self.git, commit)?.root(Root::Full);
        let head = chain.last().map(|b| b.manifest.root(Root::Full));
        let linked: BTreeSet<Digest> = self
            .domain(GIT_COMMIT)
            .into_iter()
            .filter(|(_, f)| matches!(f.get(&1), Some(Value::Text(c)) if c == commit))
            .filter_map(|(_, f)| match f.get(&0) {
                Some(Value::Bytes(b)) => Digest::from_bytes(b),
                _ => None,
            })
            .collect();
        let mut found: Vec<(bool, bool, Digest)> = self
            .proposals(commons)
            .into_iter()
            .filter(|(_, p, _)| {
                self.proposed(chain, p)
                    .is_some_and(|(_, m)| m.root(Root::Full) == root)
            })
            .map(|(id, p, _)| (Some(p.base) != head, !linked.contains(&id), id))
            .collect();
        found.sort();
        Ok(found.into_iter().map(|(_, _, id)| id).collect())
    }

    /// The block on the chain that carried a proposal out, if a matched one names it.
    pub(crate) fn landing<'b>(
        &self,
        view: &View,
        chain: &'b [BlockInfo],
        p: &Digest,
    ) -> Option<&'b BlockInfo> {
        chain.iter().find(|b| {
            b.report.as_ref().is_some_and(|r| r.proposal == Some(*p))
                && view.status(&b.id) == "matched"
        })
    }

    /// Rulings on a proposal: `(event, action)`.
    pub(crate) fn rulings_on(&self, p: &Digest) -> Vec<(&Loaded, String)> {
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
    pub(crate) fn evidence_on(&self, p: &Digest) -> Vec<(&Loaded, &kernel::Evidence)> {
        self.events
            .iter()
            .filter_map(|l| match &l.event.body {
                Body::Evidence(e) if e.at.proposal == Some(*p) => Some((l, e)),
                _ => None,
            })
            .collect()
    }

    /// Resolves what a person typed for a proposal: a short or full event id, a commit, or a branch.
    pub(crate) fn resolve(
        &self,
        chain: &[BlockInfo],
        commons: &str,
        given: &str,
    ) -> Result<Digest> {
        self.resolve_rev(chain, commons, given).map(|(p, _)| p)
    }

    /// The same, and the commit, where what was typed named one.
    pub(crate) fn resolve_rev(
        &self,
        chain: &[BlockInfo],
        commons: &str,
        given: &str,
    ) -> Result<(Digest, Option<String>)> {
        let lower = given.to_ascii_lowercase();
        let is_hex = lower.len() >= 6 && lower.chars().all(|c| c.is_ascii_hexdigit());
        if is_hex {
            let by_id: Vec<Digest> = self
                .proposals(commons)
                .into_iter()
                .map(|(id, _, _)| id)
                .filter(|id| hex::hash_part(id).starts_with(&lower) || hex::digest(id) == lower)
                .collect();
            match by_id.as_slice() {
                [one] => return Ok((*one, None)),
                [] => {}
                _ => {
                    return Err(Error::new(format!(
                        "`{given}` names several proposals; give more digits"
                    )));
                }
            }
        }
        let commit = self.git.commit(given)?.ok_or_else(|| {
            Error::new(format!(
                "`{given}` is neither a proposal's id, a commit nor a branch"
            ))
        })?;
        let found = self.proposals_for_commit(chain, commons, &commit)?;
        let first = found.first().copied();
        first.map(|p| (p, Some(commit.clone()))).ok_or_else(|| {
            Error::new(format!(
                "no proposal proposes the tree of {} yet: run `ratchet propose {given}`",
                short_commit(&commit)
            ))
        })
    }
}

pub(crate) fn short_commit(c: &str) -> &str {
    c.get(..10).unwrap_or(c)
}

fn eprintln_halted(commons: &str) {
    // Written to stderr so it shows whatever a command prints.
    let _ = std::io::Write::write_all(
        &mut std::io::stderr(),
        format!(
            "warning: `{commons}` is halted: two blocks were reported at one height. A charter block must \
             pin one (docs/blocks.md §5)\n"
        )
        .as_bytes(),
    );
}

/// Encodes a change for an event body.
pub(crate) fn rows(change: &[Change]) -> Value {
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
