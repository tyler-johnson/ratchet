//! `ratchet-github`: GitHub as a mirror. A commit status named `ratchet` on a pull request's head and
//! one summary comment, both from the core's summary; the two-file workflow; `sign`, which CI's
//! signing job runs behind the guard, for the `tests` obligation or, with `--checks`, for each frozen
//! check's and reproduction's job, which `checks` lists for the test workflow's matrix; and an
//! `after-sync` hook that starts the `ratchet` workflow so a
//! status shows approvals right away. Nothing read from GitHub changes a ruling; a review there is not a
//! signature.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod approvals;
pub mod signals;
pub mod workflow;

// The review surface: a brief, update notes, inline comments, threads, labels, reviewers, contexts.
mod brief;
mod contexts;
mod draft;
mod inline;
mod labels;
mod reviewers;
mod surface;
mod threads;
mod ui;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, VERSION};
use client::{Error, Result};
use ratchet_http::{Http, Request};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// What marks the one summary comment.
pub const MARKER: &str = "<!-- ratchet:summary -->";

/// Serves one request, with the real client.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    serve_with(io, env, &ratchet_http::Ureq::new());
}

/// Serves one request with an HTTP client: tests pass a fake.
pub fn serve_with(io: &mut dyn Io, env: &BTreeMap<String, String>, http: &dyn Http) {
    plugin::serve(io, env, |p| handle(p, http));
}

fn describe() -> Json {
    let c = |name: &str, about: &str| CommandDef {
        name: name.into(),
        about: about.into(),
    };
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "github".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![
            c(
                "status",
                "set the `ratchet` commit status for --pr N or --sha S",
            ),
            c("comment", "post or edit the one summary comment on --pr N"),
            c(
                "refresh",
                "both, for every open pull request into the commons' branch",
            ),
            c("init-workflow", "write ratchet-test.yml and ratchet.yml"),
            c(
                "sign",
                "CI's signing step: check the run, guard the workflow, draft the evidence; --checks: per check",
            ),
            c(
                "checks",
                "the test workflow's matrix for --sha S: a job per frozen check and reproduction",
            ),
            c(
                "signals",
                "one pass: what happened on GitHub since each pull request's last round, as work",
            ),
            c(
                "approvals",
                "one pass: mirror your own GitHub approvals, or reflect the ledger's ([github.approvals])",
            ),
        ]
        .into_iter()
        .chain(surface::commands())
        .collect(),
        hooks: vec!["after-sync".into()],
        config: Some("github".into()),
        emits: vec![
            "evidence".into(),
            signals::KIND.into(),
            "ruling/approve".into(),
            "ruling/veto".into(),
            "share".into(),
        ],
        queries: vec!["ui".into()],
        ..Default::default()
    })
}

fn handle(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "hook" if p.field("hook") == Some("after-sync") => after_sync(p, http),
        "hook" => Ok(json!({})),
        "query" if p.field("method") == Some("ui") => ui::panels(p, http),
        "command" => {
            let (pos, opts) =
                plugin::flags(&p.args(), &["force", "checks", "no-checks", "once", "mark"]);
            match p.field("command").unwrap_or("") {
                "status" => status(p, http, &opts),
                "comment" => comment(p, http, &opts),
                "refresh" => refresh(p, http),
                "init-workflow" => init_workflow(p, &opts),
                "sign" => sign(p, http, &opts),
                "checks" => checks(p, &opts),
                "signals" => signals::run(p, http, &opts),
                "approvals" => approvals::run(p, http, &pos, &opts),
                c if surface::COMMANDS.contains(&c) => {
                    let c = c.to_string();
                    surface::run(&c, p, http)
                }
                other => Err(Error::new(format!("no `github {other}`"))),
            }
        }
        other => Err(Error::new(format!(
            "ratchet-github doesn't answer `{other}`"
        ))),
    }
}

pub(crate) struct Gh<'a> {
    http: &'a dyn Http,
    api: String,
    pub(crate) repo: String,
    token: String,
}

/// `owner/name` from a remote URL: `https://github.com/o/n(.git)`, `git@github.com:o/n(.git)`.
pub fn slug_of_url(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let rest = url
        .split_once("github.com/")
        .or_else(|| url.split_once("github.com:"))
        .map(|(_, r)| r)?;
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut parts = rest.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    (!owner.is_empty() && !name.is_empty() && parts.next().is_none())
        .then(|| format!("{owner}/{name}"))
}

