//! GitHub through a fake that records every request: the exact shapes of the status, the comment and
//! the pull request reads. No request leaves the process, and the token is a placeholder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, line};
use ratchet_http::{Http, Log, Request, Response};
use serde_json::json;
use std::sync::Arc;

const API: &str = "https://api.github.com/repos/team/project";
const TOKEN: &str = "placeholder-not-a-token";

fn github(who: &Who) -> Who {
    let mut w = who.clone();
    w.env.insert("GITHUB_TOKEN".into(), TOKEN.into());
    w.env
        .insert("GITHUB_REPOSITORY".into(), "team/project".into());
    w
}

/// A fake GitHub: pull request 7 with the given head, comments as given, and 201 for writes.
fn fake(sha: String, comments: serde_json::Value) -> (Arc<dyn Http>, Log) {
    common::fake(move |r: &Request| {
        let pr = json!({ "number": 7, "head": { "sha": sha, "ref": "feat" }, "base": { "ref": "main" } });
        let body = match (r.method.as_str(), r.url.as_str()) {
            ("GET", u) if u.ends_with("/pulls/7") => pr.to_string(),
            ("GET", u) if u.contains("/pulls?state=open") => json!([pr]).to_string(),
            ("GET", u) if u.contains("/issues/7/comments") => comments.to_string(),
            _ => json!({ "id": 1 }).to_string(),
        };
        Response {
            status: if r.method == "GET" { 200 } else { 201 },
            body,
        }
    })
}

fn headers_ok(r: &Request) {
    assert_eq!(
        r.header("Authorization"),
        Some(format!("Bearer {TOKEN}").as_str())
    );
    assert_eq!(r.header("Accept"), Some("application/vnd.github+json"));
    assert_eq!(r.header("X-GitHub-Api-Version"), Some("2022-11-28"));
    assert!(r.header("User-Agent").is_some());
}

