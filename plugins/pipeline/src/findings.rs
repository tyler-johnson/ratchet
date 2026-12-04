//! What the brief does with reviewers' findings before anything is signed, as plain functions: read
//! each answer, place its lines on the diff, merge the reviewers' answers into one list, deduplicate
//! it against the line's findings, drop what a rule calls a nit, say where each was found against
//! earlier rounds, and decide which block and which are put to the author.
//!
//! **Where.** On a line's first round every finding is `first`. On a later one, against the diff since
//! the round before (the delta) and the diff since the first round: `delta` when its lines are in the
//! delta, `earlier` when an earlier round changed them, `miss` when nothing changed them since the first
//! round (the first round missed it), `unplaced` when it names no file. Only the first two are on new
//! code; the rest reach the author only at or above `[pipeline.review] late`, and a `miss` is counted on
//! the round, for scoring the first round.
//!
//! **Blocking** is confirmed at or above `block`, or a frozen criterion nothing covers, confirmed.
//! **Asked** is what doesn't block, wasn't refuted, is at or above `ask`, and is on new code (or at or
//! above `late`); everything else stays in the brief for the human reviewer.

use crate::config::{Review, Rule, SEVERITIES, rank};
use crate::{s, strs};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

/// A finding the pipeline holds before it is signed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Candidate {
    /// Its id in this round, `N1`, `N2`: what the verifier answers by.
    pub id: String,
    /// At most 140 characters.
    pub summary: String,
    /// `low` to `critical`.
    pub severity: String,
    /// A word the brief sorts by: `question`, `look-hard`, `nit`, ...
    pub category: String,
    /// The file, as the tree names it, or "".
    pub path: String,
    /// `12` or `12-18`, or "".
    pub lines: String,
    /// The whole finding, digested into the event.
    pub claim: String,
    /// A command that fails while the finding holds.
    pub repro: Vec<String>,
    /// A frozen criterion it says nothing covers, as `C2`.
    pub criterion: String,
    /// The reviewers that found it, by the last part of their roles.
    pub reviewers: Vec<String>,
    /// `confirmed`, `unverified` or `refuted`.
    pub verdict: String,
    /// What the verifier said.
    pub note: String,
    /// `first`, `delta`, `earlier`, `miss` or `unplaced`.
    pub found_where: String,
    /// Whether it blocks.
    pub blocking: bool,
    /// Whether it is put to the author.
    pub ask: bool,
}

/// A reviewer's name, from its role: the part after the last dot.
pub fn reviewer_of(role: &str) -> String {
    role.rsplit('.')
        .next()
        .unwrap_or(role)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(32)
        .collect()
}

