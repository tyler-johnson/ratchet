//! A session for the person a line of work waits on (`docs/ready.md` §6).
//!
//! `ratchet answer --open <proposal>` gathers what the person needs to answer (the asks still open, each
//! with its sites and the code at each, the blocking findings, the line's decisions and rules, its
//! checks, what its ready still waits on, the outside signals since its last round) into
//! `context.json` and `context.md`, read-only, and opens the person's role (`[session.person] role`,
//! `person` by default, normally `attended = true`) in a detached worktree at the line's latest
//! proposal, with `{context}`, `{context_md}` and `{output}` among its values. A second `--open` brings
//! the first forward. `--wait` drives the session here until its person closes it; else it runs apart.
//!
//! The session's agent holds no key. It writes the answers it drafts with its person to `{output}`:
//! `{ "decisions": [{ "finding", "decision", "reason", "rule", "applies_to" }], "ready": { "note" } }`.
//! `ratchet answer --apply <proposal>` shows them; with `--sign` it signs each, by the person's own key,
//! through `ratchet finding decide` and `ratchet ready`, so every check those commands make still holds
//! and the signer's `confirm` asks the person where it is set. `--skip F1,F2` leaves some out.

use crate::config::Config;
use crate::{repo, s, state_dir, strs, write_atomic, write_read_only};
use client::plugin::{self, Plugin};
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Lines of code shown around a site, before and after its span, and at most in all.
const AROUND: u64 = 3;
const MAX_LINES: u64 = 60;

/// `answer --open|--apply ...`.
pub fn run(p: &mut Plugin, args: &[String]) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["wait", "sign"]);
    let named = |k: &str| {
        opts.get(k)
            .filter(|v| !v.is_empty())
            .or(pos.first())
            .cloned()
    };
    if opts.contains_key("open")
        && let Some(given) = named("open")
    {
        return open(p, &given, &opts);
    }
    if opts.contains_key("apply")
        && let Some(given) = named("apply")
    {
        return apply(p, &given, &opts);
    }
    Err(Error::new(
        "answer --open <proposal> [--role R] [--wait]; answer --apply <proposal> [--sign] [--skip F1,F2]",
    ))
}

/// The proposal's summary, by id or revision.
fn summary(p: &mut Plugin, given: &str) -> Result<Json> {
    for key in ["proposal", "revision"] {
        let st = p.ask("status", json!({ key: given }))?;
        if !st.is_null() {
            return Ok(st);
        }
    }
    Err(Error::new(format!("`{given}` names no proposal here")))
}

fn query(p: &mut Plugin, plugin: &str, method: &str, params: Json) -> Json {
    p.ask(
        "query",
        json!({ "plugin": plugin, "method": method, "params": params }),
    )
    .unwrap_or(Json::Null)
}

/// Where a line's answers live, by its latest proposal's short id.
fn answers_dir(p: &Plugin, short: &str) -> Result<PathBuf> {
    let dir = state_dir(p)?.join("answers").join(short);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// A site's span of lines: the first and last numbers in `12`, `12-18`, `L12-L18`.
fn span(lines: &str) -> Option<(u64, u64)> {
    let numbers: Vec<u64> = lines
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|x| x.parse().ok())
        .filter(|n| *n > 0)
        .collect();
    let (a, b) = (*numbers.first()?, *numbers.last()?);
    Some((a.min(b), a.max(b)))
}

/// The code at a site, numbered, from a checkout: a few lines around its span, at most `MAX_LINES`.
fn code_at(dir: &Path, path: &str, lines: &str) -> Option<String> {
    if path.contains("..") || Path::new(path).is_absolute() {
        return None;
    }
    let (a, b) = span(lines)?;
    let text = std::fs::read_to_string(dir.join(path)).ok()?;
    let from = a.saturating_sub(AROUND).max(1);
    let to = (b + AROUND).min(from + MAX_LINES - 1);
    let out: Vec<String> = text
        .lines()
        .enumerate()
        .map(|(i, l)| (i as u64 + 1, l))
        .filter(|(n, _)| (from..=to).contains(n))
        .map(|(n, l)| format!("{n:>5}  {l}"))
        .collect();
    (!out.is_empty()).then(|| out.join("\n"))
}

