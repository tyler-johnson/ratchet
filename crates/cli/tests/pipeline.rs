//! `ratchet pipeline`, the brief and respond pipelines, end to end and offline: every step a session
//! of a fake agent plugin (`fake_agent.py`) in the fake tmux, the forge's reply command a stand-in
//! script that records its arguments; no real coding agent, multiplexer or GitHub is reached.
//!
//! Covered: two reviewer roles run at once and their answers merged into one list, a nit dropped and a
//! finding two reviewers raised kept once; the verifier's verdicts, a confirmed high blocking and the
//! unverified mediums put to the author; the round naming its pass, reviewers and asks; the author's
//! decision, refused from anyone else and on a blocking finding; a respond round handling its items in
//! the configured order, its replies through the reply command, its decision recorded once, its head
//! proposed and the watermark moved; a re-brief kept on the delta, the decided finding dropped as known,
//! a first-round miss counted and not put to the author, the second opinion due and the author's work
//! batched until it answers; a respond round that changes nothing held for a person.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Buffer, Team, Who, git, python, write};
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};

const FAKE_MUX: &str = include_str!("fake_mux.py");
const FAKE_AGENT: &str = include_str!("fake_agent.py");

/// A stand-in for the forge's reply and watermark commands: each call's arguments, one JSON line.
const STUB: &str =
    "import json, sys\nopen(sys.argv[1], 'a').write(json.dumps(sys.argv[2:]) + '\\n')\n";

const AGENTS: [&str; 5] = ["code", "sec", "verify", "second", "resp"];

struct Rig {
    t: Team,
    dir: tempfile::TempDir,
    agent: Who,
    reviewer: Who,
    stub_log: PathBuf,
}

fn bin(name: &str) -> String {
    common::binary(name).to_string_lossy().into_owned()
}

