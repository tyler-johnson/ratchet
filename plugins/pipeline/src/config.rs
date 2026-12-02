//! `[pipeline]` in `ratchet.toml`: which roles each pipeline runs, in what order, and every threshold.
//! Every value has a default here, and nothing names an agent: the roles name theirs, in
//! `[session.role.<role>]`.
//!
//! ```toml
//! [pipeline]
//! ratchet = ["ratchet"]      # how it calls ratchet: session run, finding add, review done, ...
//! push = "origin"            # each signing command pushes there; "" for none
//! held_exit = 76             # the status for a hold; `[work] held_exit` must match
//!
//! [pipeline.review]          # the brief
//! reviewers = ["reviewer.code", "reviewer.security", "reviewer.intent"]   # roles, in parallel
//! verifier = "verifier"      # checks each finding; "" leaves every one unverified
//! block = "high"             # a confirmed finding at or above blocks
//! ask = "medium"             # a non-blocking finding at or above is put to the author; "blocking": none is
//! late = "high"              # off the delta, a later round's finding reaches the author only at or above
//! drop = [{ category = ["nit", "style"] }]   # findings any rule takes are dropped
//! near = 5                   # lines apart that are one place, for deduplicating
//! similar = 60               # percent of shared words that make two summaries one finding
//! rerun = true               # a confirmed finding's reproduction is run here too, and must fail
//! max = 40                   # findings signed in one round, at most
//!
//! [pipeline.review.second]   # a second opinion once the brief passes, verified by another role
//! reviewers = ["second-opinion"]
//! verifier = "verifier"
//!
//! [pipeline.respond]
//! role = "responder"
//! order = ["conflict", "ci", "blocking", "threads", "asks", "comments"]
//! reply = ["ratchet", "github", "reply", "--pr", "{pr}", "--body", "{body}"]
//! reply_to = ["ratchet", "github", "reply", "--pr", "{pr}", "--to", "{to}", "--body", "{body}"]
//! mark = ["ratchet", "github", "signals", "--pr", "{pr}", "--mark"]
//! hold = true                # a round that shrinks neither the open findings nor the delta is held
//!
//! [pipeline.implement]
//! planner = "planner"        # skipped when the role names no agent
//! role = "author"
//! propose = true
//! ```

use crate::{s, strs};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};

/// How bad, from least to most.
pub const SEVERITIES: [&str; 4] = ["low", "medium", "high", "critical"];

/// A severity's rank, low 0 to critical 3; an unknown one is low.
pub fn rank(severity: &str) -> usize {
    SEVERITIES
        .iter()
        .position(|s| s.eq_ignore_ascii_case(severity))
        .unwrap_or(0)
}

/// What a drop rule takes: every field given must hold, any of a list's values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rule {
    /// Severities.
    pub severity: Option<Vec<String>>,
    /// Categories.
    pub category: Option<Vec<String>>,
    /// Reviewers, as a role's last part names them (`security` for `reviewer.security`).
    pub reviewer: Option<Vec<String>>,
    /// Path prefixes.
    pub path: Option<Vec<String>>,
}

const RULE_KEYS: [&str; 4] = ["severity", "category", "reviewer", "path"];

impl Rule {
    fn read(v: &Json) -> Result<Rule> {
        let o = v.as_object().ok_or_else(|| {
            Error::new("[pipeline.review] drop is a list of tables, as [{ category = [\"nit\"] }]")
        })?;
        if let Some(bad) = o.keys().find(|k| !RULE_KEYS.contains(&k.as_str())) {
            return Err(Error::new(format!(
                "[pipeline.review] drop has `{bad}`; a rule takes {RULE_KEYS:?}"
            )));
        }
        let l = |k: &str| v.get(k).map(|x| strs(Some(x)));
        Ok(Rule {
            severity: l("severity"),
            category: l("category"),
            reviewer: l("reviewer"),
            path: l("path"),
        })
    }