#[test]
fn status_and_comment_mirror_the_decision() {
    let t = Team::new(|s| s);
    let (p, sha) = t.propose_branch("feat", "feat.txt");
    let a = github(&t.dev_a);

    // Closed: tests unmet and no approval. Pending, not failure: nothing stands against it.
    let (http, log) = fake(sha.clone(), json!([]));
    let out = a
        .run_with(
            &t.a,
            &["github", "status", "--pr", "7"],
            Box::new(common::plugins(http, common::refusing())),
        )
        .unwrap();
    assert!(out.contains("pending"), "{out}");
    let sent = common::sent(&log);
    assert_eq!(
        sent.iter().map(line).collect::<Vec<_>>(),
        vec![
            format!("GET {API}/pulls/7"),
            format!("POST {API}/statuses/{sha}")
        ]
    );
    sent.iter().for_each(headers_ok);
    let body = sent[1].json().unwrap();
    assert_eq!(body["state"], "pending");
    assert_eq!(body["context"], "ratchet");
    let description = body["description"].as_str().unwrap();
    assert!(
        description.starts_with("closed: ") && description.contains(&p),
        "{description}"
    );
    assert!(description.chars().count() <= 140);
    assert_eq!(sent[1].header("Content-Type"), Some("application/json"));
    assert_eq!(sent[0].body, None);

    // One comment, posted the first time.
    let (http, log) = fake(sha.clone(), json!([{ "id": 5, "body": "another comment" }]));
    a.run_with(
        &t.a,
        &["github", "comment", "--pr", "7"],
        Box::new(common::plugins(http, common::refusing())),
    )
    .unwrap();
    let sent = common::sent(&log);
    assert_eq!(
        sent.iter().map(line).collect::<Vec<_>>(),
        vec![
            format!("GET {API}/pulls/7"),
            format!("GET {API}/issues/7/comments?per_page=100"),
            format!("POST {API}/issues/7/comments"),
        ]
    );
    let comment = sent[2].json().unwrap()["body"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(comment.starts_with("<!-- ratchet:summary -->"), "{comment}");
    assert!(
        comment.contains("| `tests` | unmet |") && comment.contains("not GitHub reviews"),
        "{comment}"
    );

    // Open once CI passes and the other member approves: success, and the comment is edited.
    t.open_up("feat", &p);
    let (http, log) = fake(sha.clone(), json!([{ "id": 9, "body": comment }]));
    a.run_with(
        &t.a,
        &["github", "status", "--sha", &sha],
        Box::new(common::plugins(http, common::refusing())),
    )
    .unwrap();
    let body = common::sent(&log)[0].json().unwrap();
    assert_eq!(common::sent(&log)[0].url, format!("{API}/statuses/{sha}"));
    assert_eq!(body["state"], "success");
    assert!(
        body["description"].as_str().unwrap().starts_with("open"),
        "{body}"
    );
    let (http, log) = fake(sha.clone(), json!([{ "id": 9, "body": comment }]));
    a.run_with(
        &t.a,
        &["github", "comment", "--pr", "7"],
        Box::new(common::plugins(http, common::refusing())),
    )
    .unwrap();
    let sent = common::sent(&log);
    assert_eq!(line(&sent[2]), format!("PATCH {API}/issues/comments/9"));
    assert!(
        sent[2].json().unwrap()["body"]
            .as_str()
            .unwrap()
            .contains("open, may land")
    );

    // A failing result is a failure, not pending.
    let (q, sha2) = t.propose_branch("other", "other.txt");
    common::git(&t.c, &["fetch", "--quiet", "origin", "+other:other"]);
    t.ci.ok(
        &t.c,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "fail",
            "--proposal",
            "other",
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let (http, log) = fake(sha2.clone(), json!([]));
    a.run_with(
        &t.a,
        &["github", "status", "--sha", &sha2],
        Box::new(common::plugins(http, common::refusing())),
    )
    .unwrap();
    let body = common::sent(&log)[0].json().unwrap();
    assert_eq!(body["state"], "failure", "{body}");
    assert!(body["description"].as_str().unwrap().contains(&q));
}

#[test]
fn a_commit_nobody_proposed_is_pending_and_refresh_covers_open_pulls() {
    let t = Team::new(|s| s);
    common::git(&t.a, &["checkout", "--quiet", "-b", "loose"]);
    common::write(&t.a.join("loose.txt"), "x\n");
    common::git(&t.a, &["add", "."]);
    common::git(&t.a, &["commit", "--quiet", "-m", "loose"]);
    let sha = common::git(&t.a, &["rev-parse", "HEAD"]);
    let a = github(&t.dev_a);
    let (http, log) = fake(sha.clone(), json!([]));
    let out = a
        .run_with(
            &t.a,
            &["github", "refresh"],
            Box::new(common::plugins(http, common::refusing())),
        )
        .unwrap();
    assert!(out.contains("#7: pending"), "{out}");
    let sent = common::sent(&log);
    assert_eq!(
        sent.iter().map(line).collect::<Vec<_>>(),
        vec![
            format!("GET {API}/pulls?state=open&per_page=100"),
            format!("POST {API}/statuses/{sha}"),
            format!("GET {API}/issues/7/comments?per_page=100"),
            format!("POST {API}/issues/7/comments"),
        ]
    );
    let body = sent[1].json().unwrap();
    assert_eq!(body["state"], "pending");
    assert!(
        body["description"]
            .as_str()
            .unwrap()
            .starts_with("no proposal for")
    );
}

#[test]
fn without_a_token_nothing_is_sent() {
    let t = Team::new(|s| s);
    let (f, log) = ratchet_http::Fake::refusing();
    let http: Arc<dyn Http> = Arc::new(f);
    let err = t
        .dev_a
        .run_with(
            &t.a,
            &["github", "status", "--pr", "1", "--repo", "team/project"],
            Box::new(common::plugins(http, common::refusing())),
        )
        .unwrap_err();
    assert!(err.contains("GITHUB_TOKEN"), "{err}");
    assert!(common::sent(&log).is_empty());
}

#[test]
fn init_workflow_writes_a_test_workflow_and_a_signing_one() {
    let t = Team::new(|s| s);
    let out = t.dev_a.ok(&t.a, &["github", "init-workflow"]);
    assert!(
        out.contains("ratchet-test.yml") && out.contains("ratchet.yml"),
        "{out}"
    );
    let test = std::fs::read_to_string(t.a.join(".github/workflows/ratchet-test.yml")).unwrap();
    let main = std::fs::read_to_string(t.a.join(".github/workflows/ratchet.yml")).unwrap();
    assert!(!test.contains("secrets.") && test.contains("run: cargo test"));
    assert!(main.contains("workflow_run:") && !main.contains("pull_request:\n"));
    assert!(
        t.dev_a
            .fails(&t.a, &["github", "init-workflow"])
            .contains("exists")
    );
    assert!(
        t.dev_a
            .ok(&t.a, &["github", "init-workflow", "--force"])
            .contains("wrote")
    );
}

/// A team whose default branch holds the two workflows, landed on the ledger as an observed block.
fn team_with_workflows() -> Team {
    let t = Team::new(|s| s);
    let a = &t.a;
    t.dev_a.ok(a, &["github", "init-workflow"]);
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "workflows"]);
    common::git(a, &["push", "--quiet", "origin", "main"]);
    t.dev_a.ok(a, &["observe", "--push", "origin"]);
    t
}

