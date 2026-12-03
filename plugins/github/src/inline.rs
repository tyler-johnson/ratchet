//! One `COMMENT` review with an inline comment for each open blocking finding that has a line on the
//! diff, on its right side. A finding commented on before is edited, never posted again; one without
//! a line on this diff stays in the brief. The head is read again right before the review is posted,
//! and nothing goes to a head that moved. The bot never approves or requests changes: a GitHub review
//! is not a signature, and the event is always `COMMENT`.

use crate::brief::{Finding, Record};
use crate::markdown_text;
use crate::surface::{File, Marks, Pr, Writer, cap, number, pages, section, text};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// The only review event this posts.
const EVENT: &str = "COMMENT";

/// Where a finding's comment goes: the right side of the diff, one line or a range in one hunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) path: String,
    pub(crate) line: u64,
    pub(crate) start: Option<u64>,
}

/// The places of the open blocking findings that have one on this diff.
#[derive(Clone, Debug, Default)]
pub(crate) struct Placements {
    by: BTreeMap<String, Place>,
}

impl Placements {
    pub(crate) fn has(&self, name: &str) -> bool {
        self.by.contains_key(name)
    }

    fn get(&self, name: &str) -> Option<&Place> {
        self.by.get(name)
    }
}

/// A finding's `lines` as a span: `12`, `12-18`, `L12-L18`, `12:18`; the first and last numbers.
pub(crate) fn span(lines: &str) -> Option<(u64, u64)> {
    let numbers: Vec<u64> = lines
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .filter(|n| *n > 0)
        .collect();
    let (a, b) = (*numbers.first()?, *numbers.last()?);
    Some((a.min(b), a.max(b)))
}

/// The lines a patch shows on its right side, each with the hunk it is in.
pub(crate) fn right_lines(patch: &str) -> Vec<(usize, u64)> {
    let mut out = Vec::new();
    let (mut hunk, mut at, mut inside) = (0usize, 0u64, false);
    for l in patch.lines() {
        if let Some(rest) = l.strip_prefix("@@") {
            // `@@ -a,b +c,d @@`: the right side starts at c.
            at = rest
                .split_whitespace()
                .find_map(|w| w.strip_prefix('+'))
                .and_then(|w| w.split(',').next())
                .and_then(|w| w.parse().ok())
                .unwrap_or(0);
            hunk += 1;
            inside = at > 0;
            continue;
        }
        if !inside {
            continue;
        }
        match l.chars().next() {
            Some('-' | '\\') => {}
            _ => {
                out.push((hunk, at));
                at += 1;
            }
        }
    }
    out
}

/// Where a finding's comment can go on this diff, if anywhere: at its own path and lines, else at the
/// first of its `sites` the diff shows; there, its whole span when that is in one hunk, else its last
/// line, its first, or the first of its lines the diff shows. The comment names its other sites.
pub(crate) fn place(f: &Finding, files: &[File]) -> Option<Place> {
    // Its own path and lines, else the first of its other sites the diff shows.
    std::iter::once((f.path.as_str(), f.lines.as_str()))
        .chain(f.sites.iter().map(|(p, l)| (p.as_str(), l.as_str())))
        .filter(|(path, _)| !path.is_empty())
        .find_map(|(path, lines)| place_at(path, lines, files))
}

/// Where a comment on `path` at `lines` can go on this diff, if anywhere.
fn place_at(path: &str, lines: &str, files: &[File]) -> Option<Place> {
    let file = files.iter().find(|x| x.path == path)?;
    let right = right_lines(file.patch.as_deref()?);
    let (a, b) = span(lines)?;
    let hunk = |n: u64| right.iter().find(|(_, l)| *l == n).map(|(h, _)| *h);
    let at = |line: u64, start: Option<u64>| Place {
        path: path.to_string(),
        line,
        start,
    };
    match (hunk(a), hunk(b)) {
        (Some(ha), Some(hb)) if ha == hb && a < b => Some(at(b, Some(a))),
        (_, Some(_)) => Some(at(b, None)),
        (Some(_), None) => Some(at(a, None)),
        _ => right
            .iter()
            .find(|(_, l)| (a..=b).contains(l))
            .map(|(_, l)| at(*l, None)),
    }
}