    /// Whether it takes a finding of this severity, category, reviewer and path.
    pub fn takes(&self, severity: &str, category: &str, reviewer: &str, path: &str) -> bool {
        let any = |want: &Option<Vec<String>>, have: &str| {
            want.as_ref()
                .is_none_or(|w| w.iter().any(|x| x.eq_ignore_ascii_case(have)))
        };
        let reviewers: Vec<&str> = reviewer.split('+').collect();
        any(&self.severity, severity)
            && any(&self.category, category)
            && self
                .reviewer
                .as_ref()
                .is_none_or(|w| reviewers.iter().any(|r| w.iter().any(|x| x == r)))
            && self
                .path
                .as_ref()
                .is_none_or(|w| w.iter().any(|x| path.starts_with(x.as_str())))
    }
}

/// The brief's settings.
#[derive(Clone, Debug)]
pub struct Review {
    /// The reviewer roles, run in parallel.
    pub reviewers: Vec<String>,
    /// The role that checks each finding; empty for none.
    pub verifier: String,
    /// A confirmed finding at or above this blocks.
    pub block: String,
    /// A non-blocking finding at or above this is put to the author; `blocking` puts none.
    pub ask: String,
    /// A later round's finding off the delta reaches the author only at or above this.
    pub late: String,
    /// Findings these take are dropped.
    pub drop: Vec<Rule>,
    /// Lines apart that are one place.
    pub near: u64,
    /// Percent of shared words that make two summaries one finding.
    pub similar: u64,
    /// Whether a confirmed finding's reproduction is run here too.
    pub rerun: bool,
    /// At most this many findings a round.
    pub max: usize,
}

/// A later pass on the same proposal, once the brief passed: its reviewers and its verifier.
#[derive(Clone, Debug)]
pub struct Pass {
    /// Its reviewer roles.
    pub reviewers: Vec<String>,
    /// The role that verifies its findings: never one of its reviewers.
    pub verifier: String,
}

/// The respond pipeline's settings.
#[derive(Clone, Debug)]
pub struct Respond {
    /// The role that responds.
    pub role: String,
    /// The order its items are handled in.
    pub order: Vec<String>,
    /// A reply on the pull request itself: `{pr}`, `{body}`.
    pub reply: Vec<String>,
    /// A reply on a review comment's thread: `{pr}`, `{to}`, `{body}`.
    pub reply_to: Vec<String>,
    /// The watermark after a round, so what it answered isn't work again: `{pr}`.
    pub mark: Vec<String>,
    /// Whether a round that shrinks neither the open findings nor the delta is held.
    pub hold: bool,
}

/// The implement pipeline's settings.
#[derive(Clone, Debug)]
pub struct Implement {
    /// The role that writes the plan; empty, or a role naming no agent, for none.
    pub planner: String,
    /// The role that makes the change.
    pub role: String,
    /// Whether the pipeline proposes the pushed head when the session didn't.
    pub propose: bool,
}

/// The kinds of item the respond pipeline orders.
pub const BUCKETS: [&str; 7] = [
    "conflict", "ci", "blocking", "threads", "asks", "comments", "requests",
];

/// `[pipeline]`, read.
#[derive(Clone, Debug)]
pub struct Settings {
    /// The section as given.
    pub raw: Json,
    /// How it calls ratchet.
    pub ratchet: Vec<String>,
    /// The remote signing commands push to, or empty.
    pub push: String,
    /// The exit status for a hold.
    pub held_exit: u64,
    /// How often it looks at its steps, in milliseconds.
    pub poll_ms: u64,
    /// The brief.
    pub review: Review,
    /// Later passes, by name: `second`.
    pub passes: Vec<(String, Pass)>,
    /// The respond pipeline.
    pub respond: Respond,
    /// The implement pipeline.
    pub implement: Implement,
}

