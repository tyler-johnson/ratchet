//! Signals from GitHub that create work, offline: a fake GitHub holding one pull request, its checks,
//! comments, reviews and threads, and `ratchet github signals` reading it into `review.signals` events
//! that `review queue` turns into `respond` or `recheck` work for the author. A failed check waits for
//! the quiet window and for the head's other checks; advisory and ignored checks; people's comments
//! and reviews, never a bot's, the agent's or marked output; a conflict counted once per base; a
//! blocking thread nobody on the author's side answered; a label asking for a sweep; a watermark that
//! answers what came before it. Nothing it records changes a decision, and no text or login reaches the
//! ledger.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who};
use ratchet_http::{Http, Request, Response};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};

const API: &str = "https://api.github.com/repos/team/project";

/// What the fake GitHub holds.
#[derive(Clone, Default)]
struct Hub {
    head: String,
    base: String,
    mergeable: Option<bool>,
    labels: Vec<String>,
    checks: Vec<Value>,
    statuses: Vec<Value>,
    comments: Vec<Value>,
    inline: Vec<Value>,
    reviews: Vec<Value>,
}

fn serve(hub: &Arc<Mutex<Hub>>) -> Arc<dyn Http> {
    let hub = hub.clone();
    common::fake(move |r: &Request| {
        let h = hub.lock().unwrap().clone();
        let path = r.url.strip_prefix(API).unwrap_or(&r.url);
        let path = path.split_once('?').map_or(path, |(p, _)| p);
        let pr = json!({
            "number": 7, "head": { "sha": h.head }, "base": { "ref": "main", "sha": h.base },
            "user": { "login": "author-login" }, "mergeable": h.mergeable,
            "labels": h.labels.iter().map(|l| json!({ "name": l })).collect::<Vec<_>>(),
        });
        let body = match (r.method.as_str(), path) {
            ("GET", "/pulls") => json!([pr]),
            ("GET", "/pulls/7") => pr,
            ("GET", "/git/ref/heads/main") => json!({ "object": { "sha": h.base } }),
            ("GET", p) if p == format!("/commits/{}/check-runs", h.head) => {
                json!({ "total_count": h.checks.len(), "check_runs": h.checks })
            }
            ("GET", p) if p == format!("/commits/{}/status", h.head) => {
                json!({ "statuses": h.statuses })
            }
            ("GET", "/issues/7/comments") => json!(h.comments),
            ("GET", "/pulls/7/comments") => json!(h.inline),
            ("GET", "/pulls/7/reviews") => json!(h.reviews),
            _ => {
                return Response {
                    status: 404,
                    body: "{}".into(),
                };
            }
        };
        Response {
            status: 200,
            body: body.to_string(),
        }
    })
    .0
}

/// A time, `m` minutes after ten o'clock on a day.
fn at(m: u32) -> String {
    format!("2026-06-01T{:02}:{:02}:00Z", 10 + m / 60, m % 60)
}

fn team() -> Team {
    Team::new(|s| {
        let s = s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\nwork = \"\"\n",
        );
        format!(
            "{s}\n[github.signals]\nquiet = 10\nagent_logins = [\"agent-login\"]\n\
             [github.signals.ci]\nadvisory = [\"coverage\"]\nignore = [\"docs-preview\"]\nsettle = 30\n\
             [github.signals.labels]\nnames = [\"ratchet: recheck\"]\n"
        )
    })
}

fn github(who: &Who) -> Who {
    who.with("GITHUB_TOKEN", "placeholder-not-a-token")
        .with("GITHUB_REPOSITORY", "team/project")
}

/// `github signals --once --now <m>` in a's clone, through the fake.
fn signals(t: &Team, hub: &Arc<Mutex<Hub>>, m: u32, extra: &[&str]) -> String {
    let now = at(m);
    let mut args = vec!["github", "signals", "--once", "--now", now.as_str()];
    args.extend_from_slice(extra);
    github(&t.dev_a)
        .run_with(
            &t.a,
            &args,
            Box::new(common::plugins(serve(hub), common::refusing())),
        )
        .unwrap_or_else(|e| panic!("signals: {e}"))
}