pub(crate) fn placements(rec: &Record, files: &[File]) -> Placements {
    Placements {
        by: rec
            .open_blocking()
            .into_iter()
            .filter_map(|f| place(f, files).map(|pl| (f.name.clone(), pl)))
            .collect(),
    }
}

const FOOTER: &str = "Cleared in the ledger, not by resolving this thread: a member other than the author \
                      answers it (`ratchet evidence record --obligation {name} --result pass`){repro}, or a \
                      member waives it.";

/// A finding's inline comment: its marker, then at most `[github.inline] max_chars` visible
/// characters.
fn comment_body(p: &Plugin, marks: &Marks, f: &Finding) -> String {
    let cfg = section(p, "inline");
    let max = usize::try_from(number(cfg, "max_chars", 600)).unwrap_or(600);
    let repro = if f.clears.iter().any(|k| k == "repro") {
        ", CI shows its reproduction passes"
    } else {
        ""
    };
    let footer = text(cfg, "footer", FOOTER)
        .replace("{name}", &f.name)
        .replace("{repro}", repro);
    let mut tags = Vec::new();
    if !f.reviewer.is_empty() {
        tags.push(markdown_text(&f.reviewer));
    }
    if !f.category.is_empty() {
        tags.push(markdown_text(&f.category));
    }
    let tags = if tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", tags.join(", "))
    };
    let visible = format!(
        "**{}**: {}, {}, blocking{tags}\n\n{}{}\n\n{footer}",
        markdown_text(&f.name),
        markdown_text(&f.severity),
        markdown_text(&f.verdict),
        markdown_text(&f.summary),
        crate::brief::also_at(f)
    );
    format!(
        "{}\n{}",
        marks.keyed("finding", &f.name),
        cap(&visible, max.max(1))
    )
}

