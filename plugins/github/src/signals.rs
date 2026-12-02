//! Signals: what happened on GitHub since a pull request's last round that gives its author work, as
//! `review.signals` events `ratchet-review`'s queue reads. Nothing here changes a ruling: a signal is an
//! event the kernel gives no effect, and the queue only turns it into a `respond` (or `recheck`) item for
//! the proposal at the pull request's head.
//!
//! Each source is on or off in `[github.signals]`, with its own settings:
//!
//! | Source | Counts |
//! | --- | --- |
//! | `ci` | A check run or commit status on the head that failed, was cancelled or timed out, completed since the watermark. An `advisory` check counts only at `failure`; an `ignore`d one never. One that fails on the base's current head too is pre-existing: said, kept for the brief, and no round (`base`: `passed-or-missing`, the default, counts it unless the base fails it; `passed` only when the base passed it; `off` reads no base) |
//! | `conflict` | The pull request can't merge into its base, at a base sha no earlier signal named: once per move of the base |
//! | `comments` | A comment or review since the watermark by someone other than the agent's own logins (`agent_logins`), no bot, and not marked as bot output (`bot_markers`). A review with its line comments is one item (`per_review`); a comment that only asks (a `questions` marker, or the `classify` command saying `question`) is a `reply` item; one made only of suggested edits a `mechanical` one (`suggestions`) |
//! | `threads` | An inline thread whose first comment carries a blocking marker and that nobody on the author's side answered |
//! | `labels` | One of the named labels on the pull request, once per head: a person asking for a sweep (`recheck` by default) |
//!
//! Every signals event says why its round happens (`causes`: `review`, `finding`, `ci`, `conflict`,
//! `request`), and its action is one for all its items: `recheck` if a label asked, `reply` when every
//! item only asks, `mechanical` when every item is a suggested edit, else `respond`.
//!
//! A round starts only once `quiet` minutes passed with no new signal, and when failed CI is the only
//! signal, once the head's other checks finished, or `settle` minutes after the first failure.
//!
//! **The watermark** is the signals event itself: each one records `read_to`, the time this side read
//! GitHub up to, and `base`, the base's sha then. The next pass reads from the last one for the same pull
//! request, and counts no item an earlier one listed, so a conflict counts again only at a new base and a
//! failed check only once per head. `signals --mark` records one with no items, which creates no work and
//! moves the watermark: a respond round runs it when it finishes.

use crate::{Gh, short};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

/// The kind, defined by `ratchet-review`.
pub const KIND: &str = "review.signals";

/// This source's name in a signals event.
pub const SOURCE: &str = "github";

/// What bot output carries by default: every comment ratchet writes.
pub const BOT_MARKER: &str = "<!-- ratchet:";

/// What marks a blocking thread by default.
pub const BLOCKING_MARKER: &str = "<!-- ratchet:blocking -->";

// ---- time, as GitHub writes it: `2026-01-02T03:04:05Z`

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Milliseconds since the epoch of an ISO 8601 time in UTC, as GitHub writes them; or a number of
/// milliseconds as it is.
pub fn parse_time(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Ok(ms) = s.parse::<i64>() {
        return Some(ms);
    }
    let num = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i64>().ok());
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if s.get(4..5) != Some("-") || s.get(10..11).is_none_or(|t| t != "T" && t != " ") {
        return None;
    }
    let rest = s.get(19..)?;
    let rest = rest
        .strip_prefix('.')
        .map_or(rest, |r| r.trim_start_matches(|c: char| c.is_ascii_digit()));
    if !matches!(rest, "Z" | "+00:00" | "") {
        return None;
    }
    Some(((days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec) * 1000).max(0))
}

/// An ISO 8601 time in UTC, to the second.
pub fn format_time(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Now, in milliseconds: `--now` (a time or milliseconds, to replay a pass), else the clock.
pub(crate) fn now(opts: &std::collections::BTreeMap<String, String>) -> Result<i64> {
    match opts.get("now") {
        Some(t) => {
            parse_time(t).ok_or_else(|| Error::new("--now takes a time, as 2026-01-02T03:04:05Z"))
        }
        None => Ok(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))),
    }
}

// ---- settings

