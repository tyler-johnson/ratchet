//! Labels by state: each `[[github.labels]]` names a label and the conditions under which a pull
//! request carries it, so Ratchet adds it when they hold and removes it when they don't. It never
//! touches a label it wasn't given. `labels --check|--create` checks the repository has them.

use crate::brief::Record;
use crate::surface::{Pr, Writer, list, pages, url_part};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

/// What a label's `when` may name, each optionally negated with `!`.
const CONDITIONS: [&str; 11] = [
    "proposal", "agent", "human", "intent", "blocking", "blocked", "open", "closed", "landed",
    "reviewed", "findings",
];

struct Rule {
    name: String,
    when: Vec<(bool, String)>,
    color: String,
    description: String,
}

fn rules(p: &Plugin) -> Result<Vec<Rule>> {
    let mut out = Vec::new();
    for r in p
        .config()
        .get("labels")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let name = r
            .get("name")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|n| !n.is_empty() && n.chars().count() <= 50)
            .ok_or_else(|| {
                Error::new("each [[github.labels]] needs a `name` of at most 50 characters")
            })?
            .to_string();
        let mut when = Vec::new();
        for c in list(&r, "when").unwrap_or_default() {
            let (neg, c) = match c.strip_prefix('!') {
                Some(rest) => (true, rest.to_string()),
                None => (false, c),
            };
            if !CONDITIONS.contains(&c.as_str()) {
                return Err(Error::new(format!(
                    "the label `{name}` is `when` `{c}`, which isn't one of {CONDITIONS:?}"
                )));
            }
            when.push((neg, c));
        }
        if when.is_empty() {
            return Err(Error::new(format!(
                "the label `{name}` needs a `when`, as [\"agent\"] or [\"human\", \"!intent\"]"
            )));
        }
        let color = r
            .get("color")
            .and_then(Json::as_str)
            .unwrap_or("ededed")
            .trim_start_matches('#')
            .to_string();
        if color.len() != 6 || !color.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::new(format!(
                "the label `{name}` has the color `{color}`; a color is six hex digits"
            )));
        }
        out.push(Rule {
            name,
            when,
            color,
            description: r
                .get("description")
                .and_then(Json::as_str)
                .unwrap_or("")
                .chars()
                .take(100)
                .collect(),
        });
    }
    Ok(out)
}

fn holds(cond: &str, rec: &Record) -> bool {
    let shared = rec.summary.get("share").is_some_and(|s| !s.is_null());
    match cond {
        "proposal" => rec.has_proposal(),
        "agent" => rec.has_proposal() && shared,
        "human" => rec.has_proposal() && !shared,
        "intent" => rec.intent.is_some(),
        "blocking" => !rec.open_blocking().is_empty(),
        "blocked" => rec.summary.get("blocked").and_then(Json::as_bool) == Some(true),
        "open" | "closed" | "landed" => rec.state() == cond,
        "reviewed" => !rec.rounds_on_latest().is_empty(),
        "findings" => rec.findings.iter().any(|f| f.verdict != "refuted"),
        _ => false,
    }
}

/// `labels --pr N`: the configured labels added or removed by state.
pub(crate) fn apply(p: &mut Plugin, w: &mut Writer<'_>, pr: &Pr, rec: &Record) -> Result<Json> {
    let rules = rules(p)?;
    let n = pr.number;
    if rules.is_empty() {
        return Ok(json!({ "added": [], "removed": [] }));
    }
    let has: BTreeSet<String> = pages(w.gh, &format!("/issues/{n}/labels"))?
        .iter()
        .filter_map(|l| l.get("name").and_then(Json::as_str))
        .map(str::to_lowercase)
        .collect();
    let (mut add, mut remove) = (Vec::new(), Vec::new());
    for r in &rules {
        let want = r.when.iter().all(|(neg, c)| holds(c, rec) != *neg);
        match (want, has.contains(&r.name.to_lowercase())) {
            (true, false) => add.push(r.name.clone()),
            (false, true) => remove.push(r.name.clone()),
            _ => {}
        }
    }
    if !add.is_empty() {
        w.rest(
            p,
            "POST",
            &format!("/issues/{n}/labels"),
            Some(json!({ "labels": add })),
            &format!("label #{n} {}", add.join(", ")),
        )?;
    }
    for name in &remove {
        w.rest(
            p,
            "DELETE",
            &format!("/issues/{n}/labels/{}", url_part(name)),
            None,
            &format!("take the label {name} off #{n}"),
        )?;
    }
    if add.is_empty() && remove.is_empty() {
        p.say(format!("#{n}: labels up to date"))?;
    }
    Ok(json!({ "added": add, "removed": remove }))
}

/// `labels --check`: whether the repository has every configured label, exiting 1 if not.
/// `labels --create`: creates the ones it lacks, with their colors and descriptions.
pub(crate) fn ensure(p: &mut Plugin, w: &mut Writer<'_>, create: bool) -> Result<Json> {
    let rules = rules(p)?;
    if rules.is_empty() {
        p.say("no labels in [[github.labels]]")?;
        return Ok(json!({ "missing": [] }));
    }
    let has: BTreeSet<String> = pages(w.gh, "/labels")?
        .iter()
        .filter_map(|l| l.get("name").and_then(Json::as_str))
        .map(str::to_lowercase)
        .collect();
    let missing: Vec<&Rule> = rules
        .iter()
        .filter(|r| !has.contains(&r.name.to_lowercase()))
        .collect();
    for r in &rules {
        let there = !missing.iter().any(|m| m.name == r.name);
        p.say(format!(
            "{}: {}",
            r.name,
            if there { "exists" } else { "missing" }
        ))?;
    }
    let names: Vec<String> = missing.iter().map(|r| r.name.clone()).collect();
    if create {
        for r in &missing {
            w.rest(
                p,
                "POST",
                "/labels",
                Some(json!({ "name": r.name, "color": r.color, "description": r.description })),
                &format!("create the label {}", r.name),
            )?;
        }
        return Ok(json!({ "missing": names, "created": !w.dry }));
    }
    let status = u8::from(!missing.is_empty());
    if status != 0 {
        p.say("create them with `ratchet github labels --create`")?;
    }
    Ok(json!({ "missing": names, "exit_status": status }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brief::{Finding, Intent};

    #[test]
    fn conditions_from_the_record() {
        let none = Record::default();
        assert!(!holds("proposal", &none) && !holds("human", &none) && !holds("agent", &none));
        let mut agent = Record {
            summary: json!({ "id": "01ab", "share": "01cd", "state": "closed", "blocked": true }),
            latest: "01ab".into(),
            intent: Some(Intent {
                issue: "ENG-9".into(),
                seat: "dev/a".into(),
            }),
            ..Record::default()
        };
        assert!(holds("agent", &agent) && !holds("human", &agent) && holds("intent", &agent));
        assert!(holds("closed", &agent) && holds("blocked", &agent) && !holds("open", &agent));
        assert!(!holds("blocking", &agent) && !holds("reviewed", &agent));
        agent.findings.push(Finding {
            name: "F1".into(),
            blocking: true,
            state: "unmet".into(),
            verdict: "confirmed".into(),
            ..Finding::default()
        });
        agent
            .rounds
            .push(json!({ "proposal": "01ab", "scope": "full" }));
        assert!(
            holds("blocking", &agent) && holds("reviewed", &agent) && holds("findings", &agent)
        );
    }
}
