//! Whether a charter's rule could open some change (judging §7), the half of "can be adopted" that reads
//! the sponsorship graph. Counted on sponsorship at admission and the roots, never on vouches, so that no
//! later revocation can make the rule impossible.

use crate::charter::{CHARTER, Text};
use crate::flow::Graph;
use crate::id::Digest;
use crate::rule::{Apart, Rule, Seats, WAIVE};
use crate::scope::{self, Cap, Need, Range, Region};
use std::collections::{BTreeMap, BTreeSet};

/// A live seat, as adoption sees it.
#[derive(Clone, Debug)]
pub(crate) struct Elector {
    pub(crate) name: Vec<u8>,
    pub(crate) voice: Digest,
    pub(crate) caps: Vec<Cap>,
}

/// The live seats of a charter, and the graph on sponsorship at admission.
#[derive(Clone, Debug, Default)]
pub(crate) struct Electorate {
    pub(crate) seats: Vec<Elector>,
    pub(crate) graph: Graph,
    /// Each voice's sponsors at admission.
    pub(crate) admitted: BTreeMap<Digest, BTreeSet<Digest>>,
}

/// Names whose change alone adoption can refuse: prefixes, and whole names.
const LOCKED: [&[u8]; 5] = [b"seat/", b"root/", b"ended/", b"commons/", b"oblige/"];
const EXACT: [&[u8]; 3] = [b"rule/charter", b"sealed", b"kernel"];

fn holds(caps: &[Cap], action: &[u8], region: Region) -> bool {
    let need = Need {
        action: action.to_vec(),
        region,
    };
    scope::all_inside(&[Cap::from(need)], caps)
}

fn on_charter(name: &[u8]) -> Region {
    Region {
        commons: CHARTER.to_vec(),
        names: Range::only(name),
    }
}

/// The first name in a range whose change alone adoption can never refuse.
pub(crate) fn free(from: &[u8], to: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut ranges: Vec<(Vec<u8>, Vec<u8>)> = LOCKED
        .iter()
        .filter_map(|prefix| {
            let (last, head) = prefix.split_last()?;
            Some((prefix.to_vec(), [head, &[last.saturating_add(1)]].concat()))
        })
        .collect();
    ranges.extend(EXACT.iter().map(|n| (n.to_vec(), [n, &[0][..]].concat())));
    let mut at = from.to_vec();
    loop {
        let was = at.clone();
        for (a, b) in &ranges {
            if a.as_slice() <= at.as_slice() && at.as_slice() < b.as_slice() {
                at = b.clone();
            }
        }
        if was == at {
            return to.is_none_or(|to| at.as_slice() < to).then_some(at);
        }
    }
}

/// For one name, the seats and apart that each action is forbidden from by the `none` terms that bind it.
fn nones(rule: &Rule, name: &[u8], out: &mut BTreeMap<Vec<u8>, Vec<(Seats, Apart)>>) {
    match rule {
        Rule::All(rules) | Rule::Any(rules) => rules.iter().for_each(|r| nones(r, name, out)),
        Rule::Changes { names, rule } if names.contains(name) => nones(rule, name, out),
        Rule::Certified { rule, .. } => nones(rule, name, out),
        Rule::None {
            action,
            seats,
            apart,
        } => out
            .entry(action.clone())
            .or_default()
            .push((seats.clone(), *apart)),
        _ => {}
    }
}

fn ends(rule: &Rule, out: &mut BTreeSet<Vec<u8>>) {
    match rule {
        Rule::All(rules) | Rule::Any(rules) => rules.iter().for_each(|r| ends(r, out)),
        Rule::Changes { names, rule } => {
            out.insert(names.from().to_vec());
            out.extend(names.to().map(<[u8]>::to_vec));
            ends(rule, out);
        }
        Rule::Certified { rule, .. } => ends(rule, out),
        _ => {}
    }
}

/// Whether the rule could open some change, and each charter obligation can be cleared by two voices.
/// Under a rule with a `certified` term, some live seat that holds `order` on the charter is taken out
/// as the maker of the block, the same one for the whole rule (verdicts §8).
pub(crate) fn could_open(text: &Text, electorate: &Electorate) -> bool {
    closed(text, electorate).is_none()
}

/// Why a charter's rule couldn't open anything: the first charter obligation, by entry name, that fewer
/// than two voices may waive, named whole; or none, where the rule could open no change.
pub(crate) fn closed(text: &Text, electorate: &Electorate) -> Option<Option<Vec<u8>>> {
    let Some(rule) = text.rules.get(CHARTER) else {
        return Some(None);
    };
    let none = BTreeSet::new();
    for (name, obligation) in &text.obliges {
        if obligation.region.commons != CHARTER {
            continue;
        }
        let waivers: BTreeSet<Digest> = electorate
            .seats
            .iter()
            .filter(|s| holds(&s.caps, &rule_action(WAIVE), obligation.region.clone()))
            .map(|s| s.voice)
            .collect();
        if electorate.graph.count(&none, &waivers, &none) < 2 {
            return Some(Some(name.clone()));
        }
    }
    let mut cuts: BTreeSet<Vec<u8>> = [Vec::new()].into_iter().collect();
    ends(rule, &mut cuts);
    for obligation in text.obliges.values() {
        let names = &obligation.region.names;
        cuts.insert(names.from().to_vec());
        cuts.extend(names.to().map(<[u8]>::to_vec));
    }
    let cuts: Vec<Vec<u8>> = cuts.into_iter().collect();
    let names: Vec<Vec<u8>> = cuts
        .iter()
        .enumerate()
        .filter_map(|(at, from)| free(from, cuts.get(at.saturating_add(1)).map(Vec::as_slice)))
        .collect();
    let makers: Vec<Option<Digest>> = if rule.is_certified() {
        let orders = |s: &&Elector| holds(&s.caps, b"order", everywhere());
        let voices: BTreeSet<Digest> = electorate
            .seats
            .iter()
            .filter(orders)
            .map(|s| s.voice)
            .collect();
        voices.into_iter().map(Some).collect()
    } else {
        vec![None]
    };
    let opens = makers.iter().any(|maker| {
        names.iter().any(|name| {
            let mut forbidden = BTreeMap::new();
            nones(rule, name, &mut forbidden);
            let best = Best {
                electorate,
                name,
                forbidden: &forbidden,
                maker: *maker,
            };
            electorate
                .seats
                .iter()
                .filter(|a| holds(&a.caps, b"propose", on_charter(name)))
                .any(|author| best.holds(rule, author))
        })
    });
    (!opens).then_some(None)
}