fn rig() -> Option<Rig> {
    use std::os::unix::fs::PermissionsExt;
    let py = python()?;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().to_path_buf();
    let mux = d.join("mux");
    std::fs::create_dir_all(&mux).unwrap();
    let tmux = d.join("tmux");
    write(
        &tmux,
        &format!(
            "#!/usr/bin/env {py}\nKIND = \"tmux\"\nSTATE = {:?}\nLOG = {:?}\n{FAKE_MUX}",
            mux.to_string_lossy(),
            d.join("mux-calls.jsonl").to_string_lossy()
        ),
    );
    std::fs::set_permissions(&tmux, std::fs::Permissions::from_mode(0o755)).unwrap();
    let fake_agent = d.join("fake_agent.py");
    write(&fake_agent, FAKE_AGENT);
    let stub = d.join("stub.py");
    write(&stub, STUB);
    let stub_log = d.join("stub.jsonl");
    let p = |x: &Path| x.to_string_lossy().into_owned();
    let (ratchet, session_bin, mux_bin, pipeline_bin) = (
        bin("ratchet"),
        bin("ratchet-session"),
        bin("ratchet-mux"),
        bin("ratchet-pipeline"),
    );
    let (mux_s, tmux_s, agent_s, stub_s, log_s) =
        (p(&mux), p(&tmux), p(&fake_agent), p(&stub), p(&stub_log));
    let mut plugins = String::new();
    let mut sections = String::new();
    for a in AGENTS {
        std::fs::create_dir_all(d.join(a)).unwrap();
        write(&d.join(format!("{a}.json")), "{}");
        plugins.push_str(&format!(
            "fake-{a} = ['{py}', '{agent_s}', 'plugin', 'fake-{a}']\n"
        ));
        sections.push_str(&format!(
            "[fake-{a}]\nstate = '{}'\nscenario = '{}'\n\n",
            p(&d.join(a)),
            p(&d.join(format!("{a}.json")))
        ));
    }
    // Every role but the responder reads: a detached checkout, which `reviewer.*` and `verifier` get
    // by default and the second opinion is given.
    let role = |name: &str, agent: &str| {
        format!(
            "[session.role.\"{name}\"]\nagents = [\"fake-{agent}\"]\nenv = {{ FAKE_MUX_STATE = '{mux_s}' }}\n{}\n",
            if name == "second-opinion" {
                "worktree = \"detached\"\n"
            } else {
                ""
            }
        )
    };
    let roles = [
        role("reviewer.code", "code"),
        role("reviewer.security", "sec"),
        role("verifier", "verify"),
        role("second-opinion", "second"),
        role("responder", "resp"),
    ]
    .concat();
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            &format!(
                "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\nsession = '{session_bin}'\n\
                 mux = '{mux_bin}'\npipeline = '{pipeline_bin}'\n{plugins}"
            ),
        )
        // Room on the machine, for the roles each pipeline starts with.
        .replace("[work]\n", "[work]\ncapacity = \"pipeline\"\n")
            + &format!(
            "\n[session]\nratchet = ['{ratchet}']\npoll_ms = 100\ngrace = 20\nanswer_poll = 0\ngate_poll = 0\n\
             status_poll = 0\nmax_restarts = 0\nmax_sessions = 4\n\n[session.stuck]\nafter = 0\n\n{roles}\
             {sections}[mux]\nbackend = \"tmux\"\ntmux = '{tmux_s}'\n\n\
             [pipeline]\nratchet = ['{ratchet}']\npush = \"origin\"\npoll_ms = 100\n\n\
             [pipeline.review]\nreviewers = [\"reviewer.code\", \"reviewer.security\"]\nverifier = \"verifier\"\nrerun = false\n\n\
             [pipeline.review.second]\nreviewers = [\"second-opinion\"]\nverifier = \"verifier\"\n\n\
             [pipeline.respond]\nreply = ['{py}', '{stub_s}', '{log_s}', 'top', '{{pr}}', '{{body}}']\n\
             reply_to = ['{py}', '{stub_s}', '{log_s}', 'to', '{{pr}}', '{{to}}', '{{body}}']\n\
             mark = ['{py}', '{stub_s}', '{log_s}', 'mark', '{{pr}}']\n\n\
             [work.run]\nreview = ['{ratchet}', 'pipeline', 'run']\nrespond = ['{ratchet}', 'pipeline', 'run']\n"
        )
    });
    let remote = t.remote.to_string_lossy().into_owned();
    git(&t.a, &["remote", "set-url", "origin", &remote]);
    git(&t.a, &["fetch", "--quiet", "origin"]);
    let bins = common::binary("ratchet")
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let with_path = |w: Who, machine: &str| {
        let mut w = w.with("RATCHET_MACHINE", machine);
        let path = format!("{bins}:{}", w.env.get("PATH").cloned().unwrap_or_default());
        w.env.insert("PATH".into(), path);
        w
    };
    let agent = with_path(t.extra["agent"].0.clone(), "agent-box");
    let reviewer = with_path(t.dev_b.clone(), "review-box");
    Some(Rig {
        t,
        dir,
        agent,
        reviewer,
        stub_log,
    })
}

impl Rig {
    fn a(&self) -> &Path {
        &self.t.a
    }

    /// What a fake agent's sessions play.
    fn scenario(&self, agent: &str, steps: Json) {
        write(
            &self.dir.path().join(format!("{agent}.json")),
            &json!({ "launch": steps }).to_string(),
        );
    }

    /// A step that writes its answer and is ready, as a reviewer or verifier does.
    fn answers(&self, agent: &str, answer: Json) {
        self.scenario(
            agent,
            json!([
                ["report", "started"],
                ["output", answer],
                ["report", "ready", "answered"]
            ]),
        );
    }

    fn findings(&self) -> Vec<Json> {
        let out = self.t.dev_a.ok(self.a(), &["finding", "list", "--json"]);
        let line = out.lines().find(|l| l.starts_with('[')).unwrap();
        serde_json::from_str::<Json>(line)
            .unwrap()
            .as_array()
            .unwrap()
            .clone()
    }

    fn named(&self, summary_part: &str) -> Json {
        self.findings()
            .into_iter()
            .find(|f| f["summary"].as_str().unwrap().contains(summary_part))
            .unwrap_or_else(|| panic!("no finding saying `{summary_part}`: {:?}", self.findings()))
    }

