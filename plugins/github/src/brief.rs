//! The brief: one comment per pull request, rendered from the ledger and edited in place. Above the
//! fold what a human reviewer acts on (blocking findings, questions, what to look hard at); collapsed
//! the rest (intent and checks, a risk map, verified and unverified findings, low ones, cost per
//! round, dropped ones). Which sections, their order, their titles and which findings each takes come
//! from `[github.brief]`. GitHub doesn't notify anyone of an edit, so a meaningful one also posts a
//! short update note, and earlier notes are minimized as outdated (`[github.notes]`).

use crate::markdown_text;
use crate::surface::{
    Marks, Pr, Writer, flag, graphql, list, number, pages, section, short_id, text,
};
use crate::{inline::Placements, reviewers};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

/// How bad, from least to most.
const SEVERITY: [&str; 4] = ["low", "medium", "high", "critical"];

fn rank(severity: &str) -> usize {
    SEVERITY.iter().position(|s| *s == severity).unwrap_or(0)
}

/// A finding, as `ratchet-review`'s `findings` query gives it, with its state on the latest proposal.
#[derive(Clone, Debug, Default)]
pub(crate) struct Finding {
    pub(crate) name: String,
    pub(crate) severity: String,
    pub(crate) verdict: String,
    pub(crate) blocking: bool,
    /// Its obligation's state on the latest proposal when it blocks: `unmet`, `met`, `waived`, ...
    pub(crate) state: String,
    pub(crate) summary: String,
    pub(crate) path: String,
    pub(crate) lines: String,
    pub(crate) category: String,
    pub(crate) reviewer: String,
    pub(crate) clears: Vec<String>,
    /// Where it was found against the line's earlier rounds: `first`, `delta`, `earlier`, `miss`,
    /// `unplaced`, or empty when the reviewer didn't say.
    pub(crate) found_where: String,
    /// The author's decision on it (`fix`, `defer`, `wontfix`), and why; empty when undecided.
    pub(crate) decision: String,
    pub(crate) reason: String,
    /// Every place it is about, `(path, lines)`, its own path first where it has one.
    pub(crate) sites: Vec<(String, String)>,
    /// The rule its decision made true, and the name patterns it reaches.
    pub(crate) rule: String,
    pub(crate) applies_to: Vec<String>,
    /// The finding whose decided rule this one says is broken.
    pub(crate) breaks: String,
}

impl Finding {
    fn read(v: &Json) -> Finding {
        let s = |k: &str| v.get(k).and_then(Json::as_str).unwrap_or("").to_string();
        Finding {
            name: s("name"),
            severity: s("severity"),
            verdict: s("verdict"),
            blocking: v.get("blocking").and_then(Json::as_bool) == Some(true),
            state: s("state"),
            summary: s("summary"),
            path: s("path"),
            lines: s("lines"),
            category: s("category"),
            reviewer: s("reviewer"),
            clears: list(v, "clears").unwrap_or_default(),
            found_where: s("where"),
            decision: s("decision"),
            reason: s("reason"),
            sites: v
                .get("sites")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| {
                            let g = |k: &str| x.get(k).and_then(Json::as_str).unwrap_or("");
                            (g("path").to_string(), g("lines").to_string())
                        })
                        .filter(|(path, _)| !path.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            rule: s("rule"),
            applies_to: list(v, "applies_to").unwrap_or_default(),
            breaks: s("breaks"),
        }
    }

    /// Its sites other than its own path and lines.
    pub(crate) fn other_sites(&self) -> Vec<&(String, String)> {
        self.sites
            .iter()
            .filter(|(path, lines)| !(path == &self.path && lines == &self.lines))
            .collect()
    }

    /// Whether the author decided it.
    pub(crate) fn decided(&self) -> bool {
        !self.decision.is_empty()
    }

    /// A blocking finding the ledger settled: its obligation met or waived, or not bound to the
    /// latest proposal because an earlier one of the line settled it.
    pub(crate) fn settled(&self) -> bool {
        self.blocking && matches!(self.state.as_str(), "met" | "waived" | "not bound here")
    }

    /// A blocking finding still standing against the proposal.
    pub(crate) fn open_blocking(&self) -> bool {
        self.blocking && !self.settled()
    }
}

/// The intent a proposal works under.
#[derive(Clone, Debug)]
pub(crate) struct Intent {
    pub(crate) issue: String,
    pub(crate) seat: String,
}

/// What the ledger says about a pull request's head: its proposal's summary (null when there is
/// none), the findings and rounds on its line of work, and its intent.
#[derive(Clone, Debug, Default)]
pub(crate) struct Record {
    pub(crate) summary: Json,
    pub(crate) findings: Vec<Finding>,
    pub(crate) rounds: Vec<Json>,
    /// The latest proposal of the line, which findings' states are read on.
    pub(crate) latest: String,
    pub(crate) intent: Option<Intent>,
    /// Checks that fail on the base's current head too, as the signals pass found them for this head:
    /// shown, and no round started for them.
    pub(crate) pre_existing: Vec<String>,
    /// The author's ready, as `ratchet-review`'s `findings` query gives it: `{ on }`, and where it is on,
    /// `ready` and what is still `open`.
    pub(crate) ready: Json,
}

impl Record {
    pub(crate) fn gather(p: &mut Plugin, sha: &str) -> Result<Record> {
        let summary = p.ask("status", json!({ "revision": sha }))?;
        let Some(id) = summary.get("id").and_then(Json::as_str).map(str::to_string) else {
            return Ok(Record {
                summary: Json::Null,
                ..Record::default()
            });
        };
        let q = p.ask(
            "query",
            json!({ "plugin": "review", "method": "findings", "params": { "proposal": id } }),
        )?;
        let findings = q
            .get("findings")
            .and_then(Json::as_array)
            .map(|a| a.iter().map(Finding::read).collect())
            .unwrap_or_default();
        let rounds = q
            .get("rounds")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default();
        let latest = q
            .get("latest")
            .and_then(Json::as_str)
            .unwrap_or(&id)
            .to_string();
        let intent = match summary.get("share").and_then(Json::as_str) {
            Some(share) => p
                .ask("events", json!({ "kind": "intent", "trusted": true }))?
                .as_array()
                .and_then(|all| {
                    all.iter()
                        .find(|e| e.pointer("/body/share").and_then(Json::as_str) == Some(share))
                })
                .map(|e| Intent {
                    issue: e
                        .pointer("/body/issue")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string(),
                    seat: e
                        .get("seat")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string(),
                }),
            None => None,
        };
        Ok(Record {
            summary,
            findings,
            rounds,
            latest,
            intent,
            pre_existing: Vec::new(),
            ready: q.get("ready").cloned().unwrap_or(Json::Null),
        })
    }

