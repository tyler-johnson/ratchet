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
        out.contains(&format!(
            "the key's newest share, {nine}, was cut, by an `unshare`, a charter's `ended/` entry or a block \
             ending, carrying"
        )) && out.contains("P421"),
        "{out}"
    );
    agent_tries(&t, "agent-next", "docs/next.txt").unwrap();
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(!synced.contains("note: agent key"), "not stuck: {synced}");
    assert!(
        synced.contains("is bound to none of ENG-9's check(s) C1, C2")
            && synced.contains("was cut, by an `unshare`, a charter's `ended/` entry or a block ending, carrying them")
            && synced.contains("P421"),
        "{synced}"
    );
}

/// One event, signed as the client signs, naming nothing beyond its `prev`: its id, and its path and wire.
#[allow(clippy::too_many_arguments)]
fn signed_raw(
    lid: kernel::Digest,
    key: &client::keys::Key,
    kind: &str,
    under: kernel::Digest,
    seq: i64,
    prev: Option<kernel::Digest>,
    body: kernel::cbor::Value,
    time: i64,
) -> (kernel::Digest, (String, Vec<u8>)) {
    use kernel::cbor::Value;
    let bytes = kernel::cbor::encode(&client::constitution::fields([
        (0, lid.value()),
        (1, Value::Text(kind.into())),
        (2, under.value()),
        (3, Value::Int(seq)),
        (4, prev.map_or(Value::Null, |d| d.value())),
        (5, Value::Array(Vec::new())),
        (6, Value::Array(vec![Value::Int(0), body])),
        (7, Value::Int(time)),
    ]));
    let wire = kernel::Event::seal(&bytes, &key.sign(&bytes));
    let id = kernel::Digest::of(kernel::id::EVENT, &bytes);
    (id, (client::store::event_path(&id), wire))
}

/// A share body for a key, with these caps, sharing or not, with no end: another tool's, for `may_share`.
fn raw_share(
    key: &client::keys::Key,
    caps: &kernel::cbor::Value,
    may_share: bool,
) -> kernel::cbor::Value {
    client::constitution::fields([
        (0, key.public().unwrap().value()),
        (1, caps.clone()),
        (2, kernel::cbor::Value::Bool(may_share)),
    ])
}

/// The ledger after a's client loads it.
fn loaded(t: &Team) -> client::state::State {
    client::state::State::load(&client::store::GitRefs::open(&t.a), None).unwrap()
}

/// R6-1 of K1's sixth round's world: member a's seat made G, a `may_share` share for a key (another
/// tool's), and G's holder, misusing it, made `subs` sub-shares to throwaway keys, each signing one note.
/// G's id, its sub-shares, and the notes under them.
fn misused(t: &Team, subs: i64) -> (kernel::Digest, Vec<kernel::Digest>, Vec<kernel::Digest>) {
    misused_by(t, subs, client::keys::Key::generate("g").unwrap())
}

