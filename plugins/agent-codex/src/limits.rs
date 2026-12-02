//! Codex's rate limits, and the budget a team sets under them.
//!
//! **Where the limits come from**, `limits` in the table:
//!
//! | `limits` | Reads |
//! | --- | --- |
//! | `"sessions"` (the default) | The newest `rate_limits` Codex recorded in a rollout file on this machine, as of its last turn. A window whose reset has passed counts as unused |
//! | `"app-server"` | Asks `codex app-server` (stdio JSON-RPC: `initialize`, then `account/rateLimits/read`), which asks the account now. It runs no session and spends nothing |
//! | a list | A command printing either shape as JSON, or `{ "exhausted": bool, "resets": text }` |
//! | `"off"` | Nothing: only the daily cap counts |
//!
//! Both shapes have windows (`primary`, `secondary`), each with the percent used, its length and when
//! it resets; the app server's are camelCase (`usedPercent`, `windowDurationMins`, `resetsAt`), the
//! rollouts' snake_case (`used_percent`, `window_minutes`, `resets_at`), and either may say a limit
//! was reached (`rateLimitReachedType`, `rate_limit_reached_type`; `ordinaryUsageAllowed: false`).
//!
//! **The budget.** `stop_at_percent` (90 by default; or a table by window, `{ primary = 80, secondary
//! = 95 }`) is how much of a window may be used before new work waits: past it the check says
//! `exhausted`, with when the window resets, so the runner's gate `agent:<name>` defers work until
//! then. `max_runs_per_day` (0, no cap) counts the runs this clone started today (UTC), kept with the
//! core's `kv-set`, never synced.

use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Seconds since the epoch, now.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// A time as ISO 8601 in UTC, as `2026-12-08T14:07:11Z`.
#[allow(
    clippy::arithmetic_side_effects,
    reason = "calendar arithmetic (Howard Hinnant's civil_from_days) on a day count from a clock"
)]
pub fn iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

/// One limit window.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// `primary` or `secondary`, after the limit's id when there are several: `codex.primary`.
    pub name: String,
    /// Percent of it used.
    pub used: f64,
    /// Its length, in minutes.
    pub minutes: Option<u64>,
    /// When it resets, in seconds since the epoch.
    pub resets_at: Option<i64>,
}

impl Window {
    /// `primary` or `secondary`, what a threshold is named by.
    pub fn kind(&self) -> &str {
        self.name.rsplit('.').next().unwrap_or(&self.name)
    }
}

fn num(v: &Json, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| v.get(*k).and_then(Json::as_f64))
}

fn int(v: &Json, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|k| v.get(*k).and_then(Json::as_i64))
}

/// The windows of one snapshot, in either shape.
fn windows_of(snapshot: &Json, prefix: &str) -> Vec<Window> {
    let mut out = Vec::new();
    for kind in ["primary", "secondary"] {
        let Some(w) = snapshot.get(kind).filter(|w| w.is_object()) else {
            continue;
        };
        let Some(used) = num(w, &["usedPercent", "used_percent"]) else {
            continue;
        };
        out.push(Window {
            name: if prefix.is_empty() {
                kind.to_string()
            } else {
                format!("{prefix}.{kind}")
            },
            used,
            minutes: int(w, &["windowDurationMins", "window_minutes"])
                .and_then(|m| u64::try_from(m).ok()),
            resets_at: int(w, &["resetsAt", "resets_at"]),
        });
    }
    out
}

fn reached(snapshot: &Json) -> bool {
    ["rateLimitReachedType", "rate_limit_reached_type"]
        .iter()
        .any(|k| snapshot.get(*k).is_some_and(|v| !v.is_null()))
}

/// What a source said, normalized: its windows, and whether it says outright that a limit is reached.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    /// The windows.
    pub windows: Vec<Window>,
    /// A limit reached, or ordinary use not allowed, by the source's own word.
    pub reached: bool,
    /// When that resets, if the source says.
    pub resets: Option<String>,
}

