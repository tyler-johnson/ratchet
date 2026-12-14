//! Linear intake, offline: a fake Linear that keeps its issues' state and records every request, and
//! fake agents that are Python scripts. A groomed issue is found by the configured query, an issue
//! another blocks is passed over, the issue is claimed on the ledger and started, a start cut short is
//! finished and not redone, the drafter's checks and plan are kept as a draft, plan reviewers tighten
//! them and one that weakens them is refused, and only a member holding `refine` freezes the draft:
//! by command, or by the owner's own comment in Linear, mirrored by their own machine.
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
use serde_json::{Value as Json, json};
use std::path::Path;
use std::sync::{Arc, Mutex};

const KEY: &str = "placeholder-not-a-key";
const ME: &str = "u-me";

/// Linear as the fake keeps it.
struct World {
    issues: Vec<Json>,
    /// How many comment creations to refuse before taking them.
    fail_comments: usize,
    next: usize,
}

fn states() -> Json {
    json!({ "nodes": [
        { "id": "s-todo", "name": "Todo", "type": "unstarted", "position": 1 },
        { "id": "s-doing", "name": "In Progress", "type": "started", "position": 2 },
        { "id": "s-done", "name": "Done", "type": "completed", "position": 3 } ] })
}

fn issue(key: &str, title: &str, state: &str, blocked_by: Option<&str>) -> Json {
    let (name, ty) = match state {
        "s-doing" => ("In Progress", "started"),
        "s-done" => ("Done", "completed"),
        _ => ("Todo", "unstarted"),
    };
    let relations: Vec<Json> = blocked_by
        .map(|b| vec![json!({ "type": "blocks", "issue": { "identifier": b, "state": { "type": "started" } } })])
        .unwrap_or_default();
    json!({
        "id": format!("uuid-{key}"), "identifier": key, "title": title,
        "description": format!("{title}: the login screen crashes on 2.3."), "priority": 2,
        "url": format!("https://linear.example/{key}"), "createdAt": "2026-11-01T00:00:00Z",
        "state": { "id": state, "name": name, "type": ty },
        "team": { "id": "t1", "key": "ENG", "states": states() },
        "assignee": { "id": ME, "displayName": "Sam", "email": "sam@example.com" },
        "labels": { "nodes": [{ "name": "agent-ready" }] },
        "comments": { "nodes": [
            { "id": "c-0", "body": "Seen on 2.3 only.", "createdAt": "2026-11-02T00:00:00Z",
              "user": { "id": "u-kim", "displayName": "Kim" }, "reactions": [] } ] },
        "inverseRelations": { "nodes": relations },
    })
}

fn world() -> Arc<Mutex<World>> {
    Arc::new(Mutex::new(World {
        issues: vec![
            issue("ENG-9", "Login crash", "s-todo", None),
            issue("ENG-10", "Logout crash", "s-todo", Some("ENG-11")),
            issue("ENG-11", "Session rework", "s-doing", None),
        ],
        fail_comments: 0,
        next: 1,
    }))
}

fn name(r: &Request) -> String {
    let q = r.json().unwrap();
    let text = q["query"].as_str().unwrap().to_string();
    text.split_whitespace()
        .nth(1)
        .unwrap()
        .split('(')
        .next()
        .unwrap()
        .to_string()
}

