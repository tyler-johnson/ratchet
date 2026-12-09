//! A proposal's status, for people: the kernel's decision and states, the rulings and evidence behind
//! them, and a hint at what is missing. The decision is the kernel's; the hint is this CLI's reading of
//! the rule and can be wrong where the kernel counts voices it doesn't (sponsorship, levels, timing).

use crate::state::{BlockInfo, KeyShare, State, short_rev};
use crate::{Result, hex, rules};
use kernel::rule::Seats;
use kernel::{Body, Digest, Level, Outcome, Root, Rule, State as St, View};
use std::collections::{BTreeMap, BTreeSet};

/// Evidence, as a summary shows it.
pub struct Ev {
    /// Its id.
    pub id: Digest,
    /// Its signer's seat.
    pub who: String,
    /// `pass`, `fail` or `unable`.
    pub result: &'static str,
    /// Its kind.
    pub kind: String,
    /// Its level: full, closing or none.
    pub level: &'static str,
    /// Whether it is current on the version judged.
    pub current: bool,
    /// Its details, as kept.
    pub detail: Option<String>,
}

/// Another share of a proposal's key ([`Summary::key_shares`], P414, P421): a live one newer than the
/// proposal's share, or made beside it, or with events left; or the newest the proposal's share names, where
/// that one has run out or is cut. Newer, beside and before are read among the shares under the proposal's
/// share's seat alone, as a share supersedes only its own seat's: another seat's share is shown only where
/// it is live with events left, and is never newer nor beside (P439, P452).
pub struct OtherShare {
    /// The share's event id.
    pub id: Digest,
    /// The name of the seat it is under: the seat that made it, or the one above the share that did.
    pub seat: String,
    /// Whether it is under the seat the proposal's share is under.
    pub same_seat: bool,
    /// Whether it has events left.
    pub left: bool,
    /// Whether it names the proposal's share, directly or through what it names, so is newer (P418).
    pub newer: bool,
    /// Whether it was made beside the proposal's share, neither naming the other (P418).
    pub beside: bool,
    /// Whether it is live; where it isn't, it is cut, by an `unshare`, a charter's `ended/` entry or a block
    /// ending (P421).
    pub live: bool,
    /// The obligations its path carries that the proposal's share's path doesn't, by id.
    pub sheds: BTreeSet<Digest>,
}

/// An obligation, as a summary shows it.
pub struct Ob {
    /// Its name in the charter, or the name the event that added it gave, or its short id.
    pub name: String,
    /// What it checks, in a line, for one an event added.
    pub about: String,
    /// Its id.
    pub id: Digest,
    /// The evidence kinds that count toward it.
    pub kinds: Vec<String>,
    /// Its state.
    pub state: String,
    /// Whether a ruling changed it.
    pub marked: bool,
    /// The evidence toward it.
    pub evidence: Vec<Ev>,
}

/// A ruling, as a summary shows it.
pub struct Rl {
    /// Its signer's seat.
    pub who: String,
    /// Its action.
    pub action: String,
    /// Its level.
    pub level: &'static str,
    /// Whether it is the author's voice.
    pub author: bool,
}

/// A proposal's status, for people and plugins.
pub struct Summary {
    /// Its id.
    pub id: Digest,
    /// Its commons.
    pub commons: String,
    /// Its author's voice: the seat it signs as, or the seat that made the share it signs under.
    pub author: String,
    /// The revision its domain names, as claimed.
    pub revision: Option<String>,
    /// What the domain found around it, as its branch.
    pub context: serde_json::Value,
    /// Where the author works under a share a seat made for it, as an agent: the share.
    pub share: Option<Digest>,
    /// Where it is under a share: the key's other live shares that it might have been meant for (P414). Each
    /// carries its own path's checks, and the proposal carries none of those its own share's path doesn't.
    pub key_shares: Vec<OtherShare>,
    /// Whether the key's newest live shares with events left are under several seats, read each seat's
    /// shares apart: where the key's machine names no seat, its client signs under none of them (P439, P452).
    pub key_split: bool,
    /// Whether a share's list binds it where the states shown were made: under version 3 there, where it
    /// landed or at the head (P365). Where it doesn't, a share's listed checks bind nothing (P367).
    pub shares_bind: bool,
    /// The block that carried it out, and the revision its landing report names (P416).
    pub landed: Option<(Digest, Option<String>)>,
    /// Whether its decision is open.
    pub open: bool,
    /// Whether its base is still on the chain. If not, no version can be made, and nothing opens.
    pub based: bool,
    /// Whether its base is the commons' head.
    pub on_head: bool,
    /// Where its base isn't the head and it hasn't landed: whether it lands on the moved head.
    pub onto: Option<Onto>,
    /// Whether the decision differs without waivers and set-asides.
    pub differs: bool,
    /// Its obligations.
    pub obligations: Vec<Ob>,
    /// Rulings on it.
    pub rulings: Vec<Rl>,
    /// What looks missing, by the client's reading of the rule.
    pub missing: Vec<String>,
    /// Issue keys its domain found.
    pub issues: Vec<String>,
    /// How many names it changes.
    pub files: usize,
    /// The names it changes, up to 2,000.
    pub changed: Vec<String>,
    /// Why an `unable` result was signed, where its signer gave a reason: as CI's guard finding that a
    /// pull request changed what produced its result.
    pub reason: Option<String>,
}

