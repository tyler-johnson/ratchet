//! The kernel: keys, grants, events and authority.
//!
//! Pure. No files, network, clock or randomness. The specification is `docs/formats.md`, and section
//! numbers in this crate refer to it.
//!
//! So far: bytes (§1), algorithms (§2), events and reach (§3), rules, obligations and evidence (§8),
//! genesis (§9), `docs/blocks.md`: lines, the charter, levels, other commons and endings by block,
//! `docs/judging.md`: obligations, evidence, rulings, voices, counting, the rule language and adoption, and
//! `docs/verdicts.md`: verdicts and their truth, kernel versions, the `certified` term, the maker apart,
//! re-judgment at a first pin, marks and acts, and `docs/proofs.md`: a proof's bytes, the prover, and the
//! checker that verifies one without the ledger.

mod adopt;
mod bits;
pub mod cbor;
pub mod charter;
pub mod event;
mod flow;
pub mod genesis;
pub mod id;
pub mod judge;
pub mod key;
pub mod ledger;
pub mod manifest;
pub mod proof;
pub mod rule;
pub mod scope;
mod shape;
pub mod verified;
pub mod view;
pub mod waiting;

pub use charter::{CHARTER, InForce, Seat};
pub use event::{
    At, Body, CharterBlock, Ending, Event, Evidence, Outcome, Proposal, Report, Share, Slice,
    Target, Unshare, Verdict,
};
pub use genesis::{Genesis, NotGenesis};
pub use id::Digest;
pub use judge::{Judged, Judgment, State, Tri};
pub use key::{PublicKey, Signature};
pub use ledger::{Granted, Ledger, Refused};
pub use manifest::{Manifest, Root};
pub use rule::{Apart, Floor, Obligation, Rule, Seats};
pub use scope::{Cap, Need, Region};
pub use verified::{Record, Secret, Verified};
pub use view::{Counted, Level, View};
pub use waiting::{
    Bounds, COPY_CHARGE, Drained, Offered, REFERENCE_CHARGE, Unkept, Waiting, arrange,
};
