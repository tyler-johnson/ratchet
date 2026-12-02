//! What Codex records of its sessions on this machine: one "rollout" file per session under
//! `<CODEX_HOME>/sessions/YYYY/MM/DD/rollout-*.jsonl`, one JSON event a line. The first is
//! `session_meta`, whose `payload` has the session's `id` and `cwd`; `event_msg` events whose `payload`
//! is of `type` `token_count` carry `info.total_token_usage` (the session's tokens so far) and
//! `rate_limits` (the account's windows as of that turn). Only those fields are read, and nothing is
//! written.

use serde_json::{Value as Json, json};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Rollout files under `dir` changed in the last `days` days, newest first.
pub fn files(dir: &Path, days: u64) -> Vec<PathBuf> {
    let since = SystemTime::now()
        .checked_sub(Duration::from_secs(days.saturating_mul(86_400)))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), 0u8)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let path = e.path();
            let Ok(meta) = e.metadata() else {
                continue;
            };
            if meta.is_dir() {
                if depth < 4 {
                    stack.push((path, depth.saturating_add(1)));
                }
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("rollout-") && name.ends_with(".jsonl")) {
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            if modified >= since {
                found.push((modified, path));
            }
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|(_, p)| p).collect()
}

/// A rollout's `session_meta` payload: its first lines, until one is that.
pub fn meta(path: &Path) -> Option<Json> {
    let f = std::fs::File::open(path).ok()?;
    for line in BufReader::new(f).lines().take(5) {
        let Ok(line) = line else { break };
        let Ok(e) = serde_json::from_str::<Json>(&line) else {
            continue;
        };
        if e.get("type").and_then(Json::as_str) == Some("session_meta") {
            return e.get("payload").cloned();
        }
    }
    None
}

fn same_dir(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if Path::new(a) == Path::new(b) {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// The rollouts of sessions that ran in `cwd`, newest first, each with its session's id.
pub fn of_dir(files: &[PathBuf], cwd: &str) -> Vec<(PathBuf, String)> {
    files
        .iter()
        .filter_map(|f| {
            let m = meta(f)?;
            let at = m.get("cwd").and_then(Json::as_str).unwrap_or("");
            if !same_dir(at, cwd) {
                return None;
            }
            let id = m
                .get("id")
                .or_else(|| m.get("session_id"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            Some((f.clone(), id))
        })
        .collect()
}

/// Every `token_count` payload in a rollout, in order.
fn token_counts(path: &Path) -> Vec<Json> {
    let Ok(f) = std::fs::File::open(path) else {
        return Vec::new();
    };
    BufReader::new(f)
        .lines()
        .map_while(std::result::Result::ok)
        .filter(|l| l.contains("token_count"))
        .filter_map(|l| serde_json::from_str::<Json>(&l).ok())
        .filter_map(|e| e.get("payload").cloned())
        .filter(|pl| pl.get("type").and_then(Json::as_str) == Some("token_count"))
        .collect()
}

/// Tokens the sessions of these rollouts used: each one's last `total_token_usage`, summed.
/// `input_tokens` includes the cached ones, which are also given apart.
pub fn usage(rollouts: &[PathBuf]) -> Option<Json> {
    let (mut input, mut cached, mut output, mut any) = (0u64, 0u64, 0u64, false);
    for r in rollouts {
        let Some(total) = token_counts(r)
            .into_iter()
            .rev()
            .find_map(|pl| pl.pointer("/info/total_token_usage").cloned())
        else {
            continue;
        };
        let n = |k: &str| total.get(k).and_then(Json::as_u64).unwrap_or(0);
        input = input.saturating_add(n("input_tokens"));
        cached = cached.saturating_add(n("cached_input_tokens"));
        output = output.saturating_add(n("output_tokens"));
        any = true;
    }
    any.then(|| {
        json!({ "input_tokens": input, "cached_input_tokens": cached, "output_tokens": output,
                "sessions": rollouts.len() })
    })
}

/// The newest `rate_limits` any of these rollouts recorded, looking at the newest `max` files.
pub fn latest_limits(files: &[PathBuf], max: usize) -> Option<Json> {
    files.iter().take(max).find_map(|f| {
        token_counts(f)
            .into_iter()
            .rev()
            .find_map(|pl| pl.get("rate_limits").filter(|r| !r.is_null()).cloned())
    })
}