/// Where a proposal stands against a head that moved since its base: whether it lands there, as the
/// block a landing reports would be judged (blocks §5: exactly its change, its decision open as of
/// the block before, judged on that version, judging §7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Onto {
    /// Its change doesn't overlap what landed since, and its decision is open on the landed tree.
    Lands,
    /// Names it changes that blocks since its base changed too: it must be proposed again on the head.
    Overlaps(Vec<String>),
    /// Its change applies, but its decision is closed on the landed tree: what isn't met there.
    Closed(Vec<String>),
    /// The commons lands fast-forward only.
    FastForwardOnly,
}

impl Onto {
    /// What it says, in a line.
    pub fn text(&self, commons: &str) -> String {
        match self {
            Onto::Lands => "its change doesn't overlap what landed since: it can land on the moved head"
                .into(),
            Onto::Overlaps(names) => format!(
                "what landed since changed {} too: propose it again on the new head",
                shown(names)
            ),
            Onto::Closed(why) if why.is_empty() => {
                "its change applies to the moved head, but its decision is closed on the landed tree: \
                 rebase and propose again"
                    .into()
            }
            Onto::Closed(why) => format!(
                "its change applies to the moved head, but on the landed tree {}: evidence made on its own \
                 tree counts there only where it carries, narrowed to what it read (--reads), so give such \
                 evidence, or rebase and propose again",
                why.join(", ")
            ),
            Onto::FastForwardOnly => format!(
                "the branch has moved since it was proposed, and `{commons}` lands fast-forward only: \
                 rebase and propose again to land"
            ),
        }
    }
}

/// Names, at most five of them, then how many more.
fn shown(names: &[String]) -> String {
    let mut out: Vec<String> = names.iter().take(5).cloned().collect();
    if names.len() > 5 {
        out.push(format!("{} more", names.len() - 5));
    }
    out.join(", ")
}

/// The names a change sets that differ between its base and a later head: a block since the base
/// changed them, so the change's starting digests no longer hold there and it can't be exactly that
/// change on the head (blocks §5, `apply`). A name changed and then changed back doesn't overlap.
pub fn overlap(
    base: &kernel::Manifest,
    head: &kernel::Manifest,
    change: &[kernel::event::Change],
) -> Vec<String> {
    change
        .iter()
        .filter(|(name, _, _)| base.get(name) != head.get(name))
        .map(|(name, _, _)| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// The names grants gave a proposal's obligations, read once per summary ([`State::names_on`]).
type Names = BTreeMap<Digest, (String, String)>;

/// An obligation's name on a proposal: in the charter, else the one the grant that bound it gave, else its
/// short id.
fn obligation_name(state: &State, names: &Names, ob: &Digest) -> String {
    state.charter.obligation_name(ob).map_or_else(
        || {
            names
                .get(ob)
                .map(|(n, _)| n.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| hex::short(ob))
        },
        str::to_string,
    )
}

/// Where a proposal not on the head stands there.
fn onto_head(
    state: &State,
    named: &Names,
    view: &View,
    id: &Digest,
    proposal: &kernel::Proposal,
    base: &BlockInfo,
    head: &BlockInfo,
) -> Onto {
    let names = overlap(&base.manifest, &head.manifest, &proposal.change);
    if !names.is_empty() {
        return Onto::Overlaps(names);
    }
    match view.judge_landing(id, head.height + 1) {
        Some(j) if j.open => Onto::Lands,
        Some(j) => Onto::Closed(
            j.states
                .iter()
                .filter_map(|(ob, s)| {
                    let st = s.state?;
                    (!matches!(st, St::Met | St::Waived)).then(|| {
                        format!(
                            "obligation `{}` is {}",
                            obligation_name(state, named, ob),
                            st.name()
                        )
                    })
                })
                .collect(),
        ),
        None => Onto::Closed(Vec::new()),
    }
}

fn level_name(level: Option<Level>) -> &'static str {
    match level {
        Some(Level::Full) => "full",
        Some(Level::Closing) => "closing",
        Some(Level::None) => "none",
        None => "not here",
    }
}

fn outcome(o: Outcome) -> &'static str {
    match o {
        Outcome::Pass => "pass",
        Outcome::Fail => "fail",
        Outcome::Unable => "unable",
    }
}

