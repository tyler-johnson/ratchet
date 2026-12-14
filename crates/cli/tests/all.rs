//! Every test file here as a module of one binary, but the daemons' (`daemons.rs`): each binary links the
//! whole CLI, so one is far cheaper than one per file. `Cargo.toml` turns off cargo's binary per file
//! (`autotests = false`).

mod agents;
mod approvals;
mod attacks;
mod board;
mod charter;
mod checks;
mod ci_jobs;
mod cli;
mod common;
mod copies;
mod decisions;
mod e2e;
mod flow;
mod github;
mod github_surface;
mod intake;
mod kept;
mod linear;
mod live;
mod mux;
mod narrow;
mod onto;
mod ops;
mod pipeline;
mod prepush;
mod presets;
mod protocol;
mod ready;
mod recurring;
mod reverts;
mod review;
mod scale;
mod session;
mod signals;
mod signals_base;
mod signer;
mod sources;
mod templates;
mod triage;
mod work;