    /// Whether the author's ready is on for this line.
    pub(crate) fn ready_on(&self) -> bool {
        self.ready.get("on").and_then(Json::as_bool) == Some(true)
    }

    /// Whether the line's person said the head's proposal is ready, where ready is on. The head's
    /// proposal must be the line's latest.
    pub(crate) fn is_ready(&self) -> bool {
        self.ready_on()
            && self.ready.get("ready").and_then(Json::as_bool) == Some(true)
            && self.summary.get("id").and_then(Json::as_str) == Some(self.latest.as_str())
    }

    /// What the author's ready still waits on, as `asks:F3a9c`.
    pub(crate) fn ready_open(&self) -> Vec<String> {
        self.ready
            .get("open")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The brief's line on the author's ready, where it is on.
    pub(crate) fn waiting_line(&self) -> Option<String> {
        if !self.ready_on() {
            return None;
        }
        let author = self
            .summary
            .get("author")
            .and_then(Json::as_str)
            .unwrap_or("");
        if self.is_ready() {
            return Some(format!(
                "Ready: `{}` says it's ready for review.",
                code(author)
            ));
        }
        let open = self.ready_open();
        let asks = open.iter().filter(|x| x.starts_with("asks:")).count();
        let rest = open.len().saturating_sub(asks);
        let mut what = Vec::new();
        if asks > 0 {
            what.push(format!("{asks} question(s) open"));
        }
        if rest > 0 {
            what.push(format!("{rest} other item(s) open"));
        }
        Some(if what.is_empty() {
            format!("Waiting on `{}` to say it's ready.", code(author))
        } else {
            format!(
                "Waiting on `{}`: {}, then their ready.",
                code(author),
                what.join(", ")
            )
        })
    }

    /// The checks the signals pass found failing on the base too, kept in this clone, if it found them
    /// for this head.
    pub(crate) fn pre_existing(p: &mut Plugin, reference: &str, head: &str) -> Vec<String> {
        let kept = p
            .ask(
                "kv-get",
                json!({ "key": format!("ci-preexisting:{reference}") }),
            )
            .unwrap_or(Json::Null);
        if kept.get("head").and_then(Json::as_str) != Some(head) {
            return Vec::new();
        }
        list(&kept, "checks").unwrap_or_default()
    }

    pub(crate) fn has_proposal(&self) -> bool {
        self.summary.get("id").is_some()
    }

    /// `closed`, `open`, `landed`, or `no proposal`.
    pub(crate) fn state(&self) -> &str {
        if !self.has_proposal() {
            return "no proposal";
        }
        self.summary
            .get("state")
            .and_then(Json::as_str)
            .unwrap_or("closed")
    }

    pub(crate) fn open_blocking(&self) -> Vec<&Finding> {
        self.findings.iter().filter(|f| f.open_blocking()).collect()
    }

    /// The rounds recorded on the latest proposal.
    pub(crate) fn rounds_on_latest(&self) -> Vec<&Json> {
        self.rounds
            .iter()
            .filter(|r| r.get("proposal").and_then(Json::as_str) == Some(self.latest.as_str()))
            .collect()
    }
}

/// Which findings a section takes: every field given must hold, any of a list's values.
#[derive(Clone, Debug, Default)]
struct Selector {
    blocking: Option<bool>,
    open: Option<bool>,
    decided: Option<bool>,
    severity: Option<Vec<String>>,
    verdict: Option<Vec<String>>,
    category: Option<Vec<String>>,
    reviewer: Option<Vec<String>>,
}

const SELECTOR_KEYS: [&str; 7] = [
    "blocking", "open", "decided", "severity", "verdict", "category", "reviewer",
];

impl Selector {
    fn read(v: &Json, section: &str) -> Result<Selector> {
        let o = v.as_object().ok_or_else(|| {
            Error::new(format!(
                "[github.brief.sections.{section}] match is a list of tables, as [{{ severity = [\"high\"] }}]"
            ))
        })?;
        if let Some(bad) = o.keys().find(|k| !SELECTOR_KEYS.contains(&k.as_str())) {
            return Err(Error::new(format!(
                "[github.brief.sections.{section}] match has `{bad}`; a match takes {SELECTOR_KEYS:?}"
            )));
        }
        Ok(Selector {
            blocking: v.get("blocking").and_then(Json::as_bool),
            open: v.get("open").and_then(Json::as_bool),
            decided: v.get("decided").and_then(Json::as_bool),
            severity: list(v, "severity"),
            verdict: list(v, "verdict"),
            category: list(v, "category"),
            reviewer: list(v, "reviewer"),
        })
    }

