//! A proposal's status, for people: the kernel's decision and states, the rulings and evidence behind
//! them, and a hint at what is missing. The decision is the kernel's; the hint is this CLI's reading of
//! the rule and can be wrong where the kernel counts voices it doesn't (sponsorship, levels, timing).

use crate::state::{BlockInfo, State, short_rev};
use crate::{Result, hex, rules};
use kernel::rule::Seats;
use kernel::{Body, Digest, Level, Outcome, Root, Rule, State as St, View};
use std::collections::BTreeSet;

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
    /// The block and revision that carried it out.
    pub landed: Option<(Digest, Option<String>)>,
    /// Whether its decision is open.
    pub open: bool,
    /// Whether its base is still on the chain. If not, no version can be made, and nothing opens.
    pub based: bool,
    /// Whether its base is the commons' head.
    pub on_head: bool,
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
        let landed = state
            .landing(view, chain, id)
            .map(|b| (b.id, b.revision.clone()));
        let judgment = view.judge(id);
        let open = judgment.as_ref().is_some_and(|j| j.open) && landed.is_none();
        let differs = judgment.as_ref().is_some_and(|j| j.differs());
        let mut obligations = Vec::new();
        let evidence = state.evidence_on(id);
        if let Some(j) = &judgment {
            for (ob_id, judged) in &j.states {
                let added = state.added_name(ob_id);
                let name = state.charter.obligation_name(ob_id).map_or_else(
                    || {
                        added
                            .as_ref()
                            .map(|(n, _)| n.clone())
                            .filter(|n| !n.is_empty())
                            .unwrap_or_else(|| hex::short(ob_id))
                    },
                    str::to_string,
                );
                let about = added.map(|(_, a)| a).unwrap_or_default();
                let kinds: Vec<String> = state
                    .charter
                    .obligations
                    .iter()
                    .map(|(_, o)| o)
                    .find(|o| o.id == *ob_id)
                    .cloned()
                    .or_else(|| {
                        state
                            .added_on(id)
                            .into_iter()
                            .find(|a| a.obligation.id == *ob_id)
                            .map(|a| a.obligation)
                    })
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
                for (l, e) in evidence.iter().filter(|(_, e)| e.obligation == *ob_id) {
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
                for c in &judged.current {
                    if !evs.iter().any(|e| e.id == *c)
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
        let mut s = Summary {
            id: *id,
            commons: commons.to_string(),
            author,
            revision: state.revisions_of(id).first().map(|(r, _)| r.clone()),
            context: state.context_of(id),
            share: state.is_share(&author_grant).then_some(author_grant),
            landed,
            open,
            based: proposed.is_some(),
            on_head,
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

    fn hint(&self, state: &State, proposal: &kernel::Proposal) -> Vec<String> {
        if self.open || self.landed.is_some() {
            return Vec::new();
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
        if !self.on_head {
            out.push(
                "the branch has moved since it was proposed: rebase and propose again to land"
                    .into(),
            );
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
            "revision": self.revision,
            "context": self.context,
            "state": self.word(),
            "open": self.open,
            "landed": self.landed.as_ref().map(|(b, r)| serde_json::json!({ "block": hex::digest(b), "revision": r })),
            "based": self.based,
            "on_head": self.on_head,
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
