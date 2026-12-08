//! Human reviewers by code area. Areas come from `[github.reviewers]`, a committed file and a local
//! one (each a TOML or JSON table; a later one's top-level keys replace an earlier one's): each file
//! of the pull request belongs to the area with the longest path prefix it starts with, else the first
//! whose keyword it contains, else the catch-all, unless the ignore list takes it. Within an area the
//! pick is random but fixed for the pull request (a digest of a seed, the area and the login), so a
//! rerun asks the same people: primaries before backups, never the author, never anyone marked away.
//! An area someone is already asked for, or has reviewed, is covered. After new commits it can ask
//! again those who reviewed an older head, and it can add an owner from the intent or its issue.

use crate::brief::Record;
use crate::surface::{Pr, Writer, flag, graphql, key_of, list, number, pages, section, text};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

/// The committed file, by default, and the local one, beside `.gitignore`d state.
const FILE: &str = ".github/ratchet-reviewers.toml";
const LOCAL: &str = ".ratchet/reviewers.local.toml";

#[derive(Clone, Debug, Default)]
pub(crate) struct Area {
    name: String,
    paths: Vec<String>,
    keywords: Vec<String>,
    primary: Vec<String>,
    backup: Vec<String>,
    count: Option<usize>,
}

impl Area {
    fn read(v: &Json, default_name: &str) -> Result<Area> {
        let names = |k: &str| list(v, k).unwrap_or_default();
        let logins = |k: &str| -> Result<Vec<String>> {
            let all = names(k);
            match all.iter().find(|l| !login_ok(l)) {
                Some(bad) => Err(Error::new(format!("`{bad}` isn't a GitHub login"))),
                None => Ok(all),
            }
        };
        Ok(Area {
            name: text(v, "name", default_name),
            paths: names("paths"),
            keywords: names("keywords").iter().map(|k| k.to_lowercase()).collect(),
            primary: logins("primary")?,
            backup: logins("backup")?,
            count: v
                .get("count")
                .and_then(Json::as_u64)
                .and_then(|n| usize::try_from(n).ok()),
        })
    }

    fn candidates(&self) -> impl Iterator<Item = &String> {
        self.primary.iter().chain(&self.backup)
    }
}

fn login_ok(l: &str) -> bool {
    !l.is_empty()
        && l.len() <= 39
        && l.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '/' || c == '_')
}

/// A path under a prefix: the prefix itself, or below it.
fn under(path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_start_matches("./");
    if prefix.is_empty() {
        return false;
    }
    if prefix.ends_with('/') {
        return path.starts_with(prefix);
    }
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// `*` matching any run of characters, `/` included.
fn glob(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
        return false;
    };
    if parts.len() == 1 {
        return pattern == text;
    }
    if !text.starts_with(first) || text.len() < first.len() + last.len() || !text.ends_with(last) {
        return false;
    }
    let mut rest = text.get(first.len()..text.len() - last.len()).unwrap_or("");
    for mid in parts.get(1..parts.len() - 1).unwrap_or_default() {
        match rest.find(mid) {
            Some(at) => rest = rest.get(at + mid.len()..).unwrap_or(""),
            None => return false,
        }
    }
    true
}

fn ignored(path: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| {
        if p.contains('*') {
            glob(p, path)
        } else {
            under(path, p)
        }
    })
}

/// Who reviews what, from the reviewers configuration.
#[derive(Clone, Debug, Default)]
pub(crate) struct Team {
    areas: Vec<Area>,
    catch_all: Option<Area>,
    ignore: Vec<String>,
    count: usize,
    rerequest: bool,
    owner: String,
    logins: BTreeMap<String, String>,
    away_file: Option<String>,
    away_status: bool,
    seed: Option<String>,
}

fn read_file(path: &std::path::Path) -> Result<Option<Json>> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(None);
    };
    let v: Json = if path.extension().is_some_and(|e| e == "json") {
        serde_json::from_str(&text)
            .map_err(|e| Error::new(format!("{} isn't JSON: {e}", path.display())))?
    } else {
        toml::from_str(&text)
            .map_err(|e| Error::new(format!("{} isn't TOML: {e}", path.display())))?
    };
    Ok(Some(v))
}