/// Normalizes an app server's `account/rateLimits/read` result, a rollout's `rate_limits`, or a
/// command's `{ exhausted, resets }`.
pub fn normalize(v: &Json) -> Limits {
    if let Some(e) = v.get("exhausted").and_then(Json::as_bool) {
        return Limits {
            windows: Vec::new(),
            reached: e,
            resets: v.get("resets").and_then(Json::as_str).map(str::to_string),
        };
    }
    let mut l = Limits::default();
    if v.get("ordinaryUsageAllowed").and_then(Json::as_bool) == Some(false) {
        l.reached = true;
    }
    if let Some(by) = v.get("rateLimitsByLimitId").and_then(Json::as_object)
        && !by.is_empty()
    {
        for (id, snap) in by {
            l.windows.extend(windows_of(snap, id));
            l.reached |= reached(snap);
        }
        return l;
    }
    let snap = v.get("rateLimits").unwrap_or(v);
    l.windows = windows_of(snap, "");
    l.reached |= reached(snap);
    l
}

/// The threshold for a window: `stop_at_percent`, a number or a table by window kind; 90 by default.
pub fn threshold(cfg: &Json, kind: &str) -> f64 {
    match cfg.get("stop_at_percent") {
        Some(Json::Object(o)) => o.get(kind).and_then(Json::as_f64).unwrap_or(100.0),
        Some(v) => v.as_f64().unwrap_or(90.0),
        None => 90.0,
    }
}

/// The day a time is in, counted from the epoch, in UTC.
pub fn day(secs: i64) -> i64 {
    secs.div_euclid(86_400)
}

/// Runs started today, from the core's `kv` for this plugin.
pub fn runs_today(p: &mut Plugin) -> Result<u64> {
    let kept = p.ask("kv-get", json!({ "key": "runs" }))?;
    let today = day(now());
    Ok(if kept.get("day").and_then(Json::as_i64) == Some(today) {
        kept.get("count").and_then(Json::as_u64).unwrap_or(0)
    } else {
        0
    })
}

/// Counts a run started now.
pub fn count_run(p: &mut Plugin) -> Result<()> {
    let n = runs_today(p)?;
    p.ask(
        "kv-set",
        json!({ "key": "runs", "value": { "day": day(now()), "count": n.saturating_add(1) } }),
    )?;
    Ok(())
}

/// The budget's verdict: the `limits` a check reports.
pub fn verdict(cfg: &Json, source: &str, got: &Limits, runs: u64, at: i64) -> Json {
    let mut why: Vec<String> = Vec::new();
    let mut resets: Vec<i64> = Vec::new();
    let mut shown = Vec::new();
    for w in &got.windows {
        let live = w.resets_at.is_none_or(|r| r > at);
        let limit = threshold(cfg, w.kind());
        if live && w.used >= limit {
            why.push(format!(
                "{} at {:.0}% (work stops at {limit:.0}%)",
                w.name, w.used
            ));
            if let Some(r) = w.resets_at {
                resets.push(r);
            }
        }
        shown.push(
            json!({ "name": w.name, "used_percent": w.used, "window_minutes": w.minutes,
                           "resets_at": w.resets_at.map(iso), "stop_at_percent": limit,
                           "reset": !live }),
        );
    }
    let mut resets_text = None;
    if got.reached {
        why.push("Codex says a limit is reached".into());
        resets_text.clone_from(&got.resets);
    }
    let cap = cfg
        .get("max_runs_per_day")
        .and_then(Json::as_u64)
        .unwrap_or(0);
    if cap > 0 && runs >= cap {
        why.push(format!("{runs} of {cap} runs today"));
        resets.push(day(at).saturating_add(1).saturating_mul(86_400));
    }
    // Work waits until every spent window has reset: the latest of them.
    if let Some(r) = resets.iter().max() {
        resets_text = Some(iso(*r));
    }
    json!({
        "exhausted": !why.is_empty(), "resets": resets_text, "why": why.join("; "),
        "source": source, "windows": shown, "runs_today": runs, "max_runs_per_day": cap,
    })
}

