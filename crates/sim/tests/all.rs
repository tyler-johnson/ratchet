//! Every test file here as a module of one binary, but `waiting_memory.rs`, whose counting allocator is the
//! whole process's: it stays a binary of its own (`Cargo.toml`).

mod admission;
mod cbor;
mod charter;
mod equiv;
mod judging;
mod judging_cases;
mod kept;
mod kept_round2;
mod kept_round3;
mod kept_round4;
mod manifest;
mod proofs;
mod proofs_cases;
mod signatures;
mod vectors;
mod verdicts;
mod verdicts_cases;
mod waiting;
mod waiting_attacks;
mod waiting_round3;
mod waiting_round4;
mod worlds;