/// A finding as the context gives it: its own fields, and each site with the code there.
fn finding_doc(f: &Json, checkout: Option<&Path>) -> Json {
    let mut sites: Vec<(String, String)> = f
        .get("sites")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .map(|x| (s(x, "/path").to_string(), s(x, "/lines").to_string()))
                .filter(|(path, _)| !path.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let own = (s(f, "/path").to_string(), s(f, "/lines").to_string());
    if !own.0.is_empty() && !sites.contains(&own) {
        sites.insert(0, own);
    }
    let sites: Vec<Json> = sites
        .into_iter()
        .map(|(path, lines)| {
            let code = checkout.and_then(|d| code_at(d, &path, &lines));
            json!({ "path": path, "lines": lines, "code": code })
        })
        .collect();
    json!({
        "name": s(f, "/name"), "summary": s(f, "/summary"), "severity": s(f, "/severity"),
        "verdict": s(f, "/verdict"), "category": s(f, "/category"), "reviewer": s(f, "/reviewer"),
        "blocking": f.get("blocking"), "state": s(f, "/state"), "person": f.get("person"),
        "breaks": s(f, "/breaks"), "sites": sites,
    })
}

/// Everything the person needs to answer, for the line whose latest proposal is `top`.
fn context(p: &mut Plugin, top: &Json) -> Result<Json> {
    let id = s(top, "/id").to_string();
    let found = query(p, "review", "findings", json!({ "proposal": id }));
    let latest_id = found
        .get("latest")
        .and_then(Json::as_str)
        .unwrap_or(&id)
        .to_string();
    let latest = summary(p, &latest_id)?;
    let findings: Vec<Json> = found
        .get("findings")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let asks = strs(found.get("asks"));
    let revision = s(&latest, "/revision").to_string();
    let checkout = if revision.is_empty() {
        None
    } else {
        let out = p.ask(
            "domain",
            json!({ "method": "checkout", "params": { "revision": revision } }),
        )?;
        Some(s(&out, "/dir").to_string()).filter(|d| !d.is_empty())
    };
    let dir = checkout.as_deref().map(Path::new);
    let ask_docs: Vec<Json> = asks
        .iter()
        .filter_map(|n| findings.iter().find(|f| s(f, "/name") == n))
        .map(|f| finding_doc(f, dir))
        .collect();
    let blocking: Vec<Json> = findings
        .iter()
        .filter(|f| {
            f.get("blocking").and_then(Json::as_bool) == Some(true)
                && !matches!(s(f, "/state"), "met" | "waived" | "not bound here")
        })
        .map(|f| finding_doc(f, dir))
        .collect();
    let decisions: Vec<Json> = findings
        .iter()
        .filter(|f| !s(f, "/decision").is_empty())
        .map(|f| {
            json!({
                "finding": s(f, "/name"), "summary": s(f, "/summary"), "decision": s(f, "/decision"),
                "reason": s(f, "/reason"), "rule": s(f, "/rule"), "applies_to": f.get("applies_to"),
            })
        })
        .collect();
    if let Some(d) = &checkout {
        let _ = p.ask(
            "domain",
            json!({ "method": "release", "params": { "dir": d } }),
        );
    }
    let queue = query(p, "review", "queue", json!({}));
    let item = queue
        .get("items")
        .and_then(Json::as_array)
        .and_then(|a| a.iter().find(|i| s(i, "/proposal") == latest_id).cloned())
        .unwrap_or(Json::Null);
    let checks = query(p, "flow", "criteria", json!({ "proposal": latest_id }));
    Ok(json!({
        "proposal": latest_id, "short": s(&latest, "/short"), "author": s(&latest, "/author"),
        "revision": revision, "issues": latest.get("issues"),
        "waits": item.get("waits"), "asks": ask_docs, "blocking": blocking, "decisions": decisions,
        "checks": checks.get("criteria").or(checks.get("checks")).cloned().unwrap_or(json!([])),
        "ready": found.get("ready"), "signals": item.get("signals"),
        "answers": "write { \"decisions\": [{ \"finding\", \"decision\": \"fix|defer|wontfix\", \"reason\", \"rule\", \"applies_to\": [patterns] }], \"ready\": { \"note\" } or null } to the output file; nothing is signed until the person runs `ratchet answer --apply`",
    }))
}

/// The context as Markdown, for a person or a prompt to read.
fn markdown(c: &Json) -> String {
    let mut out = vec![format!(
        "# What `{}` waits on\n\nProposal `{}` by `{}`, waiting on: {}.",
        s(c, "/short"),
        s(c, "/short"),
        s(c, "/author"),
        {
            let w = strs(c.get("waits"));
            if w.is_empty() {
                "nothing".to_string()
            } else {
                w.join(", ")
            }
        }
    )];
    let section = |title: &str, items: &[Json], out: &mut Vec<String>| {
        if items.is_empty() {
            return;
        }
        out.push(format!("\n## {title}\n"));
        for f in items {
            out.push(format!(
                "### {} ({}, {}{})\n\n{}",
                s(f, "/name"),
                s(f, "/severity"),
                if s(f, "/category").is_empty() {
                    "no category"
                } else {
                    s(f, "/category")
                },
                if f.get("person").and_then(Json::as_bool) == Some(true) {
                    ", yours to answer"
                } else {
                    ""
                },
                s(f, "/summary")
            ));
            for site in f
                .get("sites")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default()
            {
                let at = if s(&site, "/lines").is_empty() {
                    s(&site, "/path").to_string()
                } else {
                    format!("{}:{}", s(&site, "/path"), s(&site, "/lines"))
                };
                out.push(format!("\n`{at}`"));
                if let Some(code) = site.get("code").and_then(Json::as_str) {
                    out.push(format!("\n```\n{code}\n```"));
                }
            }
            out.push(String::new());
        }
    };
    let arr = |k: &str| {
        c.get(k)
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
    };
    section("Questions put to the author", &arr("asks"), &mut out);
    section("Blocking findings", &arr("blocking"), &mut out);
    let decisions = arr("decisions");
    if !decisions.is_empty() {
        out.push("\n## Decided so far\n".into());
        for d in &decisions {
            let mut line = format!("- {}: {}", s(d, "/finding"), s(d, "/decision"));
            if !s(d, "/reason").is_empty() {
                line.push_str(&format!(" ({})", s(d, "/reason")));
            }
            if !s(d, "/rule").is_empty() {
                line.push_str(&format!(
                    ". Rule: {} (applies to {})",
                    s(d, "/rule"),
                    strs(d.get("applies_to")).join(", ")
                ));
            }
            out.push(line);
        }
    }
    if c.pointer("/ready/on").and_then(Json::as_bool) == Some(true) {
        let open = strs(c.pointer("/ready/open"));
        out.push(format!(
            "\n## Ready\n\n{}",
            if c.pointer("/ready/ready").and_then(Json::as_bool) == Some(true) {
                "Said ready already.".to_string()
            } else if open.is_empty() {
                "Nothing stands in the way of `ratchet ready`.".to_string()
            } else {
                format!("Open before `ratchet ready`: {}.", open.join(", "))
            }
        ));
    }
    out.push(format!("\n## Answering\n\n{}", s(c, "/answers")));
    out.join("\n")
}

fn open(p: &mut Plugin, given: &str, opts: &BTreeMap<String, String>) -> Result<Json> {
    let cfg = Config::load(p)?;
    let top = summary(p, given)?;
    let ctx = context(p, &top)?;
    let short = s(&ctx, "/short").to_string();
    let role = opts.get("role").cloned().unwrap_or_else(|| {
        cfg.raw
            .pointer("/person/role")
            .and_then(Json::as_str)
            .unwrap_or("person")
            .to_string()
    });
    if cfg.role(&role).agents().is_empty() {
        return Err(Error::new(format!(
            "no agent does the {role} role here: name one in [session.role.{role}] agents"
        )));
    }
    let item = format!("answer-{short}");
    // One session per line: a second open brings the first forward.
    let rows = crate::manage::rows(p)?;
    if let Some(r) = rows.iter().find(|r| {
        s(r, "/item") == item && matches!(s(r, "/state"), "starting" | "running" | "blocked")
    }) {
        let id = s(r, "/session").to_string();
        let out = ratchet(p, &cfg, &["mux", "attach", &id]).output();
        p.say(format!("session {id} is open for {short} already"))?;
        if let Ok(o) = out {
            p.say(String::from_utf8_lossy(&o.stdout).trim().to_string())?;
        }
        return Ok(json!({ "session": id, "opened": false }));
    }
    let dir = answers_dir(p, &short)?;
    let ctx_path = dir.join("context.json");
    let md_path = dir.join("context.md");
    write_read_only(
        &ctx_path,
        &serde_json::to_string_pretty(&ctx).unwrap_or_default(),
    )?;
    write_read_only(&md_path, &markdown(&ctx))?;
    let output = dir.join("answers.json");
    if output.exists() {
        std::fs::remove_file(&output)?;
    }
    let path = |x: &Path| x.to_string_lossy().into_owned();
    let values = [
        ("item", item.clone()),
        ("proposal", s(&ctx, "/proposal").to_string()),
        ("short", short.clone()),
        ("revision", s(&ctx, "/revision").to_string()),
        ("context", path(&ctx_path)),
        ("context_md", path(&md_path)),
        ("output", path(&output)),
    ];
    let mut args: Vec<String> = vec!["--role".into(), role.clone(), "--item".into(), item];
    args.extend(values.iter().map(|(k, v)| format!("{k}={v}")));
    p.say(format!(
        "answer: {short}: the context is in {}; answers go to {}, and `ratchet answer --apply {short}` signs them",
        md_path.display(),
        output.display()
    ))?;
    if opts.contains_key("wait") {
        let out = crate::runner::run(p, &args)?;
        return Ok(
            json!({ "opened": true, "session": out, "context": path(&ctx_path), "output": path(&output) }),
        );
    }
    let mut all: Vec<&str> = vec!["session", "run"];
    all.extend(args.iter().map(String::as_str));
    let log = std::fs::File::create(dir.join("runner.log"))?;
    let err = log.try_clone()?;
    ratchet(p, &cfg, &all)
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(err))
        .spawn()
        .map_err(|e| Error::new(format!("can't start the session's runner: {e}")))?;
    p.say(format!(
        "answer: opening the {role} session for {short}; `ratchet session list` shows it"
    ))?;
    Ok(json!({ "opened": true, "context": path(&ctx_path), "output": path(&output) }))
}

