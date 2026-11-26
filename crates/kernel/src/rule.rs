//! Rules and obligations, as data (§8, judging §2 and §6).
//!
//! Reading is strict: a definition has one encoding, with its defaults left out, so it has one id.

use crate::cbor::{self, Value};
use crate::id::{Digest, OBLIGATION};
use crate::manifest::Root;
use crate::scope::{Range, Region};
use crate::shape;

/// How deep a rule may nest, the outer term being 1.
pub const MAX_RULE_DEPTH: usize = 8;

/// The two actions the kernel reads itself, which no rule may count.
pub(crate) const WAIVE: &[u8] = b"waive";
/// See [`WAIVE`].
pub(crate) const SET_ASIDE: &[u8] = b"set-aside";

/// Whose rulings or evidence don't count: bits of the author, the author and its voice's sponsors at
/// admission, and the subjects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Apart(u8);

impl Apart {
    const AUTHOR: u8 = 1;
    const SPONSORS: u8 = 2;
    const SUBJECTS: u8 = 4;

    fn read(value: Value) -> Option<Apart> {
        let bits = shape::natural(value)?;
        (bits < 8).then(|| Apart(u8::try_from(bits).unwrap_or(0)))
    }

    /// Whether the author is set apart, alone or with its sponsors.
    pub fn author(self) -> bool {
        self.0 & (Self::AUTHOR | Self::SPONSORS) != 0
    }

    /// Whether the author's sponsors at admission are set apart.
    pub fn sponsors(self) -> bool {
        self.0 & Self::SPONSORS != 0
    }

    /// Whether the subjects are set apart.
    pub fn subjects(self) -> bool {
        self.0 & Self::SUBJECTS != 0
    }

    /// Only the subjects.
    pub(crate) fn only_subjects() -> Apart {
        Apart(Self::SUBJECTS)
    }
}

/// Which seats a term is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seats {
    /// A range of seat names.
    Range(Range),
    /// The voices whose `seat/` entries a charter proposal changes.
    Subjects,
}

/// A rule: when a proposal's decision is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Every one holds.
    All(Vec<Rule>),
    /// Some one holds.
    Any(Vec<Rule>),
    /// Every obligation on the proposal is met or waived.
    Met,
    /// The voices with that ruling count for at least that many.
    Count {
        /// The ruling's action.
        action: Vec<u8>,
        /// Whose rulings.
        seats: Seats,
        /// How many.
        at_least: u64,
        /// Whose don't count.
        apart: Apart,
    },
    /// They count for at least a share of the electorate, and for one.
    ShareOf {
        /// The ruling's action.
        action: Vec<u8>,
        /// Whose rulings, and who is in the electorate.
        seats: Seats,
        /// The share's numerator.
        num: u64,
        /// Its denominator.
        den: u64,
        /// Whose don't count.
        apart: Apart,
    },
    /// The voice at that name made that ruling.
    By {
        /// The seat's name.
        seat: Vec<u8>,
        /// The ruling's action.
        action: Vec<u8>,
    },
    /// No ruling of that action, closing or full, from those seats.
    None {
        /// The ruling's action.
        action: Vec<u8>,
        /// Whose rulings.
        seats: Seats,
        /// Whose don't count.
        apart: Apart,
    },
    /// Where the proposal changes a name in the range, the rule must hold.
    Changes {
        /// The names.
        names: Range,
        /// What must hold.
        rule: Box<Rule>,
    },
    /// Its rule holds, and the voices with a current verdict on the proposal count for at least that
    /// many (verdicts §4).
    Certified {
        /// Whose verdicts.
        seats: Seats,
        /// How many.
        at_least: u64,
        /// What must hold besides, and what the judges sign.
        rule: Box<Rule>,
        /// Whose verdicts don't count.
        apart: Apart,
    },
}

impl Rule {
    /// Reads a rule. `None` if it breaks any of §8.
    pub fn read(value: Value) -> Option<Rule> {
        read_rule(value, 1)
    }

