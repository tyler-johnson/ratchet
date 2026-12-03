//! The review surface on a pull request, rendered from the ledger: a brief comment edited in place,
//! short update notes, one `COMMENT` review with an inline comment per blocking finding, threads
//! answered and resolved, labels by state, human reviewers by code area, and commit status contexts.
//!
//! Every write goes through a `Writer`, which logs it, and with `--dry-run` performs none of them.
//! Everything posted carries a hidden marker, so a rerun finds what it posted before and edits it,
//! and Ratchet's output is told apart from people's. Nothing read here changes a ruling.

use crate::{Gh, brief, contexts, draft, inline, labels, reviewers, threads};
use client::plugin::{self, Plugin};
use client::protocol::CommandDef;
use client::{Error, Result};
use ratchet_http::Request;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// The commands this module answers, under `ratchet github`.
pub(crate) const COMMANDS: [&str; 9] = [
    "brief",
    "draft",
    "inline",
    "threads",
    "reply",
    "labels",
    "reviewers",
    "contexts",
    "surface",
];

/// The parts `surface` runs, in this order, unless `[github.surface] parts` names others.
const PARTS: [&str; 7] = [
    "inline",
    "brief",
    "threads",
    "labels",
    "contexts",
    "draft",
    "reviewers",
];

pub(crate) fn commands() -> Vec<CommandDef> {
    let c = |name: &str, about: &str| CommandDef {
        name: name.into(),
        about: about.into(),
    };
    vec![
        c(
            "brief",
            "post or edit the brief on --pr N, rendered from the ledger, with an update note [--dry-run]",
        ),
        c(
            "draft",
            "keep --pr N a draft until its line's person says ready, then mark it ready for review [--dry-run]",
        ),
        c(
            "inline",
            "one COMMENT review with an inline comment per open blocking finding on --pr N [--dry-run]",
        ),
        c(
            "threads",
            "resolve the threads of findings the ledger shows fixed on --pr N [--dry-run]",
        ),
        c(
            "reply",
            "reply --pr N --body T [--to ID | --finding F] [--key K]: a marked reply [--dry-run]",
        ),
        c(
            "labels",
            "labels --pr N by state, or labels --check|--create for the repository [--dry-run]",
        ),
        c(
            "reviewers",
            "reviewers <pr> [--dry-run]: request human reviewers by code area",
        ),
        c(
            "contexts",
            "the configured commit status contexts on --pr N's head [--dry-run]",
        ),
        c(
            "surface",
            "all of it, for --pr N or every open pull request [--dry-run]",
        ),
    ]
}

/// The pull request a command names: `--pr N`, or the first positional.
fn pr_number(pos: &[String], opts: &BTreeMap<String, String>) -> Result<Option<u64>> {
    match opts.get("pr").or_else(|| pos.first()) {
        None => Ok(None),
        Some(n) => n
            .trim_start_matches('#')
            .parse()
            .map(Some)
            .map_err(|_| Error::new(format!("`{n}` isn't a pull request number"))),
    }
}

fn need_pr(n: Option<u64>) -> Result<u64> {
    n.ok_or_else(|| Error::new("which pull request? Pass --pr N"))
}

pub(crate) fn run(cmd: &str, p: &mut Plugin, http: &dyn ratchet_http::Http) -> Result<Json> {
    let (pos, opts) = plugin::flags(&p.args(), &["dry-run", "check", "create"]);
    let dry = opts.contains_key("dry-run");
    let gh = Gh::new(p, http, &opts)?;
    let mut w = Writer::new(&gh, dry);
    let n = pr_number(&pos, &opts)?;
    let mut out = match cmd {
        "labels" if opts.contains_key("check") || opts.contains_key("create") => {
            labels::ensure(p, &mut w, opts.contains_key("create"))?
        }
        "reply" => threads::reply(p, &mut w, need_pr(n)?, &opts)?,
        "surface" => match n {
            Some(n) => one(p, &mut w, n, &parts(p)?)?,
            None => every(p, &mut w)?,
        },
        part => one(p, &mut w, need_pr(n)?, &[part.to_string()])?,
    };
    if let Some(o) = out.as_object_mut() {
        o.insert("dry_run".into(), json!(dry));
        o.insert("writes".into(), Json::Array(w.log));
    }
    Ok(out)
}

fn parts(p: &Plugin) -> Result<Vec<String>> {
    let given = list(section(p, "surface"), "parts");
    let parts = given.unwrap_or_else(|| PARTS.iter().map(|s| s.to_string()).collect());
    if let Some(bad) = parts.iter().find(|x| !PARTS.contains(&x.as_str())) {
        return Err(Error::new(format!(
            "[github.surface] parts names `{bad}`; the parts are {PARTS:?}"
        )));
    }
    Ok(parts)
}

