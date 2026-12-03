//! Frozen checks and the share they go into, at the edges round 1's attack found: a share made for a
//! commons other than the command's default carries its checks on that commons (P356); an intent made
//! ready before checks went into shares says so, and the checks an `obligation` event bound earlier are
//! still run (P357); and a share listing checks is refused under a version this build lacks (P360).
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
use common::Team;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

const CHECKS: &str = "# Acceptance checks: ENG-9\n\n\
    - **C1** (unit test) The login fix is in the tree, run: `git ls-files --error-unmatch src/login.txt`\n\
    - **C2** (inspection) The login page reads well on a narrow window\n";

fn with_flow(s: String) -> String {
    s.replace(
        "[plugins]\ngit = \"\"\n",
        "[plugins]\ngit = \"\"\nflow = \"\"\n",
    )
}

/// The agent's commit, proposed and pushed: the proposal's id.
fn agent_proposes(t: &Team, args: &[&str]) -> String {
    let a = &t.a;
    let (agent, _) = t.extra["agent"].clone();
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    common::write(&a.join("src/login.txt"), "fixed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "fix the login crash"]);
    let mut full = vec!["--push", "origin"];
    full.extend_from_slice(args);
    full.push("propose");
    let out = agent.ok(a, &full);
    let p = common::id_after(&out, "proposed ");
    common::git(a, &["push", "--quiet", "origin", "agent-work"]);
    p
}

/// A1 of K1's first round: `intent ready --commons web` freezes the checks into a share for `web`, so
/// they're defined on `web` and bind the agent's proposals there, never on the default commons (P356).
#[test]
fn checks_frozen_for_another_commons_bind_its_proposals() {
    let t =
        Team::new(|s| {
            let s = with_flow(s)
            .replace(
                "\"refine main\"",
                "\"refine main\", \"refine web\", \"oblige web\", \"evidence/inspection web\"",
            )
            .replace(
                "\"propose main\", \"rule/approve main\"",
                "\"propose main\", \"propose web\", \"rule/approve web\", \"rule/approve main\"",
            )
            .replace("\"evidence/ci main\"", "\"evidence/ci main\", \"evidence/ci web\"");
            s.replace(
                "[charter]\n",
                "[commons.web]\ndomain = \"git\"\nbranch = \"web\"\n\
             rule = \"all[met, count(approve, dev/*, 1, author)]\"\n\n[charter]\n",
            )
        });
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let ready = [
        "--push",
        "origin",
        "--commons",
        "web",
        "intent",
        "ready",
        "ENG-9",
        "--agent",
        &agent_key,
        "--names",
        "*",
        "--criteria",
        "Logging in works",
        "--checks",
        checks.to_str().unwrap(),
    ];
    let out = t.dev_a.ok(a, &ready);
    assert!(out.contains("and 2 frozen check(s)"), "{out}");
    let shown = t.dev_a.ok(a, &["intent", "show", "ENG-9"]);
    assert!(
        shown.contains("C1 (test)") && shown.contains("C2 (inspection)"),
        "{shown}"
    );
    assert!(!shown.contains("not on the share"), "{shown}");
    let p = agent_proposes(&t, &["--commons", "web"]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["--commons", "web", "status", &p]);
    assert!(
        status.contains("obligation C1: unmet") && status.contains("obligation C2: unmet"),
        "{status}"
    );
}

/// A share listing checks whose capabilities span two commons is refused before anything is signed:
/// which commons each check binds would be a guess (P356).
#[test]
fn a_share_listing_checks_over_two_commons_is_refused() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (_, agent_key) = t.extra["agent"].clone();
    let err = t
        .dev_a
        .run_with(
            a,
            &["--push", "origin", "twoready", &agent_key],
            drafting(vec![json!({
            "kind": "share", "key": agent_key, "caps": ["propose main src/*", "propose web src/*"],
            "max_events": 20,
            "obligations": [{
                "name": "C1", "about": "the tests pass",
                "obligation": { "kinds": ["ci"], "names": "src/*", "by": "ci" },
            }],
            })]),
        )
        .unwrap_err();
    assert!(err.contains("one commons") && err.contains("P356"), "{err}");
    assert!(!err.contains("signing share"), "nothing signed: {err}");
}

/// A plugin whose one command drafts what it's given, as a flow of some other build would.
fn drafting(drafts: Vec<serde_json::Value>) -> Box<InProcess> {
    let drafts = Arc::new(drafts);
    let flow = move |io: &mut dyn Io, env: &BTreeMap<String, String>| {
        let drafts = drafts.clone();
        client::plugin::serve(io, env, move |p| match p.op() {
            "describe" => Ok(client::plugin::describe(&describe(&["twoready"]))),
            "command" => Ok(json!({ "drafts": *drafts })),
            _ => Ok(json!({})),
        });
    };
    Box::new(
        InProcess::new()
            .serve("git", Arc::new(ratchet_git::serve))
            .serve("flow", Arc::new(flow)),
    )
}

