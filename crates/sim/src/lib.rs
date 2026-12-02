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
    Draft, Signer, approvals, cap, genesis, genesis_listing, genesis_of, share, share_obliging,
    unshare,
};
pub use rng::Rng;

/// A value as the dump writes it, `true`, `false` or, bare, `unknown`, whether the kernel gives a bare
/// result as a bool or a value that can be unknown, so the dumper builds against kernels of either shape.
pub fn text(value: &impl std::fmt::Debug) -> String {
    format!("{value:?}").to_lowercase()
}

/// An obligation's state one way, whether the kernel gives it as a state or as none where the obligation
/// doesn't bind that way, so the dumper builds against kernels of either shape.
pub trait OneWay {
    /// The state, or none.
    fn way(&self) -> Option<kernel::State>;

    /// Its name in the text, or `none`.
    fn label(&self) -> &'static str {
        self.way().map_or("none", kernel::State::name)
    }
}

impl OneWay for kernel::State {
    fn way(&self) -> Option<kernel::State> {
        Some(*self)
    }
}

impl OneWay for Option<kernel::State> {
    fn way(&self) -> Option<kernel::State> {
        *self
    }
}