    /// The actions it counts toward opening: those in `count`, `share-of` and `by` terms. Verdicts
    /// sponsor nobody.
    pub(crate) fn counted(&self, out: &mut Vec<Vec<u8>>) {
        match self {
            Rule::All(rules) | Rule::Any(rules) => rules.iter().for_each(|r| r.counted(out)),
            Rule::Changes { rule, .. } | Rule::Certified { rule, .. } => rule.counted(out),
            Rule::Count { action, .. } | Rule::ShareOf { action, .. } | Rule::By { action, .. } => {
                if !out.contains(action) {
                    out.push(action.clone());
                }
            }
            Rule::Met | Rule::None { .. } => {}
        }
    }

    /// Whether it has a `certified` term anywhere.
    pub fn is_certified(&self) -> bool {
        match self {
            Rule::All(rules) | Rule::Any(rules) => rules.iter().any(Rule::is_certified),
            Rule::Changes { rule, .. } => rule.is_certified(),
            Rule::Certified { .. } => true,
            _ => false,
        }
    }

    /// The judged rule, which verdicts sign: every `certified` term replaced by its rule.
    pub fn judged(&self) -> Rule {
        match self {
            Rule::All(rules) => Rule::All(rules.iter().map(Rule::judged).collect()),
            Rule::Any(rules) => Rule::Any(rules.iter().map(Rule::judged).collect()),
            Rule::Changes { names, rule } => Rule::Changes {
                names: names.clone(),
                rule: Box::new(rule.judged()),
            },
            Rule::Certified { rule, .. } => rule.judged(),
            other => other.clone(),
        }
    }

    /// Its `certified` terms, each before those inside it.
    pub fn certified_terms(&self) -> Vec<&Rule> {
        let mut out = Vec::new();
        self.terms(&mut out);
        out
    }

    fn terms<'a>(&'a self, out: &mut Vec<&'a Rule>) {
        match self {
            Rule::All(rules) | Rule::Any(rules) => rules.iter().for_each(|r| r.terms(out)),
            Rule::Changes { rule, .. } => rule.terms(out),
            Rule::Certified { rule, .. } => {
                out.push(self);
                rule.terms(out);
            }
            _ => {}
        }
    }
}

fn read_rule(value: Value, depth: usize) -> Option<Rule> {
    if depth > MAX_RULE_DEPTH {
        return None;
    }
    let mut parts = shape::array(value)?.into_iter();
    let mut next = || parts.next();
    let terms = |value: Value| {
        shape::list(value, |r| read_rule(r, depth.saturating_add(1)))
            .filter(|rules| !rules.is_empty())
    };
    let rule = match shape::int(next()?)? {
        0 => Rule::All(terms(next()?)?),
        1 => Rule::Any(terms(next()?)?),
        2 => Rule::Met,
        3 => Rule::Count {
            action: action(next()?)?,
            seats: seats(next()?)?,
            at_least: shape::natural(next()?).filter(|n| *n >= 1)?,
            apart: Apart::read(next()?)?,
        },
        4 => {
            let action = action(next()?)?;
            let seats = seats(next()?)?;
            let num = shape::natural(next()?)?;
            let den = shape::natural(next()?)?;
            if num < 1 || num > den {
                return None;
            }
            Rule::ShareOf {
                action,
                seats,
                num,
                den,
                apart: Apart::read(next()?)?,
            }
        }
        5 => Rule::By {
            seat: shape::bytes(next()?)?,
            action: action(next()?)?,
        },
        6 => Rule::None {
            action: action(next()?)?,
            seats: seats(next()?)?,
            apart: Apart::read(next()?)?,
        },
        7 => Rule::Changes {
            names: shape::range(next()?, next()?)?,
            rule: Box::new(read_rule(next()?, depth.saturating_add(1))?),
        },
        8 => Rule::Certified {
            seats: seats(next()?)?,
            at_least: shape::natural(next()?).filter(|n| *n >= 1)?,
            rule: Box::new(read_rule(next()?, depth.saturating_add(1))?),
            apart: Apart::read(next()?)?,
        },
        _ => return None,
    };
    next().is_none().then_some(rule)
}