fn strings(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// One source's table: `ci = false` turns it off, as `ci = { enabled = false }` does.
fn table<'a>(cfg: &'a Json, name: &str) -> Option<&'a Json> {
    match cfg.get(name) {
        Some(Json::Bool(false)) => None,
        Some(t @ Json::Object(_)) if t.get("enabled").and_then(Json::as_bool) == Some(false) => {
            None
        }
        Some(t @ Json::Object(_)) => Some(t),
        _ => Some(&Json::Null),
    }
}

fn minutes(v: Option<&Json>, default: i64) -> i64 {
    v.and_then(Json::as_i64)
        .unwrap_or(default)
        .clamp(0, 7 * 24 * 60)
        .saturating_mul(60_000)
}

fn action_of(t: &Json, default: &str) -> Result<String> {
    let a = t.get("action").and_then(Json::as_str).unwrap_or(default);
    if matches!(a, "respond" | "recheck") {
        Ok(a.to_string())
    } else {
        Err(Error::new(format!(
            "[github.signals] action is `respond` or `recheck`, not `{a}`"
        )))
    }
}

struct Ci {
    action: String,
    advisory: Vec<String>,
    ignore: Vec<String>,
    settle: i64,
    base: BaseRule,
}

/// `[github.signals.ci] base`: when a failed check on the head counts, against the same check on the
/// base's current head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BaseRule {
    /// `"passed-or-missing"`, the default: it counts unless the base fails it too.
    PassedOrMissing,
    /// `"passed"`: it counts only when the base passed it.
    Passed,
    /// `"off"`: the base isn't read; every failure counts.
    Off,
}

impl BaseRule {
    fn read(t: &Json) -> Result<BaseRule> {
        match t.get("base").and_then(Json::as_str) {
            None | Some("passed-or-missing") => Ok(BaseRule::PassedOrMissing),
            Some("passed") => Ok(BaseRule::Passed),
            Some("off") => Ok(BaseRule::Off),
            Some(other) => Err(Error::new(format!(
                "[github.signals.ci] base is `passed-or-missing`, `passed` or `off`, not `{other}`"
            ))),
        }
    }
}

/// What the base's current head says of a check the head failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnBase {
    Passed,
    Failed,
    Missing,
}

/// The latest finished result of a check of that name on the base, by the same rule as the head's.
fn on_base(base: Option<&[Check]>, name: &str, advisory: bool) -> OnBase {
    let Some(base) = base else {
        return OnBase::Missing;
    };
    match base
        .iter()
        .filter(|c| c.name == name && c.done)
        .max_by_key(|c| c.at)
    {
        None => OnBase::Missing,
        Some(c) if failed(&c.conclusion, advisory) => OnBase::Failed,
        Some(_) => OnBase::Passed,
    }
}

/// Whether a conclusion is a failure that counts: an advisory check's only at `failure`.
fn failed(conclusion: &str, advisory: bool) -> bool {
    if advisory {
        conclusion == "failure"
    } else {
        matches!(
            conclusion,
            "failure" | "cancelled" | "timed_out" | "startup_failure"
        )
    }
}

struct Threads {
    action: String,
    markers: Vec<String>,
    author_side: Vec<String>,
}

struct Labels {
    action: String,
    names: Vec<String>,
}

/// `[github.signals.comments]`: people's comments and reviews.
struct Comments {
    action: String,
    /// A review's line comments are one item, the review's, so a review is one round however many
    /// lines it comments on.
    per_review: bool,
    /// What marks a comment that only asks something: then it gets a reply, not a round.
    questions: Vec<String>,
    /// A command that reads a comment on its standard input and prints `question` when it only asks:
    /// a team's model classifier, say. Off when empty. Anything else it prints, or its failing, is a
    /// round.
    classify: Vec<String>,
    /// A comment made only of suggested edits is a mechanical round: applied as it is, checked alone.
    suggestions: bool,
}

/// What a person's comment, or a review with its lines, asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asks {
    /// A change, or it can't be told: a round.
    Change,
    /// Only a question: a reply, and no push.
    Question,
    /// Only suggested edits: a mechanical round.
    Suggestion,
}

/// What opens a suggested edit on GitHub.
const SUGGESTION: &str = "```suggestion";