fn describe(commands: &[&str]) -> Describe {
    let kind = |name: &str| KindDef {
        name: name.into(),
        schema: json!({ "type": "object" }),
        trust: Some("member".into()),
        requires: Some("refine".into()),
        about: "x".into(),
    };
    Describe {
        protocol: VERSION,
        name: "flow".into(),
        version: "0".into(),
        roles: vec!["process".into()],
        commands: commands
            .iter()
            .map(|c| CommandDef {
                name: (*c).into(),
                about: "x".into(),
            })
            .collect(),
        hooks: vec![],
        config: None,
        kinds: vec![kind("intent"), kind("criterion")],
        emits: vec!["intent".into(), "criterion".into()],
        queries: vec![],
    }
}

/// The client before checks went into shares, as a plugin: `oldready` drafts a share with no list, the
/// criteria and an intent naming both, as `intent ready` did; `oldbind` binds a proposal to the criteria
/// by `obligation` events, as a member's sync did.
fn old_flow(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    client::plugin::serve(io, env, |p| match p.op() {
        "describe" => Ok(client::plugin::describe(&describe(&[
            "oldready", "oldbind",
        ]))),
        "command" if p.field("command") == Some("oldready") => {
            let agent = p.args()[0].clone();
            let checks = ratchet_flow::criteria::parse(CHECKS).unwrap();
            let crit = ratchet_flow::criteria::drafts(&json!({}), "ENG-9", &checks);
            let mut drafts = vec![json!({
                "kind": "share", "key": agent, "caps": ["propose main src/*"], "max_events": 20,
            })];
            drafts.extend(crit);
            drafts.push(json!({ "kind": "intent", "body": {
                "issue": "ENG-9", "signals": [],
                "criteria": client::hmac::content_digest(b"Logging in works"),
                "share": "$draft:0", "agent": agent, "names": "src/*", "events": 20, "commons": "main",
                "checks": ["$draft:1", "$draft:2"],
                "checks_digest": client::hmac::content_digest(CHECKS.as_bytes()),
            } }));
            Ok(json!({ "drafts": drafts }))
        }
        "command" if p.field("command") == Some("oldbind") => {
            let short = p.args()[0].clone();
            let summary = p.ask("status", json!({ "proposal": short }))?;
            let proposal = summary
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            let crit = p.ask("events", json!({ "kind": "criterion" }))?;
            let drafts: Vec<serde_json::Value> = crit
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    json!({
                        "kind": "obligation", "proposal": proposal,
                        "name": c.pointer("/body/id").cloned().unwrap_or_default(),
                        "about": c.pointer("/body/about").cloned().unwrap_or_default(),
                        "obligation": ratchet_flow::criteria::definition(c),
                    })
                })
                .collect();
            Ok(json!({ "drafts": drafts }))
        }
        _ => Ok(json!({})),
    });
}

fn old() -> Box<InProcess> {
    Box::new(
        InProcess::new()
            .serve("git", Arc::new(ratchet_git::serve))
            .serve("flow", Arc::new(old_flow)),
    )
}

/// A2 of K1's first round: an intent made ready before checks went into shares. `intent show` lists its
/// checks and says why they aren't on the share; a member's sync says aloud that the agent's proposal is
/// bound to none of them; and once an `obligation` event binds them, CI's `intent check` runs them (P357).
#[test]
fn an_old_intents_checks_are_shown_said_and_run_where_bound() {
    let t = Team::new(|s| with_flow(s).replace("[ledger]\n", "[ledger]\nkernel = [1]\n"));
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (_, agent_key) = t.extra["agent"].clone();
    let out = t
        .dev_a
        .run_with(a, &["--push", "origin", "oldready", &agent_key], old())
        .unwrap();
    assert!(
        out.contains("signing share") && out.contains("signing intent"),
        "{out}"
    );
    t.dev_a.ok(a, &["sync"]);
    let shown = t.dev_a.ok(a, &["intent", "show", "ENG-9"]);
    assert!(
        shown.contains("2 check(s) of ENG-9 aren't on its share"),
        "{shown}"
    );
    assert!(
        shown.contains("C1 (test)") && shown.contains("[not on the share]"),
        "{shown}"
    );

    let p = agent_proposes(&t, &[]);
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(
        synced.contains("is bound to none of ENG-9's check(s) C1, C2"),
        "{synced}"
    );

    // A member binds it, as the old client's sync did; CI then runs C1, whose obligation is on it.
    t.dev_a.ok(a, &["sync"]);
    let out = t
        .dev_a
        .run_with(a, &["--push", "origin", "oldbind", &p], old())
        .unwrap();
    assert!(out.contains("signing obligation C1"), "{out}");
    common::git(c, &["fetch", "--quiet", "origin", "+agent-work:agent-work"]);
    t.ci.ok(c, &["sync"]);
    let out = t.ci.ok(c, &["--push", "origin", "intent", "check", &p]);
    assert!(
        out.contains("C1 git ls-files") && out.contains(": pass"),
        "{out}"
    );
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(!synced.contains("is bound to none"), "{synced}");
}