fn queue(t: &Team) -> Vec<Value> {
    let out = t.dev_a.ok(&t.a, &["review", "queue", "--json"]);
    let line = out.lines().find(|l| l.starts_with('[')).unwrap();
    serde_json::from_str::<Value>(line)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn item_for<'a>(q: &'a [Value], p: &str) -> &'a Value {
    q.iter()
        .find(|i| i["proposal"].as_str().is_some_and(|x| x.contains(p)))
        .unwrap_or_else(|| panic!("no item for {p} in {q:?}"))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Every event's bytes in a clone's store, as text where they are text.
fn ledger_text(dir: &Path) -> String {
    let names = common::git(
        dir,
        &["ls-tree", "-r", "--name-only", "refs/ratchet/events"],
    );
    let mut all = String::new();
    for n in names.lines() {
        all.push_str(&common::git(
            dir,
            &["show", &format!("refs/ratchet/events:{n}")],
        ));
    }
    all
}

fn check(name: &str, conclusion: Option<&str>, completed: Option<String>) -> Value {
    json!({
        "name": name, "status": if conclusion.is_some() { "completed" } else { "in_progress" },
        "conclusion": conclusion, "completed_at": completed,
    })
}

fn comment(id: u64, login: &str, kind: &str, body: &str, m: u32) -> Value {
    json!({ "id": id, "user": { "login": login, "type": kind }, "body": body, "created_at": at(m) })
}

#[test]
fn failed_ci_waits_for_quiet_and_the_other_checks_then_is_the_authors_work_once() {
    let t = team();
    let (p, sha) = t.propose_branch("feat", "feat.txt");
    let short7 = &sha[..7];
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        base: common::git(&t.a, &["rev-parse", "main"]),
        mergeable: Some(true),
        checks: vec![
            check("build", Some("failure"), Some(at(0))),
            check("tests", None, None),
            check("docs-preview", Some("failure"), Some(at(0))),
            check("coverage", Some("cancelled"), Some(at(0))),
        ],
        // Ratchet's own status, pending while the decision is closed, is never waited for.
        statuses: vec![
            json!({ "context": "ratchet", "state": "pending", "updated_at": at(0) }),
            json!({ "context": "ratchet/approvals", "state": "pending", "updated_at": at(0) }),
        ],
        ..Hub::default()
    }));
    let before = t.dev_a.ok(&t.a, &["status", &p, "--json"]);

    let out = signals(&t, &hub, 5, &[]);
    assert!(
        out.contains("#7: 1 new signal(s); quiet until 2026-06-01T10:10:00Z"),
        "{out}"
    );
    let out = signals(&t, &hub, 15, &[]);
    assert!(
        out.contains("other check(s) still running: waits for them until 2026-06-01T10:30:00Z"),
        "{out}"
    );
    assert!(queue(&t).iter().all(|i| i.get("signals").is_none()));

    // Past the settle wait, the failure is work, though `tests` still runs.
    let out = signals(&t, &hub, 31, &[]);
    assert!(
        out.contains(&format!("#7: respond (ci): ci:{short7}:build")),
        "{out}"
    );
    let q = queue(&t);
    let item = item_for(&q, &p);
    assert!(
        strings(&item["waits"]).contains(&"respond".to_string()),
        "{item}"
    );
    assert_eq!(
        strings(&item["signals"]),
        vec![format!("ci:{short7}:build")]
    );
    assert!(
        strings(&item["respond"])
            .iter()
            .any(|r| r.starts_with("signals:")),
        "{item}"
    );
    // The author's machine takes it; another member's doesn't.
    let next = t.dev_a.ok(&t.a, &["work", "next", "--actions", "respond"]);
    assert!(next.contains("next: respond on"), "{next}");
    t.dev_b.ok(&t.b, &["sync"]);
    let next = t.dev_b.ok(&t.b, &["work", "next", "--actions", "respond"]);
    assert!(next.contains("nothing this machine may take"), "{next}");

    // Read again, nothing is new: an item counts once.
    let out = signals(&t, &hub, 40, &[]);
    assert!(
        out.contains("#7: nothing new since 2026-06-01T10:31:00Z"),
        "{out}"
    );

    // `tests` fails later, and the advisory `coverage` fails outright: both count, after the quiet.
    {
        let mut h = hub.lock().unwrap();
        h.checks[1] = check("tests", Some("failure"), Some(at(41)));
        h.checks[3] = check("coverage", Some("failure"), Some(at(42)));
    }
    let out = signals(&t, &hub, 53, &[]);
    assert!(
        out.contains(&format!(
            "#7: respond (ci): ci:{short7}:coverage, ci:{short7}:tests"
        )),
        "{out}"
    );

    // A round that finishes leaves a watermark with no items, which answers what came before it.
    let out = signals(&t, &hub, 60, &["--mark", "--pr", "7"]);
    assert!(out.contains("watermark at 2026-06-01T11:00:00Z"), "{out}");
    let q = queue(&t);
    assert!(item_for(&q, &p).get("signals").is_none(), "{q:?}");

    // Signals decide nothing.
    let after = t.dev_a.ok(&t.a, &["status", &p, "--json"]);
    let state = |s: &str| serde_json::from_str::<Value>(s).unwrap()["state"].clone();
    assert_eq!(state(&before), state(&after));
}