impl Comments {
    fn question(&self, body: &str) -> bool {
        if body.contains(SUGGESTION) {
            return false;
        }
        let lower = body.to_lowercase();
        if self
            .questions
            .iter()
            .any(|m| !m.is_empty() && lower.contains(&m.to_lowercase()))
        {
            return true;
        }
        let Some((program, args)) = self.classify.split_first() else {
            return false;
        };
        let child = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn();
        let Ok(mut child) = child else { return false };
        if let Some(mut input) = child.stdin.take() {
            use std::io::Write as _;
            let _ = input.write_all(body.as_bytes());
        }
        child.wait_with_output().is_ok_and(|o| {
            o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "question"
        })
    }

    /// What texts ask for, together: each only a suggestion, each only a question, else a change.
    /// When unsure, a round.
    fn asks(&self, texts: &[&str], changes_requested: bool) -> Asks {
        let said: Vec<&str> = texts
            .iter()
            .copied()
            .filter(|t| !t.trim().is_empty())
            .collect();
        if said.is_empty() {
            return Asks::Change;
        }
        if self.suggestions && said.iter().all(|t| t.contains(SUGGESTION)) {
            return Asks::Suggestion;
        }
        if !changes_requested && said.iter().all(|t| self.question(t)) {
            return Asks::Question;
        }
        Asks::Change
    }

    /// The item for a comment or review: its text and action by what it asks.
    fn item(&self, kind: &str, id: u64, at: i64, asks: Asks) -> Item {
        let (text, action) = match asks {
            Asks::Change => (format!("{kind}:{id}"), self.action.clone()),
            Asks::Question => (format!("reply:{kind}:{id}"), "reply".to_string()),
            Asks::Suggestion => (format!("suggest:{kind}:{id}"), "mechanical".to_string()),
        };
        Item {
            text,
            at,
            action,
            cause: "review",
        }
    }
}

/// `[github.signals]`, with its defaults.
struct Settings {
    quiet: i64,
    agents: Vec<String>,
    bot_markers: Vec<String>,
    context: String,
    ci: Option<Ci>,
    conflict: Option<String>,
    comments: Option<Comments>,
    threads: Option<Threads>,
    labels: Option<Labels>,
}

impl Settings {
    fn read(p: &Plugin) -> Result<Settings> {
        let cfg = p.config().get("signals").cloned().unwrap_or(Json::Null);
        let action = action_of(&cfg, "respond")?;
        let mut bot_markers = strings(cfg.get("bot_markers"));
        if cfg.get("bot_markers").is_none() {
            bot_markers.push(BOT_MARKER.into());
        }
        let ci = table(&cfg, "ci")
            .map(|t| -> Result<Ci> {
                Ok(Ci {
                    action: action_of(t, &action)?,
                    advisory: strings(t.get("advisory")),
                    ignore: strings(t.get("ignore")),
                    settle: minutes(t.get("settle"), 30),
                    base: BaseRule::read(t)?,
                })
            })
            .transpose()?;
        let threads = table(&cfg, "threads")
            .map(|t| -> Result<Threads> {
                let mut markers = strings(t.get("markers"));
                if t.get("markers").is_none() {
                    markers.push(BLOCKING_MARKER.into());
                }
                Ok(Threads {
                    action: action_of(t, &action)?,
                    markers,
                    author_side: strings(t.get("author_side")),
                })
            })
            .transpose()?;
        let labels = match cfg.get("labels") {
            Some(t @ Json::Object(_))
                if t.get("enabled").and_then(Json::as_bool) != Some(false) =>
            {
                Some(Labels {
                    action: action_of(t, "recheck")?,
                    names: strings(t.get("names")),
                })
            }
            _ => None,
        }
        .filter(|l| !l.names.is_empty());
        Ok(Settings {
            quiet: minutes(cfg.get("quiet"), 10),
            agents: strings(cfg.get("agent_logins")),
            bot_markers,
            context: crate::context(p),
            ci,
            conflict: table(&cfg, "conflict")
                .map(|t| action_of(t, &action))
                .transpose()?,
            comments: table(&cfg, "comments")
                .map(|t| -> Result<Comments> {
                    let mut questions = strings(t.get("questions"));
                    if t.get("questions").is_none() {
                        questions.push("[question]".into());
                    }
                    Ok(Comments {
                        action: action_of(t, &action)?,
                        per_review: t.get("per_review").and_then(Json::as_bool) != Some(false),
                        questions,
                        classify: strings(t.get("classify")),
                        suggestions: t.get("suggestions").and_then(Json::as_bool) != Some(false),
                    })
                })
                .transpose()?,
            threads,
            labels,
        })
    }

