//! The `ratchet` command line: the first trial of Ratchet's software domain, on git, GitHub and Linear.
//!
//! Not normative. Everything here is built on the kernel's public API and adds no rule of judging: a
//! commons is a git branch, a proposal is a commit against the branch's head, a manifest maps file
//! paths to digests of their content, and events live in git objects under `refs/ratchet/events`, so a
//! team needs no server beyond the git remote it already has. GitHub and Linear are mirrors and
//! context: nothing they say changes a ruling. See `crates/cli/README.md`.
//!
//! All I/O is here: the `git` binary, files under the user's config directory, and HTTP behind
//! [`http::Http`], which tests replace with [`http::Fake`].
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts, sizes and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

mod args;
mod commands;
mod constitution;
mod git;
mod github;
mod hex;
pub mod http;
mod keys;
mod linear;
mod manifest;
mod publish;
mod rules;
mod sign;
mod state;
mod store;
mod summary;
#[cfg(test)]
mod tests;
mod workflow;

use std::collections::BTreeMap;
use std::fmt;
use std::io::Write;
use std::path::PathBuf;

/// What a command fails with: a message for the person running it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Error(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error(format!("i/o: {e}"))
    }
}

impl From<std::string::FromUtf8Error> for Error {
    fn from(e: std::string::FromUtf8Error) -> Self {
        Error(format!("not UTF-8: {e}"))
    }
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

/// Where a command runs: its directory, its environment, its HTTP client and where it writes.
pub struct Ctx {
    /// The directory it runs in, as if it were the process's.
    pub cwd: PathBuf,
    /// The environment it reads: `RATCHET_*`, `GITHUB_*`, `LINEAR_API_KEY`, `HOME`, `APPDATA`, ...
    pub env: BTreeMap<String, String>,
    /// How it reaches GitHub and Linear.
    pub http: Box<dyn http::Http>,
    /// Where it writes what it reports.
    pub out: Box<dyn Write>,
}

impl Ctx {
    /// A context for the process: its directory, its environment, a real HTTP client and stdout.
    pub fn process() -> Result<Self> {
        Ok(Ctx {
            cwd: std::env::current_dir()?,
            env: std::env::vars().collect(),
            http: Box::new(http::Ureq::new()),
            out: Box::new(std::io::stdout()),
        })
    }

    pub(crate) fn var(&self, name: &str) -> Option<&str> {
        self.env
            .get(name)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    pub(crate) fn say(&mut self, line: impl AsRef<str>) -> Result<()> {
        writeln!(self.out, "{}", line.as_ref())?;
        Ok(())
    }
}

/// Runs one command, `args` without the program's name.
pub fn run(args: &[String], ctx: &mut Ctx) -> std::result::Result<(), Error> {
    commands::run(args, ctx)
}

/// The usage text.
pub fn usage() -> &'static str {
    commands::USAGE
}
