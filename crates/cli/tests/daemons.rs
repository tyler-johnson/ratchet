//! The daemons' tests, in a binary of their own: they wait on real time, as a catch-up of 3,000 events
//! written to the store one at a time, and beside every other test on a small runner they ran out of it.
//! Cargo runs one test binary at a time.

mod common;
mod serve;
mod serve_batches;