    fn agent(&self, login: &str) -> bool {
        self.agents.iter().any(|a| a.eq_ignore_ascii_case(login))
    }

    /// Whether a comment is a person's: no bot, none of the agent's logins, no bot marker.
    fn human(&self, c: &Json) -> bool {
        let login = c
            .pointer("/user/login")
            .and_then(Json::as_str)
            .unwrap_or("");
        let bot = c.pointer("/user/type").and_then(Json::as_str) == Some("Bot")
            || login.ends_with("[bot]");
        let body = c.get("body").and_then(Json::as_str).unwrap_or("");
        !login.is_empty()
            && !bot
            && !self.agent(login)
            && !self
                .bot_markers
                .iter()
                .any(|m| !m.is_empty() && body.contains(m.as_str()))
    }
}

// ---- reading GitHub

/// Every page of a list, up to 1,000 entries. `key` names the array in an object answer.
pub(crate) fn pages(gh: &Gh<'_>, path: &str, key: Option<&str>) -> Result<Vec<Json>> {
    let mut all = Vec::new();
    let sep = if path.contains('?') { '&' } else { '?' };
    for page in 1..=10 {
        let v = gh.call("GET", &format!("{path}{sep}per_page=100&page={page}"), None)?;
        let list = match key {
            Some(k) => v.get(k).and_then(Json::as_array).cloned(),
            None => v.as_array().cloned(),
        }
        .unwrap_or_default();
        let n = list.len();
        all.extend(list);
        if n < 100 {
            break;
        }
    }
    Ok(all)
}

fn text<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn at(v: &Json, key: &str) -> i64 {
    v.get(key)
        .and_then(Json::as_str)
        .and_then(parse_time)
        .unwrap_or(0)
}

/// A name as it may stand in an item: letters, digits and `._/-`, at most 100.
fn clean(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-') {
                c
            } else {
                '-'
            }
        })
        .take(100)
        .collect()
}

/// A check on the head, from a check run or a commit status.
struct Check {
    name: String,
    done: bool,
    /// `failure`, `cancelled`, `timed_out`, `success`, ...
    conclusion: String,
    at: i64,
}

fn checks(gh: &Gh<'_>, sha: &str) -> Result<Vec<Check>> {
    let mut out: Vec<Check> = pages(
        gh,
        &format!("/commits/{sha}/check-runs"),
        Some("check_runs"),
    )?
    .iter()
    .map(|r| Check {
        name: text(r, "/name").to_string(),
        done: text(r, "/status") == "completed",
        conclusion: text(r, "/conclusion").to_string(),
        at: at(r, "completed_at"),
    })
    .collect();
    let combined = gh.call("GET", &format!("/commits/{sha}/status"), None)?;
    for s in combined
        .get("statuses")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let state = text(&s, "/state");
        out.push(Check {
            name: text(&s, "/context").to_string(),
            done: state != "pending",
            // A status that errored says nothing either way, as a cancelled run doesn't.
            conclusion: match state {
                "error" => "cancelled".into(),
                other => other.to_string(),
            },
            at: at(&s, "updated_at"),
        });
    }
    Ok(out)
}

/// An item of work: what it is (`ci:<head>:<check>`, `conflict:<base>`, `comment:<id>`, `review:<id>`,
/// `thread:<id>`, `label:<name>:<head>`), when it happened, and the action its source asks for.
struct Item {
    text: String,
    at: i64,
    action: String,
    /// Why a round would happen: `review` (a person's), `finding` (an agent's, as a marked thread),
    /// `ci`, `conflict`, `request` (a label asking for a sweep).
    cause: &'static str,
}

/// The last signals event for a pull request, and every item any of them listed.
struct Mark {
    read_to: i64,
    seen: BTreeSet<String>,
}

fn mark_of(p: &mut Plugin, reference: &str) -> Result<Mark> {
    let all = p.ask("events", json!({ "kind": KIND, "trusted": true }))?;
    let mut m = Mark {
        read_to: 0,
        seen: BTreeSet::new(),
    };
    for e in all.as_array().cloned().unwrap_or_default() {
        if text(&e, "/body/source") != SOURCE || text(&e, "/body/ref") != reference {
            continue;
        }
        m.read_to = m.read_to.max(
            e.pointer("/body/read_to")
                .and_then(Json::as_i64)
                .unwrap_or(0),
        );
        m.seen.extend(strings(e.pointer("/body/items")));
    }
    Ok(m)
}

