//! Linear through a fake that records every GraphQL request. Issues are context: linking and syncing
//! change no ruling. No request leaves the process, and the key is a placeholder.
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
use ratchet_http::{Http, Log, Request, Response};
use serde_json::json;
use std::sync::Arc;

const KEY: &str = "placeholder-not-a-key";

fn linear(who: &Who) -> Who {
    let mut w = who.clone();
    w.env.insert("LINEAR_API_KEY".into(), KEY.into());
    w
}

/// A fake Linear: every issue exists, is "In Progress", and has the given comments.
fn fake(comments: serde_json::Value) -> (Arc<dyn Http>, Log) {
    common::fake(move |r: &Request| {
        let q = r.json().unwrap();
        let query = q["query"].as_str().unwrap();
        let body = if query.starts_with("query Issue") {
            let key = q["variables"]["id"].as_str().unwrap();
            json!({ "data": { "issue": {
                "id": format!("uuid-{key}"), "identifier": key, "state": { "name": "In Progress" },
                "team": { "states": { "nodes": [
                    { "id": "s1", "name": "In Progress" }, { "id": "s2", "name": "Done" } ] } },
                "comments": { "nodes": comments.clone() } } } })
        } else {
            json!({ "data": { "ok": { "success": true } } })
        };
        Response {
            status: 200,
            body: body.to_string(),
        }
    })
}

fn query_name(r: &Request) -> String {
    let q = r.json().unwrap();
    let text = q["query"].as_str().unwrap().to_string();
    let name = text.split_whitespace().nth(1).unwrap();
    name.split('(').next().unwrap().to_string()
}

#[test]
fn issues_link_from_branch_names_and_by_hand_and_get_one_comment_each() {
    let t = Team::new(|s| {
        s.replace("issue_prefixes = []", "issue_prefixes = [\"ENG\"]")
            .replace(
                "[linear]\n# landed_state = \"Done\"",
                "[linear]\nteams = [\"ENG\"]\nlanded_state = \"Done\"",
            )
    });
    let (p, _) = t.propose_branch("eng-42-faster-start", "fast.txt");
    let status = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(status.contains("issues     ENG-42"), "{status}");
    assert!(
        t.dev_a
            .ok(&t.a, &["linear", "link", &p, "eng-7"])
            .contains("ENG-7")
    );
    let again = t.dev_a.ok(
        &t.a,
        &[
            "linear",
            "link",
            &p,
            "--from-text",
            "Faster start (ENG-42, UTF-8)",
        ],
    );
    assert!(again.contains("nothing new"), "{again}");

    // A dry run sends nothing.
    let (f, log) = ratchet_http::Fake::refusing();
    let http: Arc<dyn Http> = Arc::new(f);
    let out = t
        .dev_a
        .run_with(
            &t.a,
            &["linear", "sync", "--dry-run"],
            Box::new(common::plugins(common::refusing(), http)),
        )
        .unwrap();
    assert!(
        out.contains("ENG-42: would comment") && out.contains("ENG-7"),
        "{out}"
    );
    assert!(common::sent(&log).is_empty());

    let a = linear(&t.dev_a);
    let (http, log) = fake(json!([]));
    let out = a
        .run_with(
            &t.a,
            &["linear", "sync"],
            Box::new(common::plugins(common::refusing(), http)),
        )
        .unwrap();
    assert!(
        out.contains("ENG-42: comment posted") && out.contains("ENG-7: comment posted"),
        "{out}"
    );
    let sent = common::sent(&log);
    assert_eq!(sent.len(), 4);
    for r in &sent {
        assert_eq!(
            (r.method.as_str(), r.url.as_str()),
            ("POST", "https://api.linear.app/graphql")
        );
        assert_eq!(r.header("Authorization"), Some(KEY));
        assert_eq!(r.header("Content-Type"), Some("application/json"));
    }
    assert_eq!(
        sent.iter().map(query_name).collect::<Vec<_>>(),
        vec!["Issue", "CommentCreate", "Issue", "CommentCreate"]
    );
    let first = sent[0].json().unwrap();
    assert!(first["query"].as_str().unwrap().contains("issue(id: $id)"));
    assert_eq!(first["variables"], json!({ "id": "ENG-42" }));
    assert_eq!(
        sent[2].json().unwrap()["variables"],
        json!({ "id": "ENG-7" })
    );
    let create = sent[1].json().unwrap();
    assert_eq!(create["variables"]["input"]["issueId"], "uuid-ENG-42");
    let body = create["variables"]["input"]["body"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        body.contains(&format!("ratchet-proposal:{p}")) && body.contains("**closed**"),
        "{body}"
    );
    assert!(body.contains("changes no ruling"));

    // Landed: the comment is edited, and the issue moves to the configured state.
    t.open_up("eng-42-faster-start", &p);
    t.dev_a.ok(&t.a, &["land", &p]);
    let (http, log) = fake(json!([{ "id": "c1", "body": body }]));
    let out = a
        .run_with(
            &t.a,
            &["linear", "sync"],
            Box::new(common::plugins(common::refusing(), http)),
        )
        .unwrap();
    assert!(
        out.contains("ENG-42: comment updated, moved to Done"),
        "{out}"
    );
    let sent = common::sent(&log);
    assert_eq!(
        sent.iter().map(query_name).collect::<Vec<_>>(),
        // The fake gives every issue the same comment, so ENG-7 finds one to edit too.
        vec![
            "Issue",
            "CommentUpdate",
            "IssueUpdate",
            "Issue",
            "CommentUpdate",
            "IssueUpdate"
        ]
    );
    let update = sent[1].json().unwrap();
    assert_eq!(update["variables"]["id"], "c1");
    assert!(
        update["variables"]["input"]["body"]
            .as_str()
            .unwrap()
            .contains("**landed**")
    );
    let moved = sent[2].json().unwrap();
    assert_eq!(
        moved["variables"],
        json!({ "id": "uuid-ENG-42", "input": { "stateId": "s2" } })
    );
    // Nothing in Linear changed the ledger.
    assert!(t.dev_a.ok(&t.a, &["status", &p]).contains(": landed"));
}
