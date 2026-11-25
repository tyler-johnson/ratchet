//! The kernel: keys, grants, events and authority.
//!
//! Pure. No files, network, clock or randomness. The specification is `docs/formats.md`, and section
//! numbers in this crate refer to it.
//!
//! So far: bytes (§1), algorithms (§2), events and reach (§3), authority (§4) and as much of genesis
//! (§9) as they need. Charter changes, blocks, obligations and decisions are not here yet.

pub mod authority;
pub mod cbor;
pub mod event;
pub mod genesis;
pub mod id;
pub mod key;
pub mod ledger;
pub mod scope;
mod shape;

pub use authority::{Authority, Level};
pub use event::{Body, Ending, Event, Share, Target, Unshare};
pub use genesis::{Genesis, Seat};
pub use id::Digest;
pub use key::{PublicKey, Signature};
pub use ledger::{Ledger, Reach, Refused};
pub use scope::{Cap, Need, Region};
