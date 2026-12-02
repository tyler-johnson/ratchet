//! The Linear API key, and this member's local settings. The key is never in `ratchet.toml`, which is
//! committed: it comes from `LINEAR_API_KEY`, else a command that prints it (`key_command`), else the
//! macOS keychain (`keychain = { service, account }`), each read first from the member's local file and
//! then from `[linear]`. The local file (`[linear] local_file`, else `<config dir>/linear.toml`) is
//! the member's own and never committed: how this machine gets the key, the agent key an approval
//! from Linear grants, and the map from Linear users to forge logins.

use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::process::{Command, Stdio};

/// Fields that would hold a secret, refused in `[linear]`.
const SECRETS: [&str; 4] = ["api_key", "key", "token", "secret"];

/// The member's local file, as JSON; empty when there is none.
pub fn local(p: &Plugin) -> Result<Json> {
    let path = match p.config().get("local_file").and_then(Json::as_str) {
        Some(f) => std::path::PathBuf::from(f),
        None => {
            let env = client::Env {
                vars: p.env.clone(),
                cwd: std::path::PathBuf::from(p.field("repo").unwrap_or(".")),
            };
            match client::keys::config_dir(&env) {
                Ok(d) => d.join("linear.toml"),
                Err(_) => return Ok(json!({})),
            }
        }
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(json!({}));
    };
    let v: toml::Value =
        toml::from_str(&text).map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    serde_json::to_value(v).map_err(|e| Error::new(format!("{}: {e}", path.display())))
}

/// Refuses a secret written into `[linear]`.
fn refuse_secrets(p: &Plugin) -> Result<()> {
    for k in SECRETS {
        if p.config().get(k).is_some() {
            return Err(Error::new(format!(
                "[linear] {k}: the Linear API key never goes in ratchet.toml. Set LINEAR_API_KEY, or key_command \
                 or keychain in your local file"
            )));
        }
    }
    Ok(())
}

/// How the key would be got, without getting it: `env`, `command` or `keychain`. None when no way is
/// configured.
pub fn source(p: &Plugin) -> Option<&'static str> {
    if p.var("LINEAR_API_KEY").is_some() {
        return Some("env");
    }
    let local = local(p).unwrap_or(Json::Null);
    let cfg = p.config();
    if local.get("key_command").is_some() || cfg.get("key_command").is_some() {
        return Some("command");
    }
    if local.get("keychain").is_some() || cfg.get("keychain").is_some() {
        return Some("keychain");
    }
    None
}

/// Whether a key is configured.
pub fn configured(p: &Plugin) -> bool {
    source(p).is_some()
}

/// The command that prints the key from the keychain: macOS's `security`.
pub fn keychain_argv(table: &Json) -> Result<Vec<String>> {
    let service = table
        .get("service")
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Error::new("keychain needs a service"))?;
    let mut argv = vec![
        "security".to_string(),
        "find-generic-password".into(),
        "-s".into(),
        service.into(),
    ];
    if let Some(a) = table.get("account").and_then(Json::as_str) {
        argv.push("-a".into());
        argv.push(a.into());
    }
    argv.push("-w".into());
    Ok(argv)
}

fn run(argv: &[String], what: &str) -> Result<String> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::new(format!("{what} is empty")))?;
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("{what}: couldn't start {program}: {e}")))?;
    if !out.status.success() {
        return Err(Error::new(format!("{what} failed ({})", out.status)));
    }
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if key.is_empty() {
        return Err(Error::new(format!("{what} printed no key")));
    }
    Ok(key)
}

fn argv_of(v: &Json) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The key.
pub fn api_key(p: &Plugin) -> Result<String> {
    refuse_secrets(p)?;
    if let Some(k) = p.var("LINEAR_API_KEY") {
        return Ok(k.to_string());
    }
    let local = local(p)?;
    let cfg = p.config().clone();
    for c in [&local, &cfg] {
        if let Some(cmd) = c.get("key_command") {
            return run(&argv_of(cmd), "key_command");
        }
    }
    for c in [&local, &cfg] {
        if let Some(table) = c.get("keychain") {
            if !cfg!(target_os = "macos") {
                return Err(Error::new("keychain is macOS's: use key_command elsewhere"));
            }
            return run(&keychain_argv(table)?, "the keychain");
        }
    }
    Err(Error::new(
        "no Linear API key: set LINEAR_API_KEY, or key_command or keychain in your local file",
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn the_keychain_is_asked_by_service_and_account() {
        assert_eq!(
            keychain_argv(&json!({ "service": "ratchet-linear", "account": "me" })).unwrap(),
            [
                "security",
                "find-generic-password",
                "-s",
                "ratchet-linear",
                "-a",
                "me",
                "-w"
            ]
        );
        assert!(keychain_argv(&json!({})).is_err());
    }
}