/// `inline --pr N`: edit what changed, and post the rest as one `COMMENT` review on the head the brief
/// was rendered for, if it is still the head.
pub(crate) fn run(
    p: &mut Plugin,
    w: &mut Writer<'_>,
    pr: &Pr,
    rec: &Record,
    marks: &Marks,
    placed: &Placements,
) -> Result<Json> {
    let n = pr.number;
    let open = rec.open_blocking();
    if open.is_empty() {
        p.say(format!("#{n}: no open blocking finding to comment on"))?;
        return Ok(json!({ "posted": 0, "edited": 0 }));
    }
    let mut before: BTreeMap<String, (u64, String)> = BTreeMap::new();
    for c in pages(w.gh, &format!("/pulls/{n}/comments"))? {
        let body = c.get("body").and_then(Json::as_str).unwrap_or("");
        if let (Some(key), Some(id)) = (
            marks.key_in(body, "finding"),
            c.get("id").and_then(Json::as_u64),
        ) {
            before
                .entry(key.to_string())
                .or_insert((id, body.to_string()));
        }
    }
    let (mut new, mut edited, mut only_brief) = (Vec::new(), Vec::new(), Vec::new());
    for f in open {
        let body = comment_body(p, marks, f);
        match (before.get(&f.name), placed.get(&f.name)) {
            (Some((_, old)), _) if *old == body => {}
            (Some((id, _)), _) => {
                w.rest(
                    p,
                    "PATCH",
                    &format!("/pulls/comments/{id}"),
                    Some(json!({ "body": body })),
                    &format!("edit the inline comment on {} in #{n}", f.name),
                )?;
                edited.push(f.name.clone());
            }
            (None, Some(pl)) => {
                let mut c =
                    json!({ "path": pl.path, "line": pl.line, "side": "RIGHT", "body": body });
                if let (Some(start), Some(o)) = (pl.start, c.as_object_mut()) {
                    o.insert("start_line".into(), json!(start));
                    o.insert("start_side".into(), json!("RIGHT"));
                }
                new.push((f.name.clone(), c));
            }
            (None, None) => only_brief.push(f.name.clone()),
        }
    }
    if !only_brief.is_empty() {
        p.say(format!(
            "#{n}: {} not on a line of this diff, so only in the brief",
            only_brief.join(", ")
        ))?;
    }
    if new.is_empty() {
        p.say(format!(
            "#{n}: inline comments up to date ({} edited)",
            edited.len()
        ))?;
        return Ok(json!({ "posted": 0, "edited": edited, "only_brief": only_brief }));
    }
    // Read the head again: a review on a head that moved would land on the wrong lines.
    let now = Pr::head_now(w.gh, n)?;
    if now != pr.head {
        p.say(format!(
            "#{n}: the head moved from {} to {} since this was rendered: no review posted; run it again",
            crate::short(&pr.head),
            crate::short(&now)
        ))?;
        return Ok(
            json!({ "posted": 0, "stale": true, "edited": edited, "only_brief": only_brief }),
        );
    }
    let names: Vec<String> = new.iter().map(|(name, _)| name.clone()).collect();
    let summary = text(
        section(p, "inline"),
        "body",
        "{count} blocking finding(s) from the ledger, inline. The brief has everything else.",
    )
    .replace("{count}", &names.len().to_string());
    let review = json!({
        "commit_id": pr.head,
        "event": EVENT,
        "body": format!("{}\n{}", marks.keyed("review", &pr.head), summary),
        "comments": new.into_iter().map(|(_, c)| c).collect::<Vec<_>>(),
    });
    w.rest(
        p,
        "POST",
        &format!("/pulls/{n}/reviews"),
        Some(review),
        &format!("post a COMMENT review on #{n} with {}", names.join(", ")),
    )?;
    p.say(format!(
        "#{n}: a COMMENT review with {} inline",
        names.join(", ")
    ))?;
    Ok(json!({ "posted": names, "edited": edited, "only_brief": only_brief }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    const PATCH: &str =
        "@@ -1,3 +1,4 @@\n one\n+two\n three\n-four\n+five\n@@ -20,2 +21,3 @@\n x\n+y\n z";

    fn finding(path: &str, lines: &str) -> Finding {
        Finding {
            name: "F1".into(),
            path: path.into(),
            lines: lines.into(),
            blocking: true,
            state: "unmet".into(),
            ..Finding::default()
        }
    }

    #[test]
    fn spans_and_right_lines() {
        assert_eq!(span("12"), Some((12, 12)));
        assert_eq!(span("L12-L18"), Some((12, 18)));
        assert_eq!(span("18:12"), Some((12, 18)));
        assert_eq!(span(""), None);
        assert_eq!(
            right_lines(PATCH),
            vec![(1, 1), (1, 2), (1, 3), (1, 4), (2, 21), (2, 22), (2, 23)]
        );
    }

    #[test]
    fn places_on_the_right_side() {
        let files = vec![File {
            path: "src/a.rs".into(),
            patch: Some(PATCH.into()),
            ..File::default()
        }];
        let at = |lines: &str| place(&finding("src/a.rs", lines), &files);
        assert_eq!(
            at("2-4"),
            Some(Place {
                path: "src/a.rs".into(),
                line: 4,
                start: Some(2)
            })
        );
        // Across hunks: the last line alone.
        assert_eq!(
            at("3-22").unwrap(),
            Place {
                path: "src/a.rs".into(),
                line: 22,
                start: None
            }
        );
        // Ends outside the diff: the first line.
        assert_eq!(at("4-9").unwrap().line, 4);
        // Neither end shown, a line between is.
        assert_eq!(at("20-24").unwrap().line, 21);
        assert_eq!(at("10-12"), None);
        assert_eq!(place(&finding("src/b.rs", "2"), &files), None);
        assert_eq!(place(&finding("src/a.rs", ""), &files), None);
    }
}