/// A share's key's other shares a proposal under it might have been meant for (P414, P421): each live one
/// newer than the share, by what it names, or made beside it, or with events left; and each seat's newest of
/// those the share names, where it has run out or is cut, so the key's work went under this share once it had
/// (I2 of K1's fourth round, R5-4 of its fifth, P462). None for a seat.
fn key_shares(state: &State, view: &View, grant: &Digest) -> (Vec<OtherShare>, bool) {
    let Some(Body::Share(share)) = state.event(grant).map(|l| &l.event.body) else {
        return (Vec::new(), false);
    };
    let mine = state.carries(grant);
    let ever = state.key_shares_ever(view, &share.key);
    let all: Vec<KeyShare> = ever.iter().filter(|s| s.id != *grant).cloned().collect();
    // What each names of the others, read once for them all (R6-2 of K1's sixth round).
    let ids: Vec<Digest> = all.iter().map(|s| s.id).chain([*grant]).collect();
    let reach = state.reach(&ids);
    // A share supersedes only its own seat's shares by naming them, so newer, beside and before are read
    // under the proposal's share's seat alone (P439, P452).
    let seat = state.seat_of(grant);
    let same = |s: &KeyShare| Some(s.seat) == seat;
    let older: Vec<KeyShare> = all
        .iter()
        .filter(|s| same(s) && reach.names(grant, &s.id))
        .cloned()
        .collect();
    let before: BTreeSet<Digest> = reach.newest(&older).into_iter().map(|s| s.id).collect();
    // Each seat's newest of the shares the share names, run out or cut, is shown too, with its seat (P455): read
    // per seat, as a share supersedes only its own seat's by naming them, so another seat's share naming one
    // never hides it (GONESEAT of K1's tenth-round compare, P439, P462).
    let named: Vec<KeyShare> = all
        .iter()
        .filter(|s| reach.names(grant, &s.id))
        .cloned()
        .collect();
    let gone: BTreeSet<Digest> = reach
        .newest_by_seat(&named)
        .into_iter()
        .map(|s| s.id)
        .collect();
    let live: Vec<KeyShare> = ever.iter().filter(|s| s.live).cloned().collect();
    let split = reach
        .newest_by_seat(&live)
        .iter()
        .filter(|s| s.left())
        .map(|s| s.seat)
        .collect::<BTreeSet<Digest>>()
        .len()
        > 1;
    // The shares that name the proposal's share, read in one walk up from it, never a row each (P456).
    let namers = reach.namers(grant);
    let shown = all
        .into_iter()
        .filter_map(|s| {
            let same_seat = same(&s);
            let newer = same_seat && namers.contains(&s.id);
            let beside =
                same_seat && !newer && !before.contains(&s.id) && !reach.names(grant, &s.id);
            let shown = if s.live {
                newer || beside || s.left() || before.contains(&s.id) || gone.contains(&s.id)
            } else {
                before.contains(&s.id) || gone.contains(&s.id)
            };
            shown.then(|| OtherShare {
                id: s.id,
                seat: state.who(&s.id),
                same_seat,
                left: s.left(),
                newer,
                beside,
                live: s.live,
                sheds: s.carries.difference(&mine).copied().collect(),
            })
        })
        .collect();
    (shown, split)
}

