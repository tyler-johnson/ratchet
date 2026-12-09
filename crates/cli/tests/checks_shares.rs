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

/// The agent's commit of one file on a branch of its own, from main: `propose` with the agent's key,
/// pushed where it signed. The proposal's id, or the refusal.
fn agent_tries(t: &Team, branch: &str, file: &str) -> Result<String, String> {
    let a = &t.a;
    let (agent, _) = t.extra["agent"].clone();
    common::git(a, &["checkout", "--quiet", "-B", branch, "main"]);
    common::write(&a.join(file), "fixed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", &format!("change {file}")]);
    let out = agent.run(a, &["--push", "origin", "propose"])?;
    common::git(a, &["push", "--quiet", "origin", branch]);
    Ok(common::id_after(&out, "proposed "))
}

fn ready_args<'a>(
    issue: &'a str,
    key: &'a str,
    events: &'a str,
    checks: Option<&'a str>,
) -> Vec<&'a str> {
    let mut args = vec![
        "--push",
        "origin",
        "intent",
        "ready",
        issue,
        "--agent",
        key,
        "--names",
        "*",
        "--events",
        events,
        "--criteria",
        "Logging in works",
    ];
    if let Some(c) = checks {
        args.extend(["--checks", c]);
    }
    args
}

/// A831 (R3-1 of K1's third round, its first trigger): ENG-9 is made ready with two frozen checks, then
/// ENG-10 for the same agent key with none. The client signs under a key's newest share, so the agent's
/// ENG-9 fix would have gone under ENG-10's and carried neither check, with nothing said. The second
/// freeze is refused before anything is signed, and the fix carries ENG-9's checks (P399).
#[test]
fn a_second_intent_for_one_agent_key_cant_shed_the_firsts_checks() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    let out = t
        .dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    assert!(out.contains("and 2 frozen check(s)"), "{out}");
    let err = t
        .dev_a
        .fails(a, &ready_args("ENG-10", &agent_key, "20", None));
    assert!(
        err.contains("carrying check(s)")
            && err.contains("this share wouldn't")
            && err.contains("P399"),
        "{err}"
    );
    assert!(!err.contains("signing share"), "nothing signed: {err}");
    let p = agent_proposes(&t, &[]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(
        status.contains("obligation C1") && status.contains("obligation C2"),
        "the ENG-9 fix carries ENG-9's checks: {status}"
    );
}

/// A832 (R3-1's second trigger): ENG-10 is made ready for the agent's key with no checks, and the agent
/// proposes under it; then ENG-9, for the same key, with two checks and two events, one proposal. Its
/// freeze lists every check the older share does, so it is signed, saying the older share stays live. A
/// member's sync says the proposal under ENG-10's share is bound to none of ENG-9's checks; the agent's
/// ENG-9 fix goes under ENG-9's share and carries both; and once that share has run out the client refuses
/// to sign rather than fall back to ENG-10's, which lists none (P399).
#[test]
fn a_newer_share_run_out_never_falls_back_to_an_older_one() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    t.dev_a.ok(a, &ready_args("ENG-10", &agent_key, "20", None));
    agent_tries(&t, "agent-docs", "docs/tidy.txt").unwrap();
    let out = t
        .dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "2", Some(checks)));
    assert!(
        out.contains("stays live") && out.contains("carrying 0 of this share's 2 check(s)"),
        "{out}"
    );
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(
        synced.contains("is bound to none of ENG-9's check(s) C1, C2: it is under share")
            && synced.contains("P399"),
        "{synced}"
    );
    let fix = agent_tries(&t, "agent-work", "src/login.txt").unwrap();
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &fix]);
    assert!(
        status.contains("obligation C1") && status.contains("obligation C2"),
        "{status}"
    );
    let err = agent_tries(&t, "agent-more", "src/more.txt").unwrap_err();
    assert!(
        err.contains("has no events left") && err.contains("P399"),
        "{err}"
    );
}

/// A833 (R3-1's third trigger, P357's own remedy): an intent made ready before checks went into shares,
/// its share listing none, is made ready again with its checks and two events, one proposal. The new share
/// is signed, saying the old one stays live; the agent's fix goes under the new share and carries both
/// checks; and once it has run out the client refuses to sign rather than fall back to the old share
/// (P357, P399).
#[test]
fn readying_an_old_intent_again_never_falls_back_to_its_old_share() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (_, agent_key) = t.extra["agent"].clone();
    t.dev_a
        .run_with(a, &["--push", "origin", "oldready", &agent_key], old())
        .unwrap();
    t.dev_a.ok(a, &["sync"]);
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let out = t.dev_a.ok(
        a,
        &ready_args("ENG-9", &agent_key, "2", Some(checks.to_str().unwrap())),
    );
    assert!(out.contains("stays live"), "{out}");
    let fix = agent_tries(&t, "agent-work", "src/login.txt").unwrap();
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &fix]);
    assert!(
        status.contains("obligation C1") && status.contains("obligation C2"),
        "{status}"
    );
    let err = agent_tries(&t, "agent-more", "src/more.txt").unwrap_err();
    assert!(
        err.contains("has no events left") && err.contains("P399"),
        "{err}"
    );
}