/// [`misused`], G held by this key.
fn misused_by(
    t: &Team,
    subs: i64,
    g_key: client::keys::Key,
) -> (kernel::Digest, Vec<kernel::Digest>, Vec<kernel::Digest>) {
    use kernel::cbor::Value;
    let (_, agent_key) = t.extra["agent"].clone();
    t.dev_a
        .ok(&t.a, &ready_args("ENG-9", &agent_key, "20", None));
    let state = loaded(t);
    let share = state
        .events
        .iter()
        .find(|l| matches!(l.event.body, kernel::Body::Share(_)))
        .unwrap()
        .id;
    let (body, _) = kernel::Event::open(state.ledger.wire(&share).unwrap()).unwrap();
    let Value::Map(mut m) = kernel::cbor::decode(&body).unwrap() else {
        panic!()
    };
    let Some(Value::Array(content)) = m.take(6) else {
        panic!()
    };
    let Some(Value::Map(mut content)) = content.into_iter().nth(1) else {
        panic!()
    };
    let caps = content.take(1).unwrap();
    let key_a = client::keys::Key::parse(&t.dev_a.key_text(), "a").unwrap();
    let me = client::sign::Me::find(
        &state,
        Box::new(client::keys::Key::parse(&t.dev_a.key_text(), "a").unwrap()),
    )
    .unwrap();
    let top = state
        .events
        .iter()
        .filter(|l| l.event.under == me.grant)
        .max_by_key(|l| l.event.seq);
    let (seq, prev) = (top.map_or(0, |l| l.event.seq as i64 + 1), top.map(|l| l.id));
    let lid = state.lid();
    drop(state);
    let mut time = common::ledger::now_ms() - 1_000_000;
    let (g, item) = signed_raw(
        lid,
        &key_a,
        "share",
        me.grant,
        seq,
        prev,
        raw_share(&g_key, &caps, true),
        time,
    );
    let mut items = vec![item];
    let (mut subs_made, mut notes) = (Vec::new(), Vec::new());
    let mut g_prev = None;
    for i in 0..subs {
        time += 1;
        let sub_key = client::keys::Key::generate("s").unwrap();
        let (s, item) = signed_raw(
            lid,
            &g_key,
            "share",
            g,
            i,
            g_prev,
            raw_share(&sub_key, &caps, false),
            time,
        );
        g_prev = Some(s);
        items.push(item);
        let (n, item) = signed_raw(
            lid,
            &sub_key,
            "bench.note",
            s,
            0,
            None,
            client::constitution::fields([(0, Value::Int(i))]),
            time,
        );
        items.push(item);
        subs_made.push(s);
        notes.push(n);
    }
    common::ledger::write_items(&t.a, &items);
    (g, subs_made, notes)
}

/// A863 (R6-1 of K1's sixth round, ported): member a made G, a `may_share` share for a key, and G's holder
/// made 1,000 sub-shares, each signing one note. `ratchet unshare G`, honoring every chain under it, built
/// one body of 70 KiB, past what the kernel reads; it was signed and said signed, and the kernel refused it
/// on the next load, so G stayed live. Now it is refused before anything is signed, naming `--honor own`;
/// and `ratchet unshare G --honor own` honors G's own chain alone, so the kernel admits it and cuts G, the
/// sub-shares G signed stand as events, and every note signed under them is dropped (P420, P423).
#[test]
fn an_unshare_past_what_the_kernel_reads_is_refused_and_honoring_its_own_chain_cuts_it() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (g, subs, notes) = misused(&t, 1000);
    let state = loaded(&t);
    let held = state.events.len();
    assert!(state.view().unwrap().live(&g), "G is live before");
    drop(state);
    let short = client::hex::short(&g);
    let out = t.dev_a.run(a, &["--push", "origin", "unshare", &short]);
    let state = loaded(&t);
    let live = state.view().unwrap().live(&g);
    eprintln!(
        "{held} events held; `ratchet unshare` honoring every chain: {}; G live after: {live}; not admitted: {:?}",
        match &out {
            Ok(o) => format!("said {}", o.lines().last().unwrap_or("")),
            Err(e) => format!("refused: {}", e.chars().take(240).collect::<String>()),
        },
        state.unadmitted
    );
    assert!(
        out.is_err() || !live,
        "P420: the unshare was said signed ({out:?}), and G is still live; not admitted: {:?}",
        state.unadmitted
    );
    let err = out.unwrap_err();
    assert!(
        err.contains("past the 65536 bytes") && err.contains("--honor own") && err.contains("P423"),
        "{err}"
    );
    assert_eq!(state.events.len(), held, "nothing was signed");
    drop(state);
    let out = t.dev_a.ok(
        a,
        &["--push", "origin", "unshare", &short, "--honor", "own"],
    );
    assert!(
        out.contains("its own chain alone (1 chain(s))")
            && out.contains(&format!("of share {short} by dev/a")),
        "{out}"
    );
    let state = loaded(&t);
    let view = state.view().unwrap();
    assert!(state.unadmitted.is_empty(), "{:?}", state.unadmitted);
    assert!(!view.live(&g), "G is cut");
    assert!(
        subs.iter()
            .all(|s| view.level(s) == Some(kernel::Level::Full) && !view.live(s)),
        "the sub-shares G signed stand as events, and none is live"
    );
    assert!(
        notes
            .iter()
            .all(|n| view.level(n) != Some(kernel::Level::Full)),
        "every note signed under a sub-share is dropped"
    );
}

