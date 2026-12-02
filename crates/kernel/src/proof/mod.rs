//! Proofs (`docs/proofs.md`): what one can say (§3), its bytes (§7), the prover, and the checker that
//! verifies one without the ledger (§8), deltas included (§9).
//!
//! A proof is genesis, its anchors, every event they reach as the bytes on the wire, a question and its
//! answer. The checker is the kernel: it admits the proof's events into a ledger of their own and answers
//! the question in the anchors' reach, so no rule of judging is new here. What is new is that it refuses
//! what is missing. Section numbers in this module refer to `docs/proofs.md`.
//!
//! Out of this module, as the text says: a proof lighter than a reach (§10), the strength report
//! (question 7 is reserved, and `malformed`), forks of a ledger, and the in-toto wrapper.

mod answer;
mod bytes;
mod check;

pub use answer::{answer, prove};
pub use check::Checker;

use crate::id::Digest;
use crate::scope::Cap;
use crate::view::Level;
use std::collections::{BTreeMap, BTreeSet};

/// A proof's media type, for transport (§7).
pub const MEDIA_TYPE: &str = "application/vnd.ratchet.proof.v1+cbor";
/// The proof format this kernel reads and writes: key 0.
pub const VERSION: i64 = 2;
/// A proof names this many anchors at most.
pub const MAX_ANCHORS: usize = 64;

/// What a proof can ask (§3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// The status of a block of a commons other than the charter, by the commons' name and the block's id.
    Status {
        /// The commons, by name.
        commons: Vec<u8>,
        /// The block's id (`Report::id`).
        block: Digest,
    },
    /// The decision on a proposal.
    Decision(Digest),
    /// The truth of a verdict.
    Truth(Digest),
    /// Whether an act on a proposal is permitted to a grant: the proposal, then the grant.
    Permits(Digest, Digest),
    /// The level of an event.
    Level(Digest),
    /// The standing of a grant: a seat's id or a share's event.
    Standing(Digest),
    /// Whether an event is in the reach.
    In(Digest),
}

/// A status code: matched, unmatched or uncertified (blocks §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Code 0.
    Matched,
    /// Code 1.
    Unmatched,
    /// Code 2.
    Uncertified,
}

/// An obligation in a judgment: its state with rulings and bare, each none where it doesn't bind that
/// way, and its mark. A state is its code: 0 unmet, 1 met, 2 refuted, 3 disputed, 4 waived, 5 unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    /// With rulings.
    pub state: Option<u8>,
    /// Bare: 5 where the record can't say.
    pub bare: Option<u8>,
    /// Its mark.
    pub mark: BTreeSet<Digest>,
}

/// A judgment as an answer shows it (§3): open, open bare (none where unknown), its mark, each
/// obligation, and its certificate with rulings and bare (none bare where that can't be said).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judgment {
    /// Whether the decision is open.
    pub open: bool,
    /// Whether it is open bare, or none where the record can't say.
    pub bare: Option<bool>,
    /// Where the two differ, the rulings that make them.
    pub mark: BTreeSet<Digest>,
    /// Each obligation, by id.
    pub obligations: BTreeMap<Digest, Bound>,
    /// Every current verdict of every `certified` term of the rule with rulings.
    pub certificate: BTreeSet<Digest>,
    /// The same of the bare rule, bare; none where that can't be said.
    pub bare_certificate: Option<BTreeSet<Digest>>,
}

/// A first report in a status answer: its id, the proposal it names, its own judgment and the first
/// pin's judgments of it again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct First {
    /// The proposal it names, if it names one.
    pub proposal: Option<Digest>,
    /// Its own judgment, made in its own reach: none where it names no proposal of its commons.
    pub own: Option<Judgment>,
    /// The first pin's judgment of it in its synced set, where the pin judged it again with rulings.
    pub again: Option<Judgment>,
    /// The first pin's judgment of it in its own reach with the blocks below read as final, where a
    /// block below reads otherwise there (P265).
    pub last: Option<Judgment>,
}

/// A side of a decision (§3): judged where the reach stands, or landed by an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    /// Not carried out: the judgment where it stands, never final.
    Stands(Judgment),
    /// Carried out by an event: whether that is final, and the judgment it landed with.
    Landed {
        /// The charter block or first report that carried it out.
        by: Digest,
        /// Whether it is final (§4).
        settled: bool,
        /// The judgment it landed with, both halves made in the landing's reach.
        judgment: Judgment,
    },
}

