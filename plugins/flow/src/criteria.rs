//! Acceptance checks, frozen when an intent is marked ready.
//!
//! The person who refines an issue writes its checks before any code exists: one per criterion, each an
//! observable pass or fail with how it is shown. `intent ready --checks <file>` signs one `criterion`
//! event per check and names them in the intent, so they can't be edited or dropped afterwards: the
//! examinee doesn't write the exam. Each criterion carries the obligation it becomes, read from
//! `[flow.methods]` once, at that moment, so a later edit to `ratchet.toml` changes no frozen check.
//!
//! The same `intent ready` freezes each criterion's obligation into the share it makes for the agent
//! ([`share_list`]), and the member who makes it names each one. Under kernel version 3 every proposal
//! made under that share carries them from admission, so no one signs anything after it exists: the
//! kernel needs evidence on each before the decision opens, and nothing removes one but a marked waiver.
//! A member's own line of work runs under no share, and [`crate::adopt`] binds its proposals instead.

use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// The ways a check is shown, after NASA's four: a test, an analysis, an inspection, a demonstration.
pub const METHODS: [&str; 4] = ["test", "analysis", "inspection", "demonstration"];

/// The schema of a criterion.
pub fn schema() -> Json {
    json!({
        "type": "object",
        "required": ["issue", "id", "method", "statement", "obligation"],
        "additionalProperties": false,
        "properties": {
            "issue": { "type": "string", "maxLength": 40 },
            "id": { "type": "string", "minLength": 1, "maxLength": 16, "description": "as C1, unique in its intent" },
            "method": { "enum": METHODS },
            "statement": { "type": "string", "maxLength": 100, "description": "a digest of the check's text, as sha256:<hex>" },
            "about": { "type": "string", "maxLength": 140, "description": "the check's first words, unless [flow] check_text = false" },
            "command": { "type": "array", "maxItems": 32, "items": { "type": "string", "maxLength": 400 }, "description": "what runs it, when the check names it" },
            "obligation": {
                "type": "object",
                "additionalProperties": false,
                "required": ["kinds"],
                "properties": {
                    "names": { "type": "string", "maxLength": 200 },
                    "kinds": { "type": "array", "maxItems": 8, "items": { "type": "string", "maxLength": 32 } },
                    "by": { "type": "string", "maxLength": 64 },
                    "apart": { "type": "string", "maxLength": 32 },
                    "at_least": { "type": "integer", "minimum": 1, "maximum": 16 }
                }
            }
        }
    })
}

/// One check, as a checks file has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// Its id, as `C1`.
    pub id: String,
    /// test, analysis, inspection or demonstration.
    pub method: String,
    /// Its whole text.
    pub text: String,
    /// What runs it, if the check says: `` run: `cargo test login` ``.
    pub command: Option<Vec<String>>,
}

/// The method a check's tag names: `(unit test)`, `(inspection)`, `(docs check)`.
pub fn method_of(tag: &str) -> &'static str {
    let t = tag.to_ascii_lowercase();
    if t.contains("inspect")
        || t.contains("screenshot")
        || t.contains("manual")
        || t.contains("look")
    {
        "inspection"
    } else if t.contains("demo") || t.contains("for the user") {
        "demonstration"
    } else if t.contains("analysis")
        || t.contains("review")
        || t.contains("lint")
        || t.contains("typecheck")
        || t.contains("check")
    {
        "analysis"
    } else {
        "test"
    }
}