impl Team {
    /// The configuration: `[github.reviewers]`, then its `file` and its `local` file over it. None
    /// when no area and no catch-all is configured anywhere.
    pub(crate) fn load(p: &Plugin) -> Result<Option<Team>> {
        let inline = section(p, "reviewers");
        let root = std::path::PathBuf::from(p.field("repo").unwrap_or("."));
        let mut merged = inline.as_object().cloned().unwrap_or_default();
        for (key, default) in [("file", FILE), ("local", LOCAL)] {
            let path = text(inline, key, default);
            if path.is_empty() {
                continue;
            }
            if let Some(Json::Object(more)) = read_file(&root.join(&path))? {
                merged.extend(more);
            }
        }
        let v = Json::Object(merged);
        let mut areas = Vec::new();
        for (i, a) in v
            .get("area")
            .or_else(|| v.get("areas"))
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            areas.push(Area::read(a, &format!("area {}", i + 1))?);
        }
        let catch_all = match v.get("catch_all") {
            Some(c) => Some(Area::read(c, "everything else")?),
            None => None,
        };
        if areas.is_empty() && catch_all.is_none() {
            return Ok(None);
        }
        let away = v.get("away").cloned().unwrap_or(Json::Null);
        let logins = v
            .get("logins")
            .and_then(Json::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, l)| l.as_str().map(|l| (k.clone(), l.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let owner = text(&v, "owner", "");
        if !matches!(owner.as_str(), "" | "intent" | "issue") {
            return Err(Error::new(format!(
                "reviewers' owner is `{owner}`: \"intent\", \"issue\", or \"\" for none"
            )));
        }
        Ok(Some(Team {
            areas,
            catch_all,
            ignore: list(&v, "ignore").unwrap_or_default(),
            count: usize::try_from(number(&v, "count", 1)).unwrap_or(1).max(1),
            rerequest: flag(&v, "rerequest", false),
            owner,
            logins,
            away_file: away
                .get("file")
                .and_then(Json::as_str)
                .map(|f| root.join(f).to_string_lossy().into_owned()),
            away_status: flag(&away, "github_status", false),
            seed: v.get("seed").and_then(Json::as_str).map(str::to_string),
        }))
    }

    fn area(&self, name: &str) -> Option<&Area> {
        self.areas
            .iter()
            .chain(self.catch_all.as_ref())
            .find(|a| a.name == name)
    }

    /// The area a path belongs to: the longest prefix, else a keyword, else the catch-all; none when
    /// it is ignored or nothing takes it.
    pub(crate) fn area_of(&self, path: &str) -> Option<String> {
        if ignored(path, &self.ignore) {
            return None;
        }
        let by_prefix = self
            .areas
            .iter()
            .flat_map(|a| a.paths.iter().map(move |p| (p, a)))
            .filter(|(p, _)| under(path, p))
            .max_by_key(|(p, _)| p.trim_end_matches('/').len());
        if let Some((_, a)) = by_prefix {
            return Some(a.name.clone());
        }
        let lower = path.to_lowercase();
        if let Some(a) = self.areas.iter().find(|a| {
            a.keywords
                .iter()
                .any(|k| !k.is_empty() && lower.contains(k))
        }) {
            return Some(a.name.clone());
        }
        self.catch_all.as_ref().map(|a| a.name.clone())
    }
}

/// Days since 1970-01-01 of a civil date.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn date(text: &str) -> Option<i64> {
    let mut it = text.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days(y, m, d))
}

fn today() -> i64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    i64::try_from(secs / 86_400).unwrap_or(0)
}

/// Who an away file marks away today: a login a line, `login until YYYY-MM-DD` for a while, `#` for
/// a comment.
pub(crate) fn away_in(text: &str, today: i64) -> BTreeSet<String> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let login = words.next()?.trim_start_matches('@').to_lowercase();
            match (words.next(), words.next().and_then(date)) {
                (Some("until"), Some(end)) if end < today => None,
                _ => Some(login),
            }
        })
        .collect()
}

