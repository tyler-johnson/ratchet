//! The client: what every Ratchet tool shares, and nothing about any outside system. Keys and signing,
//! the constitution to genesis, the ledger's store and sync, the state rebuilt from it and summaries of
//! proposals, and the plugin protocol: its types, the host that runs plugins, and the plugin's end for
//! plugins written in Rust.
//!
//! Not normative. Git, GitHub, Linear and every other system are plugins (`plugins/`), reached through
//! the protocol of `docs/plugins.md`. The one exception is storage: the default store keeps events in a
//! git repository's objects, as a shared folder would, behind the [`store::Store`] trait.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts, sizes and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod cache;
pub mod constitution;
pub mod copies;
pub mod hex;
pub mod hmac;
pub mod host;
pub mod json;
pub mod keys;
pub mod plugin;
pub mod protocol;
pub mod publish;
pub mod reverts;
pub mod rules;
pub mod schema;
pub mod sign;
pub mod signer;
pub mod state;
pub mod store;
pub mod summary;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

/// What a call fails with: a message for the person running it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl Error {
    /// An error with a message.
    pub fn new(message: impl Into<String>) -> Self {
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

/// A result with an [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// The environment a command runs in: its variables and its directory.
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// Variables.
    pub vars: BTreeMap<String, String>,
    /// The working directory.
    pub cwd: PathBuf,
}

impl Env {
    /// A variable, if set and not empty.
    pub fn var(&self, name: &str) -> Option<&str> {
        var_in(&self.vars, name)
    }
}

/// Whether two names are one variable's. Windows ignores their case, and a process there sees each name
/// as it was set: the search path is usually `Path`.
pub fn same_var(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// A variable of `vars`, if set and not empty: by its name as written, else, on Windows, in any case.
pub fn var_in<'a>(vars: &'a BTreeMap<String, String>, name: &str) -> Option<&'a str> {
    vars.get(name)
        .or_else(|| vars.iter().find(|(k, _)| same_var(k, name)).map(|(_, v)| v))
        .map(String::as_str)
        .filter(|v| !v.is_empty())
}