fn text_of(v: &Json, keys: &[&str]) -> String {
    for k in keys {
        match v.get(*k) {
            Some(Json::String(t)) if !t.trim().is_empty() => return t.trim().to_string(),
            Some(Json::Number(n)) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}

/// The first `max` characters of a text, on one line.
pub fn clip(text: &str, max: usize) -> String {
    let one: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let one = one.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= max {
        one
    } else {
        let mut t: String = one.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// `12`, `12-18`, `L12-L18`, `12:18` as `12` or `12-18`; "" when it names no line.
pub fn norm_lines(lines: &str) -> String {
    let n: Vec<u64> = lines
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|x| x.parse().ok())
        .filter(|x| *x > 0)
        .collect();
    match (n.first(), n.last()) {
        (Some(a), Some(b)) if a == b => a.to_string(),
        (Some(a), Some(b)) => format!("{}-{}", a.min(b), a.max(b)),
        _ => String::new(),
    }
}

fn span(lines: &str) -> Option<(u64, u64)> {
    let l = norm_lines(lines);
    let mut it = l.split('-').filter_map(|x| x.parse::<u64>().ok());
    let a = it.next()?;
    Some((a, it.next().unwrap_or(a)))
}

/// A path as the tree names it: no `./`, no leading `/`, and a diff's `a/` or `b/` gone when only the
/// rest is a file the proposal has.
pub fn norm_path(path: &str, known: &BTreeSet<String>) -> String {
    let p = path.trim().trim_start_matches("./").trim_start_matches('/');
    if known.contains(p) {
        return p.to_string();
    }
    for pre in ["a/", "b/"] {
        if let Some(rest) = p.strip_prefix(pre)
            && known.contains(rest)
        {
            return rest.to_string();
        }
    }
    p.to_string()
}

/// A reviewer's answer: `{ "findings": [...] }` or a list, each with `summary` and optionally
/// `severity`, `category`, `path`, `lines`, `detail`, `repro`, `criterion`.
pub fn read_answer(text: &str, reviewer: &str, known: &BTreeSet<String>) -> Vec<Candidate> {
    let Some(v) = crate::json_in(text) else {
        return Vec::new();
    };
    let list = match &v {
        Json::Array(a) => a.clone(),
        other => other
            .get("findings")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default(),
    };
    list.iter()
        .filter_map(|f| {
            let summary = clip(&text_of(f, &["summary", "title"]), 140);
            if summary.is_empty() {
                return None;
            }
            let severity = text_of(f, &["severity"]).to_lowercase();
            let severity = if SEVERITIES.contains(&severity.as_str()) {
                severity
            } else {
                "medium".into()
            };
            let repro = match f.get("repro") {
                Some(Json::String(t)) => t.split_whitespace().map(str::to_string).collect(),
                Some(a @ Json::Array(_)) => strs(Some(a)),
                _ => Vec::new(),
            };
            let path = norm_path(&text_of(f, &["path", "file"]), known);
            let detail = text_of(f, &["detail", "claim", "body", "why"]);
            Some(Candidate {
                claim: if detail.is_empty() {
                    summary.clone()
                } else {
                    format!("{summary}\n\n{detail}")
                },
                summary,
                severity,
                category: clip(&text_of(f, &["category"]).to_lowercase(), 32),
                lines: if path.is_empty() {
                    String::new()
                } else {
                    norm_lines(&text_of(f, &["lines", "line"]))
                },
                path: clip(&path, 300),
                repro,
                criterion: clip(&text_of(f, &["criterion"]), 16),
                reviewers: vec![reviewer.to_string()],
                verdict: "unverified".into(),
                ..Candidate::default()
            })
        })
        .collect()
}

fn words(text: &str) -> BTreeSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 3)
        .map(str::to_string)
        .collect()
}

/// How alike two summaries are: shared words over all words, in percent.
pub fn likeness(a: &str, b: &str) -> u64 {
    let (x, y) = (words(a), words(b));
    let all = x.union(&y).count();
    if all == 0 {
        return 0;
    }
    let shared = x.intersection(&y).count();
    u64::try_from(shared * 100 / all).unwrap_or(0)
}

/// What two findings are, for deduplicating: a path, lines, a summary.
pub struct Place<'a> {
    /// The file.
    pub path: &'a str,
    /// Its lines.
    pub lines: &'a str,
    /// What it says.
    pub summary: &'a str,
}

/// Whether two findings are one: at one place (the same file, lines within `near`, or either naming
/// none) and alike at half the bar, or alike at the bar wherever they are.
pub fn same(a: &Place<'_>, b: &Place<'_>, near: u64, similar: u64) -> bool {
    let alike = likeness(a.summary, b.summary);
    if alike >= similar.max(1) {
        return true;
    }
    if a.path.is_empty() || a.path != b.path {
        return false;
    }
    let close = match (span(a.lines), span(b.lines)) {
        (Some((a1, a2)), Some((b1, b2))) => {
            a1 <= b2.saturating_add(near) && b1 <= a2.saturating_add(near)
        }
        _ => true,
    };
    close && alike >= (similar / 2).max(1)
}