    fn matches(&self, f: &Finding) -> bool {
        let any = |want: &Option<Vec<String>>, have: &str| {
            want.as_ref()
                .is_none_or(|w| w.iter().any(|x| x.eq_ignore_ascii_case(have)))
        };
        self.blocking.is_none_or(|b| b == f.blocking)
            && self.open.is_none_or(|o| o == !f.settled())
            && self.decided.is_none_or(|d| d == f.decided())
            && any(&self.severity, &f.severity)
            && any(&self.verdict, &f.verdict)
            && any(&self.category, &f.category)
            && any(&self.reviewer, &f.reviewer)
    }
}

#[derive(Clone, Debug)]
enum Kind {
    Findings(Vec<Selector>),
    Intent,
    Risk,
    Cost,
}

#[derive(Clone, Debug)]
struct Section {
    id: String,
    title: String,
    collapsed: bool,
    kind: Kind,
    /// What an empty section says; with none, an empty section isn't shown.
    empty: Option<String>,
}

/// The sections above the fold, by default.
const ABOVE: [&str; 5] = [
    "blocking",
    "questions",
    "look-hard",
    "worth-a-look",
    "unusual",
];
/// And collapsed below it.
const COLLAPSED: [&str; 8] = [
    "decided",
    "intent",
    "risk",
    "verified",
    "unverified",
    "low",
    "cost",
    "dropped",
];

fn sel(pairs: &[(&str, Json)]) -> Selector {
    let v = Json::Object(
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    );
    Selector::read(&v, "").unwrap_or_default()
}

/// A built-in section: its title, what it shows, and what it says when empty.
fn builtin(id: &str) -> Option<(&'static str, Kind, Option<&'static str>)> {
    let live = json!(["confirmed", "unverified"]);
    let above = |more: Vec<(&str, Json)>| {
        // What the author decided is folded for the human reviewer, not put above the fold again.
        let mut v = vec![
            ("open", json!(true)),
            ("blocking", json!(false)),
            ("decided", json!(false)),
        ];
        v.extend(more);
        sel(&v)
    };
    Some(match id {
        "blocking" => (
            "Blocking",
            Kind::Findings(vec![sel(&[
                ("blocking", json!(true)),
                ("open", json!(true)),
            ])]),
            Some("No blocking finding is open."),
        ),
        "questions" => (
            "Questions for you",
            Kind::Findings(vec![above(vec![
                ("category", json!(["question"])),
                ("verdict", live.clone()),
            ])]),
            None,
        ),
        "look-hard" => (
            "Look hard at",
            Kind::Findings(vec![
                above(vec![
                    ("category", json!(["look-hard"])),
                    ("verdict", live.clone()),
                ]),
                above(vec![
                    ("severity", json!(["high", "critical"])),
                    ("verdict", live.clone()),
                ]),
            ]),
            None,
        ),
        "worth-a-look" => (
            "Worth a look",
            Kind::Findings(vec![
                above(vec![
                    ("category", json!(["worth-a-look"])),
                    ("verdict", live.clone()),
                ]),
                above(vec![
                    ("severity", json!(["medium"])),
                    ("verdict", json!(["confirmed"])),
                ]),
            ]),
            None,
        ),
        "unusual" => (
            "Out of the ordinary",
            Kind::Findings(vec![above(vec![
                ("category", json!(["unusual"])),
                ("verdict", live.clone()),
            ])]),
            None,
        ),
        "decided" => (
            "Decided by the author",
            Kind::Findings(vec![sel(&[
                ("blocking", json!(false)),
                ("decided", json!(true)),
            ])]),
            None,
        ),
        "intent" => ("Intent and checks", Kind::Intent, None),
        "risk" => ("Risk map", Kind::Risk, None),
        "verified" => (
            "Verified findings",
            Kind::Findings(vec![sel(&[
                ("verdict", json!(["confirmed"])),
                ("severity", json!(["medium", "high", "critical"])),
            ])]),
            None,
        ),
        "unverified" => (
            "Not verified",
            Kind::Findings(vec![sel(&[
                ("verdict", json!(["unverified"])),
                ("severity", json!(["medium", "high", "critical"])),
            ])]),
            None,
        ),
        "low" => (
            "Low findings",
            Kind::Findings(vec![sel(&[
                ("severity", json!(["low"])),
                ("verdict", live),
            ])]),
            None,
        ),
        "cost" => ("Cost per round", Kind::Cost, None),
        "dropped" => (
            "Dropped findings",
            Kind::Findings(vec![sel(&[("verdict", json!(["refuted"]))])]),
            None,
        ),
        _ => return None,
    })
}

/// The sections, in order: `[github.brief] above` then `collapsed`, each from its built-in and its
/// `[github.brief.sections.<id>]` table (`title`, `match`, `empty`). An id that isn't built in is a
/// findings section and needs a `match`.
fn sections(p: &Plugin) -> Result<Vec<Section>> {
    let cfg = section(p, "brief");
    let named = |key: &str, default: &[&str]| {
        list(cfg, key).unwrap_or_else(|| default.iter().map(|s| s.to_string()).collect())
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (ids, collapsed) in [
        (named("above", &ABOVE), false),
        (named("collapsed", &COLLAPSED), true),
    ] {
        for id in ids {
            if !seen.insert(id.clone()) {
                return Err(Error::new(format!(
                    "[github.brief] names the section `{id}` twice"
                )));
            }
            let own = cfg
                .pointer(&format!("/sections/{id}"))
                .unwrap_or(&Json::Null);
            let base = builtin(&id);
            let kind = match own.get("match") {
                Some(m) => {
                    if matches!(base, Some((_, Kind::Intent | Kind::Risk | Kind::Cost, _))) {
                        return Err(Error::new(format!(
                            "[github.brief.sections.{id}] is built in and shows no findings: it takes no match"
                        )));
                    }
                    let all = m.as_array().cloned().unwrap_or_else(|| vec![m.clone()]);
                    Kind::Findings(
                        all.iter()
                            .map(|s| Selector::read(s, &id))
                            .collect::<Result<_>>()?,
                    )
                }
                None => match &base {
                    Some((_, k, _)) => k.clone(),
                    None => {
                        return Err(Error::new(format!(
                            "[github.brief] names a section `{id}` that isn't built in; give it a match in [github.brief.sections.{id}]"
                        )));
                    }
                },
            };
            out.push(Section {
                title: own
                    .get("title")
                    .and_then(Json::as_str)
                    .map(str::to_string)
                    .or_else(|| base.as_ref().map(|(t, _, _)| (*t).to_string()))
                    .unwrap_or_else(|| id.clone()),
                empty: own
                    .get("empty")
                    .and_then(Json::as_str)
                    .map(str::to_string)
                    .or_else(|| base.as_ref().and_then(|(_, _, e)| e.map(str::to_string))),
                id,
                collapsed,
                kind,
            });
        }
    }
    Ok(out)
}

/// Text safe inside a code span: no backticks or line breaks, at most 200 characters.
fn code(text: &str) -> String {
    text.chars()
        .filter(|c| *c != '`' && !c.is_control())
        .take(200)
        .collect()
}

fn location(f: &Finding) -> String {
    match (f.path.as_str(), f.lines.as_str()) {
        ("", _) => String::new(),
        (path, "") => format!(" `{}`", code(path)),
        (path, l) => format!(" `{}:{}`", code(path), code(l)),
    }
}

/// A site as code: `path` or `path:lines`.
pub(crate) fn site_text(path: &str, lines: &str) -> String {
    if lines.is_empty() {
        format!("`{}`", code(path))
    } else {
        format!("`{}:{}`", code(path), code(lines))
    }
}

/// A finding's other sites, as a sentence, or nothing.
pub(crate) fn also_at(f: &Finding) -> String {
    let others = f.other_sites();
    if others.is_empty() {
        return String::new();
    }
    format!(
        " Also at {}.",
        others
            .iter()
            .map(|(p, l)| site_text(p, l))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn item(f: &Finding, placed: &Placements) -> String {
    let mut head = format!(
        "**{}** {}, {}",
        code(&f.name),
        code(&f.severity),
        code(&f.verdict)
    );
    if f.blocking {
        head.push_str(&format!(", blocking ({})", code(&f.state)));
    }
    let mut tags = Vec::new();
    if !f.reviewer.is_empty() {
        tags.push(markdown_text(&f.reviewer));
    }
    if !f.category.is_empty() {
        tags.push(markdown_text(&f.category));
    }
    if f.found_where == "miss" {
        tags.push("missed by the first round".into());
    }
    if !f.breaks.is_empty() {
        tags.push(format!("breaks the rule decided in {}", code(&f.breaks)));
    }
    let tags = if tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", tags.join(", "))
    };
    let mut s = format!(
        "- {head}{tags}{}: {}{}",
        location(f),
        markdown_text(&f.summary),
        also_at(f)
    );
    if f.decided() {
        let word = match f.decision.as_str() {
            "fix" => "fix",
            "defer" => "defer",
            "wontfix" => "won't fix",
            other => other,
        };
        s.push_str(&format!(" **Author: {}**", markdown_text(word)));
        if !f.reason.is_empty() {
            s.push_str(&format!(": {}", markdown_text(&f.reason)));
        }
        if !f.rule.is_empty() {
            s.push_str(&format!(" Rule: {}", markdown_text(&f.rule)));
            if !f.applies_to.is_empty() {
                s.push_str(&format!(
                    " (applies to {})",
                    f.applies_to
                        .iter()
                        .map(|a| format!("`{}`", code(a)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    }
    if f.open_blocking() && !placed.has(&f.name) {
        s.push_str(" _(not on a line of this diff, so only here)_");
    }
    s
}

/// The hidden record of what a brief showed, so the next edit can say what changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) head: String,
    pub(crate) state: String,
    pub(crate) blocking: Vec<String>,
    pub(crate) above: Vec<String>,
}

impl Shown {
    fn line(&self, marks: &Marks) -> String {
        let v = json!({
            "head": self.head, "state": self.state, "blocking": self.blocking, "above": self.above,
        });
        format!("<!-- {}-state {v} -->", marks.brief)
    }

    fn read(body: &str, marks: &Marks) -> Option<Shown> {
        let open = format!("<!-- {}-state ", marks.brief);
        let at = body.find(&open)?;
        let rest = body.get(at + open.len()..)?;
        let v: Json = serde_json::from_str(rest.get(..rest.find(" -->")?)?).ok()?;
        let names = |k: &str| list(&v, k).unwrap_or_default();
        Some(Shown {
            head: text(&v, "head", ""),
            state: text(&v, "state", ""),
            blocking: names("blocking"),
            above: names("above"),
        })
    }
}

/// What changed between two briefs, by `[github.notes] on`: `blocking`, `above`, `state`, `head`.
pub(crate) fn changes(before: &Shown, now: &Shown, on: &[String]) -> Vec<String> {
    let minus = |a: &[String], b: &[String]| -> Vec<String> {
        a.iter().filter(|x| !b.contains(x)).cloned().collect()
    };
    let names = |v: &[String]| {
        v.iter()
            .map(|n| format!("`{}`", code(n)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut out = Vec::new();
    let on = |k: &str| on.iter().any(|x| x == k);
    if on("blocking") {
        let new = minus(&now.blocking, &before.blocking);
        if !new.is_empty() {
            out.push(format!("new blocking {}", names(&new)));
        }
        let gone = minus(&before.blocking, &now.blocking);
        if !gone.is_empty() {
            out.push(format!("no longer blocking {}", names(&gone)));
        }
    }
    if on("above") {
        let skip: Vec<String> = now
            .blocking
            .iter()
            .chain(&before.blocking)
            .cloned()
            .collect();
        let new = minus(&minus(&now.above, &before.above), &skip);
        if !new.is_empty() {
            out.push(format!("new for you {}", names(&new)));
        }
        let gone = minus(&minus(&before.above, &now.above), &skip);
        if !gone.is_empty() {
            out.push(format!("settled {}", names(&gone)));
        }
    }
    if on("state") && before.state != now.state {
        out.push(format!("now {}", now.state));
    }
    if on("head") && before.head != now.head {
        out.push(format!("new head `{}`", crate::short(&now.head)));
    }
    out
}

/// One row of the risk map.
#[derive(Default)]
struct Area {
    files: u64,
    additions: u64,
    deletions: u64,
    findings: BTreeMap<usize, u64>,
}

/// The area a path is in: the reviewers file's areas when it has them, else its first
/// `[github.brief] risk_depth` directories.
fn area_name(team: Option<&reviewers::Team>, path: &str, depth: u64) -> String {
    if let Some(name) = team.and_then(|t| t.area_of(path)) {
        return name;
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() <= 1 {
        return "(top level)".into();
    }
    let n = usize::try_from(depth.max(1))
        .unwrap_or(1)
        .min(parts.len().saturating_sub(1));
    format!("{}/", parts.get(..n).unwrap_or_default().join("/"))
}

fn risk(p: &Plugin, pr: &Pr, rec: &Record) -> Result<Vec<String>> {
    let team = reviewers::Team::load(p)?;
    let depth = number(section(p, "brief"), "risk_depth", 1);
    let mut areas: BTreeMap<String, Area> = BTreeMap::new();
    let files: Vec<(String, u64, u64)> = if pr.files.is_empty() {
        list(&rec.summary, "changed")
            .unwrap_or_default()
            .into_iter()
            .map(|f| (f, 0, 0))
            .collect()
    } else {
        pr.files
            .iter()
            .map(|f| (f.path.clone(), f.additions, f.deletions))
            .collect()
    };
    for (path, add, del) in &files {
        let a = areas
            .entry(area_name(team.as_ref(), path, depth))
            .or_default();
        a.files += 1;
        a.additions += add;
        a.deletions += del;
    }
    for f in rec
        .findings
        .iter()
        .filter(|f| f.verdict != "refuted" && !f.path.is_empty())
    {
        let a = areas
            .entry(area_name(team.as_ref(), &f.path, depth))
            .or_default();
        *a.findings.entry(rank(&f.severity)).or_default() += 1;
    }
    if areas.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows: Vec<(&String, &Area)> = areas.iter().collect();
    rows.sort_by_key(|(name, a)| {
        (
            std::cmp::Reverse(a.findings.keys().next_back().copied().map_or(0, |r| r + 1)),
            std::cmp::Reverse(a.additions + a.deletions),
            (*name).clone(),
        )
    });
    let mut out = vec![
        "| Area | Files | Lines | Findings |".to_string(),
        "| --- | --- | --- | --- |".to_string(),
    ];
    for (name, a) in rows.iter().take(30) {
        let found: Vec<String> = a
            .findings
            .iter()
            .rev()
            .map(|(r, n)| format!("{n} {}", SEVERITY.get(*r).unwrap_or(&"low")))
            .collect();
        out.push(format!(
            "| `{}` | {} | +{} −{} | {} |",
            code(name),
            a.files,
            a.additions,
            a.deletions,
            if found.is_empty() {
                "none".into()
            } else {
                found.join(", ")
            }
        ));
    }
    if rows.len() > 30 {
        out.push(format!("\n{} more areas.", rows.len() - 30));
    }
    Ok(out)
}

fn intent_lines(rec: &Record) -> Vec<String> {
    let mut out = vec![match &rec.intent {
        Some(i) => format!(
            "Intent `{}`, refined by `{}`: an agent's change under that member's grant, so their approval doesn't count.",
            code(&i.issue),
            code(&i.seat)
        ),
        None if rec.summary.get("share").is_some_and(|s| !s.is_null()) => {
            "Works under a member's grant, with no intent found.".to_string()
        }
        None => "No intent: a member's own change.".to_string(),
    }];
    let finding_names: BTreeSet<&str> = rec.findings.iter().map(|f| f.name.as_str()).collect();
    let obligations: Vec<&Json> = rec
        .summary
        .get("obligations")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter(|o| {
                    !finding_names.contains(o.get("name").and_then(Json::as_str).unwrap_or(""))
                })
                .collect()
        })
        .unwrap_or_default();
    if !obligations.is_empty() {
        out.push(String::new());
        out.push("| Check | State | What | Evidence |".into());
        out.push("| --- | --- | --- | --- |".into());
        for o in obligations {
            let g = |k: &str| o.get(k).and_then(Json::as_str).unwrap_or("");
            let ev: Vec<String> = o
                .get("evidence")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .map(|e| {
                            let g = |k: &str| e.get(k).and_then(Json::as_str).unwrap_or("");
                            format!(
                                "{} `{}` by `{}`{}",
                                code(g("result")),
                                code(g("kind")),
                                code(g("by")),
                                if e.get("current").and_then(Json::as_bool) == Some(true) {
                                    ""
                                } else {
                                    " (not current)"
                                }
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.push(format!(
                "| `{}` | {}{} | {} | {} |",
                code(g("name")),
                code(g("state")),
                if o.get("marked").and_then(Json::as_bool) == Some(true) {
                    " (marked)"
                } else {
                    ""
                },
                markdown_text(g("about")),
                if ev.is_empty() {
                    "none".into()
                } else {
                    ev.join("<br>")
                }
            ));
        }
    }
    let missing = list(&rec.summary, "missing").unwrap_or_default();
    if !missing.is_empty() {
        out.push(String::new());
        out.push("Missing:".into());
        out.extend(missing.iter().map(|m| format!("- {}", markdown_text(m))));
    }
    out
}

fn cost_lines(rec: &Record) -> Vec<String> {
    let rounds: Vec<&Json> = rec
        .rounds
        .iter()
        .filter(|r| {
            r.get("cost")
                .and_then(Json::as_str)
                .is_some_and(|c| !c.is_empty())
        })
        .collect();
    if rounds.is_empty() {
        return Vec::new();
    }
    let mut out = vec![
        "| Round on | Scope | Reviewers | Findings | Blocking | Cost |".to_string(),
        "| --- | --- | --- | --- | --- | --- |".to_string(),
    ];
    for r in rounds {
        let g = |k: &str| r.get(k).and_then(Json::as_str).unwrap_or("");
        out.push(format!(
            "| `{}` | {} | {} | {} | {} | {} |",
            short_id(g("proposal")),
            code(g("scope")),
            list(r, "reviewers")
                .unwrap_or_default()
                .iter()
                .map(|x| markdown_text(x))
                .collect::<Vec<_>>()
                .join(", "),
            r.get("findings").and_then(Json::as_u64).unwrap_or(0),
            r.get("blocking").and_then(Json::as_u64).unwrap_or(0),
            markdown_text(g("cost")),
        ));
    }
    out
}

const FOOTER: &str = "_Rendered from the ledger. Findings are cleared there, not here: an answer, a \
                      reproduction or a waiver is a signed event, and a GitHub review is not a signature._";

/// The brief's body, and what it shows above the fold.
pub(crate) fn render(
    p: &Plugin,
    marks: &Marks,
    pr: &Pr,
    rec: &Record,
    placed: &Placements,
) -> Result<(String, Shown)> {
    let cfg = section(p, "brief");
    let title = markdown_text(&text(cfg, "title", "Ratchet brief"));
    let footer = text(cfg, "footer", FOOTER);
    let mut shown = Shown {
        head: pr.head.clone(),
        state: rec.state().to_string(),
        ..Shown::default()
    };
    let mut out = vec![Marks::tag(&marks.brief)];
    if !rec.has_proposal() {
        out.push(format!("### {title}: no proposal"));
        out.push(String::new());
        out.push(format!(
            "No proposal for `{}` yet: its author runs `ratchet propose` and `ratchet sync`.",
            crate::short(&pr.head)
        ));
        out.push(String::new());
        out.push(footer);
        out.push(shown.line(marks));
        return Ok((out.join("\n"), shown));
    }
    let g = |k: &str| rec.summary.get(k).and_then(Json::as_str).unwrap_or("");
    let state = match g("state") {
        "landed" => "landed",
        "open" => "open, may land",
        _ => "closed",
    };
    out.push(format!("### {title}: {state} `{}`", code(g("short"))));
    out.push(String::new());
    let obligations = rec
        .summary
        .get("obligations")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let met = obligations
        .iter()
        .filter(|o| {
            matches!(
                o.get("state").and_then(Json::as_str),
                Some("met" | "waived")
            )
        })
        .count();
    let open = rec.open_blocking().len();
    out.push(format!(
        "Proposal `{}` by `{}` at `{}`: {open} blocking finding(s) open of {} finding(s); {met} of {} obligation(s) met or waived.",
        code(g("short")),
        code(g("author")),
        crate::short(&pr.head),
        rec.findings.len(),
        obligations.len()
    ));
    if let Some(line) = rec.waiting_line() {
        out.push(String::new());
        out.push(line);
    }
    let link = text(cfg, "link", "");
    if !link.is_empty() {
        let url = link
            .replace("{proposal}", g("id"))
            .replace("{short}", g("short"))
            .replace("{pr}", &pr.number.to_string());
        if url.starts_with("https://") || url.starts_with("http://") {
            out.push(String::new());
            out.push(format!(
                "[This line on the board]({})",
                url.replace(')', "%29")
            ));
        }
    }
    if !rec.pre_existing.is_empty() {
        out.push(String::new());
        out.push(format!(
            "Pre-existing: {} fail(s) on the base too, so no round was started for it.",
            rec.pre_existing
                .iter()
                .map(|c| format!("`{}`", code(c)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    // Each finding goes to the first section, in order, that takes it.
    let all = sections(p)?;
    let mut placed_in: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
    let mut rest: Vec<&Finding> = Vec::new();
    for f in &rec.findings {
        let home = all.iter().find(|s| match &s.kind {
            Kind::Findings(m) => m.iter().any(|x| x.matches(f)),
            _ => false,
        });
        match home {
            Some(s) => placed_in.entry(s.id.clone()).or_default().push(f),
            None => rest.push(f),
        }
    }
    for s in &all {
        if !s.collapsed
            && let Some(fs) = placed_in.get(&s.id)
        {
            shown.above.extend(fs.iter().map(|f| f.name.clone()));
        }
    }
    shown.blocking = rec.open_blocking().iter().map(|f| f.name.clone()).collect();
    shown.above.sort();
    shown.blocking.sort();
    let mut blocks: Vec<(bool, String, usize, Vec<String>)> = Vec::new();
    for s in &all {
        let (n, lines) = match &s.kind {
            Kind::Findings(_) => {
                let mut fs = placed_in.get(&s.id).cloned().unwrap_or_default();
                fs.sort_by_key(|f| (std::cmp::Reverse(rank(&f.severity)), f.name.clone()));
                (
                    fs.len(),
                    fs.iter().map(|f| item(f, placed)).collect::<Vec<_>>(),
                )
            }
            Kind::Intent => (0, intent_lines(rec)),
            Kind::Risk => (0, risk(p, pr, rec)?),
            Kind::Cost => (0, cost_lines(rec)),
        };
        let lines = match (lines.is_empty(), &s.empty) {
            (false, _) => lines,
            (true, Some(e)) => vec![markdown_text(e)],
            (true, None) => continue,
        };
        blocks.push((s.collapsed, markdown_text(&s.title), n, lines));
    }
    if !rest.is_empty() {
        blocks.push((
            true,
            "Other findings".into(),
            rest.len(),
            rest.iter().map(|f| item(f, placed)).collect(),
        ));
    }
    for (collapsed, title, n, lines) in blocks {
        let count = if n > 0 {
            format!(" ({n})")
        } else {
            String::new()
        };
        out.push(String::new());
        if collapsed {
            out.push(format!("<details><summary><b>{title}</b>{count}</summary>"));
            out.push(String::new());
            out.extend(lines);
            out.push(String::new());
            out.push("</details>".into());
        } else {
            out.push(format!("#### {title}{count}"));
            out.push(String::new());
            out.extend(lines);
        }
    }
    out.push(String::new());
    out.push(footer);
    out.push(shown.line(marks));
    Ok((out.join("\n"), shown))
}

fn body_of(c: &Json) -> &str {
    c.get("body").and_then(Json::as_str).unwrap_or("")
}

/// `brief --pr N`: post the brief, or edit it in place; after a meaningful edit, a short note.
pub(crate) fn run(
    p: &mut Plugin,
    w: &mut Writer<'_>,
    pr: &Pr,
    rec: &Record,
    marks: &Marks,
    placed: &Placements,
) -> Result<Json> {
    let (body, shown) = render(p, marks, pr, rec, placed)?;
    let n = pr.number;
    if text(section(p, "brief"), "where", "comment") == "check" {
        return as_check(p, w, pr, rec, &body);
    }
    let comments = pages(w.gh, &format!("/issues/{n}/comments"))?;
    let mine = comments
        .iter()
        .find(|c| Marks::starts(body_of(c), &marks.brief));
    // What the author said, folded into the brief (`[github.reply] top = "brief"`), is kept.
    let body = match mine.and_then(|c| author_block(body_of(c), marks)) {
        Some(block) => format!("{body}\n{block}"),
        None => body,
    };
    let (did, id, before) = match mine {
        Some(c) if body_of(c) == body => ("unchanged", c.get("id").and_then(Json::as_u64), None),
        Some(c) => {
            let id = c
                .get("id")
                .and_then(Json::as_u64)
                .ok_or_else(|| Error::new("a comment without an id"))?;
            w.rest(
                p,
                "PATCH",
                &format!("/issues/comments/{id}"),
                Some(json!({ "body": body })),
                &format!("edit the brief on #{n}"),
            )?;
            ("updated", Some(id), Some(Shown::read(body_of(c), marks)))
        }
        None => {
            let made = w.rest(
                p,
                "POST",
                &format!("/issues/{n}/comments"),
                Some(json!({ "body": body })),
                &format!("post the brief on #{n}"),
            )?;
            (
                "posted",
                made.and_then(|m| m.get("id").and_then(Json::as_u64)),
                None,
            )
        }
    };
    p.say(format!("#{n}: brief {did}"))?;
    let mut note = Json::Null;
    if let Some(before) = before {
        let cfg = section(p, "notes");
        let on = list(cfg, "on").unwrap_or_else(|| {
            ["blocking", "above", "state"]
                .iter()
                .map(|s| s.to_string())
                .collect()
        });
        let what = match before {
            Some(b) => changes(&b, &shown, &on),
            None => vec!["the brief was rewritten".to_string()],
        };
        if flag(cfg, "enabled", true) && !what.is_empty() {
            note = post_note(p, w, pr, marks, &comments, id, &what)?;
        }
    }
    Ok(json!({ "comment": did, "note": note, "blocking": shown.blocking, "above": shown.above }))
}

const MINIMIZED: &str =
    "query($ids: [ID!]!) { nodes(ids: $ids) { ... on IssueComment { id isMinimized } } }";
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: { subjectId: $id, classifier: OUTDATED }) { minimizedComment { isMinimized } } }";

/// The author's block in a brief: their top-level replies, folded in.
pub(crate) fn author_block(body: &str, marks: &Marks) -> Option<String> {
    let (open, close) = author_marks(marks);
    let at = body.find(&open)?;
    let end = body.get(at..)?.find(&close)? + at + close.len();
    body.get(at..end).map(str::to_string)
}

/// The markers around the author's block.
pub(crate) fn author_marks(marks: &Marks) -> (String, String) {
    (
        Marks::tag(&format!("{}:author", marks.brief)),
        Marks::tag(&format!("/{}:author", marks.brief)),
    )
}

/// A brief with the author's block set to `said`, replacing the one before.
pub(crate) fn with_author(body: &str, marks: &Marks, said: &str) -> String {
    let (open, close) = author_marks(marks);
    let block = format!(
        "{open}\n<details open><summary><b>From the author</b></summary>\n\n{said}\n\n</details>\n{close}"
    );
    match author_block(body, marks) {
        Some(old) => body.replacen(&old, &block, 1),
        None => format!("{body}\n{block}"),
    }
}

/// `[github.brief] where = "check"`: the brief as the summary of a check run on the head, and no
/// comment. Its conclusion is `neutral`: what decides is the ledger, which `ratchet/brief`'s status says.
fn as_check(p: &mut Plugin, w: &mut Writer<'_>, pr: &Pr, rec: &Record, body: &str) -> Result<Json> {
    let name = text(section(p, "brief"), "check_name", "Ratchet brief");
    let title = if rec.open_blocking().is_empty() {
        "No blocking finding open".to_string()
    } else {
        format!("{} blocking finding(s) open", rec.open_blocking().len())
    };
    let summary: String = body.chars().take(60_000).collect();
    w.rest(
        p,
        "POST",
        "/check-runs",
        Some(json!({
            "name": name, "head_sha": pr.head, "status": "completed", "conclusion": "neutral",
            "output": { "title": title, "summary": summary },
        })),
        &format!("post the brief as the check run `{name}` on #{}", pr.number),
    )?;
    p.say(format!("#{}: brief posted as a check run", pr.number))?;
    Ok(json!({ "comment": "check" }))
}

/// A short note that the brief changed, since GitHub notifies nobody of an edit; then every earlier
/// note minimized as outdated, unless `[github.notes] minimize = false`. With `[github.notes] per =
/// "head"`, a head gets one note at most: a later change on the same head edits it.
fn post_note(
    p: &mut Plugin,
    w: &mut Writer<'_>,
    pr: &Pr,
    marks: &Marks,
    comments: &[Json],
    brief: Option<u64>,
    what: &[String],
) -> Result<Json> {
    let minimize = flag(section(p, "notes"), "minimize", true);
    let title = markdown_text(&text(section(p, "brief"), "title", "Ratchet brief"));
    let link = brief
        .map(|id| format!(" [Read the brief](#issuecomment-{id})."))
        .unwrap_or_default();
    let body = format!(
        "{}\n**{title} updated** for `{}`: {}.{link}",
        Marks::tag(&marks.note),
        crate::short(&pr.head),
        what.join("; ")
    );
    let n = pr.number;
    if text(section(p, "notes"), "per", "edit") == "head" {
        let head_tag = format!("for `{}`", crate::short(&pr.head));
        if let Some(id) = comments
            .iter()
            .find(|c| Marks::starts(body_of(c), &marks.note) && body_of(c).contains(&head_tag))
            .and_then(|c| c.get("id").and_then(Json::as_u64))
        {
            w.rest(
                p,
                "PATCH",
                &format!("/issues/comments/{id}"),
                Some(json!({ "body": body })),
                &format!("edit this head's update note on #{n}"),
            )?;
            p.say(format!("#{n}: update note edited: {}", what.join("; ")))?;
            return Ok(json!({ "body": body, "minimized": [], "edited": true }));
        }
    }
    w.rest(
        p,
        "POST",
        &format!("/issues/{n}/comments"),
        Some(json!({ "body": body })),
        &format!("post an update note on #{n}"),
    )?;
    let older: Vec<String> = comments
        .iter()
        .filter(|c| Marks::starts(body_of(c), &marks.note))
        .filter_map(|c| c.get("node_id").and_then(Json::as_str).map(str::to_string))
        .collect();
    let mut minimized = Vec::new();
    if minimize && !older.is_empty() {
        let state = graphql(w.gh, MINIMIZED, json!({ "ids": older }))?;
        let done: BTreeSet<&str> = state
            .get("nodes")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter(|x| x.get("isMinimized").and_then(Json::as_bool) == Some(true))
                    .filter_map(|x| x.get("id").and_then(Json::as_str))
                    .collect()
            })
            .unwrap_or_default();
        for id in older.iter().filter(|id| !done.contains(id.as_str())) {
            w.mutate(
                p,
                MINIMIZE,
                json!({ "id": id }),
                &format!("minimize an earlier note on #{n} as outdated"),
            )?;
            minimized.push(id.clone());
        }
    }
    p.say(format!("#{n}: update note: {}", what.join("; ")))?;
    Ok(json!({ "body": body, "minimized": minimized }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    fn f(name: &str, severity: &str, verdict: &str, blocking: bool, state: &str) -> Finding {
        Finding {
            name: name.into(),
            severity: severity.into(),
            verdict: verdict.into(),
            blocking,
            state: state.into(),
            summary: format!("{name} summary"),
            ..Finding::default()
        }
    }

    fn home(f: &Finding) -> String {
        let all: Vec<Section> = ABOVE
            .iter()
            .chain(COLLAPSED.iter())
            .map(|id| {
                let (t, k, e) = builtin(id).unwrap();
                Section {
                    id: id.to_string(),
                    title: t.into(),
                    collapsed: false,
                    kind: k,
                    empty: e.map(str::to_string),
                }
            })
            .collect();
        all.iter()
            .find(|s| match &s.kind {
                Kind::Findings(m) => m.iter().any(|x| x.matches(f)),
                _ => false,
            })
            .map(|s| s.id.clone())
            .unwrap_or_default()
    }

    #[test]
    fn each_finding_has_one_home_by_default() {
        assert_eq!(
            home(&f("F1", "high", "confirmed", true, "unmet")),
            "blocking"
        );
        assert_eq!(home(&f("F2", "high", "confirmed", true, "met")), "verified");
        assert_eq!(
            home(&f("F3", "high", "unverified", false, "not blocking")),
            "look-hard"
        );
        assert_eq!(
            home(&f("F4", "medium", "confirmed", false, "not blocking")),
            "worth-a-look"
        );
        assert_eq!(
            home(&f("F5", "medium", "unverified", false, "not blocking")),
            "unverified"
        );
        assert_eq!(
            home(&f("F6", "low", "confirmed", false, "not blocking")),
            "low"
        );
        assert_eq!(
            home(&f("F7", "critical", "refuted", false, "not blocking")),
            "dropped"
        );
        let mut q = f("F8", "low", "unverified", false, "not blocking");
        q.category = "question".into();
        assert_eq!(home(&q), "questions");
        q.category = "unusual".into();
        assert_eq!(home(&q), "unusual");
    }

    #[test]
    fn what_the_author_decided_is_folded_with_its_decision() {
        let mut d = f("F9", "high", "unverified", false, "not blocking");
        assert_eq!(home(&d), "look-hard");
        d.decision = "wontfix".into();
        d.reason = "the old path is gone next release".into();
        assert_eq!(home(&d), "decided", "decided, it leaves the fold");
        let text = item(&d, &Placements::default());
        assert!(
            text.contains("**Author: won't fix**: the old path is gone next release"),
            "{text}"
        );
        // A blocking finding is the ledger's to settle, decided or not.
        let mut b = f("F8", "high", "confirmed", true, "unmet");
        b.decision = "defer".into();
        assert_eq!(home(&b), "blocking");
        let mut miss = f("F7", "medium", "confirmed", false, "not blocking");
        miss.found_where = "miss".into();
        assert!(item(&miss, &Placements::default()).contains("missed by the first round"));
    }

    #[test]
    fn notes_say_what_changed() {
        let a = Shown {
            head: "aaaa".into(),
            state: "closed".into(),
            blocking: vec!["F1".into(), "F2".into()],
            above: vec!["F1".into(), "F2".into(), "F9".into()],
        };
        let b = Shown {
            head: "bbbb".into(),
            state: "open".into(),
            blocking: vec!["F2".into(), "F3".into()],
            above: vec!["F2".into(), "F3".into(), "F7".into()],
        };
        let all: Vec<String> = ["blocking", "above", "state", "head"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            changes(&a, &b, &all),
            vec![
                "new blocking `F3`",
                "no longer blocking `F1`",
                "new for you `F7`",
                "settled `F9`",
                "now open",
                "new head `bbbb`"
            ]
        );
        assert!(changes(&a, &a, &all).is_empty());
        assert_eq!(changes(&a, &b, &["state".to_string()]), vec!["now open"]);
    }

    #[test]
    fn areas_by_directory() {
        assert_eq!(area_name(None, "src/api/x.rs", 1), "src/");
        assert_eq!(area_name(None, "src/api/x.rs", 2), "src/api/");
        assert_eq!(area_name(None, "src/api/x.rs", 9), "src/api/");
        assert_eq!(area_name(None, "README.md", 1), "(top level)");
    }
}