/// Reads a checks file: a Markdown list whose items start with an id, bold or not, then an optional
/// tag in parentheses: `- **C1** (unit test) Logging in on 2.3 works`. Lines that follow an item and
/// aren't items themselves continue it; anything before the first item is a preamble and is skipped.
/// An item may say what runs it with `` run: `<command>` ``.
pub fn parse(text: &str) -> Result<Vec<Check>> {
    let mut out: Vec<Check> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let item = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .map(str::trim_start);
        let head = item.and_then(|rest| {
            let bare = rest.trim_start_matches("**");
            let id: String = bare
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.')
                .collect();
            let looks = id.len() >= 2
                && id.len() <= 16
                && id.starts_with(|c: char| c.is_ascii_uppercase())
                && id.chars().any(|c| c.is_ascii_digit());
            looks.then(|| {
                let after = bare
                    .get(id.len()..)
                    .unwrap_or("")
                    .trim_start_matches("**")
                    .trim_start_matches([':', '.'])
                    .trim_start();
                (id, after.to_string())
            })
        });
        match head {
            Some((id, after)) => {
                if out.iter().any(|c| c.id == id) {
                    return Err(Error::new(format!("the checks name `{id}` twice")));
                }
                let (tag, rest) = match after.strip_prefix('(').and_then(|a| a.split_once(')')) {
                    Some((tag, rest)) => (tag.to_string(), rest.trim_start().to_string()),
                    None => (String::new(), after.clone()),
                };
                out.push(Check {
                    id,
                    method: method_of(&tag).to_string(),
                    text: if tag.is_empty() {
                        rest
                    } else {
                        format!("({tag}) {rest}")
                    },
                    command: None,
                });
            }
            None => {
                if let Some(last) = out.last_mut()
                    && !line.trim().is_empty()
                    && !line.trim_start().starts_with('#')
                {
                    last.text.push(' ');
                    last.text.push_str(line.trim());
                }
            }
        }
    }
    for c in &mut out {
        c.command = command_in(&c.text);
        if let Some((tool, _)) = c.command.as_deref().and_then(live_tool) {
            let ok = !tool.is_empty()
                && tool.len() <= 40
                && tool
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
            if !ok {
                return Err(Error::new(format!(
                    "`{}` names a live tool as `live:<tool>`, the tool letters, digits, `-` and `_`",
                    c.id
                )));
            }
        }
    }
    if out.is_empty() {
        return Err(Error::new(
            "no checks found: write one list item per check, each starting with its id, as `- **C1** (unit test) ...`",
        ));
    }
    if out.len() > 64 {
        return Err(Error::new("at most 64 checks an intent"));
    }
    Ok(out)
}

/// The prefix of a command's first word that makes a check live: `` run: `live:browser e2e/login` ``.
pub const LIVE: &str = "live:";

/// A live check's tool and the command it runs, when its command starts with `live:<tool>`: one that
/// needs this machine's resources (a running stack, a browser) rather than a clean checkout, so CI and
/// `intent check` leave it to `ratchet live check` (`plugins/live`), which runs it under the tool's
/// gates and lease.
pub fn live_tool(command: &[String]) -> Option<(String, Vec<String>)> {
    let (first, rest) = command.split_first()?;
    let tool = first.strip_prefix(LIVE)?;
    Some((tool.to_string(), rest.to_vec()))
}

/// Whether a criterion event's command makes it live.
pub fn is_live(criterion: &Json) -> bool {
    let argv: Vec<String> = criterion
        .pointer("/body/command")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    live_tool(&argv).is_some()
}

/// `` run: `a b c` `` in a check's text, split at spaces.
fn command_in(text: &str) -> Option<Vec<String>> {
    let at = text.find("run: `")?;
    let rest = text.get(at + 6..)?;
    let end = rest.find('`')?;
    let argv: Vec<String> = rest
        .get(..end)?
        .split_whitespace()
        .map(str::to_string)
        .collect();
    (!argv.is_empty()).then_some(argv)
}

/// The obligation a method becomes, from `[flow.methods.<method>]`, else the default: a test or an
/// analysis is CI's `ci` evidence; an inspection or a demonstration is a member's `inspection`
/// evidence, from someone other than the author.
pub fn obligation_for(config: &Json, method: &str) -> Json {
    if let Some(t) = config.pointer(&format!("/methods/{method}"))
        && t.is_object()
    {
        let mut o = serde_json::Map::new();
        for k in ["names", "kinds", "by", "apart", "at_least"] {
            if let Some(v) = t.get(k) {
                o.insert(k.into(), v.clone());
            }
        }
        if o.contains_key("kinds") {
            return Json::Object(o);
        }
    }
    match method {
        "inspection" | "demonstration" => {
            json!({ "kinds": ["inspection"], "by": "dev/*", "apart": "author" })
        }
        _ => json!({ "kinds": ["ci"], "by": "ci" }),
    }
}