impl Summary {
    /// Summarizes a proposal on a commons.
    pub fn of(
        state: &State,
        view: &View,
        chain: &[BlockInfo],
        commons: &str,
        id: &Digest,
    ) -> Result<Summary> {
        let (proposal, author_grant) = state.proposal(id).ok_or_else(|| {
            crate::Error::new(format!("{} isn't a proposal here", hex::short(id)))
        })?;
        let author = state.who(&author_grant);
        let proposed = state.proposed(chain, proposal);
        let head = chain.last();
        let on_head = head.is_some_and(|h| h.manifest.root(Root::Full) == proposal.base);
        // The landing report's revision, read where the kernel lands it (P416).
        let landed = state
            .landed(view, chain, id)
            .map(|(b, _, revision)| (b.id, revision));
        let judgment = view.judge(id);
        let open = judgment.as_ref().is_some_and(|j| j.open) && landed.is_none();
        let differs = judgment.as_ref().is_some_and(|j| j.differs());
        let mut obligations = Vec::new();
        let evidence = state.evidence_on(id);
        // The path's list, the names and the evidence, each read once and indexed by obligation: a summary
        // costs about them, never their product (P358).
        let names = state.names_on(id);
        let on: BTreeMap<Digest, kernel::Obligation> = state
            .charter
            .obligations
            .iter()
            .map(|(_, o)| o.clone())
            .chain(state.obligations_on(id))
            .rev()
            .map(|o| (o.id, o))
            .collect();
        let mut toward: BTreeMap<Digest, Vec<usize>> = BTreeMap::new();
        for (i, (_, e)) in evidence.iter().enumerate() {
            toward.entry(e.obligation).or_default().push(i);
        }
        if let Some(j) = &judgment {
            for (ob_id, judged) in &j.states {
                let name = obligation_name(state, &names, ob_id);
                let about = names.get(ob_id).map(|(_, a)| a.clone()).unwrap_or_default();
                let kinds: Vec<String> = on
                    .get(ob_id)
                    .map(|o| {
                        o.kinds
                            .iter()
                            .map(|k| String::from_utf8_lossy(k).into_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                let st = judged.state.map_or("doesn't bind", St::name);
                let marked = judged.state != judged.bare;
                let mut evs: Vec<Ev> = Vec::new();
                let mine = toward.get(ob_id).map_or(&[][..], Vec::as_slice);
                for (l, e) in mine.iter().filter_map(|i| evidence.get(*i)) {
                    evs.push(Ev {
                        id: l.id,
                        who: state.who(&l.event.under),
                        result: outcome(e.outcome),
                        kind: String::from_utf8_lossy(&e.kind).into_owned(),
                        level: level_name(view.level(&l.id)),
                        current: judged.current.contains(&l.id),
                        detail: e
                            .detail
                            .and_then(|d| state.detail(&d))
                            .map(|b| String::from_utf8_lossy(&b).into_owned()),
                    });
                }
                // Evidence made elsewhere that carries here.
                let shown: BTreeSet<Digest> = evs.iter().map(|e| e.id).collect();
                for c in &judged.current {
                    if !shown.contains(c)
                        && let Some(l) = state.event(c)
                        && let Body::Evidence(e) = &l.event.body
                    {
                        evs.push(Ev {
                            id: *c,
                            who: state.who(&l.event.under),
                            result: outcome(e.outcome),
                            kind: String::from_utf8_lossy(&e.kind).into_owned(),
                            level: level_name(view.level(c)),
                            current: true,
                            detail: None,
                        });
                    }
                }
                obligations.push(Ob {
                    name,
                    about,
                    id: *ob_id,
                    kinds,
                    state: st.to_string(),
                    marked,
                    evidence: evs,
                });
            }
        }
        let rulings: Vec<Rl> = state
            .rulings_on(id)
            .into_iter()
            .map(|(l, action)| Rl {
                who: state.who(&l.event.under),
                action,
                level: level_name(view.level(&l.id)),
                author: state.who(&l.event.under) == author,
            })
            .collect();
        let onto = match (&proposed, head) {
            (Some((base, _)), Some(h)) if !on_head && landed.is_none() => {
                Some(onto_head(state, &names, view, id, proposal, base, h))
            }
            _ => None,
        };
        let (key_shares, key_split) = key_shares(state, view, &author_grant);
        let mut s = Summary {
            id: *id,
            commons: commons.to_string(),
            author,
            revision: state.revisions_of(id).first().map(|(r, _)| r.clone()),
            context: state.context_of(id),
            share: state.is_share(&author_grant).then_some(author_grant),
            key_shares,
            key_split,
            shares_bind: state.shares_bind_on(view, id),
            landed,
            open,
            based: proposed.is_some(),
            on_head,
            onto,
            differs,
            obligations,
            rulings,
            missing: Vec::new(),
            issues: state.issues_of(id),
            files: proposal.change.len(),
            changed: proposal
                .change
                .iter()
                .take(2000)
                .map(|(n, _, _)| String::from_utf8_lossy(n).into_owned())
                .collect(),
            reason: evidence
                .iter()
                .filter(|(_, e)| e.outcome == Outcome::Unable)
                .filter_map(|(_, e)| e.detail.and_then(|d| state.detail(&d)))
                .filter_map(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .find_map(|v| v.get("reason").and_then(|g| g.as_str()).map(str::to_string)),
        };
        s.missing = s.hint(state, proposal);
        if let Some(g) = &s.reason
            && !s.open
            && s.landed.is_none()
        {
            s.missing.insert(0, g.clone());
        }
        Ok(s)
    }

    /// For a commons that lands fast-forward only: a proposal off the head can't land there.
    pub fn fast_forward_only(&mut self) {
        let Some(onto) = &self.onto else { return };
        if matches!(onto, Onto::Overlaps(_) | Onto::FastForwardOnly) {
            return;
        }
        let old = onto.text(&self.commons);
        let now = Onto::FastForwardOnly;
        let text = now.text(&self.commons);
        match self.missing.iter_mut().find(|m| **m == old) {
            Some(m) => *m = text,
            None => self.missing.push(text),
        }
        self.onto = Some(now);
    }

    fn hint(&self, state: &State, proposal: &kernel::Proposal) -> Vec<String> {
        if self.landed.is_some() {
            return Vec::new();
        }
        if self.open {
            // Open on its base, which isn't the head: whether it lands there is the landed tree's.
            return match &self.onto {
                Some(o) if *o != Onto::Lands => vec![o.text(&self.commons)],
                _ => Vec::new(),
            };
        }
        if !self.based {
            return vec![
                "its base is no longer on the chain: propose it again from the branch's head"
                    .into(),
            ];
        }
        let Some(rule) = state.charter.rules.get(&self.commons) else {
            return vec![format!(
                "`{}` has no rule: nothing opens there",
                self.commons
            )];
        };
        let mut out = Vec::new();
        let ok = self.eval(state, proposal, rule, &mut out);
        if ok && out.is_empty() {
            out.push(
                "the kernel says closed, though the rule's terms look satisfied here: a vote may not count \
                 (its seat's standing, sponsorship or level)"
                    .into(),
            );
        }
        if let Some(o) = &self.onto
            && *o != Onto::Lands
        {
            out.push(o.text(&self.commons));
        }
        out
    }

    fn voices(
        &self,
        action: &str,
        seats: &Seats,
        apart_author: bool,
        closing_too: bool,
    ) -> BTreeSet<String> {
        self.rulings
            .iter()
            .filter(|r| r.action == action)
            .filter(|r| r.level == "full" || (closing_too && r.level == "closing"))
            .filter(|r| !(apart_author && r.author))
            .filter(|r| match seats {
                Seats::Range(range) => range.contains(r.who.as_bytes()),
                Seats::Subjects => false,
            })
            .map(|r| r.who.clone())
            .collect()
    }

    fn eval(
        &self,
        state: &State,
        p: &kernel::Proposal,
        rule: &Rule,
        out: &mut Vec<String>,
    ) -> bool {
        let seats_text = |s: &Seats| match s {
            Seats::Subjects => "the subjects".to_string(),
            Seats::Range(r) => format!("`{}`", rules::show(r)),
        };
        match rule {
            Rule::All(rules) => {
                let mut all = true;
                for r in rules {
                    all &= self.eval(state, p, r, out);
                }
                all
            }
            Rule::Any(rules) => {
                let mut inner = Vec::new();
                let any = rules.iter().any(|r| self.eval(state, p, r, &mut inner));
                if !any {
                    out.push(format!("one of: {}", inner.join("; or ")));
                }
                any
            }
            Rule::Met => {
                let mut all = true;
                for o in &self.obligations {
                    if o.state != "met" && o.state != "waived" && o.state != "doesn't bind" {
                        all = false;
                        out.push(format!("obligation `{}` is {}", o.name, o.state));
                    }
                }
                all
            }
            Rule::Count {
                action,
                seats,
                at_least,
                apart,
            } => {
                let a = String::from_utf8_lossy(action).into_owned();
                let have = self.voices(&a, seats, apart.author(), false).len() as u64;
                if have < *at_least {
                    let apart_text = if apart.author() {
                        " apart from the author"
                    } else {
                        ""
                    };
                    out.push(format!(
                        "{} more `{a}` from {}{apart_text} ({have} of {at_least})",
                        at_least - have,
                        seats_text(seats)
                    ));
                    return false;
                }
                true
            }
            Rule::ShareOf {
                action,
                seats,
                num,
                den,
                apart,
            } => {
                let a = String::from_utf8_lossy(action).into_owned();
                let have = self.voices(&a, seats, apart.author(), false).len() as u64;
                let electorate = state
                    .charter
                    .seats
                    .iter()
                    .filter(|s| match seats {
                        Seats::Range(r) => r.contains(s.name.as_bytes()),
                        Seats::Subjects => false,
                    })
                    .filter(|s| {
                        s.caps
                            .iter()
                            .any(|c| c.holds(&format!("rule/{a}"), &self.commons))
                    })
                    .count() as u64;
                if have * den < num * electorate || have == 0 {
                    out.push(format!(
                        "`{a}` from {num}/{den} of {} ({have} of {electorate} so far)",
                        seats_text(seats)
                    ));
                    return false;
                }
                true
            }
            Rule::By { seat, action } => {
                let (s, a) = (
                    String::from_utf8_lossy(seat),
                    String::from_utf8_lossy(action),
                );
                if self
                    .rulings
                    .iter()
                    .any(|r| r.who == s && r.action == a && r.level == "full")
                {
                    return true;
                }
                out.push(format!("`{a}` from `{s}`"));
                false
            }
            Rule::None {
                action,
                seats,
                apart,
            } => {
                let a = String::from_utf8_lossy(action).into_owned();
                let by = self.voices(&a, seats, apart.author(), true);
                if by.is_empty() {
                    return true;
                }
                out.push(format!(
                    "a `{a}` from {} stands; only a set-aside undoes it",
                    by.into_iter().collect::<Vec<_>>().join(", ")
                ));
                false
            }
            Rule::Changes { names, rule } => {
                if p.change.iter().any(|(n, _, _)| names.contains(n)) {
                    return self.eval(state, p, rule, out);
                }
                true
            }
            Rule::Certified { .. } => {
                out.push(
                    "verdicts from judges (`certified`), which this trial doesn't sign".into(),
                );
                false
            }
        }
    }

    /// One word for its state.
    pub fn word(&self) -> &'static str {
        if self.landed.is_some() {
            "landed"
        } else if self.open {
            "open"
        } else {
            "closed"
        }
    }

    /// Whether something stands against it that only new evidence or a ruling can clear.
    pub fn blocked(&self) -> bool {
        self.obligations
            .iter()
            .any(|o| o.state == "refuted" || o.state == "disputed")
            || self
                .rulings
                .iter()
                .any(|r| r.action == "veto" && r.level != "none")
            || !self.based
            || self.reason.is_some()
    }

    /// At most 140 characters, for a commit status.
    pub fn headline(&self) -> String {
        let text = match self.word() {
            "landed" => "landed".to_string(),
            "open" if !self.missing.is_empty() => {
                format!("open on its base: {}", self.missing.join("; "))
            }
            "open" => "open: may land".to_string(),
            _ => {
                let missing = self.missing.join("; ");
                format!("closed: {missing}")
            }
        };
        let text = format!("{text} ({})", hex::short(&self.id));
        if text.chars().count() <= 140 {
            return text;
        }
        let cut: String = text.chars().take(137).collect();
        format!("{cut}...")
    }

    /// For a terminal.
    pub fn text(&self) -> String {
        let mut out = Vec::new();
        out.push(format!(
            "proposal {} on {}: {}",
            hex::short(&self.id),
            self.commons,
            self.word()
        ));
        out.push(format!("  author     {}", self.author));
        if let Some(c) = &self.revision {
            let branch = self.context.get("branch").and_then(|b| b.as_str());
            out.push(format!(
                "  revision   {}{}",
                short_rev(c),
                branch.map(|b| format!(" ({b})")).unwrap_or_default()
            ));
        }
        if let Some(share) = &self.share {
            out.push(format!(
                "  grant      share {} of {}",
                hex::short(share),
                self.author
            ));
        }
        out.push(format!("  changes    {} file(s)", self.files));
        if let Some(o) = &self.onto {
            out.push(format!("  onto head  {}", o.text(&self.commons)));
        }
        if let Some((block, commit)) = &self.landed {
            out.push(format!(
                "  landed     block {}{}",
                hex::short(block),
                commit
                    .as_ref()
                    .map(|c| format!(" at {}", short_rev(c)))
                    .unwrap_or_default()
            ));
        }
        for o in &self.obligations {
            out.push(format!(
                "  obligation {}: {}{}{}",
                o.name,
                o.state,
                if o.about.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", o.about)
                },
                if o.marked {
                    " (marked: a ruling changed it)"
                } else {
                    ""
                }
            ));
            for e in &o.evidence {
                out.push(format!(
                    "    {} {} by {} [{}{}]{}",
                    e.result,
                    e.kind,
                    e.who,
                    e.level,
                    if e.current { ", current" } else { "" },
                    e.detail
                        .as_ref()
                        .map(|d| format!(" {}", one_line(d)))
                        .unwrap_or_default()
                ));
            }
        }
        if self.rulings.is_empty() {
            out.push("  rulings    none".into());
        }
        for r in &self.rulings {
            out.push(format!(
                "  ruling     {} by {} [{}]{}",
                r.action,
                r.who,
                r.level,
                if r.author { " (the author)" } else { "" }
            ));
        }
        for m in &self.missing {
            out.push(format!("  missing    {m}"));
        }
        if self.differs {
            out.push("  marked     the decision differs without its waivers and set-asides".into());
        }
        if !self.issues.is_empty() {
            out.push(format!("  issues     {}", self.issues.join(", ")));
        }
        out.join("\n")
    }
}

fn one_line(text: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(120).collect()
}

impl Summary {
    /// As JSON, for `status --json` and for plugins.
    pub fn json(&self) -> serde_json::Value {
        let obligations: Vec<serde_json::Value> = self
            .obligations
            .iter()
            .map(|o| {
                let evidence: Vec<serde_json::Value> = o
                    .evidence
                    .iter()
                    .map(|e| {
                        serde_json::json!({
                            "id": hex::digest(&e.id), "short": hex::short(&e.id), "by": e.who,
                            "result": e.result, "kind": e.kind, "level": e.level, "current": e.current,
                        })
                    })
                    .collect();
                serde_json::json!({ "name": o.name, "id": hex::digest(&o.id), "about": o.about, "kinds": o.kinds, "state": o.state, "marked": o.marked, "evidence": evidence })
            })
            .collect();
        let rulings: Vec<serde_json::Value> = self
            .rulings
            .iter()
            .map(|r| serde_json::json!({ "action": r.action, "by": r.who, "level": r.level, "author": r.author }))
            .collect();
        serde_json::json!({
            "id": hex::digest(&self.id),
            "short": hex::short(&self.id),
            "commons": self.commons,
            "author": self.author,
            "share": self.share.as_ref().map(hex::digest),
            "key_shares": self.key_shares.iter().map(|o| serde_json::json!({
                "share": hex::digest(&o.id), "left": o.left, "newer": o.newer, "beside": o.beside,
                "live": o.live, "seat": o.seat, "same_seat": o.same_seat,
                "sheds": o.sheds.iter().map(hex::digest).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "key_split": self.key_split,
            "shares_bind": self.shares_bind,
            "revision": self.revision,
            "context": self.context,
            "state": self.word(),
            "open": self.open,
            "landed": self.landed.as_ref().map(|(b, r)| serde_json::json!({ "block": hex::digest(b), "revision": r })),
            "based": self.based,
            "on_head": self.on_head,
            "onto_head": self.onto.as_ref().map(|o| {
                let (lands, word, names) = match o {
                    Onto::Lands => (true, "lands", Vec::new()),
                    Onto::Overlaps(n) => (false, "overlaps", n.clone()),
                    Onto::Closed(why) => (false, "closed", why.clone()),
                    Onto::FastForwardOnly => (false, "fast-forward-only", Vec::new()),
                };
                serde_json::json!({ "lands": lands, "state": word, "names": names, "text": o.text(&self.commons) })
            }),
            "blocked": self.blocked(),
            "marked": self.differs,
            "obligations": obligations,
            "rulings": rulings,
            "missing": self.missing,
            "issues": self.issues,
            "files": self.files,
            "changed": self.changed,
            "reason": self.reason,
        })
    }
}