/// A branch off main in a's clone with `edit` applied, proposed and pushed; CI records a pass for it
/// behind the guard. Returns `(proposal, commit, CI's output)`.
fn guarded(t: &Team, branch: &str, edit: impl Fn(&std::path::Path)) -> (String, String, String) {
    let a = &t.a;
    common::git(a, &["checkout", "--quiet", "-B", branch, "main"]);
    common::write(&a.join(format!("{branch}.txt")), "x\n");
    edit(a);
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", branch]);
    let p = common::id_after(&t.dev_a.ok(a, &["propose"]), "proposed ");
    common::git(a, &["push", "--quiet", "origin", branch]);
    t.dev_a.ok(a, &["sync"]);
    let sha = common::git(a, &["rev-parse", "HEAD"]);
    common::git(&t.c, &["fetch", "--quiet", "origin"]);
    let out = t.ci.ok(
        &t.c,
        &[
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
            "github",
            "sign",
            "--obligation",
            "tests",
            "--result",
            "pass",
            "--sha",
            &sha,
            "--guard-workflow",
            ".github/workflows/ratchet-test.yml",
        ],
    );
    (p, sha, out)
}

#[test]
fn ci_signs_unable_when_a_pull_request_changes_the_test_workflow_or_the_constitution() {
    let t = team_with_workflows();
    // Unchanged: the pass is signed.
    let (_, _, out) = guarded(&t, "plain", |_| {});
    assert!(
        out.contains("signing evidence for `github` as ci") && out.contains("\"result\":\"pass\""),
        "{out}"
    );

    // The test workflow rewritten to always succeed: unable, and the status fails saying why.
    let (p, sha, out) = guarded(&t, "sneaky", |a| {
        let path = a.join(".github/workflows/ratchet-test.yml");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replace("run: cargo test", "run: \"true\"")).unwrap();
    });
    assert!(
        out.contains("guard: the pull request changes .github/workflows/ratchet-test.yml"),
        "{out}"
    );
    assert!(out.contains("\"result\":\"unable\""), "{out}");
    t.dev_a.ok(&t.a, &["sync"]);
    let status = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(
        status.contains("obligation tests: unmet")
            && status.contains("a member must run the evidence"),
        "{status}"
    );
    let a = github(&t.dev_a);
    let (http, log) = fake(sha.clone(), json!([]));
    a.run_with(
        &t.a,
        &["github", "status", "--sha", &sha],
        Box::new(common::plugins(http, common::refusing())),
    )
    .unwrap();
    let body = common::sent(&log)[0].json().unwrap();
    assert_eq!(body["state"], "failure", "{body}");
    assert!(
        body["description"]
            .as_str()
            .unwrap()
            .contains("changes .github/workflows/ratchet-test.yml"),
        "{body}"
    );

    // ratchet.toml changed, here its obligation's command: unable too.
    let (_, _, out) = guarded(&t, "retuned", |a| {
        let path = a.join("ratchet.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            text.replace("command = [\"cargo\", \"test\"]", "command = [\"true\"]"),
        )
        .unwrap();
    });
    assert!(
        out.contains("guard: the pull request changes ratchet.toml")
            && out.contains("\"result\":\"unable\""),
        "{out}"
    );
}