/// The reviewers' answers as one list: nits dropped by the rules, each finding two reviewers both
/// raised kept once (its highest severity, both reviewers, a reproduction if either gave one), what
/// the line already has dropped, at most `max`, and each given its id. Gives the list, and what was
/// dropped and why.
pub fn merge(
    answers: Vec<Vec<Candidate>>,
    existing: &[Json],
    r: &Review,
) -> (Vec<Candidate>, Vec<String>) {
    let mut out: Vec<Candidate> = Vec::new();
    let mut dropped = Vec::new();
    for c in answers.into_iter().flatten() {
        let reviewer = c.reviewers.join("+");
        if let Some(rule) = r
            .drop
            .iter()
            .find(|x: &&Rule| x.takes(&c.severity, &c.category, &reviewer, &c.path))
        {
            let _ = rule;
            dropped.push(format!("{} (a nit by the rules)", c.summary));
            continue;
        }
        let here = Place {
            path: &c.path,
            lines: &c.lines,
            summary: &c.summary,
        };
        if let Some(f) = existing.iter().find(|f| {
            same(
                &here,
                &Place {
                    path: s(f, "/path"),
                    lines: s(f, "/lines"),
                    summary: s(f, "/summary"),
                },
                r.near,
                r.similar,
            )
        }) {
            dropped.push(format!(
                "{} (the line has it already, as {})",
                c.summary,
                s(f, "/name")
            ));
            continue;
        }
        match out.iter_mut().find(|o| {
            same(
                &here,
                &Place {
                    path: &o.path,
                    lines: &o.lines,
                    summary: &o.summary,
                },
                r.near,
                r.similar,
            )
        }) {
            Some(o) => {
                for who in &c.reviewers {
                    if !o.reviewers.contains(who) {
                        o.reviewers.push(who.clone());
                    }
                }
                if rank(&c.severity) > rank(&o.severity) {
                    o.severity = c.severity.clone();
                }
                if o.repro.is_empty() {
                    o.repro = c.repro.clone();
                }
                if o.criterion.is_empty() {
                    o.criterion = c.criterion.clone();
                }
                if c.claim.len() > o.claim.len() {
                    o.claim = c.claim.clone();
                }
            }
            None => out.push(c),
        }
    }
    out.sort_by_key(|c| std::cmp::Reverse(rank(&c.severity)));
    if out.len() > r.max {
        for c in out.drain(r.max..) {
            dropped.push(format!("{} (past [pipeline.review] max)", c.summary));
        }
    }
    for (n, c) in out.iter_mut().enumerate() {
        c.id = format!("N{}", n + 1);
    }
    (out, dropped)
}

/// The verifier's answer applied: `{ "verdicts": [{ id, verdict, repro, note }] }` or a list. A
/// finding it says nothing of stays unverified; a verdict it can't name is unverified.
pub fn apply_verdicts(cands: &mut [Candidate], text: &str) {
    let Some(v) = crate::json_in(text) else {
        return;
    };
    let list = match &v {
        Json::Array(a) => a.clone(),
        other => other
            .get("verdicts")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default(),
    };
    for x in &list {
        let id = text_of(x, &["id"]);
        let Some(c) = cands.iter_mut().find(|c| c.id.eq_ignore_ascii_case(&id)) else {
            continue;
        };
        let verdict = text_of(x, &["verdict"]).to_lowercase();
        c.verdict = match verdict.as_str() {
            "confirmed" | "refuted" => verdict,
            _ => "unverified".into(),
        };
        match x.get("repro") {
            Some(Json::String(t)) if !t.trim().is_empty() => {
                c.repro = t.split_whitespace().map(str::to_string).collect();
            }
            Some(a @ Json::Array(_)) if !strs(Some(a)).is_empty() => c.repro = strs(Some(a)),
            _ => {}
        }
        c.note = clip(&text_of(x, &["note", "why"]), 400);
    }
}

/// A value safe as a reproduction's argument, as `ratchet-review` takes it: no option, no shell, no
/// path out.
pub fn safe_arg(a: &str) -> bool {
    !a.is_empty()
        && !a.starts_with('-')
        && !a.contains("..")
        && a.len() <= 200
        && a.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '/' | '='))
}