/// A864 (P423): `--honor` takes `all`, `own` or `none`, and honoring less makes no grant above a share
/// that isn't: another member's `ratchet unshare --honor own` is refused as one honoring every chain is,
/// since the kernel would admit it and end nothing. `--honor none` by the seat that made the share is
/// signed, and cuts it, dropping what was signed under it too.
#[test]
fn honoring_less_is_refused_where_the_kernel_would_end_nothing() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (g, subs, notes) = misused(&t, 3);
    let short = client::hex::short(&g);
    let err = t.dev_a.fails(
        a,
        &["--push", "origin", "unshare", &short, "--honor", "mine"],
    );
    assert!(err.contains("--honor takes all, own or none"), "{err}");
    t.dev_a.ok(a, &["sync"]);
    t.dev_b.ok(b, &["sync"]);
    let err = t.dev_b.fails(
        b,
        &["--push", "origin", "unshare", &short, "--honor", "own"],
    );
    assert!(
        err.contains("isn't above share") && err.contains("end nothing"),
        "{err}"
    );
    let out = t.dev_a.ok(
        a,
        &["--push", "origin", "unshare", &short, "--honor", "none"],
    );
    assert!(out.contains("honoring nothing"), "{out}");
    let state = loaded(&t);
    let view = state.view().unwrap();
    assert!(!view.live(&g), "G is cut");
    assert!(
        subs.iter()
            .chain(&notes)
            .all(|e| view.level(e) != Some(kernel::Level::Full)),
        "what was signed under G is dropped"
    );
}

/// A865 (P423): every signing path offers what it signed to the kernel, on the ledger it was signed on,
/// before writing or pushing it. A plugin's draft of its own kind whose body is past 64 KiB was signed,
/// written and pushed, and the kernel refused it on the next load; now nothing of the call is signed.
#[test]
fn a_plugins_draft_the_kernel_would_refuse_is_never_said_signed() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let held = loaded(&t).events.len();
    let huge = "x".repeat(70_000);
    let out = t.dev_a.run_with(
        a,
        &["--push", "origin", "twoready", "x"],
        drafting(vec![
            json!({ "kind": "criterion", "body": { "id": "C1", "about": "fits" } }),
            json!({ "kind": "intent", "body": { "issue": "ENG-9", "notes": huge } }),
        ]),
    );
    let state = loaded(&t);
    eprintln!(
        "a draft of 70 KB: {}; held {} -> {}; not admitted: {:?}",
        match &out {
            Ok(o) => format!("said {}", o.lines().last().unwrap_or("")),
            Err(e) => format!("refused: {}", e.chars().take(200).collect::<String>()),
        },
        held,
        state.events.len(),
        state.unadmitted
    );
    assert!(
        state.unadmitted.is_empty(),
        "nothing the kernel refuses is written: {:?}",
        state.unadmitted
    );
    let err = out.unwrap_err();
    assert!(
        err.contains("nothing was signed")
            && err.contains("would refuse the intent")
            && err.contains("not an event: Bytes")
            && err.contains("P423"),
        "{err}"
    );
    assert_eq!(state.events.len(), held, "not the criterion either");
}