#[test]
fn a_run_from_another_path_or_for_another_head_signs_nothing() {
    let t = team_with_workflows();
    let a = &t.a;
    common::git(a, &["checkout", "--quiet", "-B", "impostor", "main"]);
    common::write(&a.join("impostor.txt"), "x\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "impostor"]);
    let p = common::id_after(&t.dev_a.ok(a, &["propose"]), "proposed ");
    common::git(a, &["push", "--quiet", "origin", "impostor"]);
    t.dev_a.ok(a, &["sync"]);
    let sha = common::git(a, &["rev-parse", "HEAD"]);
    common::git(&t.c, &["fetch", "--quiet", "origin"]);
    let record = |path: &str, head: &str| {
        t.ci.run(
            &t.c,
            &[
                "--key-env",
                "RATCHET_CI_KEY",
                "--push",
                "origin",
                "github",
                "sign",
                "--obligation",
                "tests",
                "--result",
                "pass",
                "--sha",
                &sha,
                "--guard-workflow",
                ".github/workflows/ratchet-test.yml",
                "--run-path",
                path,
                "--pr-head",
                head,
            ],
        )
    };
    // A workflow named ratchet-test at another path: nothing is signed.
    let err = record(".github/workflows/x.yml", &sha).unwrap_err();
    assert!(
        err.contains("isn't the test workflow, and nothing was signed"),
        "{err}"
    );
    // A run for a commit that isn't the pull request's head: nothing is signed.
    let other = common::git(a, &["rev-parse", "main"]);
    let err = record(".github/workflows/ratchet-test.yml", &other).unwrap_err();
    assert!(err.contains("nothing was signed"), "{err}");
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(
        status.contains("obligation tests: unmet") && !status.contains("by ci"),
        "{status}"
    );
    // The right path and head: signed.
    let out = record(".github/workflows/ratchet-test.yml", &sha).unwrap();
    assert!(
        out.contains("signing evidence for `github` as ci") && out.contains("\"result\":\"pass\""),
        "{out}"
    );
}

#[test]
fn after_sync_starts_the_workflow_so_approvals_show_now() {
    let t = Team::new(|s| s.replace("# github = \"\"", "github = \"\""));
    let (p, _) = t.propose_branch("feat", "feat.txt");
    let b = github(&t.dev_b);
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(&t.b, &["approve", &p]);
    let dispatch = format!("POST {API}/actions/workflows/ratchet.yml/dispatches");
    // The approval reaches the remote: the workflow is started on the commons' branch.
    let (http, log) = fake(String::new(), json!([]));
    let out = b
        .run_with(
            &t.b,
            &["sync"],
            Box::new(common::plugins(http, common::refusing())),
        )
        .unwrap();
    assert!(
        out.contains("started the ratchet workflow on main"),
        "{out}"
    );
    let sent = common::sent(&log);
    assert_eq!(
        sent.iter().map(line).collect::<Vec<_>>(),
        vec![dispatch.clone()]
    );
    headers_ok(&sent[0]);
    assert_eq!(sent[0].json().unwrap(), json!({ "ref": "main" }));
    // Nothing new: nothing sent.
    let (http, log) = fake(String::new(), json!([]));
    b.run_with(
        &t.b,
        &["sync"],
        Box::new(common::plugins(http, common::refusing())),
    )
    .unwrap();
    assert!(common::sent(&log).is_empty());
    // Inside GitHub Actions the workflow runs already; and without a token there is nothing to say.
    t.dev_b.ok(&t.b, &["veto", &p]);
    let (http, log) = fake(String::new(), json!([]));
    b.with("GITHUB_ACTIONS", "true")
        .run_with(
            &t.b,
            &["sync"],
            Box::new(common::plugins(http, common::refusing())),
        )
        .unwrap();
    assert!(common::sent(&log).is_empty());
    t.dev_b.ok(&t.b, &["approve", &p, "-m", "again"]);
    let (http, log) = fake(String::new(), json!([]));
    t.dev_b
        .run_with(
            &t.b,
            &["sync"],
            Box::new(common::plugins(http, common::refusing())),
        )
        .unwrap();
    assert!(common::sent(&log).is_empty());
}
