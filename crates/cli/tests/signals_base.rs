//! A failed check starts a round only when it isn't the base's failure too, through a fake GitHub: a
//! check failing on the base's current head is pre-existing (said, kept for the brief, no signals
//! event, no work), one the base passes is a round, one the base has no result for is a round by
//! default and none with `base = "passed"`, and the base turning green later makes the head's failure
//! a round then.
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
use std::sync::{Arc, Mutex};

const API: &str = "https://api.github.com/repos/team/project";

#[derive(Clone, Default)]
struct Hub {
    head: String,
    base: String,
    head_checks: Vec<Value>,
    base_checks: Option<Vec<Value>>,
}

fn serve(hub: &Arc<Mutex<Hub>>) -> Arc<dyn Http> {
    let hub = hub.clone();
    common::fake(move |r: &Request| {
        let h = hub.lock().unwrap().clone();
        let path = r.url.strip_prefix(API).unwrap_or(&r.url);
        let path = path.split_once('?').map_or(path, |(p, _)| p);
        let pr = json!({
            "number": 7, "head": { "sha": h.head }, "base": { "ref": "main", "sha": h.base },
            "user": { "login": "author-login" }, "mergeable": true, "labels": [],
        });
        let runs = |c: &[Value]| json!({ "total_count": c.len(), "check_runs": c });
        let body = match (r.method.as_str(), path) {
            ("GET", "/pulls") => json!([pr]),
            ("GET", "/pulls/7") => pr,
            ("GET", "/git/ref/heads/main") => json!({ "object": { "sha": h.base } }),
            ("GET", p) if p == format!("/commits/{}/check-runs", h.head) => runs(&h.head_checks),
            ("GET", p) if p == format!("/commits/{}/check-runs", h.base) => match &h.base_checks {
                Some(c) => runs(c),
                None => runs(&[]),
            },
            ("GET", p) if p.ends_with("/status") => json!({ "statuses": [] }),
            ("GET", "/issues/7/comments" | "/pulls/7/comments" | "/pulls/7/reviews") => json!([]),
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

fn at(m: u32) -> String {
    format!("2026-06-01T{:02}:{:02}:00Z", 10 + m / 60, m % 60)
}

fn check(name: &str, conclusion: &str, m: u32) -> Value {
    json!({ "name": name, "status": "completed", "conclusion": conclusion, "completed_at": at(m) })
}

fn team(base_rule: &str) -> Team {
    let rule = base_rule.to_string();
    Team::new(move |s| {
        let s = s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\nwork = \"\"\n",
        );
        format!("{s}\n[github.signals]\nquiet = 0\n[github.signals.ci]\nsettle = 0\n{rule}\n")
    })
}

fn signals(t: &Team, hub: &Arc<Mutex<Hub>>, m: u32) -> String {
    let now = at(m);
    t.dev_a
        .with("GITHUB_TOKEN", "placeholder-not-a-token")
        .with("GITHUB_REPOSITORY", "team/project")
        .run_with(
            &t.a,
            &["github", "signals", "--once", "--now", now.as_str()],
            Box::new(common::plugins(serve(hub), common::refusing())),
        )
        .unwrap_or_else(|e| panic!("signals: {e}"))
}

fn queue_has_signals(who: &Who, t: &Team) -> bool {
    let out = who.ok(&t.a, &["review", "queue", "--json"]);
    out.lines()
        .find(|l| l.starts_with('['))
        .is_some_and(|l| l.contains("\"signals\""))
}

#[test]
fn a_check_the_base_fails_too_is_pre_existing_and_starts_no_round() {
    let t = team("");
    let (_, sha) = t.propose_branch("feat", "feat.txt");
    let base = common::git(&t.a, &["rev-parse", "main"]);
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        base,
        head_checks: vec![check("build", "failure", 1), check("lint", "failure", 1)],
        base_checks: Some(vec![
            check("build", "failure", 0),
            check("lint", "success", 0),
        ]),
    }));
    let out = signals(&t, &hub, 5);
    assert!(
        out.contains("pre-existing, failing on the base") && out.contains("build"),
        "{out}"
    );
    // `lint` passes on the base, so it is the change's: a round, for it alone.
    assert!(
        out.contains(&format!("respond (ci): ci:{}:lint", &sha[..7])),
        "{out}"
    );
    assert!(!out.contains(&format!("ci:{}:build", &sha[..7])), "{out}");
    assert!(queue_has_signals(&t.dev_a, &t));

    // Only the base's failure: nothing to do.
    let t = team("");
    let (_, sha) = t.propose_branch("feat", "feat.txt");
    let base = common::git(&t.a, &["rev-parse", "main"]);
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        base,
        head_checks: vec![check("build", "failure", 1)],
        base_checks: Some(vec![check("build", "timed_out", 0)]),
    }));
    let out = signals(&t, &hub, 5);
    assert!(out.contains("pre-existing"), "{out}");
    assert!(out.contains("#7: nothing new"), "{out}");
    assert!(!queue_has_signals(&t.dev_a, &t), "no round for it");
    // The base goes green; the head still fails: now it is the change's.
    hub.lock().unwrap().base_checks = Some(vec![check("build", "success", 6)]);
    let out = signals(&t, &hub, 10);
    assert!(
        out.contains(&format!("respond (ci): ci:{}:build", &sha[..7])),
        "{out}"
    );
}

#[test]
fn a_base_with_no_result_counts_unless_the_rule_asks_for_a_pass() {
    for (rule, counts) in [
        ("", true),
        ("base = \"passed\"", false),
        ("base = \"off\"", true),
    ] {
        let t = team(rule);
        let (_, sha) = t.propose_branch("feat", "feat.txt");
        let base = common::git(&t.a, &["rev-parse", "main"]);
        let hub = Arc::new(Mutex::new(Hub {
            head: sha.clone(),
            base,
            head_checks: vec![check("build", "failure", 1)],
            base_checks: None,
        }));
        let out = signals(&t, &hub, 5);
        assert_eq!(
            out.contains(&format!("respond (ci): ci:{}:build", &sha[..7])),
            counts,
            "{rule}: {out}"
        );
        if !counts {
            assert!(out.contains("no result on the base"), "{out}");
        }
    }
}