fn fake(w: Arc<Mutex<World>>) -> (Arc<dyn Http>, Log) {
    common::fake(move |r: &Request| {
        let q = r.json().unwrap();
        let v = &q["variables"];
        let mut w = w.lock().unwrap();
        let find = |w: &World, id: &str| {
            w.issues
                .iter()
                .position(|i| i["identifier"] == id || i["id"] == id)
        };
        let body = match name(r).as_str() {
            "IntakeCandidates" => {
                let nodes: Vec<Json> = w
                    .issues
                    .iter()
                    .filter(|i| i["state"]["type"] == "unstarted")
                    .cloned()
                    .collect();
                json!({ "data": { "issues": { "nodes": nodes } } })
            }
            "IntakeIssue" | "Issue" => {
                let i = find(&w, v["id"].as_str().unwrap()).map(|n| w.issues[n].clone());
                json!({ "data": { "issue": i } })
            }
            "Viewer" => json!({ "data": { "viewer": { "id": ME, "name": "Sam" } } }),
            "IssueUpdate" => {
                let n = find(&w, v["id"].as_str().unwrap()).unwrap();
                if let Some(st) = v["input"]["stateId"].as_str() {
                    let s = states()["nodes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|x| x["id"] == st)
                        .unwrap()
                        .clone();
                    w.issues[n]["state"] = s;
                }
                json!({ "data": { "issueUpdate": { "success": true } } })
            }
            "CommentCreate" => {
                if w.fail_comments > 0 {
                    w.fail_comments -= 1;
                    return Response {
                        status: 500,
                        body: "the fake refuses this one".into(),
                    };
                }
                let n = find(&w, v["input"]["issueId"].as_str().unwrap()).unwrap();
                let id = format!("c-{}", w.next);
                w.next += 1;
                let c = json!({ "id": id, "body": v["input"]["body"], "createdAt": "2026-11-03T00:00:00Z",
                    "user": { "id": ME, "displayName": "Sam" }, "reactions": [] });
                w.issues[n]["comments"]["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .push(c);
                json!({ "data": { "commentCreate": { "success": true } } })
            }
            "CommentUpdate" => {
                let cid = v["id"].as_str().unwrap();
                for i in &mut w.issues {
                    for c in i["comments"]["nodes"].as_array_mut().unwrap() {
                        if c["id"] == cid {
                            c["body"] = v["input"]["body"].clone();
                        }
                    }
                }
                json!({ "data": { "commentUpdate": { "success": true } } })
            }
            other => panic!("the fake Linear doesn't know {other}"),
        };
        Response {
            status: 200,
            body: body.to_string(),
        }
    })
}

/// Fake agents, as scripts: a drafter that keeps what it was shown and drafts two checks, a reviewer
/// that tightens a check and adds one, then approves, and one that always drops a check.
fn agents(dir: &Path) -> String {
    let py = common::python().unwrap();
    let w = |name: &str, text: &str| {
        let p = dir.join(name);
        common::write(&p, text);
        p.to_string_lossy().replace('\\', "/")
    };
    let seen = dir.join("seen.md").to_string_lossy().replace('\\', "/");
    let drafter = w(
        "drafter.py",
        &format!(
            "import os, sys\nprompt = sys.stdin.read()\nopen('{seen}', 'w').write(prompt)\n\
             assert open(os.environ['RATCHET_INPUT']).read() in prompt\n\
             print('# Acceptance checks\\n\\n- **C1** (unit test) Logging in works, run: `true`\\n\
             - **C2** (inspection) The login page reads well\\n\\n# Plan\\n\\n1. Fix the crash.')\n"
        ),
    );
    let tightener = w(
        "tightener.py",
        "import os, sys\nsys.stdin.read()\ndoc = open(os.environ['RATCHET_INPUT']).read()\n\
         if '**C3**' in doc:\n    print('APPROVED')\nelse:\n\
         \x20   doc = doc.replace('run: `true`', 'run: `true`, on 2.3 too')\n\
         \x20   doc = doc.replace('\\n# Plan', '- **C3** (unit test) Logging out still works, run: `true`\\n\\n# Plan')\n\
         \x20   print(doc)\n",
    );
    let loosener = w(
        "loosener.py",
        "import os, sys\nsys.stdin.read()\ndoc = open(os.environ['RATCHET_INPUT']).read()\n\
         print('\\n'.join(l for l in doc.splitlines() if '**C2**' not in l))\n",
    );
    format!(
        "\n[flow.roles]\ndrafter = [\"drafter\"]\nplan-reviewer = [\"tightener\", \"loosener\"]\n\n\
         [flow.agents.drafter]\ncommand = ['{py}', '{drafter}']\n\n\
         [flow.agents.tightener]\ncommand = ['{py}', '{tightener}']\n\n\
         [flow.agents.loosener]\ncommand = ['{py}', '{loosener}']\n"
    )
}

const INTAKE: &str = "\n[linear.intake]\nlabels = [\"agent-ready\"]\nassignee = \"me\"\nteam = \"ENG\"\n\
    picked_up = \"Taken in for {seat} on {machine}.\"\n";

fn team(extra: impl Fn(&Path) -> String + 'static) -> Option<Team> {
    common::python()?;
    Some(Team::new(move |s| {
        let dir = std::env::temp_dir().join(format!(
            "ratchet-intake-agents-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nlinear = \"\"\nwork = \"\"\nreview = \"\"\n",
        ) + &extra(&dir)
    }))
}

fn run(who: &Who, dir: &Path, http: &Arc<dyn Http>, args: &[&str]) -> Result<String, String> {
    who.run_with(
        dir,
        args,
        Box::new(common::plugins(common::refusing(), http.clone())),
    )
}

fn ok(who: &Who, dir: &Path, http: &Arc<dyn Http>, args: &[&str]) -> String {
    run(who, dir, http, args).unwrap_or_else(|e| panic!("ratchet {args:?}: {e}"))
}

fn seen_dir(t: &Team) -> std::path::PathBuf {
    let text = std::fs::read_to_string(t.a.join("ratchet.toml")).unwrap();
    let at = text.find("drafter.py").unwrap();
    let start = text[..at].rfind('\'').unwrap() + 1;
    Path::new(&text[start..at]).to_path_buf()
}

#[test]
fn a_groomed_issue_becomes_a_draft_that_only_a_member_freezes() {
    let Some(t) = team(|dir| format!("{INTAKE}{}", agents(dir))) else {
        eprintln!("no Python 3: skipped");
        return;
    };
    let w = world();
    let (http, log) = fake(w.clone());
    let a = t.dev_a.with("LINEAR_API_KEY", KEY);

    // The query is the config's, and an issue an open one blocks is passed over.
    let out = ok(&a, &t.a, &http, &["linear", "intake", "--dry-run"]);
    assert!(out.contains("ENG-9  Login crash\n"), "{out}");
    assert!(
        out.contains("ENG-10  Logout crash  (blocked by ENG-11)"),
        "{out}"
    );
    let sent = common::sent(&log);
    let filter = &sent[0].json().unwrap()["variables"]["filter"]["and"];
    assert_eq!(
        filter[0],
        json!({ "labels": { "some": { "name": { "eq": "agent-ready" } } } })
    );
    assert!(
        filter.to_string().contains("\"isMe\":{\"eq\":true}"),
        "{filter}"
    );
    assert!(
        filter.to_string().contains("\"key\":{\"eq\":\"ENG\"}"),
        "{filter}"
    );
    assert_eq!(sent[0].header("Authorization"), Some(KEY));

    // A start cut short: the issue moved, and the comment failed. The claim is failed, not done.
    w.lock().unwrap().fail_comments = 1;
    let err = run(
        &a,
        &t.a,
        &http,
        &["--push", "origin", "linear", "intake", "--once"],
    )
    .unwrap_err();
    assert!(err.contains("work: claimed intake ENG-9"), "{err}");
    assert!(err.contains("refuses this one"), "{err}");
    // Run again: the issue is started already, so it isn't moved again, and the comment is posted.
    let out = ok(
        &a,
        &t.a,
        &http,
        &["--push", "origin", "linear", "intake", "--once"],
    );
    assert!(
        out.contains("linear: ENG-9 started: picked-up comment posted"),
        "{out}"
    );
    let moves = common::sent(&log)
        .iter()
        .filter(|r| name(r) == "IssueUpdate")
        .count();
    assert_eq!(moves, 1, "moved once");
    {
        let w = w.lock().unwrap();
        let eng9 = &w.issues[0];
        assert_eq!(eng9["state"]["name"], "In Progress");
        let bodies: Vec<&str> = eng9["comments"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["body"].as_str().unwrap())
            .collect();
        assert_eq!(
            bodies
                .iter()
                .filter(|b| b.contains("ratchet-intake:ENG-9"))
                .count(),
            1
        );
        assert!(
            bodies
                .iter()
                .any(|b| b.starts_with("Taken in for dev/a on")),
            "{bodies:?}"
        );
        let draft = bodies
            .iter()
            .find(|b| b.contains("ratchet-draft:"))
            .unwrap();
        assert!(
            draft.contains("**C3** (unit test) Logging out still works"),
            "{draft}"
        );
        assert!(draft.contains("on 2.3 too"), "{draft}");
        assert!(
            draft.contains("**C2**"),
            "the loosener's revision was refused: {draft}"
        );
    }
    // The drafter read the issue as rendered: title, owner, description, comments, without ours.
    let seen = std::fs::read_to_string(seen_dir(&t).join("seen.md")).unwrap();
    assert!(seen.contains("# ENG-9: Login crash"), "{seen}");
    assert!(seen.contains("- Owner: Sam"), "{seen}");
    assert!(seen.contains("Seen on 2.3 only."), "{seen}");
    assert!(!seen.contains("ratchet-intake"), "{seen}");

    // On the ledger: two versions and four reviews, nothing frozen.
    let drafts = ok(&a, &t.a, &http, &["intent", "drafts", "ENG-9"]);
    assert_eq!(drafts.matches("draft ").count(), 2, "{drafts}");
    assert!(
        drafts.contains("2 check(s), drafter `drafter`, round 0"),
        "{drafts}"
    );
    assert!(
        drafts.contains("3 check(s), plan-reviewer `tightener`, round 1, revising"),
        "{drafts}"
    );
    assert!(drafts.contains("round 1: `tightener` revised"), "{drafts}");
    assert!(
        drafts.contains("round 1: `loosener` refused (C2 dropped)"),
        "{drafts}"
    );
    assert!(drafts.contains("round 2: `tightener` approved"), "{drafts}");
    assert!(
        drafts.contains("round 2: `loosener` refused (C2 dropped)"),
        "{drafts}"
    );
    assert!(!drafts.contains("frozen"), "{drafts}");
    assert!(ok(&a, &t.a, &http, &["intent", "show", "ENG-9"]).contains("no intent for ENG-9"));

    // Nothing more to take: the issue is started, and its claim done.
    let out = ok(&a, &t.a, &http, &["linear", "intake", "--once"]);
    assert!(out.contains("nothing to take in"), "{out}");

    // Another machine, whose Linear still shows the issue unstarted, doesn't take it again.
    t.dev_b.ok(&t.b, &["sync"]);
    let (stale, stale_log) = fake(world());
    let b = t.dev_b.with("LINEAR_API_KEY", KEY);
    let out = ok(&b, &t.b, &stale, &["linear", "intake", "--once"]);
    assert!(out.contains("ENG-9 was taken in already"), "{out}");
    assert!(
        common::sent(&stale_log)
            .iter()
            .all(|r| !name(r).starts_with("Comment") && name(r) != "IssueUpdate")
    );

    // A seat without `refine` can't freeze it: here CI's, in the clone that has the draft's text.
    let short = common::id_after(&drafts, "draft ");
    let latest = drafts
        .lines()
        .rfind(|l| l.starts_with("draft "))
        .map(|l| common::id_after(l, "draft "))
        .unwrap();
    assert_ne!(short, latest);
    let (_, agent_key) = t.extra["agent"].clone();
    let refused = run(
        &t.ci.with("LINEAR_API_KEY", KEY),
        &t.a,
        &http,
        &["intent", "accept", &latest, "--agent", &agent_key],
    )
    .unwrap_err();
    assert!(
        refused.contains("`ci` doesn't hold `refine` on `main`"),
        "{refused}"
    );
    assert!(ok(&a, &t.a, &http, &["intent", "show", "ENG-9"]).contains("no intent for ENG-9"));

    // A member's checks that drop one of the draft's freeze only when they say so.
    let mine = t.root.path().join("mine.md");
    common::write(
        &mine,
        "- **C1** (unit test) Logging in works, run: `true`, on 2.3 too\n",
    );
    let err = run(
        &a,
        &t.a,
        &http,
        &[
            "intent",
            "accept",
            &latest,
            "--agent",
            &agent_key,
            "--checks",
            mine.to_str().unwrap(),
        ],
    )
    .unwrap_err();
    assert!(
        err.contains("drop or edit draft") && err.contains("C2, C3"),
        "{err}"
    );

    // The member freezes the latest draft as it stands: three criteria, the intent naming the draft.
    let out = ok(
        &a,
        &t.a,
        &http,
        &[
            "--push", "origin", "intent", "accept", &latest, "--agent", &agent_key, "--names",
            "src/*",
        ],
    );
    assert!(out.contains("and 3 frozen check(s)"), "{out}");
    let shown = ok(&a, &t.a, &http, &["intent", "show", "ENG-9"]);
    assert!(
        shown.contains("C1 (test) (unit test) Logging in works, run: `true`, on 2.3 too"),
        "{shown}"
    );
    assert!(shown.contains("C3 (test)"), "{shown}");
    assert!(ok(&a, &t.a, &http, &["intent", "drafts", "ENG-9"]).contains(", frozen"));
}

#[test]
fn the_owners_own_approval_in_linear_freezes_on_their_machine() {
    let Some(t) = team(|dir| {
        format!(
            "{INTAKE}[linear.intake.approve]\ncomment = \"/ratchet accept\"\nnames = \"src/*\"\n{}",
            agents(dir).replace(
                "plan-reviewer = [\"tightener\", \"loosener\"]",
                "plan-reviewer = []"
            )
        )
    }) else {
        eprintln!("no Python 3: skipped");
        return;
    };
    let (_, agent_key) = t.extra["agent"].clone();
    // The key from a command, and the agent key an approval grants, in the member's local file.
    let py = common::python().unwrap();
    common::write(
        &t.dev_a.config.join("linear.toml"),
        &format!(
            "key_command = ['{py}', '-c', 'print(\"{KEY}-from-a-command\")']\nagent = \"{agent_key}\"\n\n[users]\n\"{ME}\" = \"sam-forge\"\n"
        ),
    );
    let w = world();
    let (http, log) = fake(w.clone());
    let a = &t.dev_a;
    ok(a, &t.a, &http, &["linear", "intake", "--once"]);
    assert_eq!(
        common::sent(&log)[0].header("Authorization"),
        Some(format!("{KEY}-from-a-command").as_str())
    );
    let seen = std::fs::read_to_string(seen_dir(&t).join("seen.md")).unwrap();
    assert!(
        seen.contains("- Owner: Sam (forge login `sam-forge`)"),
        "{seen}"
    );
    let drafts = ok(a, &t.a, &http, &["intent", "drafts", "ENG-9"]);
    let short = common::id_after(&drafts, "draft ");
    let comment = |w: &Arc<Mutex<World>>, user: &str, body: &str| {
        let mut w = w.lock().unwrap();
        w.issues[0]["comments"]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "id": format!("c-{user}"), "body": body, "createdAt": "2026-11-04T00:00:00Z",
                "user": { "id": user }, "reactions": [] }));
    };
    // Someone else's approval, and the owner's naming another draft, freeze nothing.
    comment(&w, "u-kim", &format!("/ratchet accept {short}"));
    comment(&w, ME, "/ratchet accept 0000000000");
    let out = ok(a, &t.a, &http, &["linear", "intake", "--once"]);
    assert!(!out.contains("freezing"), "{out}");
    assert!(ok(a, &t.a, &http, &["intent", "show", "ENG-9"]).contains("no intent"));
    // The owner's own, naming the draft: their machine freezes it with their key.
    comment(&w, ME, &format!("/ratchet accept {short}"));
    let out = ok(a, &t.a, &http, &["linear", "intake", "--once"]);
    assert!(
        out.contains(&format!(
            "approved draft {short} in Linear; freezing it as dev/a"
        )),
        "{out}"
    );
    let shown = ok(a, &t.a, &http, &["intent", "show", "ENG-9"]);
    assert!(shown.contains("refined by dev/a"), "{shown}");
    assert!(shown.contains("`propose main src/*`"), "{shown}");
    // Once frozen, nothing is mirrored again.
    let out = ok(a, &t.a, &http, &["linear", "intake", "--once"]);
    assert!(!out.contains("freezing"), "{out}");
}