fn severity(v: &Json, key: &str, default: &str) -> Result<String> {
    let t = v.get(key).and_then(Json::as_str).unwrap_or(default);
    if SEVERITIES.contains(&t) || (key == "ask" && t == "blocking") {
        Ok(t.to_string())
    } else {
        Err(Error::new(format!(
            "[pipeline.review] {key} is one of {SEVERITIES:?}{}, not `{t}`",
            if key == "ask" { " or \"blocking\"" } else { "" }
        )))
    }
}

fn argv(v: &Json, key: &str, default: &[&str]) -> Vec<String> {
    match v.get(key) {
        Some(x) => strs(Some(x)),
        None => default.iter().map(|x| (*x).to_string()).collect(),
    }
}

impl Settings {
    /// `[pipeline]` as the core sent it.
    pub fn load(p: &Plugin) -> Result<Settings> {
        Settings::read(p.config())
    }

    /// Reads a section.
    pub fn read(raw: &Json) -> Result<Settings> {
        let raw = if raw.is_object() {
            raw.clone()
        } else {
            json!({})
        };
        let r = raw.get("review").cloned().unwrap_or(json!({}));
        let drop = match r.get("drop") {
            None => vec![Rule {
                category: Some(vec!["nit".into(), "style".into()]),
                ..Rule::default()
            }],
            Some(Json::Array(a)) => a.iter().map(Rule::read).collect::<Result<_>>()?,
            Some(other) => vec![Rule::read(other)?],
        };
        let num = |v: &Json, k: &str, d: u64| v.get(k).and_then(Json::as_u64).unwrap_or(d);
        let review = Review {
            reviewers: strs(r.get("reviewers")),
            verifier: r
                .get("verifier")
                .and_then(Json::as_str)
                .unwrap_or("verifier")
                .to_string(),
            block: severity(&r, "block", "high")?,
            ask: severity(&r, "ask", "medium")?,
            late: severity(&r, "late", "high")?,
            drop,
            near: num(&r, "near", 5),
            similar: num(&r, "similar", 60).min(100),
            rerun: r.get("rerun").and_then(Json::as_bool) != Some(false),
            max: usize::try_from(num(&r, "max", 40)).unwrap_or(40),
        };
        let mut passes = Vec::new();
        if let Some(t) = r.get("second").filter(|t| t.is_object()) {
            let reviewers = strs(t.get("reviewers"));
            let verifier = t
                .get("verifier")
                .and_then(Json::as_str)
                .map_or_else(|| review.verifier.clone(), str::to_string);
            if reviewers.contains(&verifier) {
                return Err(Error::new(format!(
                    "[pipeline.review.second] verifier `{verifier}` is one of its reviewers: a second opinion is verified by another role"
                )));
            }
            if !reviewers.is_empty() {
                passes.push((
                    "second".to_string(),
                    Pass {
                        reviewers,
                        verifier,
                    },
                ));
            }
        }
        let rs = raw.get("respond").cloned().unwrap_or(json!({}));
        let order = match rs.get("order") {
            Some(o) => strs(Some(o)),
            None => ["conflict", "ci", "blocking", "threads", "asks", "comments"]
                .iter()
                .map(|x| (*x).to_string())
                .collect(),
        };
        if let Some(bad) = order.iter().find(|x| !BUCKETS.contains(&x.as_str())) {
            return Err(Error::new(format!(
                "[pipeline.respond] order names `{bad}`; the items are {BUCKETS:?}"
            )));
        }
        let respond = Respond {
            role: rs
                .get("role")
                .and_then(Json::as_str)
                .unwrap_or("responder")
                .to_string(),
            order,
            reply: argv(
                &rs,
                "reply",
                &[
                    "ratchet", "github", "reply", "--pr", "{pr}", "--body", "{body}",
                ],
            ),
            reply_to: argv(
                &rs,
                "reply_to",
                &[
                    "ratchet", "github", "reply", "--pr", "{pr}", "--to", "{to}", "--body",
                    "{body}",
                ],
            ),
            mark: argv(
                &rs,
                "mark",
                &["ratchet", "github", "signals", "--pr", "{pr}", "--mark"],
            ),
            hold: rs.get("hold").and_then(Json::as_bool) != Some(false),
        };
        let im = raw.get("implement").cloned().unwrap_or(json!({}));
        let implement = Implement {
            planner: im
                .get("planner")
                .and_then(Json::as_str)
                .unwrap_or("planner")
                .to_string(),
            role: im
                .get("role")
                .and_then(Json::as_str)
                .unwrap_or("author")
                .to_string(),
            propose: im.get("propose").and_then(Json::as_bool) != Some(false),
        };
        let ratchet = {
            let v = strs(raw.get("ratchet"));
            if v.is_empty() {
                vec!["ratchet".to_string()]
            } else {
                v
            }
        };
        Ok(Settings {
            ratchet,
            push: s(&raw, "/push").to_string(),
            held_exit: raw
                .get("held_exit")
                .and_then(Json::as_u64)
                .unwrap_or(76)
                .min(255),
            poll_ms: raw
                .get("poll_ms")
                .and_then(Json::as_u64)
                .unwrap_or(500)
                .max(20),
            review,
            passes,
            respond,
            implement,
            raw,
        })
    }

