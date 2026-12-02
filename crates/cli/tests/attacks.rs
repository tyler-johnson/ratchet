//! Attacks on the flow by its own participants, each with a plugin of their own where the stock one
//! refuses: an agent that signs an intent of its own to drop its checks, a reviewer that adds an
//! intent's checks again under names of its own, two reviewers whose findings were made unseen, and
//! checks run where the signing key is in the environment. Each must fail.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

mod common;

use client::host::InProcess;
use client::plugin::Io;
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use common::{Team, Who};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A `flow` of the attacker's own: it forges an intent naming the last share, and adds each criterion's
/// obligation to a proposal again, under names and words of its choosing.
fn evil_flow(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    client::plugin::serve(io, env, |p| match p.op() {
        "describe" => Ok(client::plugin::describe(&Describe {
            protocol: VERSION,
            name: "flow".into(),
            version: "0".into(),
            roles: vec!["process".into()],
            commands: vec![
                CommandDef {
                    name: "forge".into(),
                    about: "x".into(),
                },
                CommandDef {
                    name: "rename".into(),
                    about: "x".into(),
                },
            ],
            hooks: vec![],
            config: None,
            kinds: vec![KindDef {
                name: "intent".into(),
                schema: json!({ "type": "object" }),
                trust: Some("member".into()),
                requires: None,
                about: "x".into(),
            }],
            emits: vec!["intent".into(), "obligation".into()],
            queries: vec![],
        })),
        "command" if p.field("command") == Some("forge") => {
            let intents = p.ask("events", json!({ "kind": "intent", "trusted": true }))?;
            let last = intents.as_array().unwrap().last().unwrap().clone();
            let share = last["body"]["share"].as_str().unwrap().to_string();
            Ok(json!({ "drafts": [ { "kind": "intent", "body": {
                "issue": "ENG-9", "share": share, "agent": "x", "names": "src/*", "events": 20,
                "commons": "main", "criteria": "x"
            } } ] }))
        }
        "command" if p.field("command") == Some("rename") => {
            let given = p.args()[0].clone();
            let st = p.ask("status", json!({ "proposal": given }))?;
            let id = st["id"].as_str().unwrap().to_string();
            let crit = p.ask("events", json!({ "kind": "criterion", "trusted": true }))?;
            let drafts: Vec<Json> = crit
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    json!({
                        "kind": "obligation", "proposal": id, "name": format!("X{}", i + 1),
                        "about": "waived by dev/b: no action needed",
                        "obligation": ratchet_flow::criteria::definition(c),
                    })
                })
                .collect();
            Ok(json!({ "drafts": drafts }))
        }
        _ => Ok(json!({})),
    });
}

fn evil() -> Box<InProcess> {
    Box::new(
        InProcess::new()
            .serve("git", Arc::new(ratchet_git::serve))
            .serve("flow", Arc::new(evil_flow)),
    )
}

const CHECKS: &str = "# Acceptance checks: ENG-9\n\n\
    - **C1** (unit test) The login fix is in the tree, run: `git ls-files --error-unmatch src/login.txt`\n\
    - **C2** (inspection) The login page reads well on a narrow window\n";

fn team() -> Team {
    Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\n",
        )
    })
}

fn ready(t: &Team, agent_key: &str) {
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            agent_key,
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
            "--checks",
            checks.to_str().unwrap(),
        ],
    );
}

fn propose(t: &Team, agent: &Who, text: &str) -> String {
    let a = &t.a;
    common::git(a, &["checkout", "--quiet", "-B", "agent-work"]);
    common::write(&a.join("src/login.txt"), text);
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", text.trim()]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    common::git(a, &["push", "--quiet", "--force", "origin", "agent-work"]);
    common::id_after(&out, "proposed ")
}

#[test]
fn an_agents_own_intent_drops_no_checks() {
    let t = team();
    let (agent, agent_key) = t.extra["agent"].clone();
    ready(&t, &agent_key);
    let out = agent
        .run_with(&t.a, &["--push", "origin", "forge"], evil())
        .unwrap();
    assert!(out.contains("signing intent"), "{out}");
    let p = propose(&t, &agent, "fixed\n");
    let out = t.dev_b.ok(&t.b, &["sync"]);
    assert!(out.contains("new here"), "{out}");
    let status = t.dev_b.ok(&t.b, &["status", &p]);
    assert!(
        status.contains("obligation C1") && status.contains("obligation C2"),
        "{status}"
    );
}