/// Every open pull request into the commons' branch.
fn every(p: &mut Plugin, w: &mut Writer<'_>) -> Result<Json> {
    let branch = crate::branch(p)?;
    let parts = parts(p)?;
    let mut done = Vec::new();
    for pr in pages(w.gh, "/pulls?state=open")? {
        let (Some(n), Some(base)) = (
            pr.get("number").and_then(Json::as_u64),
            pr.pointer("/base/ref").and_then(Json::as_str),
        ) else {
            continue;
        };
        if base != branch {
            continue;
        }
        match one(p, w, n, &parts) {
            Ok(v) => done.push(v),
            Err(e) => p.say(format!("#{n}: skipped: {e}"))?,
        }
    }
    if done.is_empty() {
        p.say(format!("no open pull requests into {branch}"))?;
    }
    Ok(json!({ "pulls": done }))
}

/// One pull request: the parts named, in the order given.
fn one(p: &mut Plugin, w: &mut Writer<'_>, n: u64, parts: &[String]) -> Result<Json> {
    let pr = Pr::read(w.gh, n)?;
    let mut rec = brief::Record::gather(p, &pr.head)?;
    rec.pre_existing =
        brief::Record::pre_existing(p, &crate::signals::reference(w.gh, n), &pr.head);
    let marks = Marks::of(p)?;
    let placed = inline::placements(&rec, &pr.files);
    let mut out = json!({ "pr": n, "head": pr.head });
    for part in parts {
        let v = match part.as_str() {
            "inline" => inline::run(p, w, &pr, &rec, &marks, &placed)?,
            "brief" => brief::run(p, w, &pr, &rec, &marks, &placed)?,
            "threads" => threads::resolve(p, w, &pr, &rec, &marks)?,
            "labels" => labels::apply(p, w, &pr, &rec)?,
            "contexts" => contexts::run(p, w, &pr, &rec)?,
            "draft" => draft::run(p, w, &pr, &rec, &marks)?,
            "reviewers" => reviewers::run(p, w, &pr, &rec)?,
            other => return Err(Error::new(format!("no part `{other}`"))),
        };
        if let Some(o) = out.as_object_mut() {
            o.insert(part.clone(), v);
        }
    }
    Ok(out)
}

/// The hidden markers on everything posted: `<!-- ratchet:brief -->`, `<!-- ratchet:finding F3a9c -->`.
pub(crate) struct Marks {
    prefix: String,
    /// The brief's own marker's name, `[github.brief] marker`.
    pub(crate) brief: String,
    /// The update notes' marker's name, `[github.notes] marker`.
    pub(crate) note: String,
}

/// A marker's name: what goes between `<!--` and `-->`, so nothing that ends a comment.
fn marker_name(v: &str, what: &str) -> Result<String> {
    let ok = !v.is_empty()
        && v.len() <= 64
        && !v.contains("--")
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '_' | '/' | '-'));
    if ok {
        Ok(v.to_string())
    } else {
        Err(Error::new(format!(
            "{what} `{v}` isn't a marker: letters, digits and `:._/-`, no `--`, at most 64"
        )))
    }
}

impl Marks {
    pub(crate) fn of(p: &Plugin) -> Result<Marks> {
        let prefix = marker_name(
            &text(section(p, "surface"), "marker", "ratchet"),
            "[github.surface] marker",
        )?;
        let brief = marker_name(
            &text(section(p, "brief"), "marker", &format!("{prefix}:brief")),
            "[github.brief] marker",
        )?;
        let note = marker_name(
            &text(section(p, "notes"), "marker", &format!("{prefix}:note")),
            "[github.notes] marker",
        )?;
        Ok(Marks {
            prefix,
            brief,
            note,
        })
    }

    /// `<!-- name -->`.
    pub(crate) fn tag(name: &str) -> String {
        format!("<!-- {name} -->")
    }

    /// `<!-- ratchet:kind key -->`.
    pub(crate) fn keyed(&self, kind: &str, key: &str) -> String {
        format!("<!-- {}:{kind} {key} -->", self.prefix)
    }

    /// The key of a body's `<!-- ratchet:kind key -->`, which Ratchet puts on its first line: a person
    /// quoting one further down doesn't make their comment Ratchet's.
    pub(crate) fn key_in<'b>(&self, body: &'b str, kind: &str) -> Option<&'b str> {
        let open = format!("<!-- {}:{kind} ", self.prefix);
        let rest = body.lines().next()?.strip_prefix(&open)?;
        let end = rest.find(" -->")?;
        rest.get(..end)
    }

    /// Whether a body is the comment a tag marks: the tag is its first line.
    pub(crate) fn starts(body: &str, name: &str) -> bool {
        body.lines().next() == Some(Self::tag(name).as_str())
    }
}

