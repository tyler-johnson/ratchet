//! A small argument reader: positionals, `--flag value` or `--flag=value`, switches, and `--`.

use client::{Error, Result};
use std::collections::BTreeMap;

/// Options that take no value.
const SWITCHES: &[&str] = &[
    "local",
    "if-missing",
    "template",
    "new-nonce",
    "force",
    "dry-run",
    "all",
    "no-move",
    "pull-only",
    "checkpoint",
    "json",
    "ff-only",
    "no-check",
    "machine",
    "reverts",
];

#[derive(Debug, Default)]
pub(crate) struct Args {
    pub(crate) pos: Vec<String>,
    opts: BTreeMap<String, Vec<String>>,
    /// After `--`.
    pub(crate) rest: Vec<String>,
}

impl Args {
    pub(crate) fn parse(raw: &[String]) -> Result<Args> {
        let mut out = Args::default();
        let mut it = raw.iter();
        while let Some(a) = it.next() {
            if a == "--" {
                out.rest = it.cloned().collect();
                break;
            }
            if let Some(flag) = a.strip_prefix("--") {
                let (name, value) = match flag.split_once('=') {
                    Some((n, v)) => (n.to_string(), Some(v.to_string())),
                    None => (flag.to_string(), None),
                };
                let value = if SWITCHES.contains(&name.as_str()) {
                    value.unwrap_or_else(|| "true".into())
                } else {
                    match value {
                        Some(v) => v,
                        None => it
                            .next()
                            .cloned()
                            .ok_or_else(|| Error::new(format!("--{name} takes a value")))?,
                    }
                };
                out.opts.entry(name).or_default().push(value);
            } else if a == "-C" || a == "-m" {
                let v = it
                    .next()
                    .cloned()
                    .ok_or_else(|| Error::new(format!("{a} takes a value")))?;
                let name = a.trim_start_matches('-').to_string();
                out.opts.entry(name).or_default().push(v);
            } else {
                out.pos.push(a.clone());
            }
        }
        Ok(out)
    }

    pub(crate) fn opt(&self, name: &str) -> Option<&str> {
        self.opts
            .get(name)
            .and_then(|v| v.last())
            .map(String::as_str)
    }

    /// Every value an option was given, in order.
    pub(crate) fn all(&self, name: &str) -> Vec<&str> {
        self.opts
            .get(name)
            .map(|v| v.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.opts.contains_key(name)
    }

    pub(crate) fn take(&mut self) -> Option<String> {
        (!self.pos.is_empty()).then(|| self.pos.remove(0))
    }

    /// Fails on options a command doesn't know.
    pub(crate) fn only(&self, known: &[&str]) -> Result<()> {
        let global = ["C", "key", "key-env", "signer", "commons", "push"];
        for name in self.opts.keys() {
            if !known.contains(&name.as_str()) && !global.contains(&name.as_str()) {
                return Err(Error::new(format!("unknown option --{name}")));
            }
        }
        Ok(())
    }
}