/// Who GitHub shows as busy: a user status that indicates limited availability.
fn busy(w: &Writer<'_>, logins: &[String]) -> Result<BTreeSet<String>> {
    if logins.is_empty() {
        return Ok(BTreeSet::new());
    }
    let take: Vec<&String> = logins.iter().take(50).collect();
    let vars: Vec<String> = (0..take.len()).map(|i| format!("$l{i}: String!")).collect();
    let fields: Vec<String> = (0..take.len())
        .map(|i| {
            format!("u{i}: user(login: $l{i}) {{ status {{ indicatesLimitedAvailability }} }}")
        })
        .collect();
    let query = format!("query({}) {{ {} }}", vars.join(", "), fields.join(" "));
    let variables: serde_json::Map<String, Json> = take
        .iter()
        .enumerate()
        .map(|(i, l)| (format!("l{i}"), json!(l)))
        .collect();
    let data = graphql(w.gh, &query, Json::Object(variables))?;
    Ok(take
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            data.pointer(&format!("/u{i}/status/indicatesLimitedAvailability"))
                .and_then(Json::as_bool)
                == Some(true)
        })
        .map(|(_, l)| l.to_lowercase())
        .collect())
}

/// The owner's login, if configured: the intent's refining member, or its issue's assignee when the
/// issue is one of this repository's (`#12`).
fn owner(team: &Team, w: &Writer<'_>, rec: &Record) -> Result<Option<(String, String)>> {
    let Some(intent) = &rec.intent else {
        return Ok(None);
    };
    match team.owner.as_str() {
        "intent" => Ok(team
            .logins
            .get(&intent.seat)
            .map(|l| (l.clone(), format!("refined intent {}", intent.issue)))),
        "issue" => {
            let num = intent.issue.trim_start_matches('#');
            if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
                return Ok(None);
            }
            let issue = w.gh.call("GET", &format!("/issues/{num}"), None)?;
            Ok(issue
                .pointer("/assignees/0/login")
                .or_else(|| issue.pointer("/assignee/login"))
                .and_then(Json::as_str)
                .map(|l| (l.to_string(), format!("assigned issue #{num}"))))
        }
        _ => Ok(None),
    }
}

/// Up to `n` of an area's people, primaries first, in an order fixed by the seed.
fn pick(area: &Area, seed: &str, n: usize, skip: &BTreeSet<String>) -> Vec<(String, &'static str)> {
    fn order<'x>(
        people: &'x [String],
        seed: &str,
        area: &str,
        skip: &BTreeSet<String>,
    ) -> Vec<&'x String> {
        let mut v: Vec<&String> = people
            .iter()
            .filter(|l| !skip.contains(&l.to_lowercase()))
            .collect();
        v.sort_by_key(|l| key_of(&format!("{seed}\n{area}\n{l}")));
        v
    }
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for (people, role) in [(&area.primary, "primary"), (&area.backup, "backup")] {
        for l in order(people, seed, &area.name, skip) {
            if out.len() >= n {
                return out;
            }
            if !out.iter().any(|(x, _)| x.eq_ignore_ascii_case(l)) {
                out.push((l.clone(), role));
            }
        }
    }
    out
}

