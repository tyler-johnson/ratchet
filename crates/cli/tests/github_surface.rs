//! The review surface on a pull request, through a fake GitHub that records every request: the brief
//! rendered from the ledger and edited in place, its update note and the earlier note minimized, one
//! COMMENT review with an inline comment per blocking finding on the diff's right side, the head read
//! again before it posts, threads resolved once a finding is met, a marked reply, labels by state,
//! status contexts, and reviewers by code area. Every write is keyed by a marker, so a rerun sends
//! none, and `--dry-run` sends none at all.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, line};
use ratchet_http::{Http, Log, Request, Response};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const API: &str = "https://api.github.com/repos/team/project";
const GRAPHQL: &str = "https://api.github.com/graphql";

const CONFIG: &str = r#"
[github.brief]
title = "Review brief"

[github.brief.sections.questions]
title = "Questions for the human"

[github.inline]
max_chars = 400

[[github.labels]]
name = "agent wrote this"
when = ["agent"]
color = "5319e7"

[[github.labels]]
name = "review only"
when = ["human", "!intent"]
description = "A person's change, here for review"

[[github.contexts]]
context = "ratchet/brief"
source = "brief"

[[github.contexts]]
context = "ratchet/second-pass"
source = "reviewer"
reviewer = "second-model"

[[github.contexts]]
context = "ratchet/round"
source = "round"

[github.reviewers]
count = 1
rerequest = true
ignore = ["*.md"]

[[github.reviewers.area]]
name = "source"
paths = ["src/"]
primary = ["rev-one", "rev-two"]
backup = ["rev-three"]

[github.reviewers.catch_all]
primary = ["rev-four"]

"#;

/// What the fake GitHub holds.
#[derive(Clone, Default)]
struct Scene {
    head: String,
    /// The head on the second read of the pull request, if it moved.
    moved_to: Option<String>,
    issue_comments: Value,
    pull_comments: Value,
    labels: Value,
    statuses: Value,
    requested: Value,
    reviews: Value,
    threads: Value,
    minimized: Value,
    repo_labels: Value,
    draft: bool,
}

fn scene(head: &str) -> Scene {
    Scene {
        head: head.to_string(),
        moved_to: None,
        issue_comments: json!([]),
        pull_comments: json!([]),
        labels: json!([{ "name": "agent wrote this" }]),
        statuses: json!([]),
        requested: json!([]),
        reviews: json!([]),
        threads: json!([]),
        minimized: json!([]),
        repo_labels: json!([]),
        draft: false,
    }
}

fn fake(s: Scene) -> (Arc<dyn Http>, Log) {
    let reads = Arc::new(AtomicUsize::new(0));
    common::fake(move |r: &Request| {
        let ok = |v: Value| Response {
            status: 200,
            body: v.to_string(),
        };
        if r.url == GRAPHQL {
            let q = r.json().unwrap()["query"].as_str().unwrap().to_string();
            return ok(if q.starts_with("mutation") {
                json!({ "data": {} })
            } else if q.contains("reviewThreads") {
                json!({ "data": { "repository": { "pullRequest": { "reviewThreads": {
                    "pageInfo": { "hasNextPage": false, "endCursor": null }, "nodes": s.threads } } } } })
            } else if q.contains("nodes(ids") {
                json!({ "data": { "nodes": s.minimized } })
            } else {
                json!({ "data": {} })
            });
        }
        let path = r.url.strip_prefix(API).unwrap_or(&r.url);
        let path = path.split('?').next().unwrap();
        if r.method != "GET" {
            return Response {
                status: 201,
                body: json!({ "id": 101, "node_id": "IC_new" }).to_string(),
            };
        }
        ok(match path {
            "/pulls/7" => {
                let n = reads.fetch_add(1, Ordering::SeqCst);
                let head = match (&s.moved_to, n) {
                    (Some(m), n) if n > 0 => m.clone(),
                    _ => s.head.clone(),
                };
                json!({ "number": 7, "title": "Tighten the auth check", "user": { "login": "author-login" },
                        "head": { "sha": head, "ref": "feat" }, "base": { "ref": "main" },
                        "draft": s.draft, "node_id": "PR_seven" })
            }
            "/pulls" => {
                json!([{ "number": 7, "head": { "sha": s.head }, "base": { "ref": "main" } }])
            }
            "/pulls/7/files" => json!([
                { "filename": "src/auth.txt", "additions": 2, "deletions": 0,
                  "patch": "@@ -0,0 +1,2 @@\n+line one\n+line two" },
                { "filename": "NOTES.md", "additions": 1, "deletions": 0, "patch": "@@ -0,0 +1 @@\n+x" },
            ]),
            "/issues/7/comments" => s.issue_comments.clone(),
            "/pulls/7/comments" => s.pull_comments.clone(),
            "/issues/7/labels" => s.labels.clone(),
            "/labels" => s.repo_labels.clone(),
            "/pulls/7/requested_reviewers" => json!({ "users": s.requested }),
            "/pulls/7/reviews" => s.reviews.clone(),
            p if p.starts_with("/commits/") => json!({ "statuses": s.statuses }),
            other => panic!("the fake has no GET {other}"),
        })
    })
}

