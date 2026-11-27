//! Signs events and builds worlds to test the kernel with. Not a client: it will sign anything.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

pub mod dump;
pub mod make;
pub mod rng;
pub mod world;

pub use make::{
    Draft, Signer, approvals, cap, genesis, genesis_listing, genesis_of, share, unshare,
};
pub use rng::Rng;