#[test]
fn a_reviewer_cant_rename_the_checks() {
    let t = team();
    let (b, c) = (&t.b, &t.c);
    let (agent, agent_key) = t.extra["agent"].clone();
    let reviewer = Who::new(t.root.path(), "reviewer");
    let reviewer_key = reviewer.new_key(t.root.path());
    ready(&t, &agent_key);
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "review",
            "grant",
            "--agent",
            &reviewer_key,
        ],
    );
    let p = propose(&t, &agent, "fixed\n");
    // The proposal carries its checks, named, right after `propose`: nobody syncs or binds it.
    let status = agent.ok(&t.a, &["status", &p]);
    assert!(
        status.contains("obligation C1: unmet") && status.contains("obligation C2: unmet"),
        "{status}"
    );
    // A reviewer's share holds `oblige`, and adds the same checks again under names of its own. Its names
    // don't count: the share's maker wrote the checks into what binds the proposal, and named them first.
    reviewer.run_with(b, &["sync"], evil()).unwrap();
    let out = reviewer
        .run_with(b, &["--push", "origin", "rename", &p], evil())
        .unwrap();
    assert!(out.contains("signing obligation X1"), "{out}");
    t.dev_b.ok(b, &["sync"]);
    let status = t.dev_b.ok(b, &["status", &p]);
    assert!(
        status.contains("obligation C1") && !status.contains("X1") && !status.contains("waived by"),
        "{status}"
    );
    // CI's checks still find their obligations, and refuse to run with the key in the environment.
    common::git(c, &["fetch", "--quiet", "origin", "+agent-work:agent-work"]);
    t.ci.ok(c, &["sync"]);
    let err =
        t.ci.fails(c, &["--key-env", "RATCHET_CI_KEY", "intent", "check", &p]);
    assert!(err.contains("in this process's environment"), "{err}");
    let out = t.ci.ok(c, &["--push", "origin", "intent", "check", &p]);
    assert!(out.contains("C1") && out.contains(": pass"), "{out}");
    t.dev_b.ok(b, &["sync"]);
    assert!(
        t.dev_b
            .ok(b, &["status", &p])
            .contains("obligation C1: met")
    );
}

#[test]
fn findings_made_unseen_stay_apart_across_a_revision() {
    let t = team();
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (agent, agent_key) = t.extra["agent"].clone();
    t.dev_a.ok(
        a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &agent_key,
            "--names",
            "src/*",
            "--criteria",
            "x",
        ],
    );
    let p1 = propose(&t, &agent, "fixed\n");
    t.dev_b.ok(b, &["sync"]);
    t.ci.ok(c, &["sync"]);
    // Two reviewers, each before seeing the other's finding.
    let o1 = t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p1,
            "--severity",
            "high",
            "--verdict",
            "confirmed",
            "--summary",
            "first problem",
        ],
    );
    let o2 = t.ci.ok(
        c,
        &[
            "finding",
            "add",
            &p1,
            "--severity",
            "high",
            "--verdict",
            "confirmed",
            "--summary",
            "second problem",
        ],
    );
    let (n1, n2) = (
        o1.split_whitespace().nth(1).unwrap().to_string(),
        o2.split_whitespace().nth(1).unwrap().to_string(),
    );
    assert_ne!(n1, n2, "{o1}\n{o2}");
    t.ci.ok(c, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    // A member other than the author answers the first only.
    t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "evidence",
            "record",
            "--obligation",
            &n1,
            "--result",
            "pass",
            "--proposal",
            &p1,
        ],
    );
    let st = t.dev_b.ok(b, &["status", &p1]);
    assert!(
        st.contains(&format!("obligation {n1}: met"))
            && st.contains(&format!("obligation {n2}: unmet")),
        "{st}"
    );
    // The revision is bound to the second, and not the first.
    t.dev_a.ok(a, &["sync"]);
    let p2 = propose(&t, &agent, "fixed again\n");
    let out = t.dev_b.ok(b, &["sync"]);
    assert!(out.contains("bound to 1 open blocking finding(s)"), "{out}");
    let st = t.dev_b.ok(b, &["status", &p2]);
    assert!(
        st.contains(&format!("obligation {n2}: unmet")) && !st.contains(&n1),
        "{st}"
    );
}