/// The lines a diff changed, by file, on its new side: each a range, or none for a file whose lines
/// it can't say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Ranges by path.
    pub files: BTreeMap<String, Vec<(u64, u64)>>,
}

impl Changes {
    /// From `git diff -U0` output.
    pub fn parse(diff: &str) -> Changes {
        let mut files: BTreeMap<String, Vec<(u64, u64)>> = BTreeMap::new();
        let mut from = String::new();
        let mut current: Option<String> = None;
        for l in diff.lines() {
            if let Some(rest) = l.strip_prefix("--- ") {
                from = rest.strip_prefix("a/").unwrap_or(rest).to_string();
            } else if let Some(rest) = l.strip_prefix("+++ ") {
                let to = if rest == "/dev/null" {
                    from.clone()
                } else {
                    rest.strip_prefix("b/").unwrap_or(rest).to_string()
                };
                files.entry(to.clone()).or_default();
                current = Some(to);
            } else if let (Some(rest), Some(path)) = (l.strip_prefix("@@"), &current) {
                let new = rest
                    .split_whitespace()
                    .find_map(|w| w.strip_prefix('+'))
                    .unwrap_or("0");
                let mut it = new.split(',');
                let start: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let count: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(1);
                // A deletion changes the place between two lines: both count.
                let range = if count == 0 {
                    (start, start.saturating_add(1))
                } else {
                    (start, start.saturating_add(count - 1))
                };
                files.entry(path.clone()).or_default().push(range);
            }
        }
        Changes { files }
    }

    /// Every file changed, its lines unknown: what a diff of names gives.
    pub fn whole(names: &[String]) -> Changes {
        Changes {
            files: names.iter().map(|n| (n.clone(), Vec::new())).collect(),
        }
    }

    /// Whether it changed a finding's place: its file, at its lines when both are known.
    pub fn touches(&self, path: &str, lines: &str) -> bool {
        let Some(ranges) = self.files.get(path) else {
            return false;
        };
        let Some((a, b)) = span(lines) else {
            return true;
        };
        ranges.is_empty() || ranges.iter().any(|(x, y)| a <= *y && *x <= b)
    }
}

/// Where a finding was found against the line's earlier rounds.
pub fn found_where(
    first_round: bool,
    c: &Candidate,
    delta: &Changes,
    since_first: &Changes,
) -> &'static str {
    if first_round {
        "first"
    } else if c.path.is_empty() {
        "unplaced"
    } else if delta.touches(&c.path, &c.lines) {
        "delta"
    } else if since_first.touches(&c.path, &c.lines) {
        "earlier"
    } else {
        "miss"
    }
}

/// Whether a finding blocks, and whether it is put to the author.
pub fn judge(c: &mut Candidate, r: &Review) {
    let sev = rank(&c.severity);
    let off_new_code = matches!(c.found_where.as_str(), "earlier" | "miss" | "unplaced");
    let reaches = !off_new_code || sev >= rank(&r.late);
    let confirmed = c.verdict == "confirmed";
    c.blocking = reaches && confirmed && (sev >= rank(&r.block) || !c.criterion.is_empty());
    c.ask = reaches
        && !c.blocking
        && c.verdict != "refuted"
        && r.ask != "blocking"
        && sev >= rank(&r.ask);
}