/// What one pass found for one pull request.
enum Found {
    /// Nothing to do, and why.
    Nothing(String),
    /// Something, but not yet: why, and until when.
    Waits(String),
    /// A signals event to sign, and what to say.
    Draft(Json, String),
}

/// When a person last said `ratchet now` of a proposal's line, from `ratchet-ops`'s query `admit`
/// (milliseconds; 0 for never, or where it isn't installed).
fn expedited(p: &mut Plugin, proposal: &str) -> Result<i64> {
    let key = format!("respond {proposal}");
    let a = p.ask(
        "query",
        json!({ "plugin": "ops", "method": "admit",
                "params": { "items": [{ "key": key, "action": "respond", "target": proposal }] } }),
    )?;
    Ok(a.pointer("/items")
        .and_then(|i| i.get(&key))
        .and_then(|v| v.get("now"))
        .and_then(Json::as_i64)
        .unwrap_or(0))
}

/// The pull request's reference in a signals event.
pub(crate) fn reference(gh: &Gh<'_>, n: u64) -> String {
    format!("{}#{n}", gh.repo)
}

fn base_sha(gh: &Gh<'_>, base: &str) -> Result<String> {
    let r = gh.call("GET", &format!("/git/ref/heads/{base}"), None)?;
    Ok(text(&r, "/object/sha").to_string())
}