    /// A later pass by name.
    pub fn pass(&self, name: &str) -> Option<&Pass> {
        self.passes.iter().find(|(n, _)| n == name).map(|(_, p)| p)
    }

    /// `ratchet`, with `--push <remote>` when one is set, then `args`.
    pub fn ratchet_argv(&self, args: &[&str]) -> Vec<String> {
        let mut v = self.ratchet.clone();
        if !self.push.is_empty() {
            v.push("--push".into());
            v.push(self.push.clone());
        }
        v.extend(args.iter().map(|a| (*a).to_string()));
        v
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn defaults_name_no_agent_and_every_threshold_is_configurable() {
        let c = Settings::read(&json!({})).unwrap();
        assert!(c.review.reviewers.is_empty());
        assert_eq!(c.review.verifier, "verifier");
        assert_eq!(
            (
                c.review.block.as_str(),
                c.review.ask.as_str(),
                c.review.late.as_str()
            ),
            ("high", "medium", "high")
        );
        assert!(c.review.drop[0].takes("low", "nit", "code", "src/a.rs"));
        assert!(!c.review.drop[0].takes("low", "bug", "code", "src/a.rs"));
        assert_eq!(c.respond.order[0], "conflict");
        assert_eq!(c.respond.order[5], "comments");
        assert!(c.passes.is_empty());
        let c = Settings::read(&json!({
            "push": "origin",
            "review": { "reviewers": ["reviewer.a"], "block": "critical", "ask": "blocking",
                        "drop": [{ "severity": ["low"], "reviewer": ["a"] }],
                        "second": { "reviewers": ["other"], "verifier": "verifier.b" } },
            "respond": { "order": ["ci", "comments"] }
        }))
        .unwrap();
        assert_eq!(c.review.block, "critical");
        assert!(c.review.drop[0].takes("low", "", "a+b", ""));
        assert!(!c.review.drop[0].takes("medium", "", "a", ""));
        assert_eq!(c.pass("second").unwrap().verifier, "verifier.b");
        assert_eq!(
            c.ratchet_argv(&["finding", "add"]),
            vec!["ratchet", "--push", "origin", "finding", "add"]
        );
        assert!(
            Settings::read(
                &json!({ "review": { "second": { "reviewers": ["v"], "verifier": "v" } } })
            )
            .is_err(),
            "a second opinion verified by itself is refused"
        );
        assert!(Settings::read(&json!({ "respond": { "order": ["lunch"] } })).is_err());
        assert!(Settings::read(&json!({ "review": { "block": "severe" } })).is_err());
    }
}