/// Every write a command makes, logged; with `--dry-run`, said and not sent.
pub(crate) struct Writer<'a> {
    pub(crate) gh: &'a Gh<'a>,
    pub(crate) dry: bool,
    pub(crate) log: Vec<Json>,
}

impl<'a> Writer<'a> {
    fn new(gh: &'a Gh<'a>, dry: bool) -> Writer<'a> {
        Writer {
            gh,
            dry,
            log: Vec::new(),
        }
    }

    fn note(
        &mut self,
        p: &mut Plugin,
        what: &str,
        method: &str,
        target: &str,
        body: &Json,
    ) -> Result<()> {
        if self.dry {
            p.say(format!("dry-run: would {what} ({method} {target})"))?;
            if let Some(text) = body.get("body").and_then(Json::as_str) {
                for line in text.lines() {
                    p.say(format!("    {line}"))?;
                }
            }
        }
        self.log.push(json!({
            "what": what, "method": method, "path": target, "body": body, "sent": !self.dry,
        }));
        Ok(())
    }

    /// A REST write under `/repos/{repo}`. None when it is a dry run.
    pub(crate) fn rest(
        &mut self,
        p: &mut Plugin,
        method: &str,
        path: &str,
        body: Option<Json>,
        what: &str,
    ) -> Result<Option<Json>> {
        self.note(p, what, method, path, body.as_ref().unwrap_or(&Json::Null))?;
        if self.dry {
            return Ok(None);
        }
        self.gh.call(method, path, body).map(Some)
    }

    /// A GraphQL mutation. None when it is a dry run.
    pub(crate) fn mutate(
        &mut self,
        p: &mut Plugin,
        query: &str,
        variables: Json,
        what: &str,
    ) -> Result<Option<Json>> {
        let body = json!({ "query": query, "variables": variables });
        self.note(p, what, "POST", "graphql", &body)?;
        if self.dry {
            return Ok(None);
        }
        graphql(self.gh, query, variables).map(Some)
    }
}

/// GitHub's GraphQL endpoint, beside the REST API: `/graphql`, or `/api/graphql` for GitHub
/// Enterprise's `/api/v3`.
fn graphql_url(gh: &Gh<'_>) -> String {
    match gh.api.strip_suffix("/api/v3") {
        Some(host) => format!("{host}/api/graphql"),
        None => format!("{}/graphql", gh.api),
    }
}

/// A GraphQL request's `data`, or its errors.
pub(crate) fn graphql(gh: &Gh<'_>, query: &str, variables: Json) -> Result<Json> {
    let url = graphql_url(gh);
    let request = Request {
        method: "POST".into(),
        url,
        headers: vec![
            ("Accept".into(), "application/vnd.github+json".into()),
            ("Authorization".into(), format!("Bearer {}", gh.token)),
            ("User-Agent".into(), "ratchet-github".into()),
            ("Content-Type".into(), "application/json".into()),
        ],
        body: Some(json!({ "query": query, "variables": variables }).to_string()),
    };
    let v = ratchet_http::json(gh.http, &request).map_err(Error::new)?;
    if let Some(errors) = v.get("errors").filter(|e| !e.is_null()) {
        return Err(Error::new(format!(
            "GitHub's GraphQL API refused: {errors}"
        )));
    }
    Ok(v.get("data").cloned().unwrap_or(Json::Null))
}

/// The owner and name of the repository, for GraphQL.
pub(crate) fn owner_name(gh: &Gh<'_>) -> (String, String) {
    match gh.repo.split_once('/') {
        Some((o, n)) => (o.to_string(), n.to_string()),
        None => (gh.repo.clone(), String::new()),
    }
}

/// Every item of a REST list, page by page, up to 30 pages of 100.
pub(crate) fn pages(gh: &Gh<'_>, path: &str) -> Result<Vec<Json>> {
    let sep = if path.contains('?') { '&' } else { '?' };
    let mut all = Vec::new();
    for page in 1..=30 {
        let v = gh.call("GET", &format!("{path}{sep}per_page=100&page={page}"), None)?;
        let items = v.as_array().cloned().unwrap_or_default();
        let n = items.len();
        all.extend(items);
        if n < 100 {
            break;
        }
    }
    Ok(all)
}

/// A file a pull request changes, as GitHub lists it.
#[derive(Clone, Debug, Default)]
pub(crate) struct File {
    pub(crate) path: String,
    pub(crate) additions: u64,
    pub(crate) deletions: u64,
    /// The unified diff's hunks, when GitHub gives them: not for binary or very large files.
    pub(crate) patch: Option<String>,
}

/// A pull request, as GitHub has it now.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pr {
    pub(crate) number: u64,
    pub(crate) head: String,
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) files: Vec<File>,
    /// Whether it is a draft, and its GraphQL node id, for the `draft` part.
    pub(crate) draft: bool,
    pub(crate) node_id: String,
}