/// One pull request: the items since its watermark, held back by the quiet window and the settle
/// wait, as a draft.
fn observe(
    p: &mut Plugin,
    gh: &Gh<'_>,
    cfg: &Settings,
    n: u64,
    now: i64,
    mark_only: bool,
) -> Result<Found> {
    let pr = gh.call("GET", &format!("/pulls/{n}"), None)?;
    let head = text(&pr, "/head/sha").to_string();
    let base_ref = text(&pr, "/base/ref").to_string();
    if head.is_empty() || base_ref.is_empty() {
        return Err(Error::new(format!(
            "pull request {n} came back without a head"
        )));
    }
    let s = p.ask("status", json!({ "revision": head }))?;
    let Some(proposal) = s.get("id").and_then(Json::as_str).map(str::to_string) else {
        return Ok(Found::Nothing(format!("no proposal for {}", short(&head))));
    };
    if s.get("landed").is_some_and(|l| !l.is_null()) {
        return Ok(Found::Nothing("landed".into()));
    }
    let reference = reference(gh, n);
    let base = base_sha(gh, &base_ref)?;
    let mark = mark_of(p, &reference)?;
    let body = |items: Vec<String>, action: &str| {
        json!({
            "kind": KIND,
            "body": {
                "proposal": proposal, "source": SOURCE, "ref": reference, "action": action,
                "items": items, "read_to": now, "base": base,
            },
            "refs": [proposal],
        })
    };
    if mark_only {
        return Ok(Found::Draft(
            body(Vec::new(), "respond"),
            format!("watermark at {}", format_time(now)),
        ));
    }
    let head7 = head.get(..7).unwrap_or(&head);
    let author = text(&pr, "/user/login").to_string();
    let mut items: Vec<Item> = Vec::new();
    let mut running = 0usize;
    let mut first_failure = i64::MAX;
    // Failed checks that fail on the base's current head too: not the change's, so no round.
    let mut pre_existing: Vec<String> = Vec::new();
    // The base's checks, read once, the first time a failure needs them; None when unreadable.
    let mut base_checks: Option<Option<Vec<Check>>> = None;
    if let Some(ci) = &cfg.ci {
        for c in checks(gh, &head)? {
            // Ratchet's own statuses (`ratchet`, `ratchet/approvals`) mirror the ledger: never signals.
            let ours = c.name == cfg.context
                || c.name
                    .strip_prefix(cfg.context.as_str())
                    .is_some_and(|r| r.starts_with('/'));
            if ours || ci.ignore.contains(&c.name) || c.name.is_empty() {
                continue;
            }
            if !c.done {
                running += 1;
                continue;
            }
            let advisory = ci.advisory.contains(&c.name);
            let mut counts = failed(&c.conclusion, advisory);
            if counts && c.at > mark.read_to && ci.base != BaseRule::Off && base != head {
                let read = base_checks.get_or_insert_with(|| checks(gh, &base).ok());
                match (on_base(read.as_deref(), &c.name, advisory), ci.base) {
                    (OnBase::Failed, _) => {
                        counts = false;
                        pre_existing.push(clean(&c.name));
                    }
                    (OnBase::Missing, BaseRule::Passed) => {
                        counts = false;
                        pre_existing.push(format!("{} (no result on the base)", clean(&c.name)));
                    }
                    _ => {}
                }
            }
            if counts && c.at > mark.read_to {
                first_failure = first_failure.min(c.at);
                items.push(Item {
                    text: format!("ci:{head7}:{}", clean(&c.name)),
                    at: c.at,
                    action: ci.action.clone(),
                    cause: "ci",
                });
            }
        }
    }
    if let Some(action) = &cfg.conflict
        && pr.get("mergeable").and_then(Json::as_bool) == Some(false)
    {
        items.push(Item {
            text: format!("conflict:{}", base.get(..10).unwrap_or(&base)),
            at: 0,
            action: action.clone(),
            cause: "conflict",
        });
    }
    let since = if mark.read_to > 0 {
        format!("?since={}", format_time(mark.read_to))
    } else {
        String::new()
    };
    let mut inline: Vec<Json> = Vec::new();
    if cfg.comments.is_some() || cfg.threads.is_some() {
        inline = pages(gh, &format!("/pulls/{n}/comments"), None)?;
    }
    if let Some(cm) = &cfg.comments {
        let id = |c: &Json| c.get("id").and_then(Json::as_u64).unwrap_or(0);
        for c in pages(gh, &format!("/issues/{n}/comments{since}"), None)? {
            if cfg.human(&c) && at(&c, "created_at") > mark.read_to {
                let asks = cm.asks(&[text(&c, "/body")], false);
                items.push(cm.item("comment", id(&c), at(&c, "created_at"), asks));
            }
        }
        let reviews = pages(gh, &format!("/pulls/{n}/reviews"), None)?;
        let review_of = |c: &Json| c.get("pull_request_review_id").and_then(Json::as_u64);
        let folded = |c: &Json| {
            cm.per_review && review_of(c).is_some_and(|r| reviews.iter().any(|x| id(x) == r))
        };
        for c in &inline {
            if cfg.human(c) && at(c, "created_at") > mark.read_to && !folded(c) {
                let asks = cm.asks(&[text(c, "/body")], false);
                items.push(cm.item("comment", id(c), at(c, "created_at"), asks));
            }
        }
        for r in &reviews {
            let state = text(r, "/state");
            if !matches!(state, "CHANGES_REQUESTED" | "COMMENTED" | "APPROVED")
                || !cfg.human(r)
                || at(r, "submitted_at") <= mark.read_to
            {
                continue;
            }
            let mut texts = vec![text(r, "/body")];
            if cm.per_review {
                texts.extend(
                    inline
                        .iter()
                        .filter(|c| review_of(c) == Some(id(r)) && cfg.human(c))
                        .map(|c| text(c, "/body")),
                );
            }
            // A bare approval asks for nothing; a review with words or lines does.
            if state == "CHANGES_REQUESTED" || texts.iter().any(|t| !t.trim().is_empty()) {
                let asks = cm.asks(&texts, state == "CHANGES_REQUESTED");
                items.push(cm.item("review", id(r), at(r, "submitted_at"), asks));
            }
        }
    }
    if let Some(t) = &cfg.threads {
        let side = |login: &str| {
            login.eq_ignore_ascii_case(&author)
                || cfg.agent(login)
                || t.author_side.iter().any(|a| a.eq_ignore_ascii_case(login))
        };
        for root in inline
            .iter()
            .filter(|c| c.get("in_reply_to_id").is_none_or(Json::is_null))
        {
            let body = text(root, "/body");
            let id = root.get("id").and_then(Json::as_u64).unwrap_or(0);
            if !t
                .markers
                .iter()
                .any(|m| !m.is_empty() && body.contains(m.as_str()))
                || side(text(root, "/user/login"))
            {
                continue;
            }
            let replies: Vec<&Json> = inline
                .iter()
                .filter(|c| c.get("in_reply_to_id").and_then(Json::as_u64) == Some(id))
                .collect();
            if replies.iter().any(|c| side(text(c, "/user/login"))) {
                continue;
            }
            let last = replies
                .iter()
                .map(|c| at(c, "created_at"))
                .fold(at(root, "created_at"), i64::max);
            items.push(Item {
                text: format!("thread:{id}"),
                at: last,
                action: t.action.clone(),
                cause: "finding",
            });
        }
    }
    if let Some(l) = &cfg.labels {
        for name in pr
            .get("labels")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|x| text(x, "/name"))
        {
            if l.names.iter().any(|w| w == name) {
                items.push(Item {
                    text: format!("label:{}:{head7}", clean(name)),
                    at: 0,
                    action: l.action.clone(),
                    cause: "request",
                });
            }
        }
    }
    let mut new: Vec<Item> = Vec::new();
    for i in items {
        if !mark.seen.contains(&i.text) && !new.iter().any(|x| x.text == i.text) {
            new.push(i);
        }
    }
    // What fails on the base too is shown, as pre-existing, and starts nothing: kept in this clone for
    // the brief, and said.
    if cfg.ci.is_some() {
        let kept = if pre_existing.is_empty() {
            Json::Null
        } else {
            json!({ "head": head, "base": base, "checks": pre_existing })
        };
        p.ask(
            "kv-set",
            json!({ "key": format!("ci-preexisting:{reference}"), "value": kept }),
        )?;
    }
    if !pre_existing.is_empty() {
        p.say(format!(
            "#{n}: pre-existing, failing on the base {} too: {}; no round for it",
            short(&base),
            pre_existing.join(", ")
        ))?;
    }
    if new.is_empty() {
        return Ok(Found::Nothing(format!(
            "nothing new since {}",
            if mark.read_to > 0 {
                format_time(mark.read_to)
            } else {
                "the start".into()
            }
        )));
    }
    let newest = new.iter().map(|i| i.at).max().unwrap_or(0);
    // A person's `ratchet now` of this line after its newest signal (`ratchet-ops`) waits for nothing.
    let asked = expedited(p, &proposal)?;
    let hurried = asked > 0 && asked >= newest;
    if now < newest.saturating_add(cfg.quiet) && !hurried {
        return Ok(Found::Waits(format!(
            "{} new signal(s); quiet until {}",
            new.len(),
            format_time(newest.saturating_add(cfg.quiet))
        )));
    }
    if let Some(ci) = &cfg.ci
        && running > 0
        && new.iter().all(|i| i.text.starts_with("ci:"))
        && now < first_failure.saturating_add(ci.settle)
        && !hurried
    {
        return Ok(Found::Waits(format!(
            "failed CI, and {running} other check(s) still running: waits for them until {}",
            format_time(first_failure.saturating_add(ci.settle))
        )));
    }
    // One round for everything new: a sweep if anyone asked for one, a reply when every item only asks,
    // a mechanical round when every item is a suggested edit, else a round.
    let action = if new.iter().any(|i| i.action == "recheck") {
        "recheck"
    } else if new.iter().all(|i| i.action == "reply") {
        "reply"
    } else if new.iter().all(|i| i.action == "mechanical") {
        "mechanical"
    } else {
        "respond"
    };
    let mut causes: Vec<&str> = new.iter().map(|i| i.cause).collect();
    causes.sort_unstable();
    causes.dedup();
    let mut texts: Vec<String> = new.into_iter().map(|i| i.text).collect();
    texts.sort();
    texts.truncate(64);
    let said = format!("{action} ({}): {}", causes.join(", "), texts.join(", "));
    let mut d = body(texts, action);
    if let Some(b) = d.get_mut("body").and_then(Json::as_object_mut) {
        b.insert("causes".into(), json!(causes));
    }
    Ok(Found::Draft(d, said))
}