/// An action a rule may name: never one the kernel reads itself.
fn action(value: Value) -> Option<Vec<u8>> {
    shape::bytes(value).filter(|a| a != WAIVE && a != SET_ASIDE)
}

fn seats(value: Value) -> Option<Seats> {
    match value {
        Value::Int(0) => Some(Seats::Subjects),
        other => {
            let [from, to] = shape::tuple(other)?;
            shape::range(from, to).map(Seats::Range)
        }
    }
}

/// A slice that evidence must cover: of the proposed version, or of a commons the obligation reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floor {
    /// The commons, or none for the proposed version.
    pub of: Option<Vec<u8>>,
    /// The names.
    pub names: Range,
    /// Whether digests are read, or only names.
    pub view: Root,
}

/// An obligation's definition. Its id is the digest of its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obligation {
    /// The digest of the definition.
    pub id: Digest,
    /// Where it applies.
    pub region: Region,
    /// The evidence kinds that count, rising.
    pub kinds: Vec<Vec<u8>>,
    /// The seat names whose evidence counts.
    pub by: Range,
    /// How many voices, by the count rule.
    pub at_least: u64,
    /// Whose evidence doesn't count.
    pub apart: Apart,
    /// Other commons it depends on, rising.
    pub reads: Vec<Vec<u8>>,
    /// Slices evidence must cover.
    pub floors: Vec<Floor>,
    /// Whether it binds later proposals in its region.
    pub standing: bool,
    /// What is checked or asked, by digest.
    pub question: Option<Digest>,
}

impl Obligation {
    /// Reads a definition. `None` if it breaks §8, a default written out included.
    pub fn read(value: Value) -> Option<Obligation> {
        let id = Digest::of(OBLIGATION, &cbor::encode(&value));
        let mut map = shape::map(value)?;
        let commons = shape::bytes(map.take(0)?)?;
        let names = shape::range(map.take(1)?, map.take(2)?)?;
        let kinds = shape::list(map.take(3)?, shape::bytes)
            .filter(|kinds| !kinds.is_empty() && shape::rising(kinds))?;
        let by = shape::optional(map.take(4), |value| {
            let [from, to] = shape::tuple(value)?;
            shape::range(from, to).filter(|r| !r.is_all())
        })?
        .unwrap_or_else(Range::all);
        let at_least =
            shape::optional(map.take(5), |v| shape::natural(v).filter(|n| *n > 1))?.unwrap_or(1);
        let apart = shape::optional(map.take(6), |v| Apart::read(v).filter(|a| a.0 != 0))?
            .unwrap_or_default();
        let reads = shape::optional(map.take(7), |value| {
            shape::list(value, shape::bytes)
                .filter(|reads| !reads.is_empty() && shape::rising(reads))
        })?
        .unwrap_or_default();
        let floors = shape::optional(map.take(8), |value| {
            shape::list(value, |f| read_floor(f, &reads)).filter(|floors| !floors.is_empty())
        })?
        .unwrap_or_default();
        let standing =
            shape::optional(map.take(9), |v| shape::boolean(v).filter(|b| *b))?.is_some();
        let question = shape::optional(map.take(10), shape::digest)?;
        map.is_empty().then_some(Obligation {
            id,
            region: Region { commons, names },
            kinds,
            by,
            at_least,
            apart,
            reads,
            floors,
            standing,
            question,
        })
    }
}

fn read_floor(value: Value, reads: &[Vec<u8>]) -> Option<Floor> {
    let [of, from, to, view] = shape::tuple(value)?;
    let of = shape::or_null(of, shape::bytes)?;
    if of.as_ref().is_some_and(|of| !reads.contains(of)) {
        return None;
    }
    Some(Floor {
        of,
        names: shape::range(from, to)?,
        view: read_view(view)?,
    })
}

/// `0` full, `1` names.
pub(crate) fn read_view(value: Value) -> Option<Root> {
    match shape::int(value)? {
        0 => Some(Root::Full),
        1 => Some(Root::Names),
        _ => None,
    }
}