#[test]
fn with_no_drafter_a_person_writes_the_checks() {
    let Some(t) = team(|_| INTAKE.to_string()) else {
        eprintln!("no Python 3: skipped");
        return;
    };
    let (http, _) = fake(world());
    let a = t.dev_a.with("LINEAR_API_KEY", KEY);
    // The daemon's work slot finds the issue through the work queue.
    let next = ok(&a, &t.a, &http, &["work", "next", "--actions", "intake"]);
    assert!(next.contains("next: intake ENG-9"), "{next}");
    let out = ok(&a, &t.a, &http, &["linear", "intake", "--once"]);
    assert!(out.contains("no agent does the drafter role"), "{out}");
    assert!(out.contains("ratchet intent ready ENG-9 --checks"), "{out}");
    assert!(ok(&a, &t.a, &http, &["intent", "drafts"]).contains("no drafts"));
    let next = ok(&a, &t.a, &http, &["work", "next", "--actions", "intake"]);
    assert!(next.contains("nothing this machine may take"), "{next}");
}

#[test]
fn reviewers_in_parallel_fold_and_a_drafter_may_answer_later() {
    let Some(t) = team(|dir| {
        let py = common::python().unwrap();
        let later = dir.join("later.py");
        common::write(
            &later,
            "import os, sys\nsys.stdin.read()\nif not os.environ.get('RATCHET_RESUME'):\n\
             \x20   print('job-7')\n    sys.exit(75)\nassert os.environ['RATCHET_RESUME'] == 'job-7'\n\
             print('- **C1** (unit test) It works\\n\\n# Plan\\n\\nDo it.')\n",
        );
        let adder = dir.join("adder.py");
        common::write(
            &adder,
            "import os, sys\nsys.stdin.read()\ndoc = open(os.environ['RATCHET_INPUT']).read()\n\
             print(doc.replace('\\n# Plan', '- **C4** (inspection) It reads well\\n\\n# Plan'))\n",
        );
        let later = later.to_string_lossy().replace('\\', "/");
        let adder = adder.to_string_lossy().replace('\\', "/");
        format!(
            "{}\n[flow.agents.later]\ncommand = ['{py}', '{later}']\n[flow.agents.adder]\ncommand = ['{py}', '{adder}']\n\
             [flow.draft]\nreview_mode = \"parallel\"\nreview_rounds = 1\n",
            agents(dir)
                .replace("drafter = [\"drafter\"]", "drafter = [\"later\"]")
                .replace(
                    "[\"tightener\", \"loosener\"]",
                    "[\"tightener\", \"adder\", \"loosener\"]"
                )
        )
    }) else {
        eprintln!("no Python 3: skipped");
        return;
    };
    let text = t.root.path().join("issue.md");
    common::write(&text, "# ENG-12: Faster start\n\nIt should start faster.\n");
    let a = &t.dev_a;
    let out = a.ok(
        &t.a,
        &[
            "intent",
            "draft",
            "ENG-12",
            "--text",
            text.to_str().unwrap(),
        ],
    );
    assert!(out.contains("waiting on drafter `later`"), "{out}");
    assert!(a.ok(&t.a, &["intent", "drafts"]).contains("no drafts"));
    let out = a.ok(
        &t.a,
        &[
            "intent",
            "draft",
            "ENG-12",
            "--text",
            text.to_str().unwrap(),
        ],
    );
    assert!(out.contains("`later` drafted 1 check(s)"), "{out}");
    let drafts = a.ok(&t.a, &["intent", "drafts", "ENG-12"]);
    assert!(
        drafts.contains("3 check(s), plan-reviewer `tightener+adder`, round 1"),
        "{drafts}"
    );
    assert!(
        drafts.contains("`loosener` approved") || drafts.contains("`loosener` refused"),
        "{drafts}"
    );
    // Drafting again keeps what is on the ledger.
    let again = a.ok(
        &t.a,
        &[
            "intent",
            "draft",
            "ENG-12",
            "--text",
            text.to_str().unwrap(),
        ],
    );
    assert!(!again.contains("drafted"), "{again}");
}