/// `signals [--once] [--pr N] [--mark] [--now T]`: one pass over the open pull requests into the
/// commons' branch, or one, drafting a signals event for each whose round is due. `--mark` records a
/// watermark with no items for `--pr N`.
pub fn run(
    p: &mut Plugin,
    http: &dyn ratchet_http::Http,
    opts: &std::collections::BTreeMap<String, String>,
) -> Result<Json> {
    let cfg = Settings::read(p)?;
    let gh = Gh::new(p, http, opts)?;
    let now = now(opts)?;
    let mark = opts.contains_key("mark");
    let numbers: Vec<u64> = match opts.get("pr") {
        Some(n) => vec![n.parse().map_err(|_| Error::new("--pr takes a number"))?],
        None if mark => return Err(Error::new("--mark needs --pr N")),
        None => crate::open_prs(p, &gh)?,
    };
    let mut drafts = Vec::new();
    let mut seen = Vec::new();
    for n in numbers {
        let found = match observe(p, &gh, &cfg, n, now, mark) {
            Ok(f) => f,
            Err(e) => {
                p.say(format!("#{n}: skipped: {e}"))?;
                continue;
            }
        };
        let (word, said) = match found {
            Found::Nothing(why) => ("nothing", why),
            Found::Waits(why) => ("waits", why),
            Found::Draft(d, said) => {
                drafts.push(d);
                ("signals", said)
            }
        };
        p.say(format!("#{n}: {said}"))?;
        seen.push(json!({ "pr": n, "outcome": word, "said": said }));
    }
    Ok(json!({ "drafts": drafts, "prs": seen }))
}