/// A870 end to end (R6-5 of K1's sixth round, P427): the agent's key holds P, a `may_share` share member a
/// made it (another tool's), and P made T for another key; a then made the agent's key Q, naming P, which is
/// its newest, not above T. `ratchet unshare T` by the agent was refused, as the client signed only under Q;
/// now it signs under P, the key's live grant above T, and the kernel cuts T.
#[test]
fn an_unshare_is_signed_under_whichever_of_the_keys_grants_is_above_the_share() {
    use kernel::cbor::Value;
    let t = Team::new(with_flow);
    let a = &t.a;
    let (agent, agent_key) = t.extra["agent"].clone();
    t.dev_a.ok(a, &ready_args("ENG-9", &agent_key, "20", None));
    let state = loaded(&t);
    let ready = state
        .events
        .iter()
        .find(|l| matches!(l.event.body, kernel::Body::Share(_)))
        .unwrap()
        .id;
    let (body, _) = kernel::Event::open(state.ledger.wire(&ready).unwrap()).unwrap();
    let Value::Map(mut m) = kernel::cbor::decode(&body).unwrap() else {
        panic!()
    };
    let Some(Value::Array(content)) = m.take(6) else {
        panic!()
    };
    let Some(Value::Map(mut content)) = content.into_iter().nth(1) else {
        panic!()
    };
    let caps = content.take(1).unwrap();
    let key_a = client::keys::Key::parse(&t.dev_a.key_text(), "a").unwrap();
    let key_m = client::keys::Key::parse(&agent.key_text(), "agent").unwrap();
    let me = client::sign::Me::find(
        &state,
        Box::new(client::keys::Key::parse(&t.dev_a.key_text(), "a").unwrap()),
    )
    .unwrap();
    let top = state
        .events
        .iter()
        .filter(|l| l.event.under == me.grant)
        .max_by_key(|l| l.event.seq)
        .map(|l| (l.id, l.event.seq as i64))
        .unwrap();
    let lid = state.lid();
    drop(state);
    let time = common::ledger::now_ms() - 1_000_000;
    let (top, seq) = top;
    let (p, i1) = signed_raw(
        lid,
        &key_a,
        "share",
        me.grant,
        seq + 1,
        Some(top),
        raw_share(&key_m, &caps, true),
        time,
    );
    let other = client::keys::Key::generate("t").unwrap();
    let (target, i2) = signed_raw(
        lid,
        &key_m,
        "share",
        p,
        0,
        None,
        raw_share(&other, &caps, false),
        time + 1,
    );
    let (q, i3) = signed_raw(
        lid,
        &key_a,
        "share",
        me.grant,
        seq + 2,
        Some(p),
        raw_share(&key_m, &caps, true),
        time + 2,
    );
    common::ledger::write_items(a, &[i1, i2, i3]);
    let state = loaded(&t);
    assert!(state.view().unwrap().live(&target), "T is live");
    let found = client::sign::Me::find(
        &state,
        Box::new(client::keys::Key::parse(&agent.key_text(), "agent").unwrap()),
    )
    .unwrap();
    assert_eq!(
        found.grant, q,
        "the agent's key signs other work under Q, its newest"
    );
    drop(state);
    let short = client::hex::short(&target);
    let out = agent.run(a, &["--push", "origin", "unshare", &short]);
    let state = loaded(&t);
    let view = state.view().unwrap();
    let signed = state
        .events
        .iter()
        .find(|l| matches!(l.event.body, kernel::Body::Unshare(_)))
        .map(|l| l.event.under);
    eprintln!(
        "`ratchet unshare` by the agent's key: {}; signed under {:?}; T live after: {}",
        match &out {
            Ok(o) => o.lines().last().unwrap_or("").to_string(),
            Err(e) => format!("refused: {}", e.chars().take(200).collect::<String>()),
        },
        signed.map(|d| client::hex::short(&d)),
        view.live(&target)
    );
    let out = out.unwrap();
    assert!(
        out.contains(&format!("(share {})", client::hex::short(&p)))
            && signed == Some(p)
            && !view.live(&target),
        "{out}"
    );
}