/// A837 (R3-3 of K1's third round): a share draft listing a definition that breaks formats §8 is refused
/// at plan time, before anything is shown as signing, as every other refusal of P368 is (P402).
#[test]
fn a_share_listing_a_malformed_check_is_refused_before_signing_is_shown() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (_, agent_key) = t.extra["agent"].clone();
    let err = t
        .dev_a
        .run_with(
            a,
            &["--push", "origin", "twoready", &agent_key],
            drafting(vec![json!({
                "kind": "share", "key": agent_key, "caps": ["propose main src/*"], "max_events": 20,
                "obligations": [{
                    "name": "C1", "about": "the tests pass",
                    "obligation": { "kinds": [], "names": "src/*", "by": "ci" },
                }],
            })]),
        )
        .unwrap_err();
    assert!(err.contains("formats §8"), "{err}");
    assert!(!err.contains("signing share"), "{err}");
}

/// A845 (the draft step's remedies, P413): ENG-9 is made ready for the agent's key with two checks, and
/// ENG-10 for the same key with none is refused, naming what a member can do. Each this client can do
/// works: ENG-10 for a key of its own is signed; so is a share for the agent's key carrying ENG-9's
/// checks, as making ENG-9 ready again does (a criterion's obligation names its intent, so ENG-10's own
/// checks are other definitions); and once ENG-9's share has run out, ENG-10 for the agent's key is
/// signed, as the stuck key's test shows. Revoking the share in the way, with `ratchet unshare`, is A854's.
#[test]
fn a_refused_freeze_is_signed_carrying_the_checks_or_for_a_key_of_its_own() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    t.dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    let err = t
        .dev_a
        .fails(a, &ready_args("ENG-10", &agent_key, "20", None));
    assert!(
        err.contains("give this work a key of")
            && err.contains("let that share run out first, or revoke it")
            && err.contains("`ratchet unshare`")
            && err.contains("carry them in this share too")
            && err.contains("P413"),
        "{err}"
    );
    let other = common::Who::new(t.root.path(), "agent2").new_key(t.root.path());
    let out = t.dev_a.ok(a, &ready_args("ENG-10", &other, "20", None));
    assert!(out.contains("signing share"), "{out}");
    let out = t
        .dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    assert!(out.contains("signing share"), "{out}");
}

/// A846, A847 (I2 and I4 of K1's fourth round): ENG-10 is made ready for the agent's key with no checks,
/// then ENG-9 with two checks and two events, and the agent's ENG-9 fix uses them up. The agent's key is
/// stuck: its newest share has run out beside ENG-10's, which has events left, and a member's sync says so,
/// naming the remedy. A member makes ENG-11 ready for the key: it is signed, saying ENG-9's share ran out
/// carrying checks ENG-11's won't; the agent signs again, under ENG-11's share; and a member's sync says
/// that proposal is bound to none of ENG-9's checks, the share before it having run out (P413, P414).
#[test]
fn a_stuck_key_is_said_on_sync_and_a_members_new_share_frees_it() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    t.dev_a.ok(a, &ready_args("ENG-10", &agent_key, "20", None));
    t.dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "2", Some(checks)));
    agent_tries(&t, "agent-work", "src/login.txt").unwrap();
    let err = agent_tries(&t, "agent-more", "src/more.txt").unwrap_err();
    assert!(err.contains("has no events left"), "{err}");
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(
        synced.contains(&format!("note: agent key {agent_key} holds no seat"))
            && synced.contains("stay unused")
            && synced.contains("A member makes the key a new share"),
        "{synced}"
    );
    let out = t.dev_a.ok(a, &ready_args("ENG-11", &agent_key, "20", None));
    assert!(
        out.contains("has run out carrying check(s)") && out.contains("P413"),
        "{out}"
    );
    agent_tries(&t, "agent-next", "docs/next.txt").unwrap();
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(!synced.contains("note: agent key"), "freed: {synced}");
    assert!(
        synced.contains("is bound to none of ENG-9's check(s) C1, C2")
            && synced.contains("has run out carrying them")
            && synced.contains("P414"),
        "{synced}"
    );
}