/// What the reviewers are given: the proposal, how much to look at, what the line has, the frozen
/// criteria. JSON, so an agent reads it whole.
pub fn input_doc(
    summary: &Json,
    pass: &str,
    scope: &str,
    delta: &[String],
    existing: &[Json],
    criteria: &[Json],
) -> String {
    let known: Vec<Json> = existing
        .iter()
        .map(|f| {
            json!({
                "name": s(f, "/name"), "severity": s(f, "/severity"), "summary": s(f, "/summary"),
                "path": s(f, "/path"), "lines": s(f, "/lines"), "decision": f.get("decision"),
                "rule": f.get("rule"), "applies_to": f.get("applies_to"), "sites": f.get("sites"),
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({
        "proposal": s(summary, "/id"), "short": s(summary, "/short"),
        "revision": s(summary, "/revision"), "pass": pass, "scope": scope,
        "changed": summary.get("changed"), "delta": delta,
        "known_findings": known, "criteria": criteria,
    }))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;
    use crate::config::Settings;

    fn review() -> Review {
        Settings::read(&json!({})).unwrap().review
    }

    fn known() -> BTreeSet<String> {
        ["src/login.rs", "src/token.rs"]
            .iter()
            .map(|x| (*x).to_string())
            .collect()
    }

    #[test]
    fn answers_are_read_and_placed_on_the_tree() {
        let a = read_answer(
            "```json\n{ \"findings\": [\
             { \"summary\": \"token never checked\", \"severity\": \"HIGH\", \"path\": \"b/src/token.rs\", \"lines\": \"L12-L18\", \"detail\": \"the check is skipped\", \"repro\": \"cargo test token\" },\
             { \"title\": \"rename x\", \"severity\": \"whatever\", \"category\": \"Nit\" },\
             { \"severity\": \"low\" }\
             ] }\n```",
            "security",
            &known(),
        );
        assert_eq!(a.len(), 2, "one without a summary is no finding");
        assert_eq!(a[0].path, "src/token.rs");
        assert_eq!(a[0].lines, "12-18");
        assert_eq!(a[0].severity, "high");
        assert_eq!(a[0].repro, vec!["cargo", "test", "token"]);
        assert!(a[0].claim.contains("the check is skipped"));
        assert_eq!(a[1].severity, "medium", "an unknown severity is medium");
        assert_eq!(a[1].category, "nit");
        assert_eq!(reviewer_of("reviewer.security"), "security");
        assert_eq!(reviewer_of("second-opinion"), "second-opinion");
    }

    #[test]
    fn answers_merge_into_one_list_without_nits_or_what_the_line_has() {
        let r = review();
        let code = read_answer(
            "[{ \"summary\": \"the session token is never checked on login\", \"severity\": \"medium\", \"path\": \"src/login.rs\", \"lines\": \"10\" },\
              { \"summary\": \"variable name is unclear\", \"severity\": \"low\", \"category\": \"nit\" },\
              { \"summary\": \"retry loop never ends when the server is down\", \"severity\": \"medium\", \"path\": \"src/login.rs\", \"lines\": \"40\" }]",
            "code",
            &known(),
        );
        let sec = read_answer(
            "[{ \"summary\": \"session token never checked at login\", \"severity\": \"high\", \"path\": \"src/login.rs\", \"lines\": \"12\", \"repro\": \"cargo test login\" }]",
            "security",
            &known(),
        );
        let existing = vec![json!({
            "name": "F1a2b", "summary": "retry loop never ends if the server is down",
            "path": "src/login.rs", "lines": "41"
        })];
        let (out, dropped) = merge(vec![code, sec], &existing, &r);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].id, "N1");
        assert_eq!(out[0].severity, "high", "the highest severity of the two");
        assert_eq!(out[0].reviewers, vec!["code", "security"]);
        assert_eq!(out[0].repro, vec!["cargo", "test", "login"]);
        assert_eq!(dropped.len(), 2, "{dropped:?}");
        assert!(dropped.iter().any(|d| d.contains("a nit")));
        assert!(dropped.iter().any(|d| d.contains("as F1a2b")));
    }

    #[test]
    fn verdicts_apply_by_id_and_judging_follows_the_thresholds() {
        let r = review();
        let mut c = vec![
            Candidate {
                id: "N1".into(),
                severity: "high".into(),
                verdict: "unverified".into(),
                found_where: "first".into(),
                ..Candidate::default()
            },
            Candidate {
                id: "N2".into(),
                severity: "medium".into(),
                verdict: "unverified".into(),
                found_where: "first".into(),
                ..Candidate::default()
            },
            Candidate {
                id: "N3".into(),
                severity: "low".into(),
                verdict: "unverified".into(),
                criterion: "C2".into(),
                found_where: "first".into(),
                ..Candidate::default()
            },
        ];
        apply_verdicts(
            &mut c,
            "{ \"verdicts\": [ { \"id\": \"n1\", \"verdict\": \"confirmed\", \"repro\": [\"cargo\", \"test\", \"x\"] },\
               { \"id\": \"N2\", \"verdict\": \"maybe\" }, { \"id\": \"N3\", \"verdict\": \"confirmed\" } ] }",
        );
        assert_eq!(c[0].verdict, "confirmed");
        assert_eq!(c[0].repro, vec!["cargo", "test", "x"]);
        assert_eq!(c[1].verdict, "unverified");
        for x in &mut c {
            judge(x, &r);
        }
        assert!(c[0].blocking && !c[0].ask, "confirmed high blocks");
        assert!(!c[1].blocking && c[1].ask, "an unverified medium is asked");
        assert!(
            c[2].blocking,
            "a frozen criterion nothing covers, confirmed, blocks"
        );
        // Off new code, below `late`, it neither blocks nor reaches the author.
        let mut miss = c[0].clone();
        miss.found_where = "miss".into();
        miss.severity = "medium".into();
        judge(&mut miss, &r);
        assert!(!miss.blocking && !miss.ask);
        miss.severity = "critical".into();
        judge(&mut miss, &r);
        assert!(miss.blocking, "a critical miss reaches the author");
    }

    #[test]
    fn a_later_rounds_finding_is_placed_against_the_delta_and_the_first_round() {
        let diff = "diff --git a/src/login.rs b/src/login.rs\n--- a/src/login.rs\n+++ b/src/login.rs\n\
                    @@ -10,2 +10,3 @@ fn x\n-a\n+b\n@@ -40,0 +41,0 @@\n\
                    diff --git a/old.rs b/old.rs\n--- a/old.rs\n+++ /dev/null\n@@ -1,3 +0,0 @@\n";
        let delta = Changes::parse(diff);
        assert_eq!(delta.files["src/login.rs"], vec![(10, 12), (41, 42)]);
        assert!(delta.files.contains_key("old.rs"));
        let since_first = Changes::whole(&["src/login.rs".into(), "src/token.rs".into()]);
        let at = |path: &str, lines: &str| Candidate {
            path: path.into(),
            lines: lines.into(),
            ..Candidate::default()
        };
        assert_eq!(
            found_where(true, &at("x", "1"), &delta, &since_first),
            "first"
        );
        assert_eq!(
            found_where(false, &at("src/login.rs", "11"), &delta, &since_first),
            "delta"
        );
        assert_eq!(
            found_where(false, &at("src/login.rs", "30"), &delta, &since_first),
            "earlier"
        );
        assert_eq!(
            found_where(false, &at("src/token.rs", "3"), &delta, &since_first),
            "earlier"
        );
        assert_eq!(
            found_where(false, &at("src/other.rs", "3"), &delta, &since_first),
            "miss"
        );
        assert_eq!(
            found_where(false, &at("", ""), &delta, &since_first),
            "unplaced"
        );
    }

    #[test]
    fn likeness_and_places() {
        assert_eq!(likeness("a b c", "x y z"), 0, "short words don't count");
        assert!(likeness("token never checked", "token is never checked") >= 60);
        let a = Place {
            path: "src/a.rs",
            lines: "10",
            summary: "unbounded retry loop here",
        };
        let b = Place {
            path: "src/a.rs",
            lines: "13",
            summary: "retry loop without a bound",
        };
        assert!(same(&a, &b, 5, 60));
        assert!(!same(&a, &b, 2, 60), "too far apart, and not alike enough");
        assert_eq!(norm_lines("L5"), "5");
        assert_eq!(norm_lines("18-12"), "12-18");
        assert_eq!(norm_lines("near the top"), "");
        assert!(safe_arg("cargo") && !safe_arg("--exec") && !safe_arg("$(x)"));
        assert_eq!(clip("a\nb   c", 140), "a b c");
    }
}
