//! Talking to a running session, for a session runner: typing a line into it (`mux send`), and looking
//! at it (`mux show`): whether it is still there, how long its screen has stayed the same, and the
//! multiplexer's own word for what an agent in it is doing where it has one (Herdr's `agent_status`).
//!
//! | | tmux | Rex | Herdr |
//! | --- | --- | --- | --- |
//! | Send | `send-keys -t <%pane> -l <text>`, then `send-keys -t <%pane> Enter` | `send -s <session> -b <block> <text>`, then `send-key -s <session> -b <block> enter` | `pane run <pane> <text>` |
//! | Screen | `capture-pane -p -t <%pane>` | `capture -s <session> -b <block>` | `pane read <pane> --source recent` |
//!
//! Idle time is the same on every backend: the screen is read, and its digest compared with the last
//! look's, kept in `<label>.screen` beside the session's record. Nothing goes through a shell.

use crate::backend::{Backend, Kind, Session};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::path::Path;

/// A line safe to type: no control characters (a newline would submit part of it), at most 4,000
/// characters, and not starting with `-`, which a backend would read as an option. Line breaks in what
/// was given become spaces.
pub fn clean_text(text: &str) -> Result<String> {
    let one: String = text
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    let one = one.trim().to_string();
    if one.is_empty() {
        return Err(Error::new("nothing to send"));
    }
    if one.chars().count() > 4000 {
        return Err(Error::new("a line to send is at most 4,000 characters"));
    }
    if one.chars().any(char::is_control) {
        return Err(Error::new("a line to send can't hold control characters"));
    }
    Ok(if one.starts_with('-') {
        format!(" {one}")
    } else {
        one
    })
}

fn owned(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_string()).collect()
}

impl Backend {
    fn with_bin(&self, args: Vec<String>) -> Vec<String> {
        let mut v = vec![self.bin.clone()];
        if self.kind == Kind::Tmux
            && let Some(sock) = &self.socket
        {
            v.extend(owned(&["-L", sock]));
        }
        v.extend(args);
        v
    }

    /// The commands that type `text` into the session and press Enter.
    pub fn send_argvs(&self, s: &Session, text: &str) -> Vec<Vec<String>> {
        match self.kind {
            Kind::Tmux => vec![
                self.with_bin(owned(&["send-keys", "-t", &s.pane, "-l", text])),
                self.with_bin(owned(&["send-keys", "-t", &s.pane, "Enter"])),
            ],
            Kind::Rex => vec![
                self.with_bin(owned(&["send", "-s", &s.id, "-b", &s.pane, text])),
                self.with_bin(owned(&["send-key", "-s", &s.id, "-b", &s.pane, "enter"])),
            ],
            Kind::Herdr => vec![self.with_bin(owned(&["pane", "run", &s.pane, text]))],
        }
    }

    /// The command that prints the session's screen.
    pub fn screen_argv(&self, s: &Session) -> Vec<String> {
        self.with_bin(match self.kind {
            Kind::Tmux => owned(&["capture-pane", "-p", "-t", &s.pane]),
            Kind::Rex => owned(&["capture", "-s", &s.id, "-b", &s.pane]),
            Kind::Herdr => owned(&["pane", "read", &s.pane, "--source", "recent"]),
        })
    }

    /// Types a line into the session, and presses Enter.
    pub fn send(&self, s: &Session, text: &str) -> Result<()> {
        let text = clean_text(text)?;
        for argv in self.send_argvs(s, &text) {
            self.exec_ok(&argv)?;
        }
        Ok(())
    }

    /// The session's screen as text.
    pub fn screen(&self, s: &Session) -> Result<String> {
        self.exec_ok(&self.screen_argv(s))
    }

    /// What the multiplexer says an agent in the session is doing, where it says: Herdr's workspace
    /// `agent_status`, unless `unknown`. Others: none.
    pub fn agent_status(&self, s: &Session) -> Option<String> {
        if self.kind != Kind::Herdr {
            return None;
        }
        let j = self
            .json(&self.with_bin(owned(&["workspace", "get", &s.id])))
            .ok()?;
        j.pointer("/result/workspace/agent_status")
            .and_then(Json::as_str)
            .filter(|x| !x.is_empty() && *x != "unknown")
            .map(str::to_string)
    }
}

/// How long a screen has stayed as it is, in seconds, given its text now: the digest is compared with
/// the one `file` keeps from the last look, and the file rewritten when it changed.
pub fn idle_seconds(file: &Path, screen: &str, now_ms: u64) -> u64 {
    let digest = client::hmac::content_digest(screen.as_bytes());
    let last: Option<Json> = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    if let Some(l) = &last
        && l.get("digest").and_then(Json::as_str) == Some(digest.as_str())
    {
        let since = l.get("since").and_then(Json::as_u64).unwrap_or(now_ms);
        return now_ms.saturating_sub(since) / 1000;
    }
    let _ = std::fs::write(
        file,
        json!({ "digest": digest, "since": now_ms }).to_string(),
    );
    0
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;
    use std::collections::BTreeMap;

    fn b(kind: Kind) -> Backend {
        Backend {
            kind,
            bin: kind.name().into(),
            socket: None,
            env: BTreeMap::new(),
        }
    }

    #[test]
    fn each_backend_types_a_line_and_reads_a_screen_with_its_own_arguments() {
        let s = Session {
            name: "x".into(),
            id: "ID".into(),
            pane: "PANE".into(),
        };
        assert_eq!(
            b(Kind::Tmux).send_argvs(&s, "go on"),
            vec![
                owned(&["tmux", "send-keys", "-t", "PANE", "-l", "go on"]),
                owned(&["tmux", "send-keys", "-t", "PANE", "Enter"])
            ]
        );
        assert_eq!(
            b(Kind::Rex).send_argvs(&s, "go on"),
            vec![
                owned(&["rex", "send", "-s", "ID", "-b", "PANE", "go on"]),
                owned(&["rex", "send-key", "-s", "ID", "-b", "PANE", "enter"])
            ]
        );
        assert_eq!(
            b(Kind::Herdr).send_argvs(&s, "go on"),
            vec![owned(&["herdr", "pane", "run", "PANE", "go on"])]
        );
        assert_eq!(
            b(Kind::Rex).screen_argv(&s),
            owned(&["rex", "capture", "-s", "ID", "-b", "PANE"])
        );
        assert_eq!(clean_text("a\nb").unwrap(), "a b");
        assert_eq!(clean_text("-rf").unwrap(), " -rf");
        assert!(clean_text("a\u{1b}[2J").is_err() && clean_text("  ").is_err());
    }

    #[test]
    fn idle_time_counts_from_the_last_change() {
        let dir = std::env::temp_dir().join(format!("ratchet-mux-idle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.screen");
        assert_eq!(idle_seconds(&f, "a", 1_000), 0);
        assert_eq!(idle_seconds(&f, "a", 31_000), 30);
        assert_eq!(idle_seconds(&f, "b", 32_000), 0);
        assert_eq!(idle_seconds(&f, "b", 42_000), 10);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