#[test]
fn peoples_comments_threads_conflicts_and_labels_are_work_and_bots_are_not() {
    let t = team();
    let (p, sha) = t.propose_branch("feat", "feat.txt");
    let short7 = sha[..7].to_string();
    let b1 = "1111111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string();
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        base: b1.clone(),
        mergeable: Some(false),
        comments: vec![
            comment(101, "reviewer-login", "User", "please rename the helper", 0),
            comment(102, "ci-helper[bot]", "Bot", "coverage went down", 0),
            comment(103, "agent-login", "User", "fixed in the last push", 0),
            comment(
                104,
                "author-login",
                "User",
                "<!-- ratchet:summary -->\n### Ratchet",
                0,
            ),
        ],
        reviews: vec![
            json!({ "id": 201, "user": { "login": "reviewer-login", "type": "User" }, "state": "CHANGES_REQUESTED",
                    "body": "", "submitted_at": at(1), "commit_id": sha }),
            json!({ "id": 202, "user": { "login": "other-login", "type": "User" }, "state": "APPROVED",
                    "body": "", "submitted_at": at(1), "commit_id": sha }),
        ],
        inline: vec![
            comment(
                301,
                "reviewer-login",
                "User",
                "<!-- ratchet:blocking --> this leaks the handle",
                2,
            ),
            comment(
                302,
                "reviewer-login",
                "User",
                "<!-- ratchet:blocking --> off by one",
                2,
            ),
            json!({ "id": 303, "in_reply_to_id": 302, "user": { "login": "author-login", "type": "User" },
                    "body": "good catch, fixed", "created_at": at(2) }),
        ],
        ..Hub::default()
    }));

    let out = signals(&t, &hub, 5, &[]);
    assert!(out.contains("quiet until 2026-06-01T10:12:00Z"), "{out}");
    // The blocking threads' first comments carry a marker of ratchet's output, so they count as
    // threads, not as comments; 302 was answered by the author, so only 301 is a thread.
    let out = signals(&t, &hub, 13, &[]);
    let q = queue(&t);
    let got = strings(&item_for(&q, &p)["signals"]);
    let want: Vec<String> = [
        "comment:101",
        "comment:303",
        "conflict:1111111111",
        "review:201",
        "thread:301",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(got, want, "{out}");

    // The same conflict at the same base isn't counted again; at a new base it is.
    let out = signals(&t, &hub, 20, &[]);
    assert!(out.contains("nothing new"), "{out}");
    hub.lock().unwrap().base = "2222222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into();
    let out = signals(&t, &hub, 21, &[]);
    assert!(
        out.contains("#7: respond (conflict): conflict:2222222222"),
        "{out}"
    );

    // A label asks for a sweep: recheck, once per head, for the author.
    hub.lock().unwrap().labels = vec!["ratchet: recheck".into()];
    let out = signals(&t, &hub, 22, &[]);
    assert!(
        out.contains(&format!(
            "#7: recheck (request): label:ratchet--recheck:{short7}"
        )),
        "{out}"
    );
    let q = queue(&t);
    let item = item_for(&q, &p);
    assert!(
        strings(&item["waits"]).contains(&"recheck".to_string()),
        "{item}"
    );
    let next = t.dev_a.ok(&t.a, &["work", "next", "--actions", "recheck"]);
    assert!(next.contains("next: recheck"), "{next}");
    let out = signals(&t, &hub, 23, &[]);
    assert!(out.contains("nothing new"), "{out}");

    // Ids and check names reach the ledger; nobody's words or logins do.
    let text = ledger_text(&t.a);
    for never in [
        "reviewer-login",
        "author-login",
        "please rename",
        "leaks the handle",
        "good catch",
    ] {
        assert!(!text.contains(never), "`{never}` is in the ledger");
    }
    assert!(text.contains("team/project#7"));
}