/// R7-1 of K1's seventh round's world, through the command line: member a makes the agent's key ready for
/// ENG-9; a's seat makes G, a `may_share` share (another tool's), whose holder makes 65 sub-makers on its
/// chain, each making the agent's key a share, so the 65 are made beside one another. G and the 65 tips.
fn sixty_five_tips(t: &Team) -> (kernel::Digest, Vec<kernel::Digest>) {
    use kernel::cbor::Value;
    let (_, agent_key) = t.extra["agent"].clone();
    t.dev_a
        .ok(&t.a, &ready_args("ENG-9", &agent_key, "20", None));
    let state = loaded(t);
    let share = state
        .events
        .iter()
        .find(|l| matches!(l.event.body, kernel::Body::Share(_)))
        .unwrap()
        .id;
    let (body, _) = kernel::Event::open(state.ledger.wire(&share).unwrap()).unwrap();
    let Value::Map(mut m) = kernel::cbor::decode(&body).unwrap() else {
        panic!()
    };
    let Some(Value::Array(content)) = m.take(6) else {
        panic!()
    };
    let Some(Value::Map(mut content)) = content.into_iter().nth(1) else {
        panic!()
    };
    let caps = content.take(1).unwrap();
    let key_a = client::keys::Key::parse(&t.dev_a.key_text(), "a").unwrap();
    let me = client::sign::Me::find(
        &state,
        Box::new(client::keys::Key::parse(&t.dev_a.key_text(), "a").unwrap()),
    )
    .unwrap();
    let top = state
        .events
        .iter()
        .filter(|l| l.event.under == me.grant)
        .max_by_key(|l| l.event.seq);
    let (seq, prev) = (top.map_or(0, |l| l.event.seq as i64 + 1), top.map(|l| l.id));
    let lid = state.lid();
    drop(state);
    let mut time = common::ledger::now_ms() - 1_000_000;
    let g_key = client::keys::Key::generate("g").unwrap();
    let (g, item) = signed_raw(
        lid,
        &key_a,
        "share",
        me.grant,
        seq,
        prev,
        raw_share(&g_key, &caps, true),
        time,
    );
    let mut items = vec![item];
    let mut g_prev = None;
    let mut makers = Vec::new();
    for i in 0..65i64 {
        time += 1;
        let p_key = client::keys::Key::generate("p").unwrap();
        let (p, item) = signed_raw(
            lid,
            &g_key,
            "share",
            g,
            i,
            g_prev,
            raw_share(&p_key, &caps, true),
            time,
        );
        g_prev = Some(p);
        items.push(item);
        makers.push((p, p_key));
    }
    let agent = client::keys::parse_public(&agent_key).unwrap();
    let body = client::constitution::fields([
        (0, agent.value()),
        (1, caps.clone()),
        (2, Value::Bool(false)),
    ]);
    let mut tips = Vec::new();
    for (p, p_key) in &makers {
        time += 1;
        let (tip, item) = signed_raw(lid, p_key, "share", *p, 0, None, body.clone(), time);
        items.push(item);
        tips.push(tip);
    }
    common::ledger::write_items(&t.a, &items);
    (g, tips)
}

/// A872 end to end (R7-1 of K1's seventh round, ported): with 65 newest shares for the agent's key, a's
/// `intent ready` is refused, saying to revoke one, which it names (P442). Revoking every tip, and then G,
/// left it refused, the cut ones counted toward the 64; only `--honor own` on G freed it. Now revoking one frees it, and so
/// does revoking the rest, and G (P412, P419, P426, P429).
#[test]
fn revoking_the_tips_in_a_keys_way_lets_a_member_ready_it_again() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (_, agent_key) = t.extra["agent"].clone();
    let (g, tips) = sixty_five_tips(&t);
    let ready = || t.dev_a.run(a, &ready_args("ENG-9", &agent_key, "20", None));
    let err = ready().unwrap_err();
    assert!(
        err.contains("holds 65 live shares made beside one another")
            && err.contains("revokes 1 of them first"),
        "{err}"
    );
    t.dev_a.ok(a, &["unshare", &client::hex::short(&tips[0])]);
    let one = ready();
    for tip in &tips[1..] {
        t.dev_a.ok(a, &["unshare", &client::hex::short(tip)]);
    }
    let all = ready();
    t.dev_a.ok(a, &["unshare", &client::hex::short(&g)]);
    let after_g = ready();
    assert!(
        one.is_ok() && all.is_ok() && after_g.is_ok(),
        "one revoked: {one:?}\nevery tip revoked: {all:?}\nG revoked: {after_g:?}"
    );
}