/// The obligation a live check becomes: `[flow.live]` (`kinds`, `by`, `apart`, `at_least`, `names`)
/// when it names kinds, as a live check is usually a member's machine's evidence rather than CI's; else
/// its method's.
pub fn live_obligation_for(config: &Json, method: &str) -> Json {
    if let Some(t) = config.get("live").and_then(Json::as_object)
        && t.contains_key("kinds")
    {
        let mut o = serde_json::Map::new();
        for k in ["names", "kinds", "by", "apart", "at_least"] {
            if let Some(v) = t.get(k) {
                o.insert(k.into(), v.clone());
            }
        }
        return Json::Object(o);
    }
    obligation_for(config, method)
}

/// Drafts of the criteria for an intent, in order.
pub fn drafts(config: &Json, issue: &str, checks: &[Check]) -> Vec<Json> {
    let keep_text = config.get("check_text").and_then(Json::as_bool) != Some(false);
    checks
        .iter()
        .map(|c| {
            let live = c.command.as_deref().and_then(live_tool).is_some();
            let obligation = if live {
                live_obligation_for(config, &c.method)
            } else {
                obligation_for(config, &c.method)
            };
            let mut body = json!({
                "issue": issue,
                "id": c.id,
                "method": c.method,
                "statement": client::hmac::content_digest(c.text.as_bytes()),
                "obligation": obligation,
            });
            if let Some(o) = body.as_object_mut() {
                if keep_text {
                    let about: String = c.text.chars().take(140).collect();
                    o.insert("about".into(), json!(about));
                }
                if let Some(cmd) = &c.command {
                    o.insert("command".into(), json!(cmd));
                }
            }
            json!({ "kind": "criterion", "body": body })
        })
        .collect()
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn events(p: &mut Plugin, kind: &str) -> Result<Vec<Json>> {
    Ok(p.ask("events", json!({ "kind": kind, "trusted": true }))?
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// An intent and its checks, read off its share: those the share lists, which bind every proposal made
/// under it from admission (kernel version 3), and those it doesn't, frozen by an intent made ready before
/// checks went into shares, which bind a proposal only where an `obligation` event bound it (P357).
pub struct ShareChecks {
    /// The intent.
    pub intent: Json,
    /// Its criteria the share lists.
    pub listed: Vec<Json>,
    /// Its criteria the share doesn't list.
    pub unlisted: Vec<Json>,
}

/// The intent a share was made for, and its checks, read off the share: of the intents naming it that
/// its maker signed holding `refine`, the first, and the criteria it names that its maker signed, split by
/// whether the share lists their obligations. An agent can sign an `intent` of its own, as anyone can sign
/// a kind the kernel doesn't know, but not one its share's maker signed, and no criterion it signs counts.
pub fn share_checks(p: &mut Plugin, share: &str) -> Result<Option<ShareChecks>> {
    let info = p.ask("event-info", json!({ "id": share }))?;
    let Some(maker) = info.get("grant").and_then(Json::as_str).map(str::to_string) else {
        return Ok(None);
    };
    let listed: Vec<String> = info
        .get("obligations")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let mut intent = None;
    for e in events(p, "intent")? {
        if s(&e, "/body/share") != share || s(&e, "/grant") != maker {
            continue;
        }
        let info = p.ask(
            "event-info",
            json!({ "id": s(&e, "/id"), "action": "refine", "commons": s(&e, "/body/commons") }),
        )?;
        if info.get("holds").and_then(Json::as_bool) == Some(true) {
            intent = Some(e);
            break;
        }
    }
    let Some(intent) = intent else {
        return Ok(None);
    };
    let commons = s(&intent, "/body/commons").to_string();
    let all = events(p, "criterion")?;
    let by_id: BTreeMap<&str, &Json> = all.iter().map(|e| (s(e, "/id"), e)).collect();
    let (mut on, mut off) = (Vec::new(), Vec::new());
    for id in &named(&intent) {
        match by_id.get(id.as_str()) {
            Some(e) if s(e, "/grant") == maker => {
                if listed.contains(&obligation_id(p, &commons, e)?) {
                    on.push((*e).clone());
                } else {
                    off.push((*e).clone());
                }
            }
            _ => {
                return Err(Error::new(format!(
                    "intent {} names a criterion {} its signer didn't sign",
                    s(&intent, "/short"),
                    id.get(2..12).unwrap_or(id)
                )));
            }
        }
    }
    Ok(Some(ShareChecks {
        intent,
        listed: on,
        unlisted: off,
    }))
}

/// The criterion events an intent or an adoption names.
pub fn named(e: &Json) -> Vec<String> {
    e.pointer("/body/checks")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// What a proposal works under, and its criteria: the intent of its share, or, for a member's own
/// proposal, the adoption of its line ([`crate::adopt`]).
///
/// Under a share, only the checks that bind this proposal, those among its judged obligations: the ones
/// the share lists where its list binds (version 3 where the states were made, touching the change), and
/// of those it doesn't, the ones an `obligation` event bound to it (P357, P367). CI runs nothing that
/// binds nothing.
pub fn of_summary(p: &mut Plugin, summary: &Json) -> Result<Option<(Json, Vec<Json>)>> {
    let Some(share) = summary.get("share").and_then(Json::as_str) else {
        return crate::adopt::of_line(p, summary);
    };
    let Some(found) = share_checks(p, share)? else {
        return Ok(None);
    };
    let on = judged(summary);
    let commons = s(summary, "/commons").to_string();
    let mut checks = Vec::new();
    for c in found.listed.into_iter().chain(found.unlisted) {
        if on.contains(&obligation_id(p, &commons, &c)?.as_str()) {
            checks.push(c);
        }
    }
    Ok(Some((found.intent, checks)))
}

/// The obligations a summary judged, by id: those that bind its proposal.
fn judged(summary: &Json) -> Vec<&str> {
    summary
        .get("obligations")
        .and_then(Json::as_array)
        .map(|a| a.iter().map(|o| s(o, "/id")).collect())
        .unwrap_or_default()
}

/// Why an intent's checks bind a proposal nothing, so nobody reads the intent as checked (P357, P367).
pub enum Unbound {
    /// Checks the share doesn't list, that no `obligation` event bound: frozen before checks went into
    /// shares.
    Unlisted(Vec<Json>),
    /// Checks the share lists, where its list doesn't bind: under a version other than 3 where the states
    /// were made, as after a charter block moved the version down.
    Version(Vec<Json>),
    /// Checks the share lists whose region the proposal's change doesn't touch.
    Region(Vec<Json>),
}

/// Of an intent's checks, those that bind this proposal nothing, by why: see [`Unbound`]. What the flow
/// says aloud, so nobody reads the intent as checked.
pub fn unbound(p: &mut Plugin, summary: &Json) -> Result<Option<(Json, Vec<Unbound>)>> {
    let Some(share) = summary.get("share").and_then(Json::as_str) else {
        return Ok(None);
    };
    let Some(found) = share_checks(p, share)? else {
        return Ok(None);
    };
    let on = judged(summary);
    let commons = s(summary, "/commons").to_string();
    let binds = summary.get("shares_bind").and_then(Json::as_bool) != Some(false);
    let (mut listed, mut unlisted) = (Vec::new(), Vec::new());
    for c in found.listed {
        if !on.contains(&obligation_id(p, &commons, &c)?.as_str()) {
            listed.push(c);
        }
    }
    for c in found.unlisted {
        if !on.contains(&obligation_id(p, &commons, &c)?.as_str()) {
            unlisted.push(c);
        }
    }
    let mut out = Vec::new();
    if !listed.is_empty() {
        out.push(if binds {
            Unbound::Region(listed)
        } else {
            Unbound::Version(listed)
        });
    }
    if !unlisted.is_empty() {
        out.push(Unbound::Unlisted(unlisted));
    }
    Ok((!out.is_empty()).then_some((found.intent, out)))
}

/// Another share's checks that bind a proposal nothing because it was signed under another share of the
/// same key ([`key_unbound`], P399, P414).
pub struct KeyUnbound {
    /// The other share, by id.
    pub share: String,
    /// Whether it has events left.
    pub left: bool,
    /// Whether it names the proposal's share, so is newer (P418).
    pub newer: bool,
    /// Whether it was made beside the proposal's share, neither naming the other (P418).
    pub beside: bool,
    /// Whether it is live; where it isn't, it was cut, by an `unshare`, a charter's `ended/` entry or a block
    /// ending (P421).
    pub live: bool,
    /// The name of the seat it is under (P452).
    pub seat: String,
    /// Whether it is under the proposal's share's seat: another seat's share is never newer nor beside, as a
    /// share supersedes only its own seat's, and with events left the proposal was never to carry its checks;
    /// its newest before the proposal's share, run out or cut, is what the key's work leaves behind (P439,
    /// P452, P455).
    pub same_seat: bool,
    /// The intent it was made for, where one counts.
    pub intent: Option<Json>,
    /// Its intent's criteria that bind the proposal nothing: those its path carries and the proposal's
    /// share's doesn't, and those it doesn't list, each where nothing bound it (P434).
    pub checks: Vec<Json>,
    /// The obligations its path carries and the proposal's share's doesn't that are no criterion of its
    /// intent, as a parent share's list, by id, where nothing bound them.
    pub others: Vec<String>,
}

/// For a proposal under a share, each other live share of the same key it might have been meant for (the
/// summary's `key_shares`: live and newer than its own, or beside it, or with events left; or the newest its
/// own names, run out or cut), whose checks bind it nothing: those its path carries that the proposal's share's
/// doesn't, and its intent's unlisted ones, that nothing bound, as an `obligation` event may. A proposal
/// carries the checks on its own share's path and no other share's (P399, P409, P414, P434).
pub fn key_unbound(p: &mut Plugin, summary: &Json) -> Result<Vec<KeyUnbound>> {
    let others: Vec<Json> = summary
        .get("key_shares")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let on = judged(summary);
    let commons = s(summary, "/commons").to_string();
    let mut out = Vec::new();
    for other in others {
        let share = s(&other, "/share").to_string();
        let mut sheds: Vec<String> = other
            .get("sheds")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let found = share_checks(p, &share)?;
        let mut checks = Vec::new();
        if let Some(found) = &found {
            for c in &found.listed {
                let id = obligation_id(p, &commons, c)?;
                if let Some(at) = sheds.iter().position(|d| *d == id) {
                    sheds.remove(at);
                    if !on.contains(&id.as_str()) {
                        checks.push(c.clone());
                    }
                }
            }
            for c in &found.unlisted {
                if !on.contains(&obligation_id(p, &commons, c)?.as_str()) {
                    checks.push(c.clone());
                }
            }
        }
        // What bound the proposal anyway, by an `obligation` event or a parent share, binds it (P414, P434).
        sheds.retain(|d| !on.contains(&d.as_str()));
        if !checks.is_empty() || !sheds.is_empty() {
            out.push(KeyUnbound {
                share,
                left: other.get("left").and_then(Json::as_bool) == Some(true),
                newer: other.get("newer").and_then(Json::as_bool) == Some(true),
                beside: other.get("beside").and_then(Json::as_bool) == Some(true),
                live: other.get("live").and_then(Json::as_bool) != Some(false),
                seat: s(&other, "/seat").to_string(),
                same_seat: other.get("same_seat").and_then(Json::as_bool) != Some(false),
                intent: found.map(|f| f.intent),
                checks,
                others: sheds,
            });
        }
    }
    Ok(out)
}

/// The id of the obligation a criterion becomes, from the core, which owns the encoding.
pub fn obligation_id(p: &mut Plugin, commons: &str, criterion: &Json) -> Result<String> {
    let def = definition(criterion);
    let r = p.ask(
        "obligation-id",
        json!({ "commons": commons, "obligation": def }),
    )?;
    Ok(s(&r, "/id").to_string())
}

/// The obligation a criterion becomes, as an obligation draft has it, its question kept.
pub fn definition(criterion: &Json) -> Json {
    let mut ob = criterion
        .pointer("/body/obligation")
        .cloned()
        .unwrap_or(json!({}));
    if let Some(o) = ob.as_object_mut() {
        o.insert("question".into(), json!(question(criterion)));
        o.insert("keep_question".into(), json!(true));
    }
    ob
}

/// The question a criterion's obligation asks: which intent, which check, and the check's digest. The
/// obligation's id is the digest of its definition, so each check gets its own.
pub fn question(criterion: &Json) -> String {
    format!(
        "criterion {} {} {}",
        s(criterion, "/body/issue"),
        s(criterion, "/body/id"),
        s(criterion, "/body/statement")
    )
}

/// A share draft's `obligations`: each check's definition, as an obligation draft has it, with its id as
/// the name and its first words as the about line. `intent ready` puts them in the share it makes, so
/// every proposal made under it carries them from admission.
pub fn share_list(criteria: &[Json]) -> Vec<Json> {
    criteria
        .iter()
        .map(|c| {
            json!({
                "obligation": definition(c),
                "name": s(c, "/body/id"),
                "about": s(c, "/body/about"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn it_reads_a_checks_file() {
        let text = "# Acceptance checks: ENG-9\n\nSurface: the unit tests.\n\n\
            - **C1** (unit test) Logging in on 2.3 works, run: `cargo test login`\n\
            - **C2** (inspection) The banner reads well\n  on a narrow window\n\
            - C3: The old flow is unchanged\n";
        let checks = parse(text).unwrap();
        assert_eq!(checks.len(), 3);
        assert_eq!(checks[0].id, "C1");
        assert_eq!(checks[0].method, "test");
        assert_eq!(
            checks[0].command,
            Some(vec!["cargo".into(), "test".into(), "login".into()])
        );
        assert_eq!(checks[1].method, "inspection");
        assert!(checks[1].text.ends_with("on a narrow window"));
        assert_eq!(checks[2].id, "C3");
        assert_eq!(checks[2].text, "The old flow is unchanged");
        assert!(parse("- **C1** a\n- **C1** b").is_err());
        assert!(parse("no list here").is_err());
    }

    #[test]
    fn methods_become_obligations() {
        assert_eq!(obligation_for(&json!({}), "test")["by"], "ci");
        assert_eq!(obligation_for(&json!({}), "inspection")["apart"], "author");
        let cfg = json!({ "methods": { "test": { "kinds": ["e2e"], "by": "ci/*" } } });
        assert_eq!(obligation_for(&cfg, "test")["kinds"][0], "e2e");
        assert_eq!(method_of("docs check"), "analysis");
        assert_eq!(method_of("E2E spec"), "test");
    }

    #[test]
    fn a_live_check_names_its_tool_and_takes_flow_live() {
        let checks = parse(
            "- **C1** (e2e) The chart shows, run: `live:browser e2e/chart.spec`\n\
             - **C2** (unit test) It adds up, run: `cargo test sum`\n",
        )
        .unwrap();
        let cmd = checks[0].command.clone().unwrap();
        assert_eq!(
            live_tool(&cmd),
            Some(("browser".to_string(), vec!["e2e/chart.spec".to_string()]))
        );
        assert_eq!(live_tool(checks[1].command.as_deref().unwrap()), None);
        let cfg = json!({ "live": { "kinds": ["live"], "by": "dev/*" } });
        let d = drafts(&cfg, "ENG-1", &checks);
        assert_eq!(d[0]["body"]["obligation"]["kinds"][0], "live");
        assert_eq!(d[1]["body"]["obligation"]["kinds"][0], "ci");
        assert!(is_live(&d[0]) && !is_live(&d[1]));
        assert!(parse("- **C1** x, run: `live: e2e`").is_err());
        assert!(parse("- **C1** x, run: `live:a/b e2e`").is_err());
    }
}