/// What an answer says of its question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// A block's status.
    Status {
        /// With rulings.
        status: Status,
        /// Bare, or none where unknown.
        bare: Option<Status>,
        /// Whether it is final (§4).
        settled: bool,
        /// Whether the block is on its commons' chain in the reach.
        on_chain: bool,
        /// Each first report, by id.
        reports: BTreeMap<Digest, First>,
        /// The block's marks.
        marks: BTreeSet<Digest>,
    },
    /// A decision's two sides, and where they differ, what makes them.
    Decision {
        /// With rulings.
        ruled: Box<Side>,
        /// Bare, or none where whether it landed bare is unknown.
        bare: Option<Box<Side>>,
        /// The marks that make the sides differ.
        marks: BTreeSet<Digest>,
    },
    /// A verdict's truth, and the judged decision it states, if its `at` names a block it can be judged
    /// on.
    Truth(bool, Option<Judgment>),
    /// Whether an act is permitted, the judgment the grant's report onto the head would get, and
    /// whether it is permitted bare (none where unknown).
    Permits(bool, Option<Judgment>, Option<bool>),
    /// An event's level, and bare (none where unknown).
    Level(Level, Option<Level>),
    /// Whether a grant stands, its capabilities, and whether it stands bare (none where unknown).
    Standing(bool, Vec<Cap>, Option<bool>),
    /// Whether an event is in the reach.
    In(bool),
}

/// A proof's answer (§7): the line, the kernel version in force, what it says, the version in force
/// bare (none where the bare line is unknown), and the line's marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The charter block in force, or the ledger's id.
    pub line: Digest,
    /// The kernel version in force.
    pub version: u64,
    /// What it says.
    pub said: Said,
    /// The version in force bare.
    pub bare_version: Option<u64>,
    /// The closure of every charter block on the line not known to be in force bare.
    pub line_marks: BTreeSet<Digest>,
}

impl Answer {
    /// Its one encoding.
    pub fn encode(&self) -> Vec<u8> {
        crate::cbor::encode(&self.value())
    }
}

/// Why a proof is refused (§8). Each but `NotAnEvent` names nothing more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not a proof of this form (step 1).
    Malformed,
    /// More events than the checker's limit (step 1).
    TooLarge,
    /// Its genesis, or an event, is of another ledger (steps 2 and 4).
    OtherLedger,
    /// Its genesis is no ledger (step 2).
    NotALedger,
    /// Its events don't rise by id (step 3).
    NotCanonical,
    /// Some event isn't one: the lowest id of those that fail (steps 3 and 8).
    NotAnEvent(Digest),
    /// A base id the checker doesn't hold (step 5).
    NoBase,
    /// A reference, or an event of the reach, isn't there (steps 6 and 7).
    Missing,
    /// An anchor isn't there (step 6).
    NoAnchor,
    /// An event outside the reach (step 7).
    Extra,
    /// The reach holds two lines (step 9).
    TwoLines,
    /// The line isn't the checker's (step 10).
    OffLine,
    /// The question names nothing in the reach (step 11).
    NoSubject,
    /// The answer isn't the one computed (step 12).
    Differs,
}

impl Refusal {
    /// Its name in the text.
    pub fn name(&self) -> &'static str {
        match self {
            Refusal::Malformed => "malformed",
            Refusal::TooLarge => "too-large",
            Refusal::OtherLedger => "other-ledger",
            Refusal::NotALedger => "not-a-ledger",
            Refusal::NotCanonical => "not-canonical",
            Refusal::NotAnEvent(_) => "not-an-event",
            Refusal::NoBase => "no-base",
            Refusal::Missing => "missing",
            Refusal::NoAnchor => "no-anchor",
            Refusal::Extra => "extra",
            Refusal::TwoLines => "two-lines",
            Refusal::OffLine => "off-line",
            Refusal::NoSubject => "no-subject",
            Refusal::Differs => "differs",
        }
    }
}

/// What a checker makes of a proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Accepted, with its answer.
    Accepted(Box<Answer>),
    /// Refused.
    Refused(Refusal),
    /// Held, naming the lowest kernel version it needs and the checker lacks. Never final.
    Held(u64),
}

/// Why no proof can be made, or no answer given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unprovable {
    /// Not 1 to 64 anchors.
    Anchors,
    /// An anchor or base event the ledger doesn't hold.
    NotHeld,
    /// The anchors reach two lines.
    TwoLines,
    /// The question names nothing in the reach.
    NoSubject,
    /// A judgment the answer needs is under a version this kernel lacks: the lowest.
    Held(u64),
}
