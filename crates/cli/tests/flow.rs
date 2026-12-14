//! The team's flow, end to end and offline: a signal comes in from the feedback system, Linear opens an
//! issue for it, a member refines the issue into an intent that grants an agent the work, the agent
//! proposes under that grant and nowhere else, CI passes it, the grantor's approval doesn't count and
//! another member's does, it lands, the issue moves to Done, and the feedback system hears the signal was
//! addressed. The feedback API is a localhost fake; Linear and GitHub are fakes that record requests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Who, items, serve_http, sourced_with, with_source};
use ratchet_http::{Http, Response};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn signal_to_issue_to_intent_to_agent_to_review_to_land() {
    let (api, feedback) = serve_http(|g| match g.method.as_str() {
        "GET" => {
            let mut all = items().as_array().unwrap().clone();
            all.push(json!({ "id": "fb-3", "category": "crash", "app_version": "2.3", "severity": "high",
                             "text": "Crashed again on login", "created": "2026-11-29T12:00:00Z", "key": "crash:login" }));
            (200, serde_json::Value::Array(all).to_string())
        }
        _ => (200, "{}".into()),
    });
    let made = Arc::new(AtomicUsize::new(0));
    let counter = made.clone();
    let (linear, linear_log) = common::fake(move |r| {
        let q = r.json().unwrap();
        let query = q["query"].as_str().unwrap().to_string();
        let data = if query.starts_with("query Issue") {
            let key = q["variables"]["id"].as_str().unwrap().to_string();
            json!({ "issue": {
                "id": format!("uuid-{key}"), "identifier": key, "title": "Crash at login",
                "description": "Acceptance: logging in works on 2.3. Value: high, it blocks everyone.", "priority": 1,
                "state": { "name": "Todo" },
                "team": { "states": { "nodes": [ { "id": "s1", "name": "Todo" }, { "id": "s2", "name": "Done" } ] } },
                "comments": { "nodes": [] } } })
        } else if query.starts_with("mutation IssueCreate") {
            let n = 9 + counter.fetch_add(1, Ordering::SeqCst);
            json!({ "issueCreate": { "success": true, "issue": { "id": format!("uuid-ENG-{n}"), "identifier": format!("ENG-{n}") } } })
        } else {
            json!({ "ok": { "success": true } })
        };
        Response {
            status: 200,
            body: json!({ "data": data }).to_string(),
        }
    });
    let Some(t) = sourced_with(&api, "github = \"\"\nlinear = \"\"\n", |s| {
        s.replace(
            "[linear]\n# landed_state = \"Done\"",
            "[linear]\nlanded_state = \"Done\"\nsignals = { open = true, team_id = \"team-1\" }\n#",
        )
    }) else {
        eprintln!("no Python 3 here: the flow test needs it");
        return;
    };
    let launcher = |gh: Arc<dyn Http>| Box::new(common::plugins(gh, linear.clone()));
    let refuse = common::refusing;
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let with_linear = |w: &Who| with_source(&t, w).with("LINEAR_API_KEY", "placeholder-not-a-key");

    // 1. Feedback comes in as signals, pulled on CI's schedule; Linear opens one issue per kind of crash.
    let ci = with_linear(&t.ci);
    let out = ci
        .run_with(
            c,
            &[
                "--key-env",
                "RATCHET_CI_KEY",
                "--push",
                "origin",
                "feedback",
                "pull",
            ],
            launcher(refuse()),
        )
        .unwrap();
    assert!(out.contains("3 new signal(s)"), "{out}");
    assert!(
        out.contains("gathers on"),
        "two crashes with one key gather on one issue: {out}"
    );
    let opened = common::sent(&linear_log)
        .iter()
        .filter(|r| {
            r.json().unwrap()["query"]
                .as_str()
                .unwrap()
                .starts_with("mutation IssueCreate")
        })
        .count();
    assert_eq!(
        opened, 2,
        "one issue for the login crashes, one for the idea"
    );
    t.dev_a.ok(a, &["sync"]);
    let list = t.dev_a.ok(a, &["signal", "list"]);
    let crash = list.lines().find(|l| l.contains("crash feedback")).unwrap();
    let issue = crash.split("-> ").nth(1).unwrap().trim().to_string();
    assert_eq!(
        list.lines()
            .filter(|l| l.contains(&format!("-> {issue}")))
            .count(),
        2,
        "{list}"
    );

    // 2. The agent can't propose: nobody has granted it anything.
    let (agent, agent_key) = t.extra["agent"].clone();
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    common::write(&a.join("src/login.txt"), "fixed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "fix the login crash"]);
    let err = agent.fails(a, &["propose"]);
    assert!(
        err.contains("holds no seat in this ledger, and no grant"),
        "{err}"
    );

    // 3. A member refines the issue in Linear, then marks the intent ready: a grant for the agent. CI,
    // which holds no `refine`, can't.
    let err = ci
        .run_with(
            c,
            &[
                "--key-env",
                "RATCHET_CI_KEY",
                "intent",
                "ready",
                &issue,
                "--agent",
                &agent_key,
            ],
            launcher(refuse()),
        )
        .unwrap_err();
    assert!(
        err.contains("may not share") || err.contains("doesn't hold `refine`"),
        "{err}"
    );
    let dev_a = with_linear(&t.dev_a);
    let out = dev_a
        .run_with(
            a,
            &[
                "--push", "origin", "intent", "ready", &issue, "--agent", &agent_key, "--names",
                "src/*", "--events", "10",
            ],
            launcher(refuse()),
        )
        .unwrap();
    assert!(
        out.contains("signing share") && out.contains("signing intent"),
        "{out}"
    );
    assert!(out.contains("with 2 linked signal(s)"), "{out}");
    let shown = t.dev_a.ok(a, &["intent", "show", &issue]);
    assert!(
        shown.contains("refined by dev/a") && shown.contains("`propose main src/*`, 10 event(s)"),
        "{shown}"
    );

    // 4. The agent proposes under its grant, and nowhere outside its names.
    common::write(&a.join("README.md"), "changed by the agent\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "and the readme"]);
    let err = agent.fails(a, &["propose"]);
    assert!(err.contains("outside its grant: README.md"), "{err}");
    common::git(a, &["reset", "--quiet", "--hard", "HEAD~1"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    let p = common::id_after(&out, "proposed ");
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(
        status.contains("grant      share") && status.contains("author     dev/a"),
        "{status}"
    );
    common::git(a, &["push", "--quiet", "origin", "agent-work"]);
    let sha = common::git(a, &["rev-parse", "HEAD"]);

    // 5. CI passes it. The grantor's approval doesn't count: the agent works as their voice.
    common::git(c, &["fetch", "--quiet", "origin", "+agent-work:agent-work"]);
    t.ci.ok(
        c,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "pass",
            "--proposal",
            "agent-work",
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
    t.dev_a.ok(a, &["sync"]);
    let out = t.dev_a.ok(a, &["approve", &p, "--push", "origin"]);
    assert!(out.contains("this proposal is your voice"), "{out}");
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(
        status.contains(": closed")
            && status.contains("1 more `approve`")
            && status.contains("(the author)"),
        "{status}"
    );
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &["approve", &p, "--push", "origin"]);
    t.dev_a.ok(a, &["sync"]);
    assert!(t.dev_a.ok(a, &["status", &p]).contains(": open"));

    // 6. The pull request's comment names the intent and who refined it.
    let pr = sha.clone();
    let (github, gh_log) = common::fake(move |r| {
        let body = if r.method == "GET" && r.url.ends_with("/pulls/7") {
            json!({ "number": 7, "head": { "sha": pr }, "base": { "ref": "main" } })
        } else if r.method == "GET" {
            json!([])
        } else {
            json!({ "id": 1 })
        };
        Response {
            status: if r.method == "GET" { 200 } else { 201 },
            body: body.to_string(),
        }
    });
    t.dev_a
        .with("GITHUB_TOKEN", "placeholder-not-a-token")
        .with("GITHUB_REPOSITORY", "team/project")
        .run_with(a, &["github", "comment", "--pr", "7"], launcher(github))
        .unwrap();
    let comment = common::sent(&gh_log).last().unwrap().json().unwrap()["body"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        comment.contains(&format!("intent {issue}, refined by dev/a")),
        "{comment}"
    );

    // 7. It lands: the issue moves to Done, and the feedback system hears both crashes were addressed.
    let before = common::sent(&linear_log).len();
    let out = dev_a
        .run_with(a, &["land", &p], launcher(refuse()))
        .unwrap();
    assert!(
        out.contains("landed") && out.contains("main is at"),
        "{out}"
    );
    assert!(out.contains("reported addressed to its source"), "{out}");
    let moved: Vec<serde_json::Value> = common::sent(&linear_log)[before..]
        .iter()
        .filter_map(|r| r.json())
        .filter(|q| {
            q["query"]
                .as_str()
                .unwrap()
                .starts_with("mutation IssueUpdate")
        })
        .map(|q| q["variables"].clone())
        .collect();
    assert_eq!(
        moved,
        vec![json!({ "id": format!("uuid-{issue}"), "input": { "stateId": "s2" } })]
    );
    let mut resolved: Vec<String> = feedback
        .lock()
        .unwrap()
        .iter()
        .filter(|g| g.method == "POST")
        .map(|g| g.path.clone())
        .collect();
    resolved.sort();
    assert_eq!(
        resolved,
        ["/feedback/fb-1/resolved", "/feedback/fb-3/resolved"]
    );
    assert!(t.dev_a.ok(a, &["status", &p]).contains(": landed"));
}
