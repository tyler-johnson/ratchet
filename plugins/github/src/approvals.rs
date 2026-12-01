//! Approvals between GitHub and the ledger, as each team chooses (`[github.approvals] mode`):
//!
//! - `off`, the default: a GitHub review is not a signature, and nothing reads them.
//! - `mirror`: a member's own machine signs a ledger `approve`, with that member's own key, for an
//!   APPROVED review by the GitHub login *this member* set in a file of their own, outside the
//!   repository, on exactly the head the proposal names. The member's own later CHANGES_REQUESTED, after
//!   an approval it mirrored, is signed as a veto: the kernel has no way to take an approval back. A
//!   dismissal only says so, unless the team turns it into a veto too. Nobody signs for anyone else: a
//!   machine mirrors one login, as one voice, the one its key already is.
//! - `reflect`: ledger approvals shown on GitHub, as a commit status (`ratchet/approvals`) or a COMMENT
//!   review, never an approval. A team can set both: `mode = ["mirror", "reflect"]`.
//!
//! The mirror signs through the core's ruling draft, which only `approve` and `veto` take, only from a
//! plugin that declares it emits them, and only where the signer holds `rule/<action>`; a signer with
//! `ruling` in its `confirm` list asks the person first, as it does for `ratchet approve`.

use crate::{Gh, short};
use client::plugin::Plugin;
use client::{Error, Result};
use ratchet_http::Http;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// What marks a reflected COMMENT review.
pub const MARKER: &str = "<!-- ratchet:approvals";

/// How a team uses GitHub approvals.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Mode {
    /// GitHub approvals become ledger approvals, each member's on their own machine.
    pub mirror: bool,
    /// Ledger approvals shown on GitHub: `status` or `review`.
    pub reflect: Option<String>,
}

/// `[github.approvals] mode`: `"off"`, `"mirror"`, `"reflect"`, or a list of the last two; `reflect`,
/// `"status"` by default or `"review"`, says how.
pub fn mode(cfg: &Json) -> Result<Mode> {
    let t = cfg.get("approvals").cloned().unwrap_or(Json::Null);
    let words: Vec<String> = match t.get("mode") {
        None | Some(Json::Null) => Vec::new(),
        Some(Json::String(s)) => vec![s.clone()],
        Some(Json::Array(a)) => a
            .iter()
            .map(|v| v.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Error::new("[github.approvals] mode: a word or a list of words"))?,
        Some(_) => {
            return Err(Error::new(
                "[github.approvals] mode: a word or a list of words",
            ));
        }
    };
    let mut m = Mode::default();
    for w in &words {
        match w.as_str() {
            "off" => {}
            "mirror" => m.mirror = true,
            "reflect" => {
                let how = t.get("reflect").and_then(Json::as_str).unwrap_or("status");
                if !matches!(how, "status" | "review") {
                    return Err(Error::new(format!(
                        "[github.approvals] reflect is `status` or `review`, not `{how}`"
                    )));
                }
                m.reflect = Some(how.to_string());
            }
            other => {
                return Err(Error::new(format!(
                    "[github.approvals] mode: `off`, `mirror` or `reflect`, not `{other}`"
                )));
            }
        }
    }
    Ok(m)
}