fn remote_url(p: &Plugin) -> Option<String> {
    let repo = p.field("repo")?;
    let out = std::process::Command::new("git")
        .args(["-C", repo, "remote", "get-url", "origin"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

impl<'a> Gh<'a> {
    pub(crate) fn new(
        p: &Plugin,
        http: &'a dyn Http,
        opts: &BTreeMap<String, String>,
    ) -> Result<Gh<'a>> {
        let slug = opts
            .get("repo")
            .cloned()
            .or_else(|| {
                p.config()
                    .get("repo")
                    .and_then(Json::as_str)
                    .map(str::to_string)
            })
            .or_else(|| p.var("GITHUB_REPOSITORY").map(str::to_string))
            .or_else(|| remote_url(p).and_then(|u| slug_of_url(&u)))
            .ok_or_else(|| {
                Error::new("which GitHub repository? Pass --repo owner/name, or set [github] repo")
            })?;
        let token = p
            .var("GITHUB_TOKEN")
            .ok_or_else(|| Error::new("GITHUB_TOKEN isn't set"))?
            .to_string();
        let api = p
            .var("GITHUB_API_URL")
            .unwrap_or("https://api.github.com")
            .trim_end_matches('/')
            .to_string();
        Ok(Gh {
            http,
            api,
            repo: slug,
            token,
        })
    }

    fn req(&self, method: &str, path: &str, body: Option<Json>) -> Request {
        let mut headers = vec![
            (
                "Accept".to_string(),
                "application/vnd.github+json".to_string(),
            ),
            (
                "Authorization".to_string(),
                format!("Bearer {}", self.token),
            ),
            ("X-GitHub-Api-Version".to_string(), "2022-11-28".to_string()),
            ("User-Agent".to_string(), "ratchet-github".to_string()),
        ];
        if body.is_some() {
            headers.push(("Content-Type".to_string(), "application/json".to_string()));
        }
        Request {
            method: method.into(),
            url: format!("{}/repos/{}{path}", self.api, self.repo),
            headers,
            body: body.map(|b| b.to_string()),
        }
    }

    pub(crate) fn call(&self, method: &str, path: &str, body: Option<Json>) -> Result<Json> {
        ratchet_http::json(self.http, &self.req(method, path, body)).map_err(Error::new)
    }

    fn pr(&self, n: u64) -> Result<(String, String)> {
        let v = self.call("GET", &format!("/pulls/{n}"), None)?;
        let sha = v.pointer("/head/sha").and_then(Json::as_str);
        let base = v.pointer("/base/ref").and_then(Json::as_str);
        match (sha, base) {
            (Some(s), Some(b)) => Ok((s.to_string(), b.to_string())),
            _ => Err(Error::new(format!(
                "pull request {n} came back without a head"
            ))),
        }
    }

    pub(crate) fn set_status(
        &self,
        sha: &str,
        state: &str,
        description: &str,
        context: &str,
        url: Option<&str>,
    ) -> Result<()> {
        let mut body = json!({ "state": state, "description": description, "context": context });
        if let (Some(u), Some(fields)) = (url, body.as_object_mut()) {
            fields.insert("target_url".into(), json!(u));
        }
        self.call("POST", &format!("/statuses/{sha}"), Some(body))
            .map(|_| ())
    }

    fn upsert_comment(&self, n: u64, body: &str) -> Result<&'static str> {
        let list = self.call("GET", &format!("/issues/{n}/comments?per_page=100"), None)?;
        let mine = list.as_array().and_then(|a| {
            a.iter().find(|c| {
                c.get("body")
                    .and_then(Json::as_str)
                    .is_some_and(|b| b.contains(MARKER))
            })
        });
        match mine {
            Some(c) if c.get("body").and_then(Json::as_str) == Some(body) => Ok("unchanged"),
            Some(c) => {
                let id = c
                    .get("id")
                    .and_then(Json::as_u64)
                    .ok_or_else(|| Error::new("a comment without an id"))?;
                self.call(
                    "PATCH",
                    &format!("/issues/comments/{id}"),
                    Some(json!({ "body": body })),
                )?;
                Ok("updated")
            }
            None => {
                self.call(
                    "POST",
                    &format!("/issues/{n}/comments"),
                    Some(json!({ "body": body })),
                )?;
                Ok("posted")
            }
        }
    }
}

fn run_url(p: &Plugin) -> Option<String> {
    Some(format!(
        "{}/{}/actions/runs/{}",
        p.var("GITHUB_SERVER_URL")?,
        p.var("GITHUB_REPOSITORY")?,
        p.var("GITHUB_RUN_ID")?
    ))
}

pub(crate) fn short(s: &str) -> &str {
    s.get(..10).unwrap_or(s)
}

/// The line naming the intent an agent's proposal works under, if it does: from `intent` events.
fn intent_line(p: &mut Plugin, summary: &Json) -> Result<Option<String>> {
    let Some(share) = summary.get("share").and_then(Json::as_str) else {
        return Ok(None);
    };
    let intents = p.ask("events", json!({ "kind": "intent", "trusted": true }))?;
    Ok(intents.as_array().and_then(|all| {
        all.iter()
            .find(|e| e.pointer("/body/share").and_then(Json::as_str) == Some(share))
            .map(|e| {
                format!(
                    "intent {}, refined by {}",
                    e.pointer("/body/issue")
                        .and_then(Json::as_str)
                        .unwrap_or("?"),
                    e.get("seat").and_then(Json::as_str).unwrap_or("?")
                )
            })
    }))
}

/// At most 140 characters, for a commit status.
fn headline(s: &Json) -> String {
    let id = s.get("short").and_then(Json::as_str).unwrap_or("?");
    let text = match s.get("state").and_then(Json::as_str) {
        Some("landed") => "landed".to_string(),
        Some("open") => "open: may land".to_string(),
        _ => {
            let missing: Vec<&str> = s
                .get("missing")
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            format!("closed: {}", missing.join("; "))
        }
    };
    let text = format!("{text} ({id})");
    if text.chars().count() <= 140 {
        return text;
    }
    let cut: String = text.chars().take(137).collect();
    format!("{cut}...")
}

/// Text someone else wrote, as Markdown that shows it as text: no links, images, HTML, emphasis or
/// table breaks of theirs.
fn markdown_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().take(140) {
        match c {
            '\n' | '\r' | '\t' => out.push(' '),
            '\\' | '`' | '*' | '_' | '[' | ']' | '(' | ')' | '<' | '>' | '#' | '|' | '!' | '~' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn markdown(s: &Json, intent: Option<&str>, proof: Option<&str>) -> String {
    let get = |k: &str| s.get(k).and_then(Json::as_str).unwrap_or("");
    let state = match get("state") {
        "landed" => "landed",
        "open" => "open, may land",
        _ => "closed",
    };
    let mut out = vec![
        format!("{MARKER}\n### Ratchet: {state} `{}`", get("short")),
        String::new(),
        format!(
            "Proposal `{}` on `{}` by `{}`{}, changing {} file(s).",
            get("short"),
            get("commons"),
            get("author"),
            s.get("revision")
                .and_then(Json::as_str)
                .map(|r| format!(" at `{}`", short(r)))
                .unwrap_or_default(),
            s.get("files").and_then(Json::as_u64).unwrap_or(0)
        ),
    ];
    if let Some(i) = intent {
        out.push(String::new());
        out.push(format!("Works {i}: an agent's change, under that member's grant, so their approval doesn't count."));
    }
    out.push(String::new());
    let obligations = s
        .get("obligations")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    if !obligations.is_empty() {
        out.push("| Obligation | State | Evidence |".into());
        out.push("| --- | --- | --- |".into());
        for o in &obligations {
            let ev: Vec<String> = o
                .get("evidence")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .map(|e| {
                            format!(
                                "{} `{}` by `{}`{}",
                                e.get("result").and_then(Json::as_str).unwrap_or(""),
                                e.get("kind").and_then(Json::as_str).unwrap_or(""),
                                e.get("by").and_then(Json::as_str).unwrap_or(""),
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
            let about = o
                .get("about")
                .and_then(Json::as_str)
                .filter(|a| !a.is_empty())
                .map(|a| format!(": {}", markdown_text(a)))
                .unwrap_or_default();
            out.push(format!(
                "| `{}`{about} | {}{} | {} |",
                o.get("name").and_then(Json::as_str).unwrap_or(""),
                o.get("state").and_then(Json::as_str).unwrap_or(""),
                if o.get("marked").and_then(Json::as_bool) == Some(true) {
                    " (marked)"
                } else {
                    ""
                },
                if ev.is_empty() {
                    "none".into()
                } else {
                    ev.join("<br>")
                }
            ));
        }
        out.push(String::new());
    }
    let rulings: Vec<String> = s
        .get("rulings")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .map(|r| {
                    format!(
                        "`{}` by `{}`{}",
                        r.get("action").and_then(Json::as_str).unwrap_or(""),
                        r.get("by").and_then(Json::as_str).unwrap_or(""),
                        if r.get("author").and_then(Json::as_bool) == Some(true) {
                            " (author)"
                        } else {
                            ""
                        }
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    out.push(format!(
        "Rulings: {}",
        if rulings.is_empty() {
            "none".into()
        } else {
            rulings.join(", ")
        }
    ));
    let missing: Vec<&str> = s
        .get("missing")
        .and_then(Json::as_array)
        .map(|a| a.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    if !missing.is_empty() {
        out.push(String::new());
        out.push("Missing:".into());
        out.extend(missing.iter().map(|m| format!("- {m}")));
    }
    if let Some(pr) = proof {
        out.push(String::new());
        out.push(format!("Proof: {pr}"));
    }
    out.push(String::new());
    out.push(
        "_Approvals are signed ratchet events (`ratchet approve`), not GitHub reviews. This status mirrors the \
         ledger; it decides nothing._"
            .into(),
    );
    out.join("\n")
}

/// What GitHub should show for a commit: `(state, description, comment)`.
fn verdict_for(
    p: &mut Plugin,
    sha: &str,
    opts: &BTreeMap<String, String>,
) -> Result<(&'static str, String, String)> {
    let s = p.ask("status", json!({ "revision": sha }))?;
    if s.is_null() {
        let text = format!(
            "no proposal for {}: its author runs `ratchet propose` and `ratchet sync`",
            short(sha)
        );
        return Ok((
            "pending",
            text.clone(),
            format!("{MARKER}\n### Ratchet: no proposal\n\n{text}."),
        ));
    }
    let state = match s.get("state").and_then(Json::as_str) {
        Some("open" | "landed") => "success",
        _ if s.get("blocked").and_then(Json::as_bool) == Some(true) => "failure",
        _ => "pending",
    };
    let mut head = headline(&s);
    if state == "success"
        && s.get("state").and_then(Json::as_str) == Some("open")
        && land(p)? == "github"
    {
        head = head.replacen("open: may land", "open: merge on GitHub", 1);
    }
    let intent = intent_line(p, &s)?;
    let comment = markdown(
        &s,
        intent.as_deref(),
        opts.get("proof-url").map(String::as_str),
    );
    Ok((state, head, comment))
}

/// How the team lands (`[github] land`): `ratchet` (the default), where `ratchet land` makes the block
/// and pushes the branch, which GitHub reads as the pull request merged; or `github`, where people merge
/// there once `ratchet` is `success`, and CI's `observe` records the push as the landing where the kernel
/// matches it.
pub(crate) fn land(p: &Plugin) -> Result<&'static str> {
    match p.config().get("land").and_then(Json::as_str) {
        None | Some("ratchet") => Ok("ratchet"),
        Some("github") => Ok("github"),
        Some(other) => Err(Error::new(format!(
            "[github] land is `ratchet` or `github`, not `{other}`"
        ))),
    }
}

pub(crate) fn context(p: &Plugin) -> String {
    p.config()
        .get("context")
        .and_then(Json::as_str)
        .unwrap_or("ratchet")
        .to_string()
}

fn status(p: &mut Plugin, http: &dyn Http, opts: &BTreeMap<String, String>) -> Result<Json> {
    let gh = Gh::new(p, http, opts)?;
    let sha = match (opts.get("sha"), opts.get("pr")) {
        (Some(s), _) => s.clone(),
        (None, Some(n)) => {
            gh.pr(n.parse().map_err(|_| Error::new("--pr takes a number"))?)?
                .0
        }
        _ => return Err(Error::new("--pr <number> or --sha <commit>")),
    };
    let (state, desc, _) = verdict_for(p, &sha, opts)?;
    let url = opts.get("url").cloned().or_else(|| run_url(p));
    gh.set_status(&sha, state, &desc, &context(p), url.as_deref())?;
    p.say(format!("{} {}: {state}: {desc}", gh.repo, short(&sha)))?;
    Ok(json!({ "state": state }))
}

fn comment(p: &mut Plugin, http: &dyn Http, opts: &BTreeMap<String, String>) -> Result<Json> {
    let gh = Gh::new(p, http, opts)?;
    let n: u64 = opts
        .get("pr")
        .ok_or_else(|| Error::new("a comment needs --pr"))?
        .parse()
        .map_err(|_| Error::new("--pr takes a number"))?;
    let sha = match opts.get("sha") {
        Some(s) => s.clone(),
        None => gh.pr(n)?.0,
    };
    let (_, _, body) = verdict_for(p, &sha, opts)?;
    let did = gh.upsert_comment(n, &body)?;
    p.say(format!("#{n}: comment {did}"))?;
    Ok(json!({ "comment": did }))
}

fn branch(p: &mut Plugin) -> Result<String> {
    let ledger = p.ask("ledger", json!({}))?;
    let commons = p.field("commons").unwrap_or("main").to_string();
    Ok(ledger
        .pointer(&format!("/settings/{commons}/branch"))
        .and_then(Json::as_str)
        .unwrap_or(&commons)
        .to_string())
}

/// The numbers of the open pull requests into the commons' branch.
pub(crate) fn open_prs(p: &mut Plugin, gh: &Gh<'_>) -> Result<Vec<u64>> {
    let branch = branch(p)?;
    Ok(signals::pages(gh, "/pulls?state=open", None)?
        .iter()
        .filter(|pr| pr.pointer("/base/ref").and_then(Json::as_str) == Some(branch.as_str()))
        .filter_map(|pr| pr.get("number").and_then(Json::as_u64))
        .collect())
}

fn refresh(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    let opts = BTreeMap::new();
    let gh = Gh::new(p, http, &opts)?;
    let branch = branch(p)?;
    let list = gh.call("GET", "/pulls?state=open&per_page=100", None)?;
    let mut n = 0;
    for pr in list.as_array().cloned().unwrap_or_default() {
        let (Some(num), Some(sha), Some(base)) = (
            pr.get("number").and_then(Json::as_u64),
            pr.pointer("/head/sha").and_then(Json::as_str),
            pr.pointer("/base/ref").and_then(Json::as_str),
        ) else {
            continue;
        };
        if base != branch {
            continue;
        }
        match verdict_for(p, sha, &opts) {
            Ok((state, desc, body)) => {
                gh.set_status(sha, state, &desc, &context(p), run_url(p).as_deref())?;
                let c = gh.upsert_comment(num, &body)?;
                p.say(format!("#{num}: {state}, comment {c}"))?;
            }
            Err(e) => p.say(format!("#{num}: skipped: {e}"))?,
        }
        n += 1;
    }
    if n == 0 {
        p.say(format!("no open pull requests into {branch}"))?;
    }
    Ok(json!({ "refreshed": n }))
}

/// After a sync that brought or sent something new: start the `ratchet` workflow, so its `refresh` job
/// sets each pull request's status now, rather than at the next scheduled run.
fn after_sync(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    let polled = poll_on_sync(p, http)?;
    let mut out = dispatch_on_sync(p, http)?;
    if let Some(o) = out.as_object_mut()
        && !polled.is_empty()
    {
        o.insert("drafts".into(), Json::Array(polled));
    }
    Ok(out)
}

/// The polls a team runs after each sync, so `ratchet serve`, which syncs its remote every minute, runs
/// them: `[github.signals] on_sync = true` and `[github.approvals] on_sync = true`, each at most every
/// `every` seconds (120). Their drafts are signed with the user's key, as any hook's are. A poll that
/// fails is said and passed over.
fn poll_on_sync(p: &mut Plugin, http: &dyn Http) -> Result<Vec<Json>> {
    if p.var("GITHUB_TOKEN").is_none() || p.var("GITHUB_ACTIONS").is_some() {
        return Ok(Vec::new());
    }
    let none = BTreeMap::new();
    let now = signals::now(&none)?;
    let mut drafts = Vec::new();
    if signals::due(p, "signals", now)? {
        match signals::run(p, http, &none) {
            Ok(r) => drafts.extend(
                r.get("drafts")
                    .and_then(Json::as_array)
                    .cloned()
                    .unwrap_or_default(),
            ),
            Err(e) => p.say(format!("github: signals: {e}"))?,
        }
    }
    if signals::due(p, "approvals", now)? {
        match approvals::run(p, http, &[], &none) {
            Ok(r) => drafts.extend(
                r.get("drafts")
                    .and_then(Json::as_array)
                    .cloned()
                    .unwrap_or_default(),
            ),
            Err(e) => p.say(format!("github: approvals: {e}"))?,
        }
    }
    Ok(drafts)
}

fn dispatch_on_sync(p: &mut Plugin, http: &dyn Http) -> Result<Json> {
    let data = p.request.get("data").cloned().unwrap_or(Json::Null);
    // Only a sync that sent the remote something new: what others haven't seen yet.
    let sent = data.get("sent").and_then(Json::as_bool) == Some(true);
    if p.var("GITHUB_TOKEN").is_none() || !sent || p.var("GITHUB_ACTIONS").is_some() {
        return Ok(json!({ "dispatched": false }));
    }
    let gh = Gh::new(p, http, &BTreeMap::new())?;
    let branch = branch(p)?;
    gh.call(
        "POST",
        "/actions/workflows/ratchet.yml/dispatches",
        Some(json!({ "ref": branch })),
    )?;
    p.say(format!(
        "github: started the ratchet workflow on {branch}, so statuses show this sync now"
    ))?;
    Ok(json!({ "dispatched": true }))
}

/// Whether another plugin answers a query: null when it isn't installed.
fn answers(p: &mut Plugin, plugin: &str, method: &str) -> Result<bool> {
    Ok(!p
        .ask(
            "query",
            json!({ "plugin": plugin, "method": method, "params": {} }),
        )?
        .is_null())
}

fn init_workflow(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let ledger = p.ask("ledger", json!({}))?;
    let commons = p.field("commons").unwrap_or("main").to_string();
    let branch = branch(p)?;
    let ob = ledger
        .get("obligations")
        .and_then(Json::as_array)
        .and_then(|a| {
            a.iter().find(|o| {
                o.get("commons").and_then(Json::as_str) == Some(commons.as_str())
                    && o.get("command").is_some_and(|c| !c.is_null())
            })
        })
        .cloned()
        .ok_or_else(|| Error::new("no obligation on this commons has a `command` for CI to run"))?;
    let name = ob
        .get("name")
        .and_then(Json::as_str)
        .unwrap_or("tests")
        .to_string();
    let command: Vec<String> = ob
        .get("command")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let environment = p
        .config()
        .get("environment")
        .and_then(Json::as_str)
        .unwrap_or("ratchet-ci")
        .to_string();
    let remote = ledger
        .get("remote")
        .and_then(Json::as_str)
        .unwrap_or("origin")
        .to_string();
    // A job per frozen check and reproduction, when something here freezes checks or finds them, unless
    // the flags say otherwise.
    let checks = if opts.contains_key("no-checks") {
        false
    } else {
        opts.contains_key("checks")
            || answers(p, "flow", "checks")?
            || answers(p, "review", "repros")?
    };
    let root = std::path::PathBuf::from(p.field("repo").unwrap_or("."));
    let files = [
        (
            workflow::TEST_FILE,
            workflow::render_test(&name, &command, &branch, checks),
        ),
        (
            workflow::MAIN_FILE,
            workflow::render_main(&branch, &name, &remote, &environment, checks),
        ),
    ];
    for (file, _) in &files {
        if root.join(file).exists() && !opts.contains_key("force") {
            return Err(Error::new(format!(
                "{} exists; pass --force to replace it",
                root.join(file).display()
            )));
        }
    }
    for (file, text) in &files {
        let path = root.join(file);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, text)?;
        p.say(format!("wrote {}", path.display()))?;
    }
    if checks {
        p.say(
            "ratchet-test.yml also runs each frozen check that names a command, and each open finding's \
             reproduction, as a job of its own, listed by a `plan` job that runs none of the pull request's \
             code; ratchet.yml signs each job's conclusion by a name it computes itself",
        )?;
    }
    p.say(format!(
        "ratchet-test.yml runs the pull request's code with no secrets; ratchet.yml runs as the default branch \
         defines it, and signs. Commit both to the default branch. Then: create the environment `{environment}` \
         with deployment branches \"Selected branches: {branch}\", and put the secrets RATCHET_CI_KEY and \
         LINEAR_API_KEY there, never as repository secrets (those reach every pull request's workflows). Add \
         the variables RATCHET_GIT and RATCHET_REV, and require the status check `ratchet` on {branch}, from \
         GitHub Actions. See crates/cli/README.md."
    ))?;
    Ok(json!({}))
}

/// What `--run-path` and `--pr-head` say of the run, checked before anything is read: a run of another
/// workflow, or of another commit than the pull request's head, signs nothing.
fn check_run(opts: &BTreeMap<String, String>, sha: &str, workflow: &str) -> Result<()> {
    if let Some(run) = opts.get("run-path")
        && run != workflow
    {
        return Err(Error::new(format!(
            "the run came from {run}, not {workflow}: it isn't the test workflow, and nothing was signed"
        )));
    }
    if let Some(head) = opts.get("pr-head")
        && head != sha
    {
        return Err(Error::new(format!(
            "the run is for {sha}, but the pull request's head is {head}: nothing was signed"
        )));
    }
    Ok(())
}

/// Whether CI already gave evidence other than `unable` toward an obligation, by its name or its id.
fn ci_gave(summary: &Json, obligation: &str) -> bool {
    summary
        .get("obligations")
        .and_then(Json::as_array)
        .and_then(|a| {
            a.iter().find(|x| {
                x.get("name").and_then(Json::as_str) == Some(obligation)
                    || x.get("id").and_then(Json::as_str) == Some(obligation)
            })
        })
        .and_then(|x| x.get("evidence"))
        .and_then(Json::as_array)
        .is_some_and(|evs| {
            evs.iter().any(|e| {
                e.get("result").and_then(Json::as_str) != Some("unable")
                    && e.get("by").and_then(Json::as_str) == Some("ci")
            })
        })
}

/// CI's signing step. It signs nothing for a run of another workflow or another commit; it signs
/// `unable`, with the reason, if the pull request changed the test workflow or `ratchet.toml`, or the
/// base's test workflow doesn't run the command the base's `ratchet.toml` gives; otherwise it drafts the
/// run's conclusion as evidence, which the core signs with the CI key it was given. With `--checks`, it
/// signs each frozen check's and reproduction's job instead: see `sign_checks`.
fn sign(p: &mut Plugin, http: &dyn Http, opts: &BTreeMap<String, String>) -> Result<Json> {
    if opts.contains_key("checks") {
        return sign_checks(p, http, opts);
    }
    let o = |k: &str| opts.get(k).cloned();
    let sha = o("sha").ok_or_else(|| Error::new("--sha <head commit>"))?;
    let obligation = o("obligation").unwrap_or_else(|| "tests".into());
    let mut result = o("result").ok_or_else(|| Error::new("--result pass|fail|unable"))?;
    let workflow = o("guard-workflow").unwrap_or_else(|| workflow::TEST_FILE.into());
    check_run(opts, &sha, &workflow)?;
    let s = p.ask("status", json!({ "revision": sha }))?;
    let proposal = s
        .get("id")
        .and_then(Json::as_str)
        .ok_or_else(|| {
            Error::new(format!(
                "no proposal for {}: nothing was signed",
                short(&sha)
            ))
        })?
        .to_string();
    let reason = guard(p, &sha, &obligation, &workflow)?;
    if let Some(r) = &reason {
        p.say(format!("guard: {r}"))?;
        result = "unable".into();
    }
    if ci_gave(&s, &obligation) && reason.is_none() {
        p.say(format!(
            "CI already gave evidence on {} toward `{obligation}`",
            short(&proposal)
        ))?;
        return Ok(json!({ "drafts": [] }));
    }
    let draft = json!({
        "kind": "evidence", "obligation": obligation, "result": result, "proposal": proposal,
        "revision": sha, "note": o("note"), "reason": reason,
    });
    Ok(json!({ "drafts": [draft], "result": result }))
}

/// One job of the test workflow's matrix.
#[derive(Clone, Debug)]
struct Job {
    name: String,
    revision: String,
    command: Vec<String>,
}

/// What one evidence event is signed from: a frozen check, by one job, or a finding's reproduction, by
/// two, the first on the proposal it was found on, the second on the head.
#[derive(Clone, Debug)]
struct Target {
    /// `C1`, or a finding's name.
    label: String,
    /// `check` or `repro`.
    what: &'static str,
    obligation: String,
    proposal: String,
    jobs: Vec<Job>,
}

/// A check's id or a finding's name as it may appear in a job's name.
fn label(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
        .take(16)
        .collect()
}

/// A job's name, computed from what it must run, so a job counts toward one obligation only if its name
/// is exactly the one this computes: `check C1 <key>`, `repro F3a9c before <key>`. The key is a digest of
/// the proposal, the obligation, the job's role, the revision it checks out and the command it runs.
fn job_name(what: &str, label: &str, role: &str, key_of: [&str; 4]) -> String {
    let [proposal, obligation, revision, command] = key_of;
    let digest = client::hmac::content_digest(
        format!("ratchet-github job v1\n{proposal}\n{obligation}\n{role}\n{revision}\n{command}")
            .as_bytes(),
    );
    let hex = digest.strip_prefix("sha256:").unwrap_or(&digest);
    let key = hex.get(..16).unwrap_or(hex);
    if role == "check" {
        format!("{what} {label} {key}")
    } else {
        format!("{what} {label} {role} {key}")
    }
}

fn argv(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The checks and reproductions a proposal's head has to run, from the ledger as this ratchet reads it:
/// `ratchet-flow`'s frozen checks that name a command, and `ratchet-review`'s open blocking findings a
/// reproduction may clear. Nothing here comes from the pull request: the checks are the criteria its
/// intent froze, signed by the refining member, and the reproductions are reviewers' findings.
fn targets(p: &mut Plugin, summary: &Json, sha: &str) -> Result<Vec<Target>> {
    let proposal = summary
        .get("id")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let mut out = Vec::new();
    let checks = p.ask(
        "query",
        json!({ "plugin": "flow", "method": "checks", "params": { "proposal": proposal } }),
    )?;
    for c in checks
        .get("checks")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let command = argv(c.get("command"));
        let obligation = c.get("obligation").and_then(Json::as_str).unwrap_or("");
        if command.is_empty() || obligation.is_empty() {
            continue;
        }
        let id = label(c.get("id").and_then(Json::as_str).unwrap_or(""));
        let line = workflow::command_line(&command);
        out.push(Target {
            label: id.clone(),
            what: "check",
            obligation: obligation.to_string(),
            proposal: proposal.clone(),
            jobs: vec![Job {
                name: job_name("check", &id, "check", [&proposal, obligation, sha, &line]),
                revision: sha.to_string(),
                command,
            }],
        });
    }
    let repros = p.ask(
        "query",
        json!({ "plugin": "review", "method": "repros", "params": { "proposal": proposal } }),
    )?;
    for r in repros
        .get("repros")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let command = argv(r.get("command"));
        let obligation = r.get("obligation").and_then(Json::as_str).unwrap_or("");
        let found_on = r.get("found_on").and_then(Json::as_str).unwrap_or("");
        if command.is_empty() || obligation.is_empty() || found_on.is_empty() {
            continue;
        }
        let name = label(r.get("finding").and_then(Json::as_str).unwrap_or(""));
        let line = workflow::command_line(&command);
        let job = |role: &str, revision: &str| Job {
            name: job_name(
                "repro",
                &name,
                role,
                [&proposal, obligation, revision, &line],
            ),
            revision: revision.to_string(),
            command: command.clone(),
        };
        out.push(Target {
            label: name.clone(),
            what: "repro",
            obligation: obligation.to_string(),
            proposal: proposal.clone(),
            jobs: vec![job("before", found_on), job("after", sha)],
        });
    }
    Ok(out)
}

/// `checks --sha S [--output FILE]`: the test workflow's matrix for a head, one job per frozen check and
/// two per reproduction, as `{"include": [{ job, revision, command }]}`, and how many. With `--output`
/// (the plan job's `$GITHUB_OUTPUT`) it appends `matrix=` and `count=` lines there; else it prints the
/// matrix. It signs nothing and runs nothing.
fn checks(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let sha = opts
        .get("sha")
        .cloned()
        .ok_or_else(|| Error::new("--sha <head commit>"))?;
    let s = p.ask("status", json!({ "revision": sha }))?;
    let found = if s.is_null() {
        p.say(format!("no proposal for {}: no checks to run", short(&sha)))?;
        Vec::new()
    } else {
        targets(p, &s, &sha)?
    };
    let mut include = Vec::new();
    for t in &found {
        for j in &t.jobs {
            p.say(format!(
                "{}: `{}` at {}",
                j.name,
                j.command.join(" "),
                short(&j.revision)
            ))?;
            include.push(json!({
                "job": j.name, "revision": j.revision, "command": workflow::command_line(&j.command),
            }));
        }
    }
    let count = include.len();
    let matrix = json!({ "include": include });
    match opts.get("output") {
        Some(path) => {
            use std::io::Write as _;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?;
            writeln!(f, "matrix={matrix}")?;
            writeln!(f, "count={count}")?;
            p.say(format!("{count} job(s) for {}", short(&sha)))?;
        }
        None => p.say(matrix.to_string())?,
    }
    Ok(json!({ "matrix": matrix, "count": count }))
}

/// A run's jobs, every page, as GitHub lists the latest attempt's.
fn run_jobs(gh: &Gh<'_>, run: u64) -> Result<Vec<Json>> {
    let mut all = Vec::new();
    for page in 1..=10 {
        let v = gh.call(
            "GET",
            &format!("/actions/runs/{run}/jobs?filter=latest&per_page=100&page={page}"),
            None,
        )?;
        let jobs = v
            .get("jobs")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default();
        let total = v.get("total_count").and_then(Json::as_u64).unwrap_or(0);
        let empty = jobs.is_empty();
        all.extend(jobs);
        if empty || all.len() as u64 >= total {
            break;
        }
    }
    Ok(all)
}

/// What a job of the run says, found by the name this side computed: `Ok(true)` for success,
/// `Ok(false)` for failure, else why it says nothing. A job of that name only counts if GitHub reports
/// it for this run and this head, and only if it is the only one.
fn judge(jobs: &[Json], name: &str, run: u64, sha: &str) -> std::result::Result<bool, String> {
    let named: Vec<&Json> = jobs
        .iter()
        .filter(|j| j.get("name").and_then(Json::as_str) == Some(name))
        .collect();
    let ours: Vec<&&Json> = named
        .iter()
        .filter(|j| {
            j.get("run_id").and_then(Json::as_u64) == Some(run)
                && j.get("head_sha").and_then(Json::as_str) == Some(sha)
        })
        .collect();
    match ours.as_slice() {
        [] if named.is_empty() => Err(format!(
            "run {run} has no job named `{name}`: its plan listed other checks, or ran before this one reached \
             the ledger; run the workflow again"
        )),
        [] => Err(format!(
            "the job named `{name}` isn't this run's, for {}",
            short(sha)
        )),
        [one] => {
            let status = one.get("status").and_then(Json::as_str).unwrap_or("");
            match one.get("conclusion").and_then(Json::as_str) {
                _ if status != "completed" => {
                    Err(format!("job `{name}` hasn't finished ({status})"))
                }
                Some("success") => Ok(true),
                Some("failure") => Ok(false),
                other => Err(format!(
                    "job `{name}` concluded {}, which says nothing either way",
                    other.unwrap_or("nothing")
                )),
            }
        }
        many => Err(format!(
            "run {run} has {} jobs named `{name}`, so none of them counts",
            many.len()
        )),
    }
}

/// `sign --checks --run-id R --sha S`: signs one evidence event per frozen check and reproduction of the
/// head's proposal, from the jobs of the test workflow's run R. It reads the run through the API and
/// signs nothing if the run is of another workflow, another commit or not a pull request's; it lists the
/// checks itself, from its own ledger, and finds each one's job by the name it computes, never by
/// anything the pull request's code printed. Each is `pass` or `fail` by its job's conclusion (a
/// reproduction: it must fail where it was found and then pass), or `unable` with why: the pull request
/// changed the test workflow or `ratchet.toml`, no job or more than one has that name, or it concluded
/// neither way. An obligation that doesn't bind the proposal, or one CI already gave evidence on, is
/// passed over.
fn sign_checks(p: &mut Plugin, http: &dyn Http, opts: &BTreeMap<String, String>) -> Result<Json> {
    let sha = opts
        .get("sha")
        .cloned()
        .ok_or_else(|| Error::new("--sha <head commit>"))?;
    let workflow = opts
        .get("guard-workflow")
        .cloned()
        .unwrap_or_else(|| workflow::TEST_FILE.into());
    check_run(opts, &sha, &workflow)?;
    let run: u64 = opts
        .get("run-id")
        .ok_or_else(|| Error::new("--run-id <the test workflow's run>"))?
        .parse()
        .map_err(|_| Error::new("--run-id takes a number"))?;
    let gh = Gh::new(p, http, opts)?;
    let r = gh.call("GET", &format!("/actions/runs/{run}"), None)?;
    let get = |k: &str| r.get(k).and_then(Json::as_str).unwrap_or("");
    if get("path") != workflow {
        return Err(Error::new(format!(
            "run {run} came from {}, not {workflow}: it isn't the test workflow, and nothing was signed",
            get("path")
        )));
    }
    if get("head_sha") != sha || get("event") != "pull_request" {
        return Err(Error::new(format!(
            "run {run} is a {} run for {}, not the pull request's run for {}: nothing was signed",
            get("event"),
            short(get("head_sha")),
            short(&sha)
        )));
    }
    let url = get("html_url").to_string();
    let s = p.ask("status", json!({ "revision": sha }))?;
    if s.get("id").and_then(Json::as_str).is_none() {
        return Err(Error::new(format!(
            "no proposal for {}: nothing was signed",
            short(&sha)
        )));
    }
    let found = targets(p, &s, &sha)?;
    if found.is_empty() {
        p.say(format!(
            "no frozen check or reproduction to sign for {}",
            short(&sha)
        ))?;
        return Ok(json!({ "drafts": [] }));
    }
    let reason = guard_checks(p, &sha, &workflow)?;
    let jobs = match &reason {
        Some(r) => {
            p.say(format!("guard: {r}"))?;
            Vec::new()
        }
        None => run_jobs(&gh, run)?,
    };
    let bound: Vec<String> = s
        .get("obligations")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|o| o.get("id").and_then(Json::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let mut drafts = Vec::new();
    for t in &found {
        let what = format!("{} {}", t.what, t.label);
        if !bound.contains(&t.obligation) {
            p.say(format!(
                "{what}: its obligation doesn't bind {}: its share doesn't list it, its change misses the check's names, or it is an adopted line's revision no member's sync has bound yet: not signed",
                short(&sha)
            ))?;
            continue;
        }
        if reason.is_none() && ci_gave(&s, &t.obligation) {
            p.say(format!("{what}: CI already gave evidence on it"))?;
            continue;
        }
        let said: std::result::Result<bool, String> = match (&reason, t.jobs.as_slice()) {
            (Some(r), _) => Err(r.clone()),
            (None, [one]) => judge(&jobs, &one.name, run, &sha),
            (None, [before, after]) => match judge(&jobs, &before.name, run, &sha) {
                Err(e) => Err(format!("where it was found: {e}")),
                Ok(true) => Err(format!(
                    "the reproduction passes on {}, where it was found: it shows nothing; a member answers it",
                    short(&before.revision)
                )),
                Ok(false) => judge(&jobs, &after.name, run, &sha),
            },
            (None, _) => Err("no job to read".into()),
        };
        let (result, why) = match said {
            Ok(true) => ("pass", None),
            Ok(false) => ("fail", None),
            Err(e) => ("unable", Some(e)),
        };
        let job = t.jobs.last().map_or("", |j| j.name.as_str());
        p.say(format!(
            "{what}: {result}{}",
            why.as_ref().map(|w| format!(": {w}")).unwrap_or_default()
        ))?;
        drafts.push(json!({
            "kind": "evidence", "obligation": t.obligation, "result": result, "proposal": t.proposal,
            "revision": sha, "note": format!("ratchet-test run {url}, job `{job}`"), "reason": why,
        }));
    }
    Ok(json!({ "drafts": drafts }))
}

/// The base branch's revision the guard compares against: the remote's tracking ref, else the local
/// branch.
fn base_rev(p: &mut Plugin) -> Result<(String, String)> {
    let ledger = p.ask("ledger", json!({}))?;
    let branch = branch(p)?;
    let remote = ledger
        .get("remote")
        .and_then(Json::as_str)
        .unwrap_or("origin")
        .to_string();
    let tracking = format!("refs/remotes/{remote}/{branch}");
    let found = p.ask(
        "domain",
        json!({ "method": "manifest", "params": { "revision": tracking } }),
    )?;
    let base = if found.get("revision").is_some_and(|r| !r.is_null()) {
        tracking
    } else {
        format!("refs/heads/{branch}")
    };
    Ok((branch, base))
}

/// Why CI's result can't be trusted, if the pull request changes the test workflow or `ratchet.toml`,
/// or the base has neither.
fn guard_files(
    p: &mut Plugin,
    sha: &str,
    workflow: &str,
    branch: &str,
    base: &str,
    member: &str,
) -> Result<Option<String>> {
    for path in [workflow, "ratchet.toml"] {
        let blob = |p: &mut Plugin, rev: &str| -> Result<Json> {
            Ok(p.ask(
                "domain",
                json!({ "method": "blob", "params": { "revision": rev, "path": path } }),
            )?
            .get("id")
            .cloned()
            .unwrap_or(Json::Null))
        };
        let at_base = blob(p, base)?;
        if at_base.is_null() {
            return Ok(Some(format!(
                "{branch} has no {path}, so CI's result can't be checked: {member}"
            )));
        }
        if blob(p, sha)? != at_base {
            return Ok(Some(format!(
                "the pull request changes {path}, so CI's result can't be trusted: {member}"
            )));
        }
    }
    Ok(None)
}

fn guard(p: &mut Plugin, sha: &str, obligation: &str, workflow: &str) -> Result<Option<String>> {
    let ledger = p.ask("ledger", json!({}))?;
    let (branch, base) = base_rev(p)?;
    let member = format!(
        "a member must run the evidence (`ratchet evidence run --obligation {obligation} -- ...`)"
    );
    if let Some(r) = guard_files(p, sha, workflow, &branch, &base, &member)? {
        return Ok(Some(r));
    }
    let command: Option<Vec<String>> = ledger
        .get("obligations")
        .and_then(Json::as_array)
        .and_then(|a| {
            a.iter()
                .find(|o| o.get("name").and_then(Json::as_str) == Some(obligation))
        })
        .and_then(|o| o.get("command"))
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        });
    let Some(command) = command else {
        return Ok(Some(format!(
            "`{obligation}` has no command in ratchet.toml on {branch}: {member}"
        )));
    };
    let want = format!("run: {}", workflow::command_line(&command));
    let yml = p.ask(
        "domain",
        json!({ "method": "file", "params": { "revision": base, "path": workflow } }),
    )?;
    let yml = yml.get("text").and_then(Json::as_str).unwrap_or("");
    if !yml.lines().any(|l| l.trim() == want) {
        return Ok(Some(format!(
            "{workflow} on {branch} doesn't run `{}`, the command ratchet.toml gives `{obligation}`; regenerate it \
             with `ratchet github init-workflow --force`. Until then {member}",
            command.join(" ")
        )));
    }
    Ok(None)
}

/// The guard for per-check jobs: the pull request changes neither the test workflow nor `ratchet.toml`,
/// and the base's test workflow has the plan and check jobs as `init-workflow` writes them.
fn guard_checks(p: &mut Plugin, sha: &str, workflow: &str) -> Result<Option<String>> {
    let (branch, base) = base_rev(p)?;
    let member = "a member runs the checks where no key is (`ratchet intent check`, `ratchet finding repro`)";
    if let Some(r) = guard_files(p, sha, workflow, &branch, &base, member)? {
        return Ok(Some(r));
    }
    let yml = p.ask(
        "domain",
        json!({ "method": "file", "params": { "revision": base, "path": workflow } }),
    )?;
    let yml = yml.get("text").and_then(Json::as_str).unwrap_or("");
    if let Some(missing) = workflow::CHECK_LINES
        .iter()
        .find(|want| !yml.lines().any(|l| l.trim() == **want))
    {
        return Ok(Some(format!(
            "{workflow} on {branch} has no `{missing}`, so it doesn't run each check as its own job; regenerate it \
             with `ratchet github init-workflow --force`. Until then {member}"
        )));
    }
    Ok(None)
}