    fn queue_item(&self, proposal: &str) -> Json {
        let out = self.t.dev_a.ok(self.a(), &["review", "queue", "--json"]);
        let line = out.lines().find(|l| l.starts_with('[')).unwrap();
        let items: Json = serde_json::from_str(line).unwrap();
        items
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["short"] == proposal || i["proposal"] == proposal)
            .cloned()
            .unwrap_or_else(|| panic!("no queue item for {proposal}: {items}"))
    }

    fn review(&self) -> String {
        self.reviewer.ok(
            self.a(),
            &["--push", "origin", "work", "run", "--actions", "review"],
        )
    }

    /// `ratchet pipeline run` as the agent, for a work item given whole: its status and output.
    fn respond(&self, item: &Json) -> (u8, String) {
        let who = self.agent.with("RATCHET_WORK_ITEM", &item.to_string());
        let out = Buffer::default();
        let mut ctx = cli::Ctx {
            env: client::Env {
                vars: who.env.clone(),
                cwd: self.a().to_path_buf(),
            },
            launcher: Box::new(common::plugins(common::refusing(), common::refusing())),
            out: Box::new(out.clone()),
        };
        let args: Vec<String> = ["--push", "origin", "pipeline", "run", "--kind", "respond"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let code = cli::run_status(&args, &mut ctx).unwrap_or_else(|e| {
            panic!(
                "pipeline run failed: {}{e}",
                String::from_utf8_lossy(&out.0.borrow())
            )
        });
        let text = String::from_utf8_lossy(&out.0.borrow()).into_owned();
        (code, text)
    }

    fn full_id(&self, short: &str) -> String {
        let out = self.t.dev_a.ok(self.a(), &["status", short, "--json"]);
        let v: Json = serde_json::from_str(&out).unwrap();
        v["id"].as_str().unwrap().to_string()
    }

    fn revision(&self, short: &str) -> String {
        let out = self.t.dev_a.ok(self.a(), &["status", short, "--json"]);
        let v: Json = serde_json::from_str(&out).unwrap();
        v["revision"].as_str().unwrap().to_string()
    }

    fn stub_calls(&self) -> Vec<Vec<String>> {
        std::fs::read_to_string(&self.stub_log)
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// The latest input a fake agent's session was given, read from the file its values named.
    fn input_of(&self, agent: &str) -> Json {
        let calls =
            std::fs::read_to_string(self.dir.path().join(agent).join("calls.jsonl")).unwrap();
        let launch: Json = calls
            .lines()
            .rev()
            .filter_map(|l| serde_json::from_str::<Json>(l).ok())
            .find(|c| c["method"] == "launch")
            .unwrap();
        let path = launch["params"]["values"]["input"].as_str().unwrap();
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn the_brief_and_respond_pipelines_ask_each_question_once() {
    let Some(r) = rig() else {
        eprintln!("no Python 3 here: the pipeline tests need it");
        return;
    };
    let a = r.a().to_path_buf();
    // An intent, and the agent's first proposal under it.
    r.t.dev_a.ok(
        &a,
        &[
            "--push",
            "origin",
            "intent",
            "ready",
            "ENG-9",
            "--agent",
            &r.t.extra["agent"].1,
            "--names",
            "src/*",
            "--criteria",
            "Logging in works",
        ],
    );
    git(&a, &["checkout", "--quiet", "-b", "agent-work"]);
    write(&a.join("src/login.txt"), "token = read()\n");
    git(&a, &["add", "."]);
    git(&a, &["commit", "--quiet", "-m", "log in"]);
    let out = r.agent.ok(&a, &["--push", "origin", "propose"]);
    let p1 = common::id_after(&out, "proposed ");
    git(&a, &["push", "--quiet", "origin", "agent-work"]);
    git(&a, &["checkout", "--quiet", "main"]);

    // The brief: two reviewers at once, a verifier after.
    r.answers(
        "code",
        json!({ "findings": [
            { "summary": "the session token is never checked on login", "severity": "medium",
              "path": "src/login.txt", "lines": "1", "detail": "read() returns it unchecked" },
            { "summary": "rename this variable", "severity": "low", "category": "nit" },
            { "summary": "the error message names the internal host", "severity": "medium",
              "path": "src/login.txt", "lines": "1" }
        ] }),
    );
    r.answers(
        "sec",
        json!([
            { "summary": "session token never checked at login", "severity": "high",
              "path": "b/src/login.txt", "lines": "L1" },
            { "summary": "the retry loop has no upper bound", "severity": "medium", "path": "src/login.txt" }
        ]),
    );
    r.answers(
        "verify",
        json!({ "verdicts": [
            { "id": "N1", "verdict": "confirmed", "note": "read() is never checked" },
            { "id": "N2", "verdict": "unverified" },
            { "id": "N3", "verdict": "unverified" }
        ] }),
    );
    let out = r.review();
    assert!(out.contains("done (exit 0)"), "{out}");
    let found = r.findings();
    assert_eq!(
        found.len(),
        3,
        "the nit dropped, the shared one kept once: {found:?} {out}"
    );
    let f1 = r.named("token");
    assert_eq!(
        f1["severity"], "high",
        "the higher of the two reviewers' severities"
    );
    assert_eq!(f1["verdict"], "confirmed");
    assert_eq!(f1["blocking"], true);
    assert_eq!(f1["where"], "first");
    let f2 = r.named("internal host");
    let f3 = r.named("retry loop");
    assert_eq!(f2["blocking"], false);
    let (f1n, f2n, f3n) = (
        f1["name"].as_str().unwrap().to_string(),
        f2["name"].as_str().unwrap().to_string(),
        f3["name"].as_str().unwrap().to_string(),
    );
    // Both reviewers saw the same proposal, scoped whole, and the verifier every merged finding.
    let given = r.input_of("code");
    assert_eq!(given["scope"], "full");
    assert_eq!(given["pass"], "brief");
    let verify = r.input_of("verify");
    assert_eq!(verify["findings"].as_array().unwrap().len(), 3, "{verify}");
    // The author's work: the blocker, and the two mediums put to them. Nothing more is due.
    let item = r.queue_item(&p1);
    let respond = strings(&item["respond"]);
    assert!(respond.contains(&f1n), "{item}");
    assert!(
        respond.contains(&format!("ask:{f2n}")) && respond.contains(&format!("ask:{f3n}")),
        "{item}"
    );
    assert!(
        !strings(&item["waits"]).contains(&"review".to_string()),
        "{item}"
    );

    // Deciding is the author's, and never a blocking finding's.
    let err = r
        .reviewer
        .fails(&a, &["finding", "decide", &f2n, "wontfix", "--reason", "x"]);
    assert!(err.contains("deciding it is the author's"), "{err}");
    let err = r.agent.fails(
        &a,
        &["finding", "decide", &f1n, "defer", "--reason", "later"],
    );
    assert!(err.contains("blocks"), "{err}");
    let err = r.agent.fails(&a, &["finding", "decide", &f2n, "wontfix"]);
    assert!(err.contains("needs --reason"), "{err}");

    // A respond round: its items in order, its replies posted, its decision recorded, its head proposed.
    let rev1 = r.revision(&p1);
    let p1_full = r.full_id(&p1);
    r.scenario(
        "resp",
        json!([
            ["report", "started"], ["commit", "src/login.txt", "token = checked(read())\n"], ["push"],
            ["output", { "replies": [
                { "to": "thread:77", "body": "checked now" }, { "to": "comment:5", "body": "thanks" }
            ], "decisions": [
                { "finding": f2n, "decision": "wontfix", "reason": "the host name is public" }
            ] }],
            ["report", "ready", "fixed"]
        ]),
    );
    let item = json!({
        "item": format!("respond {p1_full}"), "action": "respond", "target": p1_full,
        "detail": {
            "proposal": p1_full, "short": p1, "revision": rev1,
            "respond": [f1n, format!("ask:{f2n}"), format!("ask:{f3n}")],
            "signals": ["comment:5", "thread:77", "ci:abc1234:build", "conflict:0123456789"],
            "signals_ref": "team/project#7",
        }
    });
    let (code, out) = r.respond(&item);
    assert_eq!(code, 0, "{out}");
    let input = r.input_of("resp");
    let kinds: Vec<String> = input["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["kind"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        kinds,
        ["conflict", "ci", "blocking", "threads", "asks", "comments"]
    );
    let calls = r.stub_calls();
    assert!(
        calls.contains(&vec![
            "to".into(),
            "7".into(),
            "77".into(),
            "checked now".into()
        ]),
        "{calls:?}"
    );
    assert!(
        calls.contains(&vec!["top".into(), "7".into(), "thanks".into()]),
        "{calls:?}"
    );
    assert!(
        calls.contains(&vec!["mark".into(), "7".into()]),
        "{calls:?}"
    );
    let p2 = common::id_after(&out, "proposed ");
    // Deciding again changes nothing: decided once.
    let again = r.agent.ok(&a, &["finding", "decide", &f2n, "fix"]);
    assert!(again.contains("decided already: wontfix"), "{again}");

    // The re-brief stays on the delta: the decided finding raised again is known, a finding on the
    // unchanged README is a first-round miss nobody asks the author about.
    r.answers(
        "code",
        json!({ "findings": [
            { "summary": "the error message names the internal host", "severity": "medium",
              "path": "src/login.txt", "lines": "1" },
            { "summary": "checked() returns early on an empty token", "severity": "medium",
              "path": "src/login.txt", "lines": "1" },
            { "summary": "the README overstates what logging in checks", "severity": "medium",
              "path": "README.md", "lines": "1" }
        ] }),
    );
    r.answers("sec", json!({ "findings": [] }));
    r.answers(
        "verify",
        json!({ "verdicts": [ { "id": "N1", "verdict": "confirmed" }, { "id": "N2", "verdict": "confirmed" } ] }),
    );
    let out = r.review();
    assert!(out.contains("done (exit 0)"), "{out}");
    let given = r.input_of("code");
    assert_eq!(given["scope"], "delta");
    assert_eq!(strings(&given["delta"]), ["src/login.txt"]);
    assert!(
        given["known_findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k["name"] == f2n.as_str() && k["decision"] == "wontfix"),
        "{given}"
    );
    assert_eq!(r.findings().len(), 5, "{:?}", r.findings());
    let early = r.named("returns early");
    let readme = r.named("README");
    assert_eq!(early["where"], "delta");
    assert_eq!(readme["where"], "miss");
    assert_eq!(
        readme["blocking"], false,
        "a confirmed medium miss, under `late`"
    );
    let (early_n, readme_n) = (
        early["name"].as_str().unwrap().to_string(),
        readme["name"].as_str().unwrap().to_string(),
    );
    // The brief passed, so the second opinion is due, and the author is asked nothing until it answers.
    let item = r.queue_item(&p2);
    assert_eq!(item["pass"], "second", "{item}");
    assert!(
        strings(&item["waits"]).contains(&"review".to_string()),
        "{item}"
    );
    assert!(
        !strings(&item["waits"]).contains(&"respond".to_string()),
        "{item}"
    );
    assert!(
        strings(&item["batched"]).contains(&format!("ask:{early_n}")),
        "{item}"
    );
    r.answers("second", json!({ "findings": [] }));
    let out = r.review();
    assert!(out.contains("done (exit 0)"), "{out}");
    let item = r.queue_item(&p2);
    let respond = strings(&item["respond"]);
    assert!(
        !strings(&item["waits"]).contains(&"review".to_string()),
        "{item}"
    );
    assert!(
        respond.contains(&format!("ask:{early_n}")),
        "new code is asked: {item}"
    );
    assert!(
        respond.contains(&format!("ask:{f3n}")),
        "an older ask stays until decided: {item}"
    );
    assert!(
        !respond.contains(&format!("ask:{f2n}")),
        "decided, never asked again: {item}"
    );
    assert!(
        !respond.contains(&format!("ask:{readme_n}")),
        "a miss under `late` isn't asked: {item}"
    );

    // A respond round that changes nothing goes to a person.
    let p2_full = r.full_id(&p2);
    r.scenario(
        "resp",
        json!([
            ["report", "started"],
            ["push"],
            ["output", {}],
            ["report", "ready", "nothing to do"]
        ]),
    );
    let item = json!({
        "item": format!("respond {p2_full}"), "action": "respond", "target": p2_full,
        "detail": {
            "proposal": p2_full, "short": p2, "revision": r.revision(&p2),
            "respond": [format!("ask:{early_n}"), format!("ask:{f3n}")],
        }
    });
    let (code, out) = r.respond(&item);
    assert_eq!(code, 76, "{out}");
    assert!(
        out.contains("shrank neither the open findings nor the delta"),
        "{out}"
    );
}