/// The GitHub login whose approvals this machine mirrors: `--login`, `RATCHET_GITHUB_LOGIN`, else the
/// member's own file, `<config dir>/github.toml` (`login = "..."`, or `[repo."owner/name"] login`), which
/// no repository holds. Never `ratchet.toml`: a committed mapping would let whoever edits it choose whose
/// GitHub clicks are whose voice.
pub fn login(p: &Plugin, opts: &BTreeMap<String, String>, repo: &str) -> Result<Option<String>> {
    if let Some(l) = opts.get("login") {
        return Ok(Some(l.clone()));
    }
    if let Some(l) = p.var("RATCHET_GITHUB_LOGIN") {
        return Ok(Some(l.to_string()));
    }
    let env = client::Env {
        vars: p.env.clone(),
        cwd: std::path::PathBuf::from("."),
    };
    let Ok(dir) = client::keys::config_dir(&env) else {
        return Ok(None);
    };
    let path = dir.join("github.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let t: toml::Table = text
        .parse()
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    let per_repo = t
        .get("repo")
        .and_then(|r| r.get(repo))
        .and_then(|r| r.get("login"))
        .and_then(toml::Value::as_str);
    Ok(per_repo
        .or_else(|| t.get("login").and_then(toml::Value::as_str))
        .map(str::to_string))
}

fn text<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// Whether a seat already has a ruling of an action on a proposal.
fn ruled(summary: &Json, action: &str, seat: &str) -> bool {
    summary
        .get("rulings")
        .and_then(Json::as_array)
        .is_some_and(|a| {
            a.iter()
                .any(|r| text(r, "/action") == action && text(r, "/by") == seat)
        })
}

/// What one member's reviews on one pull request ask this machine to sign, if anything.
fn mirror_pr(
    p: &mut Plugin,
    gh: &Gh<'_>,
    n: u64,
    login: &str,
    cfg: &Json,
) -> Result<(Option<Json>, String)> {
    let pr = gh.call("GET", &format!("/pulls/{n}"), None)?;
    let head = text(&pr, "/head/sha").to_string();
    let s = p.ask("status", json!({ "revision": head }))?;
    let Some(proposal) = s.get("id").and_then(Json::as_str).map(str::to_string) else {
        return Ok((None, format!("no proposal for {}", short(&head))));
    };
    if s.get("landed").is_some_and(|l| !l.is_null()) {
        return Ok((None, "landed".into()));
    }
    let commons = text(&s, "/commons").to_string();
    let shown = text(&s, "/short").to_string();
    let me = p.ask(
        "may",
        json!({ "action": "rule/approve", "commons": commons }),
    )?;
    let seat = text(&me, "/seat").to_string();
    if me.get("may").and_then(Json::as_bool) != Some(true) {
        return Ok((None, format!("`{seat}` may not approve on `{commons}`")));
    }
    if text(&s, "/author") == seat {
        return Ok((
            None,
            format!(
                "{} is your voice's work: your approval wouldn't count, so none is mirrored",
                shown
            ),
        ));
    }
    let reviews = crate::signals::pages(gh, &format!("/pulls/{n}/reviews"), None)?;
    // GitHub's own reading: a person's latest approval, request for changes or dismissal decides;
    // a comment changes nothing.
    let latest = reviews.iter().rfind(|r| {
        text(r, "/user/login").eq_ignore_ascii_case(login)
            && matches!(
                text(r, "/state"),
                "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED"
            )
    });
    let Some(r) = latest else {
        return Ok((None, format!("no review by {login}")));
    };
    let id = r.get("id").and_then(Json::as_u64).unwrap_or(0);
    let commit = text(r, "/commit_id");
    let (approved, vetoed) = (ruled(&s, "approve", &seat), ruled(&s, "veto", &seat));
    let t = cfg.get("approvals").cloned().unwrap_or(Json::Null);
    let revoke = t.get("revoke").and_then(Json::as_str).unwrap_or("veto");
    let dismissed = t
        .get("dismissed")
        .and_then(Json::as_str)
        .unwrap_or("report");
    let draft = |action: &str, why: String| json!({ "kind": "ruling", "action": action, "proposal": proposal, "reason": why });
    match text(r, "/state") {
        "APPROVED" if commit != head => Ok((
            None,
            format!(
                "{login} approved {} on GitHub, but the head is {}: not mirrored; approve again at the head",
                short(commit),
                short(&head)
            ),
        )),
        "APPROVED" if vetoed => Ok((
            None,
            format!(
                "your veto on {} stands: the kernel can't undo it, and a member who may set it aside does",
                shown
            ),
        )),
        "APPROVED" if approved => Ok((None, format!("{} approved already", shown))),
        "APPROVED" => Ok((
            Some(draft(
                "approve",
                format!("mirrored: GitHub review {id} approved {head}"),
            )),
            format!("approve {} as {seat}", shown),
        )),
        "CHANGES_REQUESTED" if approved && !vetoed && revoke == "veto" => Ok((
            Some(draft(
                "veto",
                format!("mirrored: GitHub review {id} asked for changes after approving {head}"),
            )),
            format!(
                "veto {} as {seat}: changes requested after your approval",
                shown
            ),
        )),
        "DISMISSED" if approved && !vetoed && dismissed == "revoke" && revoke == "veto" => Ok((
            Some(draft(
                "veto",
                format!("mirrored: GitHub review {id}, an approval of {head}, was dismissed"),
            )),
            format!("veto {} as {seat}: your approval was dismissed", shown),
        )),
        "CHANGES_REQUESTED" | "DISMISSED" if approved && !vetoed => Ok((
            None,
            format!(
                "your approval of {} was {} on GitHub, and stands on the ledger, which can't take it back: \
                 `ratchet veto {}` if you mean it",
                shown,
                if text(r, "/state") == "DISMISSED" {
                    "dismissed"
                } else {
                    "followed by a request for changes"
                },
                shown
            ),
        )),
        _ => Ok((None, "nothing to mirror".into())),
    }
}

/// Shows a pull request's ledger approvals on GitHub, as a status or a COMMENT review.
fn reflect_pr(p: &mut Plugin, gh: &Gh<'_>, n: u64, how: &str, cfg: &Json) -> Result<String> {
    let pr = gh.call("GET", &format!("/pulls/{n}"), None)?;
    let head = text(&pr, "/head/sha").to_string();
    let s = p.ask("status", json!({ "revision": head }))?;
    if s.is_null() {
        return Ok(format!("no proposal for {}", short(&head)));
    }
    let mut by: Vec<String> = s
        .get("rulings")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter(|r| text(r, "/action") == "approve")
                .map(|r| {
                    let who = text(r, "/by").to_string();
                    if r.get("author").and_then(Json::as_bool) == Some(true) {
                        format!("{who} (author)")
                    } else {
                        who
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    by.sort();
    by.dedup();
    let list = by.join(", ");
    if how == "status" {
        let context = cfg
            .pointer("/approvals/context")
            .and_then(Json::as_str)
            .map_or_else(
                || format!("{}/approvals", crate::context(p)),
                str::to_string,
            );
        let (state, description) = if by.is_empty() {
            ("pending", "no ledger approval yet".to_string())
        } else {
            ("success", format!("approved on the ledger by {list}"))
        };
        let description: String = description.chars().take(140).collect();
        let now = gh.call("GET", &format!("/commits/{head}/status"), None)?;
        let same = now
            .get("statuses")
            .and_then(Json::as_array)
            .is_some_and(|a| {
                a.iter().any(|x| {
                    text(x, "/context") == context
                        && text(x, "/state") == state
                        && text(x, "/description") == description
                })
            });
        if !same {
            gh.set_status(&head, state, &description, &context, None)?;
        }
        return Ok(format!("{context}: {state}: {description}"));
    }
    if by.is_empty() {
        return Ok("no ledger approval to show".into());
    }
    let key = client::hmac::content_digest(format!("{head}\n{list}").as_bytes());
    let key = key.get(7..23).unwrap_or("");
    let marker = format!("{MARKER} {key} -->");
    let reviews = crate::signals::pages(gh, &format!("/pulls/{n}/reviews"), None)?;
    if reviews.iter().any(|r| text(r, "/body").contains(&marker)) {
        return Ok(format!("shown already: {list}"));
    }
    let body = format!(
        "{marker}\nApproved on the ratchet ledger at `{}` by {}.\n\nThese are signed ledger approvals, shown here \
         as a comment. A comment is not a GitHub approval, and nothing here approves on anyone's behalf.",
        short(&head),
        by.iter()
            .map(|b| format!("`{b}`"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    // A COMMENT review, never APPROVE: a bot's approval would be a voice nobody signed.
    gh.call(
        "POST",
        &format!("/pulls/{n}/reviews"),
        Some(json!({ "commit_id": head, "event": "COMMENT", "body": body })),
    )?;
    Ok(format!("commented: {list}"))
}

/// `approvals grant --key <public> [--events N]`: a share for a mirror key under the member's own seat,
/// holding only `rule/approve` and `rule/veto` on the commons: the member's voice, so it counts as theirs
/// and never as another's, ending after N events (`[github.approvals] mirror_events`, 500), and
/// revocable without touching the member's own key.
fn grant(p: &mut Plugin, opts: &BTreeMap<String, String>) -> Result<Json> {
    let key = opts
        .get("key")
        .cloned()
        .ok_or_else(|| Error::new("approvals grant --key <the mirror key's public half>"))?;
    let commons = p.field("commons").unwrap_or("main").to_string();
    let n: i64 = opts
        .get("events")
        .and_then(|n| n.parse().ok())
        .or_else(|| {
            p.config()
                .pointer("/approvals/mirror_events")
                .and_then(Json::as_i64)
        })
        .unwrap_or(500);
    p.say(format!(
        "granting the mirror key {key} `rule/approve {commons}` and `rule/veto {commons}` for {n} events, as your voice"
    ))?;
    Ok(json!({ "drafts": [{
        "kind": "share", "key": key,
        "caps": [format!("rule/approve {commons}"), format!("rule/veto {commons}")], "max_events": n,
    }] }))
}

/// `approvals [--once] [--pr N] [--login L]`, or `approvals grant --key K`: one pass, mirroring this
/// member's GitHub approvals and reflecting the ledger's, as `[github.approvals] mode` says.
pub fn run(
    p: &mut Plugin,
    http: &dyn Http,
    pos: &[String],
    opts: &BTreeMap<String, String>,
) -> Result<Json> {
    if pos.first().map(String::as_str) == Some("grant") {
        return grant(p, opts);
    }
    let cfg = p.config().clone();
    let m = mode(&cfg)?;
    if !m.mirror && m.reflect.is_none() {
        return Err(Error::new(
            "[github.approvals] mode is `off`: a GitHub review is not a signature here. Set mode = \"mirror\" \
             or \"reflect\" to use them",
        ));
    }
    let gh = Gh::new(p, http, opts)?;
    let login = if m.mirror {
        let l = login(p, opts, &gh.repo)?;
        if l.is_none() && m.reflect.is_none() {
            return Err(Error::new(
                "whose approvals? Set `login = \"<your GitHub login>\"` in github.toml in your ratchet config \
                 directory (never in ratchet.toml), RATCHET_GITHUB_LOGIN, or --login",
            ));
        }
        l
    } else {
        None
    };
    let numbers: Vec<u64> = match opts.get("pr") {
        Some(n) => vec![n.parse().map_err(|_| Error::new("--pr takes a number"))?],
        None => crate::open_prs(p, &gh)?,
    };
    let mut drafts = Vec::new();
    for n in numbers {
        if let Some(l) = &login {
            match mirror_pr(p, &gh, n, l, &cfg) {
                Ok((d, said)) => {
                    p.say(format!("#{n}: mirror: {said}"))?;
                    drafts.extend(d);
                }
                Err(e) => p.say(format!("#{n}: mirror skipped: {e}"))?,
            }
        }
        if let Some(how) = &m.reflect {
            match reflect_pr(p, &gh, n, how, &cfg) {
                Ok(said) => p.say(format!("#{n}: reflect: {said}"))?,
                Err(e) => p.say(format!("#{n}: reflect skipped: {e}"))?,
            }
        }
    }
    Ok(json!({ "drafts": drafts }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn modes_read_as_written() {
        assert_eq!(mode(&json!({})).unwrap(), Mode::default());
        assert_eq!(
            mode(&json!({ "approvals": { "mode": "off" } })).unwrap(),
            Mode::default()
        );
        assert!(
            mode(&json!({ "approvals": { "mode": "mirror" } }))
                .unwrap()
                .mirror
        );
        let both =
            mode(&json!({ "approvals": { "mode": ["mirror", "reflect"], "reflect": "review" } }))
                .unwrap();
        assert!(both.mirror && both.reflect.as_deref() == Some("review"));
        assert!(mode(&json!({ "approvals": { "mode": "approve-for-everyone" } })).is_err());
        assert!(
            mode(&json!({ "approvals": { "mode": "reflect", "reflect": "approve" } })).is_err()
        );
    }
}