/// The writes a log holds: everything but reads and GraphQL queries.
fn writes(log: &Log) -> Vec<Request> {
    common::sent(log)
        .into_iter()
        .filter(|r| {
            if r.url == GRAPHQL {
                return r.json().unwrap()["query"]
                    .as_str()
                    .unwrap()
                    .starts_with("mutation");
            }
            r.method != "GET"
        })
        .collect()
}

fn body(r: &Request) -> String {
    r.json().unwrap()["body"].as_str().unwrap_or("").to_string()
}

fn finding(t: &Team, p: &str, args: &[&str]) -> String {
    let mut all = vec!["--push", "origin", "finding", "add", p];
    all.extend_from_slice(args);
    let out = t.dev_b.ok(&t.b, &all);
    let at = out.find("finding F").unwrap();
    out[at + 8..].split_whitespace().next().unwrap().to_string()
}

#[test]
fn a_brief_review_and_threads_from_the_ledger_and_reruns_send_nothing() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        )
        .replacen("\n[flow]\n", &format!("{CONFIG}\n[flow]\n"), 1)
    });
    let (p, sha) = t.propose_branch("feat", "src/auth.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    let high = finding(
        &t,
        &p,
        &[
            "--severity",
            "high",
            "--verdict",
            "confirmed",
            "--summary",
            "the token is compared with ==, not in constant time",
            "--path",
            "src/auth.txt",
            "--lines",
            "2",
            "--reviewer",
            "security",
        ],
    );
    let lineless = finding(
        &t,
        &p,
        &[
            "--severity",
            "medium",
            "--blocking",
            "--summary",
            "no test covers a revoked token",
            "--reviewer",
            "second-model",
        ],
    );
    let question = finding(
        &t,
        &p,
        &[
            "--severity",
            "low",
            "--summary",
            "should a revoked token log the user out everywhere?",
            "--category",
            "question",
            "--site",
            "src/auth.txt:2",
            "--site",
            "src/session.txt",
        ],
    );
    let dropped = finding(
        &t,
        &p,
        &[
            "--severity",
            "medium",
            "--verdict",
            "refuted",
            "--summary",
            "the import looked unused",
        ],
    );
    t.dev_b.ok(
        &t.b,
        &[
            "--push",
            "origin",
            "review",
            "done",
            &p,
            "--scope",
            "full",
            "--reviewers",
            "security,second-model",
            "--cost",
            "0.42 USD",
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let mut a = t.dev_a.with("GITHUB_TOKEN", "placeholder-not-a-token");
    a.env
        .insert("GITHUB_REPOSITORY".into(), "team/project".into());
    common::write(
        &t.a.join(".ratchet/reviewers.local.toml"),
        "away = { file = \".ratchet/away.txt\" }\n",
    );
    common::write(&t.a.join(".ratchet/away.txt"), "# out this week\nrev-one\n");
    let round = "round: full, 4 finding(s), 2 blocking";
    let mut s = scene(&sha);
    s.statuses = json!([{ "context": "ratchet/round", "state": "success", "description": round }]);
    s.reviews = json!([
        { "user": { "login": "rev-three" }, "commit_id": "0000000000", "state": "COMMENTED" },
    ]);
    let run = |s: &Scene, args: &[&str]| {
        let (http, log) = fake(s.clone());
        let out = a
            .run_with(
                &t.a,
                args,
                Box::new(common::plugins(http, common::refusing())),
            )
            .unwrap();
        (out, log)
    };

    // A dry run reads and says, and writes nothing.
    let (out, log) = run(&s, &["github", "surface", "--pr", "7", "--dry-run"]);
    assert!(writes(&log).is_empty(), "{:?}", writes(&log));
    assert!(out.contains("dry-run: would post the brief on #7"), "{out}");
    assert!(
        out.contains("dry-run: would post a COMMENT review on #7"),
        "{out}"
    );
    assert!(out.contains("<!-- ratchet:brief -->"), "{out}");

    // The real thing.
    let (out, log) = run(&s, &["github", "surface", "--pr", "7"]);
    let w = writes(&log);
    assert_eq!(
        w.iter().map(line).collect::<Vec<_>>(),
        vec![
            format!("POST {API}/pulls/7/reviews"),
            format!("POST {API}/issues/7/comments"),
            format!("POST {API}/issues/7/labels"),
            format!("DELETE {API}/issues/7/labels/agent%20wrote%20this"),
            format!("POST {API}/statuses/{sha}"),
            format!("POST {API}/statuses/{sha}"),
            format!("POST {API}/pulls/7/requested_reviewers"),
        ],
        "{out}"
    );
    // The head was read again right before the review.
    let sent = common::sent(&log);
    let review_at = sent
        .iter()
        .position(|r| r.url.ends_with("/pulls/7/reviews"))
        .unwrap();
    assert_eq!(line(&sent[review_at - 1]), format!("GET {API}/pulls/7"));
    let review = w[0].json().unwrap();
    assert_eq!(review["event"], "COMMENT");
    assert_eq!(review["commit_id"], sha.as_str());
    let comments = review["comments"].as_array().unwrap();
    assert_eq!(comments.len(), 1, "{review}");
    assert_eq!(comments[0]["path"], "src/auth.txt");
    assert_eq!(comments[0]["line"], 2);
    assert_eq!(comments[0]["side"], "RIGHT");
    let inline = comments[0]["body"].as_str().unwrap().to_string();
    assert!(
        inline.starts_with(&format!("<!-- ratchet:finding {high} -->\n")),
        "{inline}"
    );
    assert!(
        inline.chars().count() - inline.lines().next().unwrap().len() <= 401,
        "{inline}"
    );

    let brief = body(&w[1]);
    println!("{brief}");
    assert!(
        brief.starts_with("<!-- ratchet:brief -->\n### Review brief: closed"),
        "{brief}"
    );
    assert!(brief.contains("#### Blocking (2)"), "{brief}");
    assert!(
        brief.contains(&format!("**{high}** high, confirmed, blocking (unmet)")),
        "{brief}"
    );
    assert!(
        brief.contains(&format!(
            "**{lineless}** medium, unverified, blocking (unmet)"
        )) && brief.contains("not on a line of this diff, so only here"),
        "{brief}"
    );
    assert!(
        brief.contains("#### Questions for the human (1)") && brief.contains(&question),
        "{brief}"
    );
    assert!(
        brief.contains("Also at `src/auth.txt:2`, `src/session.txt`."),
        "{brief}"
    );
    assert!(
        brief.contains("<details><summary><b>Intent and checks</b></summary>"),
        "{brief}"
    );
    assert!(brief.contains("| `tests` | unmet |"), "{brief}");
    assert!(
        brief.contains("<details><summary><b>Risk map</b></summary>")
            && brief.contains("| `source` | 1 | +2 −0 | 1 high |"),
        "{brief}"
    );
    assert!(
        brief.contains(&format!(
            "| `{p}` | full | security, second-model | 4 | 2 | 0.42 USD |"
        )),
        "{brief}"
    );
    assert!(
        brief.contains("<b>Dropped findings</b> (1)") && brief.contains(&dropped),
        "{brief}"
    );
    // Questions come before the collapsed sections, and blocking first of all.
    let at = |s: &str| brief.find(s).unwrap();
    assert!(at("#### Blocking") < at("#### Questions") && at("#### Questions") < at("<details>"));

    assert_eq!(w[2].json().unwrap()["labels"], json!(["review only"]));
    let contexts: Vec<Value> = w[4..6].iter().map(|r| r.json().unwrap()).collect();
    assert_eq!(contexts[0]["context"], "ratchet/brief");
    assert_eq!(contexts[0]["state"], "failure");
    assert_eq!(contexts[1]["context"], "ratchet/second-pass");
    assert_eq!(contexts[1]["state"], "failure");
    assert!(
        contexts[1]["description"]
            .as_str()
            .unwrap()
            .contains(&lineless)
    );
    // rev-three reviewed an older head, which covers the area, and is asked again.
    assert_eq!(w[6].json().unwrap()["reviewers"], json!(["rev-three"]));
    assert!(
        out.contains("source (1 file(s)): covered by rev-three"),
        "{out}"
    );

    // Run again against what that left: nothing to write.
    let mut again = s.clone();
    again.issue_comments = json!([{ "id": 55, "node_id": "IC_brief", "body": brief }]);
    again.pull_comments = json!([{ "id": 66, "body": inline }]);
    again.labels = json!([{ "name": "review only" }]);
    again.statuses = json!([
        { "context": "ratchet/round", "state": "success", "description": round },
        contexts[0], contexts[1],
    ]);
    again.requested = json!([{ "login": "rev-three" }]);
    let (out, log) = run(&again, &["github", "surface", "--pr", "7"]);
    assert!(writes(&log).is_empty(), "{out}\n{:?}", writes(&log));
    assert!(out.contains("brief unchanged"), "{out}");

    // A head that moved since it was read: no review goes to it.
    let mut moved = s.clone();
    moved.moved_to = Some("f".repeat(40));
    let (out, log) = run(&moved, &["github", "inline", "--pr", "7"]);
    assert!(writes(&log).is_empty(), "{:?}", writes(&log));
    assert!(out.contains("the head moved"), "{out}");

    // The other member answers the high finding: the brief is edited, a note says so, the earlier
    // note is minimized, and the finding's thread gets a reply and is resolved.
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(
        &t.b,
        &[
            "--push",
            "origin",
            "evidence",
            "record",
            "--obligation",
            &high,
            "--result",
            "pass",
            "--proposal",
            &p,
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let mut later = again.clone();
    later.issue_comments = json!([
        { "id": 55, "node_id": "IC_brief", "body": brief },
        { "id": 56, "node_id": "IC_note", "body": "<!-- ratchet:note -->\nan earlier note" },
    ]);
    later.minimized = json!([{ "id": "IC_note", "isMinimized": false }]);
    later.threads = json!([{ "id": "T1", "isResolved": false,
        "comments": { "nodes": [{ "databaseId": 66, "body": inline }] } }]);
    let (out, log) = run(&later, &["github", "surface", "--pr", "7"]);
    let w = writes(&log);
    let shapes: Vec<String> = w
        .iter()
        .map(|r| {
            if r.url == GRAPHQL {
                let q = r.json().unwrap()["query"].as_str().unwrap().to_string();
                let op = q.split(['(', '{']).nth(2).unwrap_or("").trim().to_string();
                format!("graphql {op}")
            } else {
                line(r)
            }
        })
        .collect();
    assert_eq!(
        shapes,
        vec![
            format!("PATCH {API}/issues/comments/55"),
            format!("POST {API}/issues/7/comments"),
            "graphql minimizeComment".to_string(),
            format!("POST {API}/pulls/7/comments/66/replies"),
            "graphql resolveReviewThread".to_string(),
            format!("POST {API}/statuses/{sha}"),
        ],
        "{out}"
    );
    let note = body(&w[1]);
    println!("{note}");
    assert!(
        note.starts_with("<!-- ratchet:note -->\n**Review brief updated**"),
        "{note}"
    );
    assert!(
        note.contains(&format!("no longer blocking `{high}`")),
        "{note}"
    );
    assert!(note.contains("(#issuecomment-55)"), "{note}");
    assert_eq!(w[2].json().unwrap()["variables"]["id"], "IC_note");
    assert!(body(&w[3]).starts_with(&format!("<!-- ratchet:resolved {high} -->")));
    assert_eq!(w[4].json().unwrap()["variables"]["id"], "T1");
    let edited = body(&w[0]);
    assert!(edited.contains("#### Blocking (1)"), "{edited}");
    assert!(
        edited.contains(&format!("**{high}** high, confirmed, blocking (met)")),
        "{edited}"
    );

    // A marked reply on the finding's thread; again, and it is the same reply.
    let (out, log) = run(
        &later,
        &[
            "github",
            "reply",
            "--pr",
            "7",
            "--finding",
            &high,
            "--body",
            "Fixed by comparing digests.",
        ],
    );
    let w = writes(&log);
    assert_eq!(
        line(&w[0]),
        format!("POST {API}/pulls/7/comments/66/replies"),
        "{out}"
    );
    let reply = body(&w[0]);
    assert!(
        reply.starts_with("<!-- ratchet:reply ") && reply.ends_with("Fixed by comparing digests.")
    );
    let mut replied = later.clone();
    replied.pull_comments = json!([{ "id": 66, "body": inline }, { "id": 67, "body": reply }]);
    let (out, log) = run(
        &replied,
        &[
            "github",
            "reply",
            "--pr",
            "7",
            "--finding",
            &high,
            "--body",
            "Fixed by comparing digests.",
        ],
    );
    assert!(
        writes(&log).is_empty() && out.contains("unchanged"),
        "{out}"
    );
    // A top-level reply goes on the pull request.
    let (_, log) = run(
        &later,
        &["github", "reply", "--pr", "7", "--body", "Thanks, all."],
    );
    assert_eq!(
        line(&writes(&log)[0]),
        format!("POST {API}/issues/7/comments")
    );
}

#[test]
fn reviewers_by_area_labels_checked_and_created() {
    let t = Team::new(|s| s.replacen("\n[flow]\n", &format!("{CONFIG}\n[flow]\n"), 1));
    let (_, sha) = t.propose_branch("feat", "src/auth.txt");
    let mut a = t.dev_a.with("GITHUB_TOKEN", "placeholder-not-a-token");
    a.env
        .insert("GITHUB_REPOSITORY".into(), "team/project".into());
    let run = |s: &Scene, args: &[&str]| {
        let (http, log) = fake(s.clone());
        let out = a
            .run_with(
                &t.a,
                args,
                Box::new(common::plugins(http, common::refusing())),
            )
            .unwrap();
        (out, log)
    };
    // Nobody asked yet: one primary for `src/`, the same one every time; NOTES.md is ignored.
    let s = scene(&sha);
    let (out, log) = run(&s, &["github", "reviewers", "7", "--dry-run"]);
    assert!(writes(&log).is_empty());
    assert!(out.contains("source (1 file(s)): rev-"), "{out}");
    assert!(
        out.contains("(primary)") && !out.contains("everything else"),
        "{out}"
    );
    assert!(out.contains("dry-run: would request rev-"), "{out}");
    let (again, _) = run(&s, &["github", "reviewers", "7", "--dry-run"]);
    assert_eq!(out, again);
    // Both primaries away: the backup.
    common::write(
        &t.a.join(".ratchet/reviewers.local.toml"),
        "away = { file = \".ratchet/away.txt\" }\n",
    );
    common::write(
        &t.a.join(".ratchet/away.txt"),
        "rev-one\nrev-two until 2999-01-01\n",
    );
    let (out, log) = run(&s, &["github", "reviewers", "--pr", "7"]);
    assert!(
        out.contains("rev-three (backup); skipped rev-one (away), rev-two (away)"),
        "{out}"
    );
    let w = writes(&log);
    assert_eq!(
        line(&w[0]),
        format!("POST {API}/pulls/7/requested_reviewers")
    );
    assert_eq!(w[0].json().unwrap()["reviewers"], json!(["rev-three"]));

    // Labels: one missing in the repository.
    let mut s = scene(&sha);
    s.repo_labels = json!([{ "name": "Review Only" }]);
    let (out, log) = run(&s, &["github", "labels", "--check"]);
    assert!(writes(&log).is_empty());
    assert!(
        out.contains("agent wrote this: missing") && out.contains("review only: exists"),
        "{out}"
    );
    let (_, log) = run(&s, &["github", "labels", "--create", "--dry-run"]);
    assert!(writes(&log).is_empty());
    let (_, log) = run(&s, &["github", "labels", "--create"]);
    let w = writes(&log);
    assert_eq!(w.len(), 1);
    assert_eq!(line(&w[0]), format!("POST {API}/labels"));
    assert_eq!(
        w[0].json().unwrap(),
        json!({ "name": "agent wrote this", "color": "5319e7", "description": "" })
    );
}

/// The mutation queries a log holds, by their first field.
fn mutations(log: &Log) -> Vec<String> {
    writes(log)
        .iter()
        .filter(|r| r.url == GRAPHQL)
        .map(|r| r.json().unwrap()["query"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_pull_request_stays_a_draft_until_its_author_says_ready() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        )
        .replace("\n[review]\n", "\n[review]\nready = true\n")
        .replacen("\n[flow]\n", &format!("{CONFIG}\n[flow]\n"), 1)
    });
    let (p, sha) = t.propose_branch("feat", "src/auth.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(
        &t.b,
        &["--push", "origin", "review", "done", &p, "--scope", "full"],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let mut a = t.dev_a.with("GITHUB_TOKEN", "placeholder-not-a-token");
    a.env
        .insert("GITHUB_REPOSITORY".into(), "team/project".into());
    let run = |s: &Scene, args: &[&str]| {
        let (http, log) = fake(s.clone());
        let out = a
            .run_with(
                &t.a,
                args,
                Box::new(common::plugins(http, common::refusing())),
            )
            .unwrap();
        (out, log)
    };

    // Marked ready by hand while the line waits: back to draft, with one reply for this head.
    let s = scene(&sha);
    let (_, log) = run(&s, &["github", "draft", "--pr", "7"]);
    let m = mutations(&log);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("convertPullRequestToDraft"), "{m:?}");
    let posted: Vec<String> = writes(&log)
        .iter()
        .filter(|r| r.url.ends_with("/issues/7/comments"))
        .map(body)
        .collect();
    assert_eq!(posted.len(), 1, "{posted:?}");
    let mark = format!("<!-- ratchet:draft {} -->", &sha[..10]);
    assert!(
        posted[0].starts_with(&mark) && posted[0].contains("Back to draft"),
        "{posted:?}"
    );
    // Again on the same head: put back, and no second reply.
    let mut s2 = scene(&sha);
    s2.issue_comments =
        json!([{ "id": 5, "body": format!("{mark}\nBack to draft"), "user": { "login": "bot" } }]);
    let (_, log) = run(&s2, &["github", "draft", "--pr", "7"]);
    assert_eq!(mutations(&log).len(), 1);
    assert!(
        !writes(&log)
            .iter()
            .any(|r| r.url.ends_with("/issues/7/comments")),
        "{:?}",
        writes(&log)
    );
    // A draft that waits stays one; nobody is asked to review; the brief says what it waits on.
    let mut d = scene(&sha);
    d.draft = true;
    let (_, log) = run(&d, &["github", "draft", "--pr", "7"]);
    assert!(writes(&log).is_empty(), "{:?}", writes(&log));
    let (out, log) = run(&d, &["github", "reviewers", "7"]);
    assert!(out.contains("waits on its author's ready"), "{out}");
    assert!(writes(&log).is_empty());
    let (out, _) = run(&d, &["github", "brief", "--pr", "7", "--dry-run"]);
    assert!(
        out.contains("Waiting on `dev/a` to say it's ready."),
        "{out}"
    );

    // The author says ready: marked ready for review, and the brief says so.
    t.dev_a.ok(&t.a, &["--push", "origin", "ready", &p]);
    let (_, log) = run(&d, &["github", "draft", "--pr", "7"]);
    let m = mutations(&log);
    assert!(
        m.len() == 1 && m[0].contains("markPullRequestReadyForReview"),
        "{m:?}"
    );
    let (out, _) = run(&s, &["github", "brief", "--pr", "7", "--dry-run"]);
    assert!(
        out.contains("Ready: `dev/a` says it's ready for review."),
        "{out}"
    );
    let (_, log) = run(&s, &["github", "draft", "--pr", "7"]);
    assert!(writes(&log).is_empty(), "{:?}", writes(&log));
}

#[test]
fn a_quieter_pull_request_folds_replies_mentions_nobody_and_notes_once_per_head() {
    let quiet = "\n[github.reply]\ntop = \"brief\"\n\n[github.notes]\nper = \"head\"\n";
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        )
        .replace("\n[github]\n", "\n[github]\nmention_self = false\n")
        .replacen(
            "\n[flow]\n",
            &format!(
                "{}{quiet}\n[flow]\n",
                CONFIG.replace(
                    "title = \"Review brief\"\n",
                    "title = \"Review brief\"\nlink = \"https://board.example/line/{short}\"\n",
                )
            ),
            1,
        )
    });
    let (p, sha) = t.propose_branch("feat", "src/auth.txt");
    let mut a = t.dev_a.with("GITHUB_TOKEN", "placeholder-not-a-token");
    a.env
        .insert("GITHUB_REPOSITORY".into(), "team/project".into());
    let run = |s: &Scene, args: &[&str]| {
        let (http, log) = fake(s.clone());
        let out = a
            .run_with(
                &t.a,
                args,
                Box::new(common::plugins(http, common::refusing())),
            )
            .unwrap();
        (out, log)
    };
    // The brief, with its link to the board.
    let s0 = scene(&sha);
    let (_, log) = run(&s0, &["github", "brief", "--pr", "7"]);
    let brief = body(&writes(&log)[0]);
    assert!(
        brief.contains(&format!(
            "[This line on the board](https://board.example/line/{p})"
        )),
        "{brief}"
    );
    // A top-level reply is folded into the brief, not posted; and mentions nobody.
    let mut s1 = scene(&sha);
    s1.issue_comments =
        json!([{ "id": 11, "node_id": "IC_brief", "body": brief, "user": { "login": "bot" } }]);
    let (out, log) = run(
        &s1,
        &[
            "github",
            "reply",
            "--pr",
            "7",
            "--body",
            "@author-login, both answered. cc @author-login-two",
        ],
    );
    assert!(out.contains("folded into the brief"), "{out}");
    let w = writes(&log);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(line(&w[0]), format!("PATCH {API}/issues/comments/11"));
    let folded = body(&w[0]);
    assert!(
        folded.contains("From the author")
            && folded.contains("author-login, both answered. cc @author-login-two")
            && !folded.contains("@author-login,"),
        "{folded}"
    );
    // The next render keeps what the author said.
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(
        &t.b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p,
            "--severity",
            "high",
            "--verdict",
            "confirmed",
            "--summary",
            "a blocker",
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let mut s2 = scene(&sha);
    s2.issue_comments =
        json!([{ "id": 11, "node_id": "IC_brief", "body": folded, "user": { "login": "bot" } }]);
    let (_, log) = run(&s2, &["github", "brief", "--pr", "7"]);
    let w = writes(&log);
    let edited = body(&w[0]);
    assert!(
        edited.contains("From the author") && edited.contains("both answered"),
        "{edited}"
    );
    // Its note is posted once for this head, and a later change on the same head edits it.
    assert!(
        w.iter()
            .any(|r| r.method == "POST" && body(r).contains("updated** for")),
        "{w:?}"
    );
    let note = w
        .iter()
        .find(|r| r.method == "POST" && body(r).contains("updated** for"))
        .map(body)
        .unwrap();
    let mut s3 = scene(&sha);
    s3.issue_comments = json!([
        { "id": 11, "node_id": "IC_brief", "body": brief, "user": { "login": "bot" } },
        { "id": 12, "node_id": "IC_note", "body": note, "user": { "login": "bot" } },
    ]);
    let (_, log) = run(&s3, &["github", "brief", "--pr", "7"]);
    let w = writes(&log);
    assert!(
        w.iter()
            .any(|r| line(r) == format!("PATCH {API}/issues/comments/12")),
        "{w:?}"
    );
    assert!(
        !w.iter()
            .any(|r| r.method == "POST" && body(r).contains("updated** for")),
        "{w:?}"
    );
}

#[test]
fn the_brief_can_be_a_check_run_instead_of_a_comment() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        )
        .replacen(
            "\n[flow]\n",
            &format!(
                "{}\n[flow]\n",
                CONFIG.replace(
                    "title = \"Review brief\"\n",
                    "title = \"Review brief\"\nwhere = \"check\"\n",
                )
            ),
            1,
        )
    });
    let (_, sha) = t.propose_branch("feat", "src/auth.txt");
    let mut a = t.dev_a.with("GITHUB_TOKEN", "placeholder-not-a-token");
    a.env
        .insert("GITHUB_REPOSITORY".into(), "team/project".into());
    let (http, log) = fake(scene(&sha));
    a.run_with(
        &t.a,
        &["github", "brief", "--pr", "7"],
        Box::new(common::plugins(http, common::refusing())),
    )
    .unwrap();
    let w = writes(&log);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(line(&w[0]), format!("POST {API}/check-runs"));
    let v = w[0].json().unwrap();
    assert_eq!(v["head_sha"], sha.as_str());
    assert_eq!(v["conclusion"], "neutral");
    assert!(
        v["output"]["summary"]
            .as_str()
            .unwrap()
            .contains("Review brief"),
        "{v}"
    );
}
