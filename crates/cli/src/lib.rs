//! The `ratchet` command line: the core commands, and the host that runs plugins.
//!
//! Not normative. The core knows keys, the constitution, the ledger's store, and the plugin protocol of
//! `docs/plugins.md`; git, GitHub, Linear, signals and every other system are plugins (`plugins/`).
//! See `crates/cli/README.md`.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts, sizes and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

mod args;
pub mod board;
mod charter;
mod commands;
mod core;
mod intake;
mod machine;
mod onto;
mod scaffold;
pub mod serve;
mod signer;

use client::host::Launcher;
use std::io::Write;

pub use client::{Error, Result};

/// Where a command runs: its environment, how it starts plugins, and where it writes.
pub struct Ctx {
    /// Variables and the working directory.
    pub env: client::Env,
    /// How plugins are started: processes, or for tests functions in this one.
    pub launcher: Box<dyn Launcher>,
    /// Where it writes what it reports.
    pub out: Box<dyn Write>,
}

impl Ctx {
    /// A context for the process: its directory, its environment, plugins as processes, and stdout.
    pub fn process() -> Result<Self> {
        Ok(Ctx {
            env: client::Env {
                vars: std::env::vars().collect(),
                cwd: std::env::current_dir()?,
            },
            launcher: Box::new(client::host::Processes),
            out: Box::new(std::io::stdout()),
        })
    }

    pub(crate) fn say(&mut self, line: impl AsRef<str>) -> Result<()> {
        writeln!(self.out, "{}", line.as_ref())?;
        Ok(())
    }
}

/// Runs one command, `args` without the program's name.
pub fn run(args: &[String], ctx: &mut Ctx) -> Result<()> {
    commands::run(args, ctx)
}

/// Runs one command, and gives the status to exit with: 0, or the `exit_status` a plugin's command
/// answered with.
pub fn run_status(args: &[String], ctx: &mut Ctx) -> Result<u8> {
    commands::run_status(args, ctx)
}

/// The usage text.
pub fn usage() -> &'static str {
    commands::USAGE
}
