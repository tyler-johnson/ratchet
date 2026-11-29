//! A proposal's status, for people: the kernel's decision and states, the rulings and evidence behind
//! them, and a hint at what is missing. The decision is the kernel's; the hint is this CLI's reading of
//! the rule and can be wrong where the kernel counts voices it doesn't (sponsorship, levels, timing).

use crate::state::{BlockInfo, State, short_commit};
use crate::{Result, hex, rules};
use kernel::rule::Seats;
use kernel::{Body, Digest, Level, Outcome, Root, Rule, State as St, View};
use std::collections::BTreeSet;

pub(crate) struct Ev {
    pub(crate) id: Digest,
    pub(crate) who: String,
    pub(crate) result: &'static str,
    pub(crate) kind: String,
    pub(crate) level: &'static str,
    pub(crate) current: bool,
    pub(crate) detail: Option<String>,
}

pub(crate) struct Ob {
    pub(crate) name: String,
    pub(crate) state: String,
    pub(crate) marked: bool,
    pub(crate) evidence: Vec<Ev>,
}

pub(crate) struct Rl {
    pub(crate) who: String,
    pub(crate) action: String,
    pub(crate) level: &'static str,
    pub(crate) author: bool,
}

pub(crate) struct Summary {
    pub(crate) id: Digest,
    pub(crate) commons: String,
    pub(crate) author: String,
    pub(crate) commit: Option<String>,
    pub(crate) branch: Option<String>,
    /// The block and commit that carried it out.
    pub(crate) landed: Option<(Digest, Option<String>)>,
    pub(crate) open: bool,
    /// Whether its base is still on the chain. If not, no version can be made, and nothing opens.
    pub(crate) based: bool,
    pub(crate) on_head: bool,
    pub(crate) differs: bool,
    pub(crate) obligations: Vec<Ob>,
    pub(crate) rulings: Vec<Rl>,
    pub(crate) missing: Vec<String>,
    pub(crate) issues: Vec<String>,
    pub(crate) files: usize,
    /// Why CI signed `unable`: its guard found the pull request changed the test workflow or the
    /// constitution.
    pub(crate) guard: Option<String>,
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
    pub(crate) fn of(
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
            .map(|b| (b.id, b.commit.clone()));
        let judgment = view.judge(id);
        let open = judgment.as_ref().is_some_and(|j| j.open) && landed.is_none();
        let differs = judgment.as_ref().is_some_and(|j| j.differs());
        let mut obligations = Vec::new();
        let evidence = state.evidence_on(id);
        if let Some(j) = &judgment {
            for (ob_id, judged) in &j.states {
                let name = state
                    .charter
                    .obligation_name(ob_id)
                    .map_or_else(|| hex::short(ob_id), str::to_string);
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
            commit: state.commits_of(chain, id).first().map(|(c, _)| c.clone()),
            branch: state.branch_of(id),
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
            guard: evidence
                .iter()
                .filter(|(_, e)| e.outcome == Outcome::Unable)
                .filter_map(|(_, e)| e.detail.and_then(|d| state.detail(&d)))
                .filter_map(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .find_map(|v| v.get("guard").and_then(|g| g.as_str()).map(str::to_string)),
        };
        s.missing = s.hint(state, proposal);
        if let Some(g) = &s.guard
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
                        s.caps.iter().any(|c| {
                            c.starts_with(&format!("rule/{a}"))
                                || c.starts_with("rule/*")
                                || c.starts_with('*')
                        })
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
    pub(crate) fn word(&self) -> &'static str {
        if self.landed.is_some() {
            "landed"
        } else if self.open {
            "open"
        } else {
            "closed"
        }
    }

    /// Whether something stands against it that only new evidence or a ruling can clear.
    pub(crate) fn blocked(&self) -> bool {
        self.obligations
            .iter()
            .any(|o| o.state == "refuted" || o.state == "disputed")
            || self
                .rulings
                .iter()
                .any(|r| r.action == "veto" && r.level != "none")
            || !self.based
            || self.guard.is_some()
    }

    /// At most 140 characters, for a commit status.
    pub(crate) fn headline(&self) -> String {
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

    pub(crate) fn text(&self) -> String {
        let mut out = Vec::new();
        out.push(format!(
            "proposal {} on {}: {}",
            hex::short(&self.id),
            self.commons,
            self.word()
        ));
        out.push(format!("  author     {}", self.author));
        if let Some(c) = &self.commit {
            out.push(format!(
                "  commit     {}{}",
                short_commit(c),
                self.branch
                    .as_ref()
                    .map(|b| format!(" ({b})"))
                    .unwrap_or_default()
            ));
        }
        out.push(format!("  changes    {} file(s)", self.files));
        if let Some((block, commit)) = &self.landed {
            out.push(format!(
                "  landed     block {}{}",
                hex::short(block),
                commit
                    .as_ref()
                    .map(|c| format!(" at {}", short_commit(c)))
                    .unwrap_or_default()
            ));
        }
        for o in &self.obligations {
            out.push(format!(
                "  obligation {}: {}{}",
                o.name,
                o.state,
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

    pub(crate) fn markdown(&self, proof: Option<&str>) -> String {
        let mut out = Vec::new();
        out.push(format!(
            "### Ratchet: {} `{}`",
            match self.word() {
                "landed" => "landed",
                "open" => "open, may land",
                _ => "closed",
            },
            hex::short(&self.id)
        ));
        out.push(String::new());
        out.push(format!(
            "Proposal `{}` on `{}` by `{}`{}, changing {} file(s).",
            hex::short(&self.id),
            self.commons,
            self.author,
            self.commit
                .as_ref()
                .map(|c| format!(" at `{}`", short_commit(c)))
                .unwrap_or_default(),
            self.files
        ));
        out.push(String::new());
        if !self.obligations.is_empty() {
            out.push("| Obligation | State | Evidence |".into());
            out.push("| --- | --- | --- |".into());
            for o in &self.obligations {
                let ev: Vec<String> = o
                    .evidence
                    .iter()
                    .map(|e| {
                        format!(
                            "{} `{}` by `{}`{}",
                            e.result,
                            e.kind,
                            e.who,
                            if e.current { "" } else { " (not current)" }
                        )
                    })
                    .collect();
                out.push(format!(
                    "| `{}` | {}{} | {} |",
                    o.name,
                    o.state,
                    if o.marked { " (marked)" } else { "" },
                    if ev.is_empty() {
                        "none".into()
                    } else {
                        ev.join("<br>")
                    }
                ));
            }
            out.push(String::new());
        }
        let rulings: Vec<String> = self
            .rulings
            .iter()
            .map(|r| {
                format!(
                    "`{}` by `{}`{}",
                    r.action,
                    r.who,
                    if r.author { " (author)" } else { "" }
                )
            })
            .collect();
        out.push(format!(
            "Rulings: {}",
            if rulings.is_empty() {
                "none".into()
            } else {
                rulings.join(", ")
            }
        ));
        if !self.missing.is_empty() {
            out.push(String::new());
            out.push("Missing:".into());
            for m in &self.missing {
                out.push(format!("- {m}"));
            }
        }
        if let Some(p) = proof {
            out.push(String::new());
            out.push(format!("Proof: {p}"));
        }
        out.push(String::new());
        out.push(
            "_Approvals are signed ratchet events (`ratchet approve`), not GitHub reviews. This status mirrors the \
             ledger; it decides nothing._"
                .into(),
        );
        out.join("\n")
    }
}

fn one_line(text: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(120).collect()
}