fn ratchet(p: &Plugin, cfg: &Config, args: &[&str]) -> Command {
    let argv = cfg.ratchet();
    let mut c = Command::new(argv.first().map_or("ratchet", String::as_str));
    c.args(argv.get(1..).unwrap_or_default())
        .args(args)
        .current_dir(repo(p).unwrap_or_default())
        .env_clear()
        .envs(&p.env)
        .stdin(Stdio::null());
    c
}

/// One answer, as the session wrote it, checked.
struct Answer {
    finding: String,
    args: Vec<String>,
}

fn answers_of(doc: &Json) -> Result<(Vec<Answer>, Option<String>)> {
    let mut out = Vec::new();
    for d in doc
        .get("decisions")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let finding = s(&d, "/finding").to_string();
        let decision = s(&d, "/decision").to_string();
        if finding.is_empty() || !matches!(decision.as_str(), "fix" | "defer" | "wontfix") {
            return Err(Error::new(format!(
                "an answer names no finding, or a decision that isn't fix, defer or wontfix: {d}"
            )));
        }
        let mut args = vec![
            "finding".to_string(),
            "decide".into(),
            finding.clone(),
            decision,
        ];
        for (k, flag) in [("reason", "--reason"), ("rule", "--rule")] {
            if !s(&d, &format!("/{k}")).is_empty() {
                args.push(flag.into());
                args.push(s(&d, &format!("/{k}")).to_string());
            }
        }
        let applies = strs(d.get("applies_to"));
        if !applies.is_empty() {
            args.push("--applies-to".into());
            args.push(applies.join(","));
        }
        out.push(Answer { finding, args });
    }
    let ready = match doc.get("ready") {
        Some(r) if r.is_object() => Some(s(r, "/note").to_string()),
        _ => None,
    };
    Ok((out, ready))
}

