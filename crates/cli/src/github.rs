//! GitHub, by REST, as a mirror: a commit status named `ratchet` on a pull request's head, and one
//! summary comment. A team makes `ratchet` a required check, so GitHub refuses a merge the ledger hasn't
//! opened. Nothing read from GitHub changes a ruling; a review there is not a signature.
//!
//! The pull request and its proposal are matched by the head commit's tree: a proposal is the one whose
//! proposed manifest is that tree's, based on the commons' head. No event records the pull request.

use crate::args::Args;
use crate::commands::{Here, Repo, commons_of};
use crate::http::{self, Http, Request};
use crate::state::short_commit;
use crate::{Ctx, Error, Result, workflow};
use serde_json::{Value as Json, json};

pub(crate) const MARKER: &str = "<!-- ratchet:summary -->";

struct Gh<'a> {
    http: &'a dyn Http,
    api: String,
    repo: String,
    token: String,
}

#[derive(Debug)]
struct Pr {
    number: u64,
    sha: String,
    base: String,
}

/// `owner/name` from a remote URL: `https://github.com/o/n(.git)`, `git@github.com:o/n(.git)`.
pub(crate) fn slug_of_url(url: &str) -> Option<String> {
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

impl<'a> Gh<'a> {
    fn new(ctx: &'a Ctx, repo: &Repo, a: &Args) -> Result<Gh<'a>> {
        let slug = a
            .opt("repo")
            .map(str::to_string)
            .or_else(|| repo.toml.github.repo.clone())
            .or_else(|| ctx.var("GITHUB_REPOSITORY").map(str::to_string))
            .or_else(|| {
                let url = repo
                    .git
                    .run(&["remote", "get-url", &repo.toml.remote()])
                    .ok()?;
                slug_of_url(&url)
            })
            .ok_or_else(|| {
                Error::new("which GitHub repository? Pass --repo owner/name, or set [github] repo")
            })?;
        let token = ctx
            .var("GITHUB_TOKEN")
            .ok_or_else(|| Error::new("GITHUB_TOKEN isn't set"))?
            .to_string();
        let api = ctx
            .var("GITHUB_API_URL")
            .unwrap_or("https://api.github.com")
            .trim_end_matches('/')
            .to_string();
        Ok(Gh {
            http: &*ctx.http,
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
            ("User-Agent".to_string(), "ratchet-cli".to_string()),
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

    fn call(&self, method: &str, path: &str, body: Option<Json>) -> Result<Json> {
        http::json(self.http, &self.req(method, path, body))
    }

    fn pr_of(v: &Json) -> Option<Pr> {
        Some(Pr {
            number: v.get("number")?.as_u64()?,
            sha: v.get("head")?.get("sha")?.as_str()?.to_string(),
            base: v.get("base")?.get("ref")?.as_str()?.to_string(),
        })
    }

    fn pr(&self, n: u64) -> Result<Pr> {
        let v = self.call("GET", &format!("/pulls/{n}"), None)?;
        Self::pr_of(&v)
            .ok_or_else(|| Error::new(format!("pull request {n} came back without a head")))
    }

    fn open_prs(&self) -> Result<Vec<Pr>> {
        let v = self.call("GET", "/pulls?state=open&per_page=100", None)?;
        Ok(v.as_array()
            .map(|a| a.iter().filter_map(Self::pr_of).collect())
            .unwrap_or_default())
    }

    fn set_status(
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

    /// Posts the one summary comment, or edits it. Returns what it did.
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

/// The run's page, when in GitHub Actions.
fn run_url(ctx: &Ctx) -> Option<String> {
    Some(format!(
        "{}/{}/actions/runs/{}",
        ctx.var("GITHUB_SERVER_URL")?,
        ctx.var("GITHUB_REPOSITORY")?,
        ctx.var("GITHUB_RUN_ID")?
    ))
}

/// What GitHub should show for a commit: `(state, description, comment)`.
fn verdict_for(repo: &Repo, a: &Args, sha: &str) -> Result<(&'static str, String, String)> {
    let commons = commons_of(a, &repo.toml);
    if !repo.git.has_object(sha)? {
        let _ = repo
            .git
            .run(&["fetch", "--no-tags", "--quiet", &repo.toml.remote(), sha]);
    }
    if !repo.git.has_object(sha)? {
        return Err(Error::new(format!(
            "this clone lacks {}: fetch the pull request's head first",
            short_commit(sha)
        )));
    }
    let here = Here {
        state: repo.load()?,
        commons: commons.clone(),
    };
    let chain = here.chain()?;
    let found = here.state.proposals_for_commit(&chain, &commons, sha)?;
    let Some(p) = found.first() else {
        let text = format!(
            "no proposal for {}: its author runs `ratchet propose` and `ratchet sync`",
            short_commit(sha)
        );
        let comment = format!("{MARKER}\n### Ratchet: no proposal\n\n{text}.");
        return Ok(("pending", text, comment));
    };
    let s = here.summary(p)?;
    let state = if s.open || s.landed.is_some() {
        "success"
    } else if s.blocked() {
        "failure"
    } else {
        "pending"
    };
    let comment = format!("{MARKER}\n{}", s.markdown(a.opt("proof-url")));
    Ok((state, s.headline(), comment))
}

fn shas(gh: &Gh, a: &Args) -> Result<Vec<(Option<u64>, String)>> {
    if let Some(sha) = a.opt("sha") {
        return Ok(vec![(
            a.opt("pr").and_then(|n| n.parse().ok()),
            sha.to_string(),
        )]);
    }
    let n: u64 = a
        .opt("pr")
        .ok_or_else(|| Error::new("--pr <number> or --sha <commit>"))?
        .parse()
        .map_err(|_| Error::new("--pr takes a number"))?;
    Ok(vec![(Some(n), gh.pr(n)?.sha)])
}

pub(crate) fn run(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["pr", "sha", "repo", "proof-url", "url", "force"])?;
    let sub = a
        .take()
        .ok_or_else(|| Error::new("github status, comment, refresh or init-workflow"))?;
    let repo = Repo::open(ctx)?;
    if sub == "init-workflow" {
        return init_workflow(ctx, &repo, &a);
    }
    let mut said = Vec::new();
    {
        let gh = Gh::new(ctx, &repo, &a)?;
        let context = repo
            .toml
            .github
            .context
            .clone()
            .unwrap_or_else(|| "ratchet".into());
        let url = a.opt("url").map(str::to_string).or_else(|| run_url(ctx));
        match sub.as_str() {
            "status" => {
                for (_, sha) in shas(&gh, &a)? {
                    let (state, desc, _) = verdict_for(&repo, &a, &sha)?;
                    gh.set_status(&sha, state, &desc, &context, url.as_deref())?;
                    said.push(format!(
                        "{} {}: {state}: {desc}",
                        gh.repo,
                        short_commit(&sha)
                    ));
                }
            }
            "comment" => {
                for (n, sha) in shas(&gh, &a)? {
                    let n = n.ok_or_else(|| Error::new("a comment needs --pr"))?;
                    let (_, _, comment) = verdict_for(&repo, &a, &sha)?;
                    said.push(format!("#{n}: comment {}", gh.upsert_comment(n, &comment)?));
                }
            }
            "refresh" => {
                let branch = repo.toml.branch(&commons_of(&a, &repo.toml));
                for pr in gh.open_prs()?.into_iter().filter(|p| p.base == branch) {
                    match verdict_for(&repo, &a, &pr.sha) {
                        Ok((state, desc, comment)) => {
                            gh.set_status(&pr.sha, state, &desc, &context, url.as_deref())?;
                            let c = gh.upsert_comment(pr.number, &comment)?;
                            said.push(format!("#{}: {state}, comment {c}", pr.number));
                        }
                        Err(e) => said.push(format!("#{}: skipped: {e}", pr.number)),
                    }
                }
                if said.is_empty() {
                    said.push(format!("no open pull requests into {branch}"));
                }
            }
            other => return Err(Error::new(format!("no `github {other}`"))),
        }
    }
    for line in said {
        ctx.say(line)?;
    }
    Ok(())
}

fn init_workflow(ctx: &mut Ctx, repo: &Repo, a: &Args) -> Result<()> {
    let environment = repo
        .toml
        .github
        .environment
        .clone()
        .unwrap_or_else(|| "ratchet-ci".into());
    let commons = commons_of(a, &repo.toml);
    let branch = repo.toml.branch(&commons);
    let (name, ob) = repo
        .toml
        .obligation
        .iter()
        .find(|(_, o)| o.commons == commons && o.command.is_some())
        .ok_or_else(|| Error::new("no obligation on this commons has a `command` for CI to run"))?;
    let command = ob.command.as_ref().map(|c| c.argv()).unwrap_or_default();
    let files = [
        (workflow::TEST_FILE, workflow::render_test(name, &command)),
        (
            workflow::MAIN_FILE,
            workflow::render_main(&branch, name, &repo.toml.remote(), &environment),
        ),
    ];
    for (file, _) in &files {
        let path = repo.top.join(file);
        if path.exists() && !a.has("force") {
            return Err(Error::new(format!(
                "{} exists; pass --force to replace it",
                path.display()
            )));
        }
    }
    for (file, text) in &files {
        let path = repo.top.join(file);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, text)?;
        ctx.say(format!("wrote {}", path.display()))?;
    }
    ctx.say(
        "ratchet-test.yml runs the pull request's code with no secrets; ratchet.yml runs as the default branch \
         defines it, and signs. Commit both to the default branch.",
    )?;
    ctx.say(format!(
        "Then: create the environment `{environment}` with deployment branches \"Selected branches: {branch}\", and \
         put the secrets RATCHET_CI_KEY and LINEAR_API_KEY there, never as repository secrets (those reach every \
         pull request's workflows). Add the variables RATCHET_GIT and RATCHET_REV, and require the status check \
         `ratchet` on {branch}, from GitHub Actions. See crates/cli/README.md."
    ))
}