fn everywhere() -> Region {
    Region {
        commons: CHARTER.to_vec(),
        names: Range::all(),
    }
}

fn rule_action(action: &[u8]) -> Vec<u8> {
    [b"rule/", action].concat()
}

/// The best case for one proposal of one free name by one author: every live seat makes every ruling it
/// may, except where a `none` that binds the name would count it.
struct Best<'a> {
    electorate: &'a Electorate,
    name: &'a [u8],
    forbidden: &'a BTreeMap<Vec<u8>, Vec<(Seats, Apart)>>,
    /// The voice of the block's maker, apart from every `certified` term.
    maker: Option<Digest>,
}

impl Best<'_> {
    fn gone(&self, apart: Apart, author: &Elector) -> BTreeSet<Digest> {
        let mut out = BTreeSet::new();
        if apart.author() {
            out.insert(author.voice);
        }
        if apart.sponsors() {
            out.extend(
                self.electorate
                    .admitted
                    .get(&author.voice)
                    .into_iter()
                    .flatten(),
            );
        }
        out
    }

    /// A single free name has no subjects.
    fn within(seat: &Elector, seats: &Seats) -> bool {
        matches!(seats, Seats::Range(range) if range.contains(&seat.name))
    }

    fn makes(&self, seat: &Elector, action: &[u8], author: &Elector) -> bool {
        let may = holds(&seat.caps, &rule_action(action), on_charter(self.name));
        let barred = self
            .forbidden
            .get(action)
            .into_iter()
            .flatten()
            .any(|(s, a)| Self::within(seat, s) && !self.gone(*a, author).contains(&seat.voice));
        may && !barred
    }

    fn holds(&self, rule: &Rule, author: &Elector) -> bool {
        let seats = &self.electorate.seats;
        let count = |action: &[u8], within: &Seats, apart: Apart| {
            let yes: BTreeSet<Digest> = seats
                .iter()
                .filter(|s| Self::within(s, within) && self.makes(s, action, author))
                .map(|s| s.voice)
                .collect();
            let graph = &self.electorate.graph;
            graph.count(&BTreeSet::new(), &yes, &self.gone(apart, author))
        };
        match rule {
            Rule::All(rules) => rules.iter().all(|r| self.holds(r, author)),
            Rule::Any(rules) => rules.iter().any(|r| self.holds(r, author)),
            Rule::Changes { names, rule } => !names.contains(self.name) || self.holds(rule, author),
            // Two voices may waive every charter obligation.
            Rule::None { .. } | Rule::Met => true,
            Rule::By { seat, action } => seats
                .iter()
                .any(|s| s.name == *seat && self.makes(s, action, author)),
            Rule::Count {
                action,
                seats,
                at_least,
                apart,
            } => count(action, seats, *apart) >= *at_least,
            Rule::ShareOf {
                action,
                seats,
                apart,
                ..
            } => count(action, seats, *apart) >= 1,
            // Its rule, and the live seats in range that may sign verdicts, its apart and the maker out.
            Rule::Certified {
                seats: within,
                at_least,
                rule,
                apart,
            } => {
                let judges: BTreeSet<Digest> = seats
                    .iter()
                    .filter(|s| Self::within(s, within))
                    .filter(|s| holds(&s.caps, b"verdict", on_charter(self.name)))
                    .map(|s| s.voice)
                    .collect();
                let mut gone = self.gone(*apart, author);
                gone.extend(self.maker);
                let graph = &self.electorate.graph;
                self.holds(rule, author)
                    && graph.count(&BTreeSet::new(), &judges, &gone) >= *at_least
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::free;

    #[test]
    fn free_names() {
        assert_eq!(free(b"", None), Some(Vec::new()));
        assert_eq!(free(b"seat/", None), Some(b"seat0".to_vec()));
        assert_eq!(
            free(b"rule/charter", None),
            Some(b"rule/charter\0".to_vec())
        );
        assert_eq!(free(b"rule/charter", Some(b"rule/charter\0")), None);
        assert_eq!(free(b"root/zz", Some(b"root0")), None);
        assert_eq!(free(b"commons/", None), Some(b"commons0".to_vec()));
        assert_eq!(free(b"sealed", None), Some(b"sealed\0".to_vec()));
        assert_eq!(free(b"kernel", None), Some(b"kernel\0".to_vec()));
    }
}