fn apply(p: &mut Plugin, given: &str, opts: &BTreeMap<String, String>) -> Result<Json> {
    let cfg = Config::load(p)?;
    let top = summary(p, given)?;
    let short = s(&top, "/short").to_string();
    // The line's latest proposal names the directory, as `--open` made it.
    let found = query(
        p,
        "review",
        "findings",
        json!({ "proposal": s(&top, "/id") }),
    );
    let latest = match found.get("latest").and_then(Json::as_str) {
        Some(l) => summary(p, l)?,
        None => top.clone(),
    };
    let latest_short = s(&latest, "/short").to_string();
    let file = answers_dir(p, &latest_short)?.join("answers.json");
    let text = std::fs::read_to_string(&file).map_err(|_| {
        Error::new(format!(
            "no answers for {short} yet: `ratchet answer --open {short}`, and its session writes {}",
            file.display()
        ))
    })?;
    let doc: Json = serde_json::from_str(&text)
        .map_err(|e| Error::new(format!("{} isn't JSON: {e}", file.display())))?;
    let (answers, ready) = answers_of(&doc)?;
    let skip: Vec<String> = opts
        .get("skip")
        .map(|x| x.split(',').map(|y| y.trim().to_string()).collect())
        .unwrap_or_default();
    let sign = opts.contains_key("sign");
    let mut done = Vec::new();
    let mut failed = Vec::new();
    for a in &answers {
        if skip.contains(&a.finding) {
            p.say(format!("skipped: {}", a.finding))?;
            continue;
        }
        let shown = format!("ratchet {}", a.args.join(" "));
        if !sign {
            p.say(format!("would sign: {shown}"))?;
            continue;
        }
        let mut args: Vec<&str> = a.args.iter().map(String::as_str).collect();
        args.extend(["--proposal", s(&latest, "/id")]);
        let out = ratchet(p, &cfg, &args)
            .output()
            .map_err(|e| Error::new(format!("can't run ratchet: {e}")))?;
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if out.status.success() {
            p.say(format!("signed: {}", said.trim()))?;
            done.push(a.finding.clone());
        } else {
            p.say(format!("refused: {shown}: {}", said.trim()))?;
            failed.push(a.finding.clone());
        }
    }
    let mut ready_done = false;
    if let Some(note) = ready {
        let mut args = vec!["ready", s(&latest, "/id")];
        if !note.is_empty() {
            args.extend(["--note", note.as_str()]);
        }
        if !sign {
            p.say(format!("would sign: ratchet {}", args.join(" ")))?;
        } else if !failed.is_empty() {
            p.say("not ready: an answer above was refused")?;
        } else {
            let out = ratchet(p, &cfg, &args)
                .output()
                .map_err(|e| Error::new(format!("can't run ratchet: {e}")))?;
            let said = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            ready_done = out.status.success();
            p.say(format!(
                "{}: {}",
                if ready_done { "signed" } else { "refused" },
                said.trim()
            ))?;
        }
    }
    if sign && !failed.is_empty() {
        p.say(format!(
            "kept {}: fix what was refused, or pass --skip, and apply again; what was signed isn't signed twice",
            file.display()
        ))?;
    } else if sign {
        let kept = file.with_file_name(format!("answers.applied-{}.json", crate::now_ms()));
        write_atomic(&kept, &text)?;
        std::fs::remove_file(&file)?;
        p.say("signed here: `ratchet sync` publishes them")?;
    } else {
        p.say(format!(
            "nothing signed: `ratchet answer --apply {latest_short} --sign` signs these, by your own key"
        ))?;
    }
    Ok(json!({ "signed": done, "refused": failed, "ready": ready_done, "dry": !sign }))
}