/// `reviewers <pr> [--dry-run]`: the areas the pull request touches, who is picked for each and why,
/// and the one request for them.
pub(crate) fn run(p: &mut Plugin, w: &mut Writer<'_>, pr: &Pr, rec: &Record) -> Result<Json> {
    let n = pr.number;
    // While the line waits on its person's ready, nobody is asked to review it yet.
    if rec.ready_on() && !rec.is_ready() {
        p.say(format!(
            "#{n}: waits on its author's ready: no reviewers asked yet"
        ))?;
        return Ok(json!({ "requested": [], "waits": "ready" }));
    }
    let Some(team) = Team::load(p)? else {
        p.say(format!(
            "#{n}: no reviewer areas: set [github.reviewers], or write {FILE} or {LOCAL}"
        ))?;
        return Ok(json!({ "requested": [] }));
    };
    let mut touched: BTreeMap<String, usize> = BTreeMap::new();
    for f in &pr.files {
        if let Some(a) = team.area_of(&f.path) {
            *touched.entry(a).or_default() += 1;
        }
    }
    let title = pr.title.to_lowercase();
    for a in &team.areas {
        if a.keywords
            .iter()
            .any(|k| !k.is_empty() && title.contains(k))
        {
            touched.entry(a.name.clone()).or_default();
        }
    }
    let requested: BTreeSet<String> =
        w.gh.call("GET", &format!("/pulls/{n}/requested_reviewers"), None)?
            .get("users")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|u| u.get("login").and_then(Json::as_str))
                    .map(str::to_lowercase)
                    .collect()
            })
            .unwrap_or_default();
    // Each reviewer's latest review, and the head it was on.
    let mut reviewed: BTreeMap<String, (String, String)> = BTreeMap::new();
    for r in pages(w.gh, &format!("/pulls/{n}/reviews"))? {
        let (Some(login), Some(commit)) = (
            r.pointer("/user/login").and_then(Json::as_str),
            r.get("commit_id").and_then(Json::as_str),
        ) else {
            continue;
        };
        reviewed.insert(
            login.to_lowercase(),
            (login.to_string(), commit.to_string()),
        );
    }
    let involved: BTreeSet<String> = requested.iter().chain(reviewed.keys()).cloned().collect();
    let mut authors: BTreeSet<String> = BTreeSet::new();
    if !pr.author.is_empty() {
        authors.insert(pr.author.to_lowercase());
    }
    if let Some(l) = rec
        .summary
        .get("author")
        .and_then(Json::as_str)
        .and_then(|seat| team.logins.get(seat))
    {
        authors.insert(l.to_lowercase());
    }
    let mut people: Vec<String> = touched
        .keys()
        .filter_map(|a| team.area(a))
        .flat_map(Area::candidates)
        .cloned()
        .collect();
    people.sort();
    people.dedup();
    let mut away = match &team.away_file {
        Some(f) => away_in(&std::fs::read_to_string(f).unwrap_or_default(), today()),
        None => BTreeSet::new(),
    };
    if team.away_status {
        away.extend(busy(w, &people)?);
    }
    let seed = team
        .seed
        .clone()
        .unwrap_or_else(|| format!("{}#{n}", w.gh.repo));
    let mut ask: Vec<String> = Vec::new();
    let mut report = Vec::new();
    for (name, files) in &touched {
        let Some(area) = team.area(name) else {
            continue;
        };
        let covered: Vec<&String> = area
            .candidates()
            .filter(|l| involved.contains(&l.to_lowercase()))
            .collect();
        let skipped: Vec<String> = area
            .candidates()
            .filter_map(|l| {
                let k = l.to_lowercase();
                if authors.contains(&k) {
                    Some(format!("{l} (the author)"))
                } else if away.contains(&k) {
                    Some(format!("{l} (away)"))
                } else {
                    None
                }
            })
            .collect();
        let line_end = if skipped.is_empty() {
            String::new()
        } else {
            format!("; skipped {}", skipped.join(", "))
        };
        if !covered.is_empty() {
            let names: Vec<&str> = covered.iter().map(|s| s.as_str()).collect();
            p.say(format!(
                "#{n}: {name} ({files} file(s)): covered by {}",
                names.join(", ")
            ))?;
            report.push(json!({ "area": name, "files": files, "covered_by": names, "picked": [] }));
            continue;
        }
        let skip: BTreeSet<String> = authors
            .iter()
            .chain(&away)
            .cloned()
            .chain(ask.iter().map(|l| l.to_lowercase()))
            .collect();
        let picked = pick(area, &seed, area.count.unwrap_or(team.count), &skip);
        let said: Vec<String> = picked.iter().map(|(l, r)| format!("{l} ({r})")).collect();
        p.say(format!(
            "#{n}: {name} ({files} file(s)): {}{line_end}",
            if said.is_empty() {
                "nobody to ask".to_string()
            } else {
                said.join(", ")
            }
        ))?;
        ask.extend(picked.iter().map(|(l, _)| l.clone()));
        report.push(json!({
            "area": name, "files": files, "covered_by": [],
            "picked": picked.iter().map(|(l, r)| json!({ "login": l, "as": r })).collect::<Vec<_>>(),
            "skipped": skipped,
        }));
    }
    let mut owner_json = Json::Null;
    if let Some((login, why)) = owner(&team, w, rec)? {
        let k = login.to_lowercase();
        let fresh = !authors.contains(&k)
            && !involved.contains(&k)
            && !ask.iter().any(|l| l.eq_ignore_ascii_case(&login));
        p.say(format!(
            "#{n}: owner {login} ({why}){}",
            if fresh {
                ""
            } else {
                ": already asked, or the author"
            }
        ))?;
        if fresh {
            ask.push(login.clone());
        }
        owner_json = json!({ "login": login, "why": why, "asked": fresh });
    }
    let mut again = Vec::new();
    if team.rerequest {
        let wanted: BTreeSet<String> = touched
            .keys()
            .filter_map(|a| team.area(a))
            .flat_map(Area::candidates)
            .map(|l| l.to_lowercase())
            .chain(
                owner_json
                    .get("login")
                    .and_then(Json::as_str)
                    .map(str::to_lowercase),
            )
            .collect();
        for (k, (login, commit)) in &reviewed {
            if *commit != pr.head
                && !requested.contains(k)
                && wanted.contains(k)
                && !authors.contains(k)
                && !ask.iter().any(|l| l.eq_ignore_ascii_case(login))
            {
                again.push(login.clone());
            }
        }
        if !again.is_empty() {
            p.say(format!(
                "#{n}: new commits since {} reviewed: asking again",
                again.join(", ")
            ))?;
        }
    }
    let all: Vec<String> = ask.iter().chain(&again).cloned().collect();
    if all.is_empty() {
        p.say(format!("#{n}: no reviewer to request"))?;
    } else {
        w.rest(
            p,
            "POST",
            &format!("/pulls/{n}/requested_reviewers"),
            Some(json!({ "reviewers": all })),
            &format!("request {} on #{n}", all.join(", ")),
        )?;
    }
    Ok(json!({ "areas": report, "owner": owner_json, "again": again, "requested": all }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    fn team() -> Team {
        let area = |name: &str, paths: &[&str], keywords: &[&str]| Area {
            name: name.into(),
            paths: paths.iter().map(|s| s.to_string()).collect(),
            keywords: keywords.iter().map(|s| s.to_string()).collect(),
            primary: vec!["p1".into(), "p2".into(), "p3".into()],
            backup: vec!["b1".into()],
            count: None,
        };
        Team {
            areas: vec![
                area("server", &["src/"], &[]),
                area("billing", &["src/billing"], &["invoice"]),
            ],
            catch_all: Some(area("rest", &[], &[])),
            ignore: vec!["*.lock".into(), "docs/".into()],
            count: 1,
            ..Team::default()
        }
    }

    #[test]
    fn the_longest_prefix_wins() {
        let t = team();
        assert_eq!(t.area_of("src/billing/a.rs").unwrap(), "billing");
        assert_eq!(t.area_of("src/billing").unwrap(), "billing");
        assert_eq!(t.area_of("src/billingx/a.rs").unwrap(), "server");
        assert_eq!(t.area_of("src/a.rs").unwrap(), "server");
        assert_eq!(t.area_of("web/invoice.ts").unwrap(), "billing");
        assert_eq!(t.area_of("web/app.ts").unwrap(), "rest");
        assert_eq!(t.area_of("Cargo.lock"), None);
        assert_eq!(t.area_of("docs/x.md"), None);
    }

    #[test]
    fn picks_are_fixed_by_the_seed_and_skip_the_away() {
        let t = team();
        let area = t.area("server").unwrap();
        let none = BTreeSet::new();
        let a = pick(area, "seed", 2, &none);
        assert_eq!(a, pick(area, "seed", 2, &none));
        assert!(a.iter().all(|(_, r)| *r == "primary"));
        let all_away: BTreeSet<String> = ["p1", "p2", "p3"].map(String::from).into();
        assert_eq!(
            pick(area, "seed", 1, &all_away),
            vec![("b1".to_string(), "backup")]
        );
        let mut two_away = all_away.clone();
        two_away.remove(&a[0].0);
        assert_eq!(
            pick(area, "seed", 1, &two_away),
            vec![(a[0].0.clone(), "primary")]
        );
    }

    #[test]
    fn away_files_and_globs() {
        let today = date("2026-06-15").unwrap();
        let away = away_in(
            "# out\n@Alice\nbob until 2026-06-20\ncarol until 2026-06-01\n\n",
            today,
        );
        assert_eq!(away, ["alice", "bob"].map(String::from).into());
        assert!(glob("*.lock", "a/b/Cargo.lock"));
        assert!(glob("src/*/gen/*", "src/x/gen/y.rs"));
        assert!(!glob("*.lock", "Cargo.toml"));
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(days(2000, 3, 1), 11_017);
    }
}