#[test]
fn sources_turned_off_read_nothing_of_theirs() {
    let t = Team::new(|s| {
        let s = s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        );
        format!(
            "{s}\n[github.signals]\nquiet = 0\nci = false\nconflict = false\ncomments = {{ enabled = false }}\n\
             threads = false\n"
        )
    });
    let (_, sha) = t.propose_branch("feat", "feat.txt");
    let hub = Arc::new(Mutex::new(Hub {
        head: sha,
        base: common::git(&t.a, &["rev-parse", "main"]),
        mergeable: Some(false),
        checks: vec![check("build", Some("failure"), Some(at(0)))],
        comments: vec![comment(101, "reviewer-login", "User", "please rename", 0)],
        ..Hub::default()
    }));
    let http = serve(&hub);
    let log_http = common::fake({
        let http = http.clone();
        move |r: &Request| http.send(r).unwrap()
    });
    let out = github(&t.dev_a)
        .run_with(
            &t.a,
            &["github", "signals", "--once", "--now", &at(30)],
            Box::new(common::plugins(log_http.0, common::refusing())),
        )
        .unwrap();
    assert!(out.contains("#7: nothing new"), "{out}");
    let urls: Vec<String> = common::sent(&log_http.1).iter().map(common::line).collect();
    assert!(
        urls.iter().all(|u| !u.contains("check-runs")
            && !u.contains("/comments")
            && !u.contains("/reviews")),
        "{urls:?}"
    );
}

fn line(id: u64, review: u64, login: &str, body: &str, m: u32) -> Value {
    json!({ "id": id, "pull_request_review_id": review, "user": { "login": login, "type": "User" },
            "body": body, "created_at": at(m) })
}

fn reviewed(id: u64, state: &str, body: &str, m: u32) -> Value {
    json!({ "id": id, "user": { "login": "reviewer-login", "type": "User" }, "state": state, "body": body,
            "submitted_at": at(m) })
}