/// A plugin standing in for the flow with one command, `bindone <proposal> <check>`: an `obligation` event
/// binding the proposal to that one criterion, as a member's sync once did for each.
fn binding_one() -> Box<InProcess> {
    let flow = |io: &mut dyn Io, env: &BTreeMap<String, String>| {
        client::plugin::serve(io, env, |p| match p.op() {
            "describe" => Ok(client::plugin::describe(&describe(&["bindone"]))),
            "command" => {
                let (short, check) = (p.args()[0].clone(), p.args()[1].clone());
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
                    .filter(|c| {
                        c.pointer("/body/id").and_then(serde_json::Value::as_str) == Some(&check)
                    })
                    .take(1)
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
    };
    Box::new(
        InProcess::new()
            .serve("git", Arc::new(ratchet_git::serve))
            .serve("flow", Arc::new(flow)),
    )
}

/// A878 (SYNCBOUND of K1's seventh-round compare, seed 2's world 204): ENG-10 is made ready for the agent's
/// key with no checks, and the agent proposes under it; then ENG-9 with C1 and C2, a newer share, and a member
/// binds C1 to the proposal by an `obligation` event. A member's sync named C1 and C2 as checks the proposal
/// is bound to none of, listing every check on the newer share's path without asking what bound the proposal,
/// as it does for checks off the share; it now names only C2, which nothing bound (P414, P434).
#[test]
fn a_members_sync_names_only_the_checks_nothing_bound() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    t.dev_a.ok(a, &ready_args("ENG-10", &agent_key, "20", None));
    let p = agent_tries(&t, "agent-work", "src/login.txt").unwrap();
    t.dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "2", Some(checks)));
    let out = t
        .dev_a
        .run_with(a, &["--push", "origin", "bindone", &p, "C1"], binding_one())
        .unwrap();
    assert!(out.contains("signing obligation C1"), "{out}");
    let synced = t.dev_b.ok(b, &["sync"]);
    assert!(
        synced.contains("is bound to none of ENG-9's check(s) C2: it is under share")
            && !synced.contains("check(s) C1"),
        "{synced}"
    );
}

/// A880 end to end (STAYS of K1's seventh-round compare): ENG-9 is made ready with C1 and C2, then made
/// ready again with the same checks, P399's own case. The older share, with events left and carrying the
/// same checks, stays live; the draft said so only for one carrying strictly fewer, so here it said nothing.
/// Now it notes it (P399, P413, P436).
#[test]
fn readying_an_intent_again_notes_that_its_old_share_stays_live() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (_, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    t.dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    let out = t
        .dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    assert!(
        out.contains("stays live") && out.contains("carrying 2 of this share's 2 check(s)"),
        "{out}"
    );
}

