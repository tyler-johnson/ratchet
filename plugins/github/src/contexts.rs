//! Commit status contexts beside `ratchet`, each named in `[[github.contexts]]` and read from one
//! part of the ledger: `brief` (blocking findings), `round` (a round on this proposal), `reviewer` (one
//! reviewer's pass, as a second model's), or `decision` (the kernel's, as `ratchet`). A context
//! already showing the same state and description is left alone.

use crate::brief::Record;
use crate::surface::{Pr, Writer, cap, list, text};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};

const SOURCES: [&str; 4] = ["brief", "round", "reviewer", "decision"];

struct Context {
    name: String,
    source: String,
    reviewer: String,
}

fn contexts(p: &Plugin) -> Result<Vec<Context>> {
    let given = p.config().get("contexts").and_then(Json::as_array).cloned();
    let all =
        given.unwrap_or_else(|| vec![json!({ "context": "ratchet/brief", "source": "brief" })]);
    let mut out = Vec::new();
    for c in all {
        let name = text(&c, "context", "");
        let source = text(&c, "source", "");
        if name.is_empty() || name.chars().count() > 100 {
            return Err(Error::new(
                "each [[github.contexts]] needs a `context` name of at most 100 characters",
            ));
        }
        if !SOURCES.contains(&source.as_str()) {
            return Err(Error::new(format!(
                "the context `{name}` has the source `{source}`; a source is one of {SOURCES:?}"
            )));
        }
        let reviewer = text(&c, "reviewer", "");
        if source == "reviewer" && reviewer.is_empty() {
            return Err(Error::new(format!(
                "the context `{name}` reads a reviewer's pass: name it with `reviewer`"
            )));
        }
        out.push(Context {
            name,
            source,
            reviewer,
        });
    }
    Ok(out)
}

fn names(fs: &[&crate::brief::Finding]) -> String {
    fs.iter()
        .map(|f| f.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What one context shows: `(state, description)`.
fn verdict(c: &Context, rec: &Record) -> (&'static str, String) {
    if !rec.has_proposal() {
        return ("pending", "no proposal for this head yet".into());
    }
    let open = rec.open_blocking();
    let latest = rec.rounds_on_latest();
    match c.source.as_str() {
        "brief" if !open.is_empty() => (
            "failure",
            format!("{} blocking finding(s) open: {}", open.len(), names(&open)),
        ),
        "brief" if rec.rounds.is_empty() => ("pending", "no review round yet".into()),
        "brief" => (
            "success",
            format!(
                "no blocking finding open; {} finding(s) in all",
                rec.findings.len()
            ),
        ),
        "round" => match latest.last() {
            Some(r) => (
                "success",
                format!(
                    "round: {}, {} finding(s), {} blocking",
                    r.get("scope").and_then(Json::as_str).unwrap_or("?"),
                    r.get("findings").and_then(Json::as_u64).unwrap_or(0),
                    r.get("blocking").and_then(Json::as_u64).unwrap_or(0)
                ),
            ),
            None => ("pending", "no round on this proposal yet".into()),
        },
        "reviewer" => {
            let theirs: Vec<&crate::brief::Finding> = open
                .iter()
                .copied()
                .filter(|f| f.reviewer.eq_ignore_ascii_case(&c.reviewer))
                .collect();
            let looked = latest.iter().any(|r| {
                list(r, "reviewers")
                    .unwrap_or_default()
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(&c.reviewer))
            });
            match (theirs.is_empty(), looked) {
                (false, _) => (
                    "failure",
                    format!(
                        "{}: {} blocking open: {}",
                        c.reviewer,
                        theirs.len(),
                        names(&theirs)
                    ),
                ),
                (true, true) => ("success", format!("{}: nothing blocking", c.reviewer)),
                (true, false) => (
                    "pending",
                    format!("{} hasn't reviewed this proposal", c.reviewer),
                ),
            }
        }
        _ => {
            let s = &rec.summary;
            let state = match s.get("state").and_then(Json::as_str) {
                Some("open" | "landed") => "success",
                _ if s.get("blocked").and_then(Json::as_bool) == Some(true) => "failure",
                _ => "pending",
            };
            (state, crate::headline(s))
        }
    }
}

/// `contexts --pr N`: each configured context on the head.
pub(crate) fn run(p: &mut Plugin, w: &mut Writer<'_>, pr: &Pr, rec: &Record) -> Result<Json> {
    let all = contexts(p)?;
    let sha = &pr.head;
    let now = w.gh.call("GET", &format!("/commits/{sha}/status"), None)?;
    let shown: Vec<(String, String, String)> = now
        .get("statuses")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .map(|s| {
                    let g = |k: &str| s.get(k).and_then(Json::as_str).unwrap_or("").to_string();
                    (g("context"), g("state"), g("description"))
                })
                .collect()
        })
        .unwrap_or_default();
    let url = crate::run_url(p);
    let mut out = Vec::new();
    for c in &all {
        let (state, description) = verdict(c, rec);
        let description = cap(&description, 140);
        let same = shown
            .iter()
            .any(|(n, s, d)| *n == c.name && s == state && *d == description);
        if !same {
            let mut body = json!({ "state": state, "description": description, "context": c.name });
            if let (Some(u), Some(o)) = (&url, body.as_object_mut()) {
                o.insert("target_url".into(), json!(u));
            }
            w.rest(
                p,
                "POST",
                &format!("/statuses/{sha}"),
                Some(body),
                &format!("set {} to {state} on {}", c.name, crate::short(sha)),
            )?;
        }
        p.say(format!(
            "#{}: {}: {state}: {description}{}",
            pr.number,
            c.name,
            if same { " (unchanged)" } else { "" }
        ))?;
        out.push(json!({ "context": c.name, "state": state, "description": description, "changed": !same }));
    }
    Ok(Json::Array(out))
}
