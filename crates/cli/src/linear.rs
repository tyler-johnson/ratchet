//! Linear, by GraphQL, as context: proposals link to issues by key (`ENG-123`), found in branch
//! names, commit messages and titles or linked by hand, and `linear sync` keeps one comment per issue
//! and proposal, and may move an issue to a configured state once its proposal lands. Nothing in Linear
//! changes a ruling, and nothing read from it is signed.

use crate::args::Args;
use crate::commands::{Here, Repo, commons_of, issue_keys, me, target};
use crate::http::{self, Http, Request};
use crate::publish;
use crate::state::LINEAR_LINK;
use crate::summary::Summary;
use crate::{Ctx, Error, Result, constitution::fields, hex};
use kernel::cbor::Value;
use serde_json::{Value as Json, json};

const API: &str = "https://api.linear.app/graphql";

const ISSUE: &str = "query Issue($id: String!) { issue(id: $id) { id identifier state { name } \
                     team { states { nodes { id name } } } comments(first: 100) { nodes { id body } } } }";
const CREATE: &str = "mutation CommentCreate($input: CommentCreateInput!) { commentCreate(input: $input) { success } }";
const UPDATE: &str = "mutation CommentUpdate($id: String!, $input: CommentUpdateInput!) { commentUpdate(id: $id, input: $input) { success } }";
const MOVE: &str = "mutation IssueUpdate($id: String!, $input: IssueUpdateInput!) { issueUpdate(id: $id, input: $input) { success } }";

struct Linear<'a> {
    http: &'a dyn Http,
    key: String,
}

impl Linear<'_> {
    fn call(&self, query: &str, variables: Json) -> Result<Json> {
        let request = Request {
            method: "POST".into(),
            url: API.into(),
            headers: vec![
                ("Authorization".into(), self.key.clone()),
                ("Content-Type".into(), "application/json".into()),
                ("User-Agent".into(), "ratchet-cli".into()),
            ],
            body: Some(json!({ "query": query, "variables": variables }).to_string()),
        };
        let v = http::json(self.http, &request)?;
        if let Some(errors) = v.get("errors") {
            return Err(Error::new(format!("Linear refused: {errors}")));
        }
        Ok(v.get("data").cloned().unwrap_or(Json::Null))
    }
}

pub(crate) fn marker(p: &kernel::Digest) -> String {
    format!("ratchet-proposal:{}", hex::short(p))
}

fn comment(s: &Summary) -> String {
    let mut out = vec![format!(
        "**Ratchet**: proposal `{}` on `{}` by `{}` is **{}**.",
        hex::short(&s.id),
        s.commons,
        s.author,
        s.word()
    )];
    for o in &s.obligations {
        out.push(format!("- obligation `{}`: {}", o.name, o.state));
    }
    let approvals: Vec<String> = s
        .rulings
        .iter()
        .filter(|r| r.action == "approve")
        .map(|r| format!("`{}`", r.who))
        .collect();
    out.push(format!(
        "- approvals: {}",
        if approvals.is_empty() {
            "none".into()
        } else {
            approvals.join(", ")
        }
    ));
    for m in &s.missing {
        out.push(format!("- missing: {m}"));
    }
    out.push(String::new());
    out.push(format!(
        "_Context only: the ledger decides, and this issue changes no ruling._ {}",
        marker(&s.id)
    ));
    out.join("\n")
}

pub(crate) fn run(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["from-text", "push", "dry-run", "no-move"])?;
    let sub = a
        .take()
        .ok_or_else(|| Error::new("linear link or linear sync"))?;
    match sub.as_str() {
        "link" => link(ctx, a),
        "sync" => sync(ctx, a),
        other => Err(Error::new(format!("no `linear {other}`"))),
    }
}