/// O127 end to end (K1's eighth round): dev/a makes the agent's key ready for ENG-9 with C1 and C2; dev/b,
/// having synced, makes it ready for ENG-10, its share naming ENG-9's, as a client's share names the
/// frontier it holds. That share was the key's newest, so the agent's ENG-9 work went under dev/b's share,
/// dev/b's voice, and nothing said so. Now a share under another seat never supersedes the key's share by
/// naming it: with no seat set the agent is refused, split by seat, the refusal naming `ratchet key seat`;
/// set to dev/a on the agent's machine, its fix goes under ENG-9's share and carries C1 and C2; a member's
/// machine naming the key's seat too notes dev/b's newer share once, at the sync that brings it, as one the
/// key doesn't speak for; unset again, the agent is refused (P439).
#[test]
fn an_agent_key_speaks_for_the_seat_it_was_set_up_for() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (agent, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let checks = checks.to_str().unwrap();
    t.dev_a
        .ok(a, &ready_args("ENG-9", &agent_key, "20", Some(checks)));
    t.dev_b.ok(b, &["sync"]);
    let out_b = t
        .dev_b
        .ok(b, &ready_args("ENG-10", &agent_key, "20", Some(checks)));
    assert!(out_b.contains("signing share"), "{out_b}");
    t.dev_a.ok(a, &["sync"]);
    let refused = agent_tries(&t, "agent-try", "src/login.txt").unwrap_err();
    assert!(
        refused.contains("`ratchet key seat") && refused.contains("P439"),
        "split by seat, naming the setting: {refused}"
    );
    let set = agent.ok(a, &["key", "seat", "dev/a"]);
    assert!(set.contains("speaks for seat `dev/a`"), "{set}");
    let shown = agent.ok(a, &["key", "seat"]);
    assert!(shown.contains("speaks for seat `dev/a`"), "{shown}");
    // dev/a's machine names the agent key's seat too, and dev/b makes ENG-10 ready again, a newer share:
    // dev/a's sync brings in a share for the key from a seat it doesn't speak for.
    let watched = t
        .dev_a
        .ok(a, &["key", "seat", "dev/a", "--public", &agent_key]);
    assert!(watched.contains("speaks for seat `dev/a`"), "{watched}");
    t.dev_b.ok(b, &["sync"]);
    t.dev_b
        .ok(b, &ready_args("ENG-10", &agent_key, "20", Some(checks)));
    let synced = t.dev_a.ok(a, &["sync"]);
    assert!(
        synced.contains("from seat dev/b, which it doesn't speak for"),
        "dev/a's sync notes dev/b's share: {synced}"
    );
    let again = t.dev_a.ok(a, &["sync"]);
    assert!(
        !again.contains("which it doesn't speak for"),
        "once: {again}"
    );
    common::git(a, &["checkout", "--quiet", "main"]);
    let p = agent_proposes(&t, &[]);
    t.dev_a.ok(a, &["sync"]);
    let status = t.dev_a.ok(a, &["status", &p]);
    assert!(
        status.contains("obligation C1")
            && status.contains("obligation C2")
            && status.contains("dev/a"),
        "the fix goes under ENG-9's share, dev/a's voice: {status}"
    );
    agent.ok(a, &["key", "seat", "--unset"]);
    let unset = agent_tries(&t, "agent-again", "src/other.txt").unwrap_err();
    assert!(unset.contains("`ratchet key seat"), "{unset}");
}

/// P439's setting itself: `ratchet key seat` says the key names no seat, sets one, shows it, takes
/// `RATCHET_SEAT` over the file, and unsets it. Set to dev/b, a seat the agent's key holds no share from, the
/// agent signs nothing, saying so and naming dev/a, whose share it holds; a name that is no seat here is
/// refused at signing, naming it.
#[test]
fn a_keys_seat_is_set_shown_and_unset_and_names_what_it_holds() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (agent, agent_key) = t.extra["agent"].clone();
    let none = agent.ok(a, &["key", "seat"]);
    assert!(none.contains("names no seat"), "{none}");
    t.dev_a.ok(a, &ready_args("ENG-9", &agent_key, "20", None));
    agent.ok(a, &["key", "seat", "dev/b"]);
    let other = agent_tries(&t, "agent-b", "src/login.txt").unwrap_err();
    assert!(
        other.contains("speaks for seat `dev/b`")
            && other.contains("no live share from it")
            && other.contains("dev/a"),
        "{other}"
    );
    let by_env = agent.with("RATCHET_SEAT", "dev/a");
    let shown = by_env.ok(a, &["key", "seat"]);
    assert!(
        shown.contains("speaks for seat `dev/a`") && shown.contains("RATCHET_SEAT"),
        "{shown}"
    );
    let stray = agent.with("RATCHET_SEAT", "nobody");
    common::git(a, &["checkout", "--quiet", "-B", "agent-stray", "main"]);
    let err = stray.fails(a, &["propose"]);
    assert!(err.contains("`nobody`, which is no seat here"), "{err}");
    agent.ok(a, &["key", "seat", "--unset"]);
    let after = agent.ok(a, &["key", "seat"]);
    assert!(after.contains("names no seat"), "{after}");
    let fix = agent_tries(&t, "agent-fix", "src/login.txt");
    assert!(fix.is_ok(), "one seat's share alone: {fix:?}");
}