impl Pr {
    pub(crate) fn read(gh: &Gh<'_>, n: u64) -> Result<Pr> {
        let v = gh.call("GET", &format!("/pulls/{n}"), None)?;
        let head = v
            .pointer("/head/sha")
            .and_then(Json::as_str)
            .ok_or_else(|| Error::new(format!("pull request {n} came back without a head")))?
            .to_string();
        let files = pages(gh, &format!("/pulls/{n}/files"))?
            .iter()
            .map(|f| File {
                path: f
                    .get("filename")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                additions: f.get("additions").and_then(Json::as_u64).unwrap_or(0),
                deletions: f.get("deletions").and_then(Json::as_u64).unwrap_or(0),
                patch: f.get("patch").and_then(Json::as_str).map(str::to_string),
            })
            .collect();
        Ok(Pr {
            number: n,
            head,
            title: v
                .get("title")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            author: v
                .pointer("/user/login")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            files,
            draft: v.get("draft").and_then(Json::as_bool) == Some(true),
            node_id: v
                .get("node_id")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
        })
    }

    /// The login of a pull request's author.
    pub(crate) fn author_of(gh: &Gh<'_>, n: u64) -> Result<String> {
        let v = gh.call("GET", &format!("/pulls/{n}"), None)?;
        Ok(v.pointer("/user/login")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string())
    }

    /// The head GitHub has now, read again right before a write that must not go to a stale head.
    pub(crate) fn head_now(gh: &Gh<'_>, n: u64) -> Result<String> {
        gh.pr(n).map(|(sha, _)| sha)
    }
}

/// A subsection of `[github]`: `[github.brief]`, `[github.notes]`, ...
pub(crate) fn section<'b>(p: &'b Plugin, name: &str) -> &'b Json {
    p.config().get(name).unwrap_or(&Json::Null)
}

/// A string setting, or its default.
pub(crate) fn text(v: &Json, key: &str, default: &str) -> String {
    v.get(key)
        .and_then(Json::as_str)
        .unwrap_or(default)
        .to_string()
}

/// A boolean setting, or its default.
pub(crate) fn flag(v: &Json, key: &str, default: bool) -> bool {
    v.get(key).and_then(Json::as_bool).unwrap_or(default)
}

/// A number setting, or its default.
pub(crate) fn number(v: &Json, key: &str, default: u64) -> u64 {
    v.get(key).and_then(Json::as_u64).unwrap_or(default)
}

/// A list of strings, a single string taken as a list of one.
pub(crate) fn list(v: &Json, key: &str) -> Option<Vec<String>> {
    match v.get(key)? {
        Json::String(s) => Some(vec![s.clone()]),
        Json::Array(a) => Some(
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect(),
        ),
        _ => None,
    }
}

/// Text cut to at most `max` visible characters, with an ellipsis where it was cut.
pub(crate) fn cap(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// A short digest of text, for keys in markers.
pub(crate) fn key_of(text: &str) -> String {
    let d = client::hmac::content_digest(text.as_bytes());
    let hex = d.strip_prefix("sha256:").unwrap_or(&d);
    hex.get(..12).unwrap_or(hex).to_string()
}

/// A ledger id as people see it: ten hex digits of the hash, after the algorithm's number, as
/// `ratchet status` shows it.
pub(crate) fn short_id(id: &str) -> &str {
    crate::short(id.get(2..).unwrap_or(id))
}

/// A path segment for a URL: everything but unreserved characters percent-encoded.
pub(crate) fn url_part(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn markers_and_caps() {
        assert!(marker_name("ratchet:brief", "x").is_ok());
        assert!(marker_name("a--b", "x").is_err());
        assert!(marker_name("a>b", "x").is_err());
        let m = Marks {
            prefix: "rx".into(),
            brief: "rx:brief".into(),
            note: "rx:note".into(),
        };
        let body = format!("{}\nmore", m.keyed("finding", "F3a9c"));
        assert_eq!(m.key_in(&body, "finding"), Some("F3a9c"));
        assert_eq!(m.key_in(&body, "reply"), None);
        // Quoted further down, it doesn't make a person's comment Ratchet's.
        assert_eq!(m.key_in(&format!("I saw\n> {body}"), "finding"), None);
        assert!(Marks::starts("<!-- rx:brief -->\nx", "rx:brief"));
        assert!(!Marks::starts("x\n<!-- rx:brief -->", "rx:brief"));
        assert_eq!(cap("abcdef", 4), "abc…");
        assert_eq!(cap("abc", 4), "abc");
        assert_eq!(url_part("review only"), "review%20only");
        assert_eq!(short_id("01595be5ca8f00"), "595be5ca8f");
    }
}