/// Whether a poll set to run after each sync (`on_sync = true` in its table) is due by `every` seconds,
/// kept in the plugin's own state of this clone. Marks it run when it is.
pub(crate) fn due(p: &mut Plugin, table: &str, now: i64) -> Result<bool> {
    let t = p.config().get(table).cloned().unwrap_or(Json::Null);
    if t.get("on_sync").and_then(Json::as_bool) != Some(true) {
        return Ok(false);
    }
    let every = t
        .get("every")
        .and_then(Json::as_i64)
        .unwrap_or(120)
        .clamp(10, 86_400)
        .saturating_mul(1000);
    let key = format!("{table}-polled");
    let last = p
        .ask("kv-get", json!({ "key": key }))?
        .as_i64()
        .unwrap_or(0);
    if now < last.saturating_add(every) {
        return Ok(false);
    }
    p.ask("kv-set", json!({ "key": key, "value": now }))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn times_read_back_as_written() {
        for (text, ms) in [
            ("1970-01-01T00:00:00Z", 0),
            ("2000-02-29T12:34:56Z", 951_827_696_000),
            ("2026-12-01T23:59:59Z", 1_796_169_599_000),
        ] {
            assert_eq!(parse_time(text), Some(ms), "{text}");
            assert_eq!(format_time(ms), text);
        }
        assert_eq!(
            parse_time("2026-12-01T23:59:59.123Z"),
            Some(1_796_169_599_000)
        );
        assert_eq!(
            parse_time("2026-12-01T23:59:59+00:00"),
            Some(1_796_169_599_000)
        );
        assert_eq!(parse_time("2026-12-01T23:59:59+02:00"), None);
        assert_eq!(parse_time("yesterday"), None);
    }

    #[test]
    fn a_check_failing_on_the_base_too_is_pre_existing() {
        let c = |name: &str, conclusion: &str, at: i64| Check {
            name: name.into(),
            done: true,
            conclusion: conclusion.into(),
            at,
        };
        let base = vec![
            c("build", "failure", 1),
            c("tests", "failure", 1),
            c("tests", "success", 2),
            c("lint", "neutral", 1),
            Check {
                name: "e2e".into(),
                done: false,
                conclusion: String::new(),
                at: 0,
            },
        ];
        let on = |name: &str| on_base(Some(&base), name, false);
        assert_eq!(on("build"), OnBase::Failed);
        assert_eq!(on("tests"), OnBase::Passed, "the latest result counts");
        assert_eq!(on("lint"), OnBase::Passed);
        assert_eq!(on("e2e"), OnBase::Missing, "still running is no result");
        assert_eq!(on("docs"), OnBase::Missing);
        assert_eq!(on_base(None, "build", false), OnBase::Missing);
        // An advisory check fails only at `failure`, on the base as on the head.
        let cancelled = vec![c("coverage", "cancelled", 1)];
        assert_eq!(on_base(Some(&cancelled), "coverage", true), OnBase::Passed);
        assert!(BaseRule::read(&json!({ "base": "sometimes" })).is_err());
        assert_eq!(
            BaseRule::read(&json!({})).unwrap(),
            BaseRule::PassedOrMissing
        );
    }

    #[test]
    fn names_are_cleaned_for_items() {
        assert_eq!(clean("build (ubuntu, stable)"), "build--ubuntu--stable-");
        assert_eq!(clean("lint/clippy_1.2"), "lint/clippy_1.2");
    }
}