/// A854 (R5-2 of K1's fifth round, ported, end to end): members a and b each make the agent's key ready, for
/// ENG-9 and ENG-10, each with checks, neither having synced the other's. Both are signed, and the agent is
/// refused: neither newest share carries the other's checks. Readying either again is refused, as P413 has
/// it, and this cli signed no `unshare`, so nothing it signed freed the key. Now the refusal and a member's
/// sync name `ratchet unshare` first; b revokes ENG-10's share with it, the agent signs under ENG-9's, and
/// readying ENG-9 again is signed, saying ENG-10's share was cut carrying checks it won't (P420, P421).
#[test]
fn two_members_ready_two_intents_at_once_and_an_unshare_frees_the_key() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    // b readies ENG-10 locally, before a's ENG-9 is anywhere b could see it.
    let local = ready_args("ENG-10", &agent_key, "20", Some(checks));
    let out_b = t.dev_b.ok(b, local.get(2..).unwrap());
    assert!(out_b.contains("signing share"), "{out_b}");
    let out_a = t
        .dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    assert!(out_a.contains("signing share"), "{out_a}");
    let synced_b = t.dev_b.ok(b, &["sync"]);
    let synced_a = t.dev_a.ok(a, &["sync"]);
    let err = agent_tries(&t, "agent-work", "src/login.txt").unwrap_err();
    let said = format!("{synced_a}\n{synced_b}");
    assert!(err.contains("`ratchet unshare"), "the agent: {err}");
    assert!(
        said.contains("note: agent key") && said.contains("`ratchet unshare"),
        "a member's sync says the key is stuck, naming the remedy: {said}"
    );
    let shown = t.dev_b.ok(b, &["intent", "show", "ENG-10"]);
    let ten = shown
        .split(": share ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .to_string();
    let out = t.dev_b.ok(b, &["--push", "origin", "unshare", &ten]);
    assert!(out.contains("signing unshare"), "{out}");
    let fix = agent_tries(&t, "agent-fix", "src/login.txt");
    assert!(fix.is_ok(), "the agent signs under ENG-9's share: {fix:?}");
    let again = t
        .dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    assert!(
        again.contains("signing share") && again.contains("was cut"),
        "readying ENG-9 again is signed, saying ENG-10's share was cut: {again}"
    );
}

/// A858 (P420, end to end): `ratchet unshare` is signed by the member whose seat made the share, and
/// refused where the kernel would admit it and end nothing: by another member's seat, which isn't above
/// it, by the agent's own key, under the share itself, and of an event that isn't a share. Once it is
/// signed the agent signs nothing, the key holding no live share, and its proposal before still stands.
#[test]
fn an_unshare_is_signed_by_a_grant_above_the_share_and_refused_elsewhere() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (agent, agent_key) = t.extra["agent"].clone();
    t.dev_a.ok(a, &ready_args("ENG-9", &agent_key, "20", None));
    let p = agent_proposes(&t, &[]);
    t.dev_b.ok(b, &["sync"]);
    let shown = t.dev_a.ok(a, &["intent", "show", "ENG-9"]);
    let nine = shown
        .split(": share ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .to_string();
    let intent = shown
        .strip_prefix("intent ")
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .to_string();
    let err = t.dev_b.fails(b, &["--push", "origin", "unshare", &nine]);
    assert!(
        err.contains("isn't above share") && err.contains("end nothing"),
        "{err}"
    );
    let err = agent.fails(a, &["--push", "origin", "unshare", &nine]);
    assert!(err.contains("isn't above share"), "{err}");
    let err = t.dev_a.fails(a, &["--push", "origin", "unshare", &intent]);
    assert!(err.contains("isn't a share here"), "{err}");
    let out = t.dev_a.ok(a, &["--push", "origin", "unshare", &nine]);
    assert!(
        out.contains("signing unshare") && out.contains(&format!("of share {nine} by dev/a")),
        "{out}"
    );
    let err = agent_tries(&t, "agent-more", "src/more.txt").unwrap_err();
    assert!(err.contains("no live share"), "{err}");
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(
        !status.contains("isn't a proposal"),
        "the proposal before stands: {status}"
    );
}

/// A859 (P421, end to end): ENG-9 is made ready for the agent's key with two checks, and the agent's fix
/// goes under its share. A member revokes the share with `ratchet unshare`, and makes ENG-10 ready for the
/// key with no checks: it is signed, saying ENG-9's share was cut carrying checks ENG-10's won't. The agent
/// signs again, under ENG-10's share, and a member's sync says that proposal is bound to none of ENG-9's
/// checks, the share before it having ended or been cut carrying them.
#[test]
fn a_share_after_one_revoked_says_what_the_keys_work_no_longer_carries() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    t.dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    agent_tries(&t, "agent-work", "src/login.txt").unwrap();
    let shown = t.dev_a.ok(a, &["intent", "show", "ENG-9"]);
    let nine = shown
        .split(": share ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .to_string();
    t.dev_a.ok(a, &["--push", "origin", "unshare", &nine]);
    let out = t.dev_a.ok(a, &ready_args("ENG-10", &agent_key, "20", None));
    assert!(
        out.contains(&format!("the key's newest share, {nine}, was cut")) && out.contains("P421"),
        "{out}"
    );
    agent_tries(&t, "agent-next", "docs/next.txt").unwrap();
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(!synced.contains("note: agent key"), "not stuck: {synced}");
    assert!(
        synced.contains("is bound to none of ENG-9's check(s) C1, C2")
            && synced.contains("ended or was cut carrying them")
            && synced.contains("P421"),
        "{synced}"
    );
}