/// P439: the cli sets a key's seat where it knows it. A member readying an agent key it holds locally sets
/// that key's seat to the member's, and says so; `ratchet key new --seat`, run in the ledger's repository,
/// sets it there for the new key (P446); a member
/// readying a key it doesn't hold sets nothing.
#[test]
fn readying_a_key_held_here_sets_the_seat_it_speaks_for() {
    let t = Team::new(with_flow);
    let (a, r) = (&t.a, t.root.path());
    let made = t.dev_a.ok(r, &["key", "new", "--name", "bot"]);
    let bot = made
        .lines()
        .find_map(|l| l.strip_prefix("public key: "))
        .unwrap()
        .trim()
        .to_string();
    let out = t.dev_a.ok(a, &ready_args("ENG-9", &bot, "20", None));
    assert!(
        out.contains("key `bot`") && out.contains("speaks for seat `dev/a`"),
        "{out}"
    );
    let shown = t.dev_a.ok(a, &["key", "seat", "--name", "bot"]);
    assert!(shown.contains("speaks for seat `dev/a`"), "{shown}");
    let fresh = t
        .dev_a
        .ok(a, &["key", "new", "--name", "bot2", "--seat", "dev/b"]);
    assert!(fresh.contains("speaks for seat `dev/b`"), "{fresh}");
    let (_, agent_key) = t.extra["agent"].clone();
    let other = t.dev_a.ok(a, &ready_args("ENG-10", &agent_key, "20", None));
    assert!(!other.contains("speaks for seat"), "{other}");
}

/// UNSHARESEAT of K1's ninth-round compare (P454): under a seat setting, `ratchet unshare` reads only the
/// key's grants under that seat, and where it held one above the share only under another seat, it said the
/// key "isn't above share, and holds no live grant that is", which is false. Here member a made the agent's
/// key G, a `may_share` share, and the agent made a sub-share S under it. With its setting naming dev/b, the
/// agent's unshare of S is refused naming its setting and dev/a, the seat its grant above S is under; with
/// it naming dev/a, the unshare is signed.
#[test]
fn an_unshare_under_another_seats_setting_names_the_seat_its_grant_is_under() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let (agent, _) = t.extra["agent"].clone();
    let holder = client::keys::Key::parse(&agent.key_text(), "agent").unwrap();
    let (_, subs, _) = misused_by(&t, 1, holder);
    let short = client::hex::short(&subs[0]);
    let refused = agent
        .with("RATCHET_SEAT", "dev/b")
        .run(a, &["unshare", &short])
        .unwrap_err();
    eprintln!("set to dev/b: {refused}");
    assert!(
        refused.contains("speaks for seat `dev/b`")
            && refused.contains("under seat(s) dev/a")
            && !refused.contains("holds no live grant that is"),
        "{refused}"
    );
    let signed = agent
        .with("RATCHET_SEAT", "dev/a")
        .run(a, &["unshare", &short]);
    assert!(signed.is_ok(), "set to dev/a: {signed:?}");
}