#[test]
fn a_review_is_one_round_a_question_a_reply_and_a_suggestion_a_mechanical_round() {
    let t = team();
    let (p, sha) = t.propose_branch("feat", "feat.txt");
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        base: common::git(&t.a, &["rev-parse", "main"]),
        mergeable: Some(true),
        // One review with two line comments: one item, one round.
        reviews: vec![reviewed(401, "COMMENTED", "", 0)],
        inline: vec![
            line(501, 401, "reviewer-login", "rename this", 0),
            line(502, 401, "reviewer-login", "and this", 0),
        ],
        ..Hub::default()
    }));
    let out = signals(&t, &hub, 11, &[]);
    assert!(out.contains("#7: respond (review): review:401"), "{out}");
    let q = queue(&t);
    assert_eq!(strings(&item_for(&q, &p)["cause"]), ["review"]);
    signals(&t, &hub, 12, &["--mark", "--pr", "7"]);

    // A comment that only asks gets a reply, and no round.
    hub.lock().unwrap().comments = vec![comment(
        601,
        "reviewer-login",
        "User",
        "[question] why a mutex here?",
        20,
    )];
    let out = signals(&t, &hub, 31, &[]);
    assert!(
        out.contains("#7: reply (review): reply:comment:601"),
        "{out}"
    );
    let q = queue(&t);
    let item = item_for(&q, &p);
    assert!(
        strings(&item["waits"]).contains(&"reply".to_string()),
        "{item}"
    );
    assert!(
        !strings(&item["waits"]).contains(&"respond".to_string()),
        "{item}"
    );
    let next = t.dev_a.ok(&t.a, &["work", "next", "--actions", "reply"]);
    assert!(next.contains("next: reply"), "{next}");
    signals(&t, &hub, 32, &["--mark", "--pr", "7"]);

    // A review made only of suggested edits is a mechanical round.
    {
        let mut h = hub.lock().unwrap();
        h.reviews.push(reviewed(402, "COMMENTED", "", 40));
        h.inline.push(line(
            503,
            402,
            "reviewer-login",
            "```suggestion\nlet n = 1;\n```",
            40,
        ));
    }
    let out = signals(&t, &hub, 51, &[]);
    assert!(
        out.contains("#7: mechanical (review): suggest:review:402"),
        "{out}"
    );
    let q = queue(&t);
    assert!(strings(&item_for(&q, &p)["waits"]).contains(&"mechanical".to_string()));

    // The author applies it and proposes again: that proposal's review is mechanical, its cause the push.
    let a = &t.a;
    common::write(&a.join("feat.txt"), "let n = 1;\n");
    common::git(a, &["commit", "--quiet", "-am", "apply the suggestion"]);
    let out = t.dev_a.ok(a, &["--push", "origin", "propose"]);
    let p2 = common::id_after(&out, "proposed ");
    let q = queue(&t);
    let item = item_for(&q, &p2);
    assert_eq!(item["size"], "mechanical", "{item}");
    t.dev_b.ok(&t.b, &["sync"]);
    let out = t.dev_b.ok(
        &t.b,
        &[
            "review",
            "done",
            &p2,
            "--scope",
            "mechanical",
            "--cause",
            "push,review",
        ],
    );
    assert!(out.contains("round on"), "{out}");
    let err = t.dev_b.fails(
        &t.b,
        &[
            "review", "done", &p2, "--scope", "full", "--cause", "boredom",
        ],
    );
    assert!(err.contains("--cause is some of"), "{err}");
}

#[test]
fn a_teams_classifier_decides_a_question_and_a_round_when_unsure() {
    let Some(py) = common::python() else {
        eprintln!("no Python 3 here: the classifier's stand-in needs it");
        return;
    };
    let t = Team::new(move |s| {
        let s = s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        );
        // A question when a line begins with "how".
        format!(
            "{s}\n[github.signals]\nquiet = 0\n[github.signals.comments]\nquestions = []\n\
             classify = [\"{py}\", \"-c\", \"import sys; print('question' if any(l.lower().startswith('how') \
             for l in sys.stdin) else 'change')\"]\n"
        )
    });
    let (_, sha) = t.propose_branch("feat", "feat.txt");
    let hub = Arc::new(Mutex::new(Hub {
        head: sha,
        base: common::git(&t.a, &["rev-parse", "main"]),
        comments: vec![comment(
            701,
            "reviewer-login",
            "User",
            "How does this retry?",
            0,
        )],
        ..Hub::default()
    }));
    let out = signals(&t, &hub, 1, &[]);
    assert!(
        out.contains("#7: reply (review): reply:comment:701"),
        "{out}"
    );
    hub.lock().unwrap().comments.push(comment(
        702,
        "reviewer-login",
        "User",
        "This drops errors.",
        2,
    ));
    let out = signals(&t, &hub, 3, &[]);
    assert!(out.contains("#7: respond (review): comment:702"), "{out}");
}