/// A7 of K1's first round: under a version this build lacks, every judgment is held, so `intent ready`
/// doesn't freeze checks it can't say bind: it refuses before signing, and says to update (P360).
#[test]
fn checks_arent_frozen_under_a_version_this_build_lacks() {
    let t = Team::new(|s| with_flow(s).replace("[ledger]\n", "[ledger]\nkernel = [4]\n"));
    let a = &t.a;
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let err = t.dev_a.fails(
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
            "Logging in works",
            "--checks",
            checks.to_str().unwrap(),
        ],
    );
    assert!(
        err.contains("kernel version 4") && err.contains("P360"),
        "{err}"
    );
    assert!(!err.contains("signing share"), "{err}");
}

/// A7 of K1's second round: checks a share lists whose region the agent's change doesn't touch bind it
/// nothing (P285). The member's sync says so, and CI's `intent check` runs only what binds: C2, never C1
/// (P367).
#[test]
fn listed_checks_whose_region_the_change_misses_are_said_and_not_run() {
    let t = Team::new(|s| {
        with_flow(s) + "\n[flow.methods.test]\nkinds = [\"ci\"]\nby = \"ci\"\nnames = \"docs/*\"\n"
    });
    let (a, b, c) = (&t.a, &t.b, &t.c);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let ready = [
        "--push",
        "origin",
        "intent",
        "ready",
        "ENG-9",
        "--agent",
        &agent_key,
        "--names",
        "*",
        "--criteria",
        "Logging in works",
        "--checks",
        checks.to_str().unwrap(),
    ];
    let out = t.dev_a.ok(a, &ready);
    assert!(out.contains("and 2 frozen check(s)"), "{out}");
    let p = agent_proposes(&t, &[]);
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(
        synced.contains("is bound to none of ENG-9's check(s) C1: its share lists them, but its change touches none of their names"),
        "{synced}"
    );
    assert!(!synced.contains("C1, C2"), "C2 binds: {synced}");
    t.dev_a.ok(a, &["sync"]);
    common::git(c, &["fetch", "--quiet", "origin", "+agent-work:agent-work"]);
    t.ci.ok(c, &["sync"]);
    let out = t.ci.ok(c, &["--push", "origin", "intent", "check", &p]);
    assert!(!out.contains("C1 git ls-files"), "C1 binds nothing: {out}");
}

/// D4 of K1's second round: a share draft is refused at the first check that fails, in one order at plan
/// time and at signing (P368): may share; then, listing checks, version 3 in force, implemented, one
/// commons. A capability without a commons names every one, beside a named one too.
#[test]
fn a_share_draft_is_refused_in_one_order() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (agent, agent_key) = t.extra["agent"].clone();
    // A capability without a commons beside one naming main: every commons, not several.
    let err = t
        .dev_a
        .run_with(
            a,
            &["--push", "origin", "twoready", &agent_key],
            drafting(vec![json!({
                "kind": "share", "key": agent_key, "caps": ["propose main src/*", "propose * src/*"],
                "max_events": 20,
                "obligations": [{
                    "name": "C1", "about": "the tests pass",
                    "obligation": { "kinds": ["ci"], "names": "src/*", "by": "ci" },
                }],
            })]),
        )
        .unwrap_err();
    assert!(
        err.contains("not every one") && err.contains("P368"),
        "{err}"
    );
    // An agent, which may not share, is refused for that first, whatever else the draft gets wrong.
    let ready = [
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
        "Logging in works",
    ];
    t.dev_a.ok(a, &ready);
    let err = agent
        .run_with(
            a,
            &["twoready", &agent_key],
            drafting(vec![json!({
                "kind": "share", "key": agent_key, "caps": [], "max_events": 20,
                "obligations": [{
                    "name": "C1", "about": "the tests pass",
                    "obligation": { "kinds": ["ci"], "names": "src/*", "by": "ci" },
                }],
            })]),
        )
        .unwrap_err();
    assert!(err.contains("may not share"), "{err}");
}