fn link(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    let repo = Repo::open(ctx)?;
    repo.pull_for(&a)?;
    let commons = commons_of(&a, &repo.toml);
    let given = a
        .take()
        .ok_or_else(|| Error::new("linear link <proposal> <KEY>..."))?;
    let state = repo.load()?;
    let p = {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        state.resolve(&chain, &commons, &given)?
    };
    let mut keys: Vec<String> = a.pos.iter().map(|k| k.to_ascii_uppercase()).collect();
    if let Some(text) = a.opt("from-text") {
        keys.extend(issue_keys(text, &repo.toml.linear.teams));
    }
    let have = state.issues_of(&p);
    keys.retain(|k| !have.contains(k));
    keys.sort();
    keys.dedup();
    if keys.is_empty() {
        return ctx.say(format!("nothing new to link to {}", hex::short(&p)));
    }
    let me = me(ctx, &a, &state)?;
    publish::publish(&repo.git, &repo.toml, &me, &target(&a), |_, signer| {
        for k in &keys {
            signer.sign(
                LINEAR_LINK,
                fields([(0, p.value()), (1, Value::Text(k.clone()))]),
                &[p],
            )?;
        }
        Ok(Vec::new())
    })?;
    ctx.say(format!("linked {} to {}", hex::short(&p), keys.join(", ")))
}

fn sync(ctx: &mut Ctx, a: Args) -> Result<()> {
    let repo = Repo::open(ctx)?;
    let commons = commons_of(&a, &repo.toml);
    let here = Here {
        state: repo.load()?,
        commons: commons.clone(),
    };
    let mut work: Vec<(String, Summary)> = Vec::new();
    for (p, _, _) in here.state.proposals(&commons) {
        let issues = here.state.issues_of(&p);
        if issues.is_empty() {
            continue;
        }
        for i in issues {
            work.push((i, here.summary(&p)?));
        }
    }
    let dry = a.has("dry-run");
    let landed_state = repo
        .toml
        .linear
        .landed_state
        .clone()
        .filter(|s| !s.is_empty() && !a.has("no-move"));
    let mut said = Vec::new();
    if dry {
        for (issue, s) in &work {
            said.push(format!(
                "{issue}: would comment that {} is {}",
                hex::short(&s.id),
                s.word()
            ));
        }
    } else if !work.is_empty() {
        let key = ctx
            .var("LINEAR_API_KEY")
            .ok_or_else(|| Error::new("LINEAR_API_KEY isn't set"))?
            .to_string();
        let linear = Linear {
            http: &*ctx.http,
            key,
        };
        for (issue, s) in &work {
            let data = linear.call(ISSUE, json!({ "id": issue }))?;
            let Some(found) = data.get("issue").filter(|v| !v.is_null()) else {
                said.push(format!("{issue}: no such issue in Linear"));
                continue;
            };
            let id = found
                .get("id")
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_string();
            let body = comment(s);
            let mark = marker(&s.id);
            let mine = found
                .pointer("/comments/nodes")
                .and_then(Json::as_array)
                .and_then(|n| {
                    n.iter().find(|c| {
                        c.get("body")
                            .and_then(Json::as_str)
                            .is_some_and(|b| b.contains(&mark))
                    })
                });
            let did = match mine {
                Some(c) if c.get("body").and_then(Json::as_str) == Some(body.as_str()) => {
                    "unchanged"
                }
                Some(c) => {
                    let cid = c.get("id").and_then(Json::as_str).unwrap_or_default();
                    linear.call(UPDATE, json!({ "id": cid, "input": { "body": body } }))?;
                    "updated"
                }
                None => {
                    linear.call(CREATE, json!({ "input": { "issueId": id, "body": body } }))?;
                    "posted"
                }
            };
            let mut line = format!("{issue}: comment {did}");
            if let Some(target_state) = &landed_state
                && s.landed.is_some()
            {
                let now = found.pointer("/state/name").and_then(Json::as_str);
                if now != Some(target_state.as_str()) {
                    let to = found
                        .pointer("/team/states/nodes")
                        .and_then(Json::as_array)
                        .and_then(|n| {
                            n.iter().find(|st| {
                                st.get("name").and_then(Json::as_str) == Some(target_state)
                            })
                        })
                        .and_then(|st| st.get("id").and_then(Json::as_str));
                    match to {
                        Some(to) => {
                            linear.call(MOVE, json!({ "id": id, "input": { "stateId": to } }))?;
                            line.push_str(&format!(", moved to {target_state}"));
                        }
                        None => line.push_str(&format!(", no state `{target_state}` in its team")),
                    }
                }
            }
            said.push(line);
        }
    }
    if said.is_empty() {
        said.push("no proposal links a Linear issue".into());
    }
    for line in said {
        ctx.say(line)?;
    }
    Ok(())
}
