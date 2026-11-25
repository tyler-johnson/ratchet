//! The kernel: keys, grants, events and authority.
//!
//! Pure. No files, network, clock or randomness. The specification is `docs/formats.md`, and section
//! numbers in this crate refer to it.
//!
//! So far: bytes (§1), algorithms (§2), events and reach (§3), genesis (§9), and `docs/blocks.md`: lines,
//! the charter, levels, other commons and endings by block. Obligations, evidence and the rule language
//! are not here yet; a decision is a count of approvals.

mod bits;
pub mod cbor;
pub mod charter;
pub mod event;
pub mod genesis;
pub mod id;
pub mod key;
pub mod ledger;
pub mod manifest;
pub mod scope;
mod shape;
pub mod view;

pub use charter::{CHARTER, Seat};
pub use event::{Body, CharterBlock, Ending, Event, Proposal, Report, Share, Target, Unshare};
pub use genesis::Genesis;
pub use id::Digest;
pub use key::{PublicKey, Signature};
pub use ledger::{Ledger, Refused};
pub use manifest::{Manifest, Root};
pub use scope::{Cap, Need, Region};
pub use view::{Level, View};