/// Asks `codex app-server` over stdio: `initialize`, `initialized`, then `account/rateLimits/read`,
/// for at most `timeout`; the read's result.
pub fn app_server(
    argv: &[String],
    env: &std::collections::BTreeMap<String, String>,
    timeout: Duration,
) -> Result<Json> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::new("the app server command is empty"))?;
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::new(format!("couldn't start {program}: {e}")))?;
    let out = child.stdout.take();
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        if let Some(o) = out {
            for line in BufReader::new(o).lines().map_while(std::result::Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        }
    });
    let hello = [
        json!({ "id": 1, "method": "initialize",
                "params": { "clientInfo": { "name": "ratchet-agent-codex", "version": env!("CARGO_PKG_VERSION") } } }),
        json!({ "method": "initialized" }),
        json!({ "id": 2, "method": "account/rateLimits/read",
                "params": { "excludeResetCreditDetails": true } }),
    ];
    let mut stdin = child.stdin.take();
    if let Some(w) = stdin.as_mut() {
        for m in &hello {
            let _ = writeln!(w, "{m}");
        }
        let _ = w.flush();
    }
    let started = Instant::now();
    let answer = loop {
        let left = timeout.saturating_sub(started.elapsed());
        if left.is_zero() {
            break Err(Error::new(format!(
                "{program} app-server gave no rate limits in {} s",
                timeout.as_secs()
            )));
        }
        match rx.recv_timeout(left) {
            Ok(line) => {
                let Ok(m) = serde_json::from_str::<Json>(&line) else {
                    continue;
                };
                if m.get("id").and_then(Json::as_i64) != Some(2) {
                    continue;
                }
                if let Some(e) = m.get("error") {
                    break Err(Error::new(format!("the app server refused: {e}")));
                }
                break Ok(m.get("result").cloned().unwrap_or(Json::Null));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break Err(Error::new(format!(
                    "{program} app-server ended without rate limits"
                )));
            }
        }
    };
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    answer
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn both_shapes_normalize_and_the_budget_stops_past_its_threshold() {
        let rollout = json!({ "limit_id": "codex", "primary": { "used_percent": 92.0, "window_minutes": 300,
                              "resets_at": 2_000_000_000 }, "secondary": { "used_percent": 40.0,
                              "window_minutes": 10080, "resets_at": 2_000_500_000 },
                              "rate_limit_reached_type": null });
        let l = normalize(&rollout);
        assert_eq!(l.windows.len(), 2);
        assert!(!l.reached);
        let v = verdict(&json!({}), "sessions", &l, 0, 1_999_000_000);
        assert_eq!(v["exhausted"], true);
        assert_eq!(v["resets"], iso(2_000_000_000));
        assert!(v["why"].as_str().unwrap().contains("primary at 92%"));
        // Past its reset, a window counts as unused.
        let v = verdict(&json!({}), "sessions", &l, 0, 2_000_000_001);
        assert_eq!(v["exhausted"], false);
        // A table of thresholds by window.
        let cfg = json!({ "stop_at_percent": { "primary": 95, "secondary": 30 } });
        let v = verdict(&cfg, "sessions", &l, 0, 1_999_000_000);
        assert!(
            v["why"].as_str().unwrap().contains("secondary at 40%"),
            "{v}"
        );
        assert_eq!(v["resets"], iso(2_000_500_000));

        let app = json!({ "rateLimits": { "primary": { "usedPercent": 10, "windowDurationMins": 300,
                          "resetsAt": 2_000_000_000 } },
                          "rateLimitsByLimitId": { "codex": { "primary": { "usedPercent": 10 },
                          "rateLimitReachedType": "rate_limit_reached" } } });
        let l = normalize(&app);
        assert_eq!(l.windows[0].name, "codex.primary");
        assert_eq!(l.windows[0].kind(), "primary");
        assert!(l.reached);
        assert!(normalize(&json!({ "ordinaryUsageAllowed": false, "rateLimits": {} })).reached);

        // The daily cap: spent at its count, until the next midnight, UTC.
        let cfg = json!({ "max_runs_per_day": 3 });
        let v = verdict(&cfg, "off", &Limits::default(), 3, 86_400 * 10 + 5);
        assert_eq!(v["exhausted"], true);
        assert_eq!(v["resets"], "1970-01-12T00:00:00Z");
        assert_eq!(
            verdict(&cfg, "off", &Limits::default(), 2, 0)["exhausted"],
            false
        );
        assert_eq!(iso(1_796_237_231), "2026-12-02T18:47:11Z");
    }
}
