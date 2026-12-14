//! Frozen checks and reproductions on GitHub, end to end and offline: the plan the test workflow's first
//! job writes, one job per check and two per reproduction; then CI's guarded step reading that run's
//! jobs through a fake GitHub and signing one evidence event per check by the job of the name it
//! computes itself. A passing job, a failing one, one missing, one named twice, impostors named like a
//! check, a job of another run, a cancelled one, and a reproduction that failed where it was found and
//! passes now; a run of another workflow or commit signs nothing; a pull request that changes the test
//! workflow, or a base whose test workflow has no check jobs, signs `unable` on every check.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, line};
use ratchet_http::{Http, Log, Request, Response};
use serde_json::{Value, json};
use std::sync::Arc;

const API: &str = "https://api.github.com/repos/team/project";
const TOKEN: &str = "placeholder-not-a-token";
const TEST_FILE: &str = ".github/workflows/ratchet-test.yml";

const CHECKS: &str = "# Acceptance checks: ENG-9\n\n\
    - **C1** (unit test) The login fix is in the tree, run: `git ls-files --error-unmatch src/login.txt`\n\
    - **C2** (inspection) The login page reads well on a narrow window\n\
    - **C3** (unit test) Logging out still works, run: `cargo test logout`\n\
    - **C4** (unit test) Sessions survive a restart, run: `cargo test session`\n\
    - **C5** (unit test) Tokens are checked, run: `cargo test token`\n\
    - **C6** (unit test) The audit log records it, run: `cargo test audit`\n\
    - **C7** (unit test) Cancelling a login works, run: `cargo test cancel`\n";

fn team() -> Team {
    Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\n",
        )
        .replace(
            "# repro_programs = [\"cargo\"]",
            "repro = true\nrepro_programs = [\"git\"]",
        )
    })
}

fn github(who: &Who) -> Who {
    who.with("GITHUB_TOKEN", TOKEN)
        .with("GITHUB_REPOSITORY", "team/project")
}

/// The workflows on main, as `init-workflow` writes them with `flags`, landed as an observed block.
fn workflows(t: &Team, flags: &[&str]) {
    let a = &t.a;
    common::git(a, &["checkout", "--quiet", "main"]);
    let mut args = vec!["github", "init-workflow"];
    args.extend_from_slice(flags);
    t.dev_a.ok(a, &args);
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "workflows"]);
    common::git(a, &["push", "--quiet", "origin", "main"]);
    t.dev_a.ok(a, &["observe", "--push", "origin"]);
}

/// An intent with the checks above, for the agent, on `names`.
fn intent(t: &Team, names: &str) {
    let (_, agent_key) = &t.extra["agent"];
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
            names,
            "--criteria",
            "Logging in works",
            "--checks",
            checks.to_str().unwrap(),
        ],
    );
}

/// The agent commits `files` on `branch`, proposes and pushes; b's clone binds it; CI's clone fetches it.
/// Returns `(proposal, commit)`.
fn agent_proposes(t: &Team, branch: &str, files: &[(&str, &str)], force: bool) -> (String, String) {
    let a = &t.a;
    let (agent, _) = &t.extra["agent"];
    for (path, text) in files {
        common::write(&a.join(path), text);
    }
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", branch]);
    let p = common::id_after(&agent.ok(a, &["--push", "origin", "propose"]), "proposed ");
    let mut push = vec!["push", "--quiet"];
    if force {
        push.push("--force");
    }
    push.extend(["origin", branch]);
    common::git(a, &push);
    t.dev_b.ok(&t.b, &["sync"]);
    common::git(&t.c, &["fetch", "--quiet", "origin"]);
    common::git(
        &t.c,
        &["fetch", "--quiet", "origin", &format!("+{branch}:{branch}")],
    );
    t.ci.ok(&t.c, &["sync"]);
    (p, common::git(a, &["rev-parse", "HEAD"]))
}

/// The plan's matrix for a head, as the plan job prints it without `--output`.
fn plan(t: &Team, sha: &str) -> Vec<Value> {
    let out = t.ci.ok(&t.c, &["github", "checks", "--sha", sha]);
    let line = out
        .lines()
        .find(|l| l.starts_with("{\"include\""))
        .unwrap_or_else(|| panic!("no matrix in {out}"));
    let m: Value = serde_json::from_str(line).unwrap();
    m["include"].as_array().unwrap().clone()
}

fn named<'a>(jobs: &'a [Value], prefix: &str) -> &'a Value {
    jobs.iter()
        .find(|j| j["job"].as_str().unwrap().starts_with(prefix))
        .unwrap_or_else(|| panic!("no job `{prefix}` in {jobs:?}"))
}

fn job(name: &str, run: u64, sha: &str, conclusion: Option<&str>) -> Value {
    json!({
        "id": 1000, "run_id": run, "name": name, "head_sha": sha,
        "status": if conclusion.is_some() { "completed" } else { "in_progress" },
        "conclusion": conclusion, "html_url": "https://github.com/team/project/actions/runs/99/job/1000",
    })
}

/// A fake GitHub holding run 99 of `path` for `sha`, with `jobs`.
fn fake(path: &str, sha: &str, jobs: Vec<Value>) -> (Arc<dyn Http>, Log) {
    let run = json!({
        "id": 99, "path": path, "head_sha": sha, "event": "pull_request",
        "html_url": "https://github.com/team/project/actions/runs/99",
    });
    common::fake(move |r: &Request| {
        let body = match (r.method.as_str(), r.url.as_str()) {
            ("GET", u) if u.ends_with("/actions/runs/99") => run.to_string(),
            ("GET", u) if u.contains("/actions/runs/99/jobs") => {
                json!({ "total_count": jobs.len(), "jobs": jobs }).to_string()
            }
            _ => {
                return Response {
                    status: 404,
                    body: "{}".into(),
                };
            }
        };
        Response { status: 200, body }
    })
}

/// CI's guarded step, through the fake.
fn sign(t: &Team, http: Arc<dyn Http>, sha: &str, run_path: &str) -> Result<String, String> {
    github(&t.ci).run_with(
        &t.c,
        &[
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
            "github",
            "sign",
            "--checks",
            "--run-id",
            "99",
            "--sha",
            sha,
            "--guard-workflow",
            TEST_FILE,
            "--run-path",
            run_path,
            "--pr-head",
            sha,
        ],
        Box::new(common::plugins(http, common::refusing())),
    )
}

fn status(t: &Team, p: &str) -> Value {
    t.dev_a.ok(&t.a, &["sync"]);
    serde_json::from_str(&t.dev_a.ok(&t.a, &["status", p, "--json"])).unwrap()
}

/// The results CI signed toward an obligation, by its name.
fn ci_results(s: &Value, name: &str) -> Vec<String> {
    s["obligations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == name)
        .unwrap_or_else(|| panic!("no obligation {name} in {s}"))["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["by"] == "ci")
        .map(|e| e["result"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn each_check_is_signed_by_the_job_of_the_name_ci_computes() {
    let t = team();
    let (a, b) = (&t.a, &t.b);
    workflows(&t, &[]);
    let test = std::fs::read_to_string(a.join(TEST_FILE)).unwrap();
    assert!(
        test.contains("  plan:\n") && test.contains("  check:\n"),
        "{test}"
    );
    intent(&t, "src/*");
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    let (p1, sha1) = agent_proposes(&t, "agent-work", &[("src/login.txt", "fixed\n")], false);

    // A reviewer finds a blocking problem with a reproduction; the agent revises.
    let reviewer = Who::new(t.root.path(), "reviewer");
    let reviewer_key = reviewer.new_key(t.root.path());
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
    let out = reviewer.ok(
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
            "the fix leaves the session token unchecked",
            "--repro",
            "git show HEAD:src/fix.txt",
        ],
    );
    let at = out.find("finding F").unwrap();
    let f1 = out[at + 8..].split_whitespace().next().unwrap().to_string();
    t.dev_a.ok(a, &["sync"]);
    let (p2, sha2) = agent_proposes(
        &t,
        "agent-work",
        &[("src/fix.txt", "token checked\n")],
        true,
    );

    // The plan: a job per check that names a command, two for the reproduction, none for C2.
    let jobs = plan(&t, &sha2);
    let names: Vec<&str> = jobs.iter().map(|j| j["job"].as_str().unwrap()).collect();
    assert_eq!(jobs.len(), 8, "{names:?}");
    assert!(!names.iter().any(|n| n.contains(" C2 ")), "{names:?}");
    let c1 = named(&jobs, "check C1 ");
    assert_eq!(c1["revision"], sha2.as_str());
    assert_eq!(c1["command"], "git ls-files --error-unmatch src/login.txt");
    let before = named(&jobs, &format!("repro {f1} before "));
    let after = named(&jobs, &format!("repro {f1} after "));
    assert_eq!(before["revision"], sha1.as_str());
    assert_eq!(after["revision"], sha2.as_str());
    assert_eq!(before["command"], "git show HEAD:src/fix.txt");
    // Every job's name carries a key of its own: a digest of what it runs, where.
    let mut keys: Vec<&str> = names
        .iter()
        .map(|n| n.rsplit(' ').next().unwrap())
        .collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 8);
    assert!(keys.iter().all(|k| k.len() == 16));
    // As the plan job writes it: the matrix and the count, for the check job.
    let output = t.root.path().join("github-output");
    t.ci.ok(
        &t.c,
        &[
            "github",
            "checks",
            "--sha",
            &sha2,
            "--output",
            output.to_str().unwrap(),
        ],
    );
    let written = std::fs::read_to_string(&output).unwrap();
    let lines: Vec<&str> = written.lines().collect();
    assert_eq!(lines.len(), 2, "{written}");
    let m: Value = serde_json::from_str(lines[0].strip_prefix("matrix=").unwrap()).unwrap();
    assert_eq!(m["include"].as_array().unwrap(), &jobs);
    assert_eq!(lines[1], "count=8");

    // The run's jobs, as GitHub reports them.
    let n = |prefix: &str| named(&jobs, prefix)["job"].as_str().unwrap().to_string();
    let c5_true = n("check C5 ").replace(
        n("check C5 ").rsplit(' ').next().unwrap(),
        "0000000000000000",
    );
    let reported = vec![
        job("test", 99, &sha2, Some("success")),
        job("plan", 99, &sha2, Some("success")),
        job(&n("check C1 "), 99, &sha2, Some("success")),
        job(&n("check C3 "), 99, &sha2, Some("failure")),
        // Two jobs of one name: neither counts.
        job(&n("check C4 "), 99, &sha2, Some("success")),
        job(&n("check C4 "), 99, &sha2, Some("failure")),
        // C5's own job is missing; jobs named like it don't stand in for it.
        job("C5", 99, &sha2, Some("success")),
        job(&c5_true, 99, &sha2, Some("success")),
        job(
            &format!("check C5 {}", "1".repeat(16)),
            99,
            &sha2,
            Some("success"),
        ),
        // C6's name, but another run's job.
        job(&n("check C6 "), 98, &sha2, Some("success")),
        job(&n("check C7 "), 99, &sha2, Some("cancelled")),
        job(
            &n(&format!("repro {f1} before ")),
            99,
            &sha2,
            Some("failure"),
        ),
        job(
            &n(&format!("repro {f1} after ")),
            99,
            &sha2,
            Some("success"),
        ),
    ];
    let (http, log) = fake(TEST_FILE, &sha2, reported.clone());
    let out = sign(&t, http, &sha2, TEST_FILE).unwrap();
    let sent = common::sent(&log);
    assert_eq!(
        sent.iter().map(line).collect::<Vec<_>>(),
        vec![
            format!("GET {API}/actions/runs/99"),
            format!("GET {API}/actions/runs/99/jobs?filter=latest&per_page=100&page=1"),
        ]
    );
    for r in &sent {
        assert_eq!(
            r.header("Authorization"),
            Some(format!("Bearer {TOKEN}").as_str())
        );
        assert_eq!(r.body, None);
    }
    for said in [
        "check C1: pass".to_string(),
        "check C3: fail".to_string(),
        format!(
            "check C4: unable: run 99 has 2 jobs named `{}`",
            n("check C4 ")
        ),
        format!(
            "check C5: unable: run 99 has no job named `{}`",
            n("check C5 ")
        ),
        format!(
            "check C6: unable: the job named `{}` isn't this run's",
            n("check C6 ")
        ),
        format!(
            "check C7: unable: job `{}` concluded cancelled",
            n("check C7 ")
        ),
        format!("repro {f1}: pass"),
    ] {
        assert!(out.contains(&said), "{said} in {out}");
    }
    assert_eq!(
        out.matches("signing evidence for `github` as ci").count(),
        7,
        "{out}"
    );

    // What the ledger holds now: one event per check, each the kind its obligation takes.
    let s = status(&t, &p2);
    assert_eq!(ci_results(&s, "C1"), ["pass"]);
    assert_eq!(ci_results(&s, "C3"), ["fail"]);
    for c in ["C4", "C5", "C6", "C7"] {
        assert_eq!(ci_results(&s, c), ["unable"], "{c}");
    }
    assert!(ci_results(&s, "C2").is_empty());
    assert_eq!(ci_results(&s, &f1), ["pass"]);
    let state = |name: &str| {
        s["obligations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == name)
            .unwrap()["state"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(state("C1"), "met");
    assert_eq!(state(&f1), "met");
    assert_eq!(state("C5"), "unmet");
    let repro = s["obligations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == f1.as_str())
        .unwrap();
    assert_eq!(repro["evidence"][0]["kind"], "repro");

    // Run again: what CI already showed isn't signed twice, and a met finding has nothing to run;
    // what said nothing is tried again.
    let (http, _) = fake(TEST_FILE, &sha2, reported);
    let out = sign(&t, http, &sha2, TEST_FILE).unwrap();
    assert!(
        out.contains("check C1: CI already gave evidence on it"),
        "{out}"
    );
    assert!(!out.contains(&format!("repro {f1}")), "{out}");
    assert_eq!(plan(&t, &sha2).len(), 6);
    assert_eq!(
        out.matches("signing evidence for `github` as ci").count(),
        4,
        "{out}"
    );
}

#[test]
fn a_reproduction_that_never_reproduced_shows_nothing() {
    let t = team();
    let (a, b) = (&t.a, &t.b);
    workflows(&t, &[]);
    intent(&t, "src/*");
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    let (p1, _) = agent_proposes(&t, "agent-work", &[("src/login.txt", "fixed\n")], false);
    let reviewer = Who::new(t.root.path(), "reviewer");
    let reviewer_key = reviewer.new_key(t.root.path());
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
    let out = reviewer.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p1,
            "--severity",
            "critical",
            "--verdict",
            "confirmed",
            "--summary",
            "the banner is wrong",
            "--repro",
            "git show HEAD:README.md",
        ],
    );
    let at = out.find("finding F").unwrap();
    let f1 = out[at + 8..].split_whitespace().next().unwrap().to_string();
    t.dev_a.ok(a, &["sync"]);
    let (p2, sha2) = agent_proposes(&t, "agent-work", &[("src/other.txt", "x\n")], true);
    let jobs = plan(&t, &sha2);
    let name = |prefix: &str| named(&jobs, prefix)["job"].as_str().unwrap().to_string();
    // Where it was found, the reproduction passed: it never showed the problem.
    let (http, _) = fake(
        TEST_FILE,
        &sha2,
        vec![
            job(
                &name(&format!("repro {f1} before ")),
                99,
                &sha2,
                Some("success"),
            ),
            job(
                &name(&format!("repro {f1} after ")),
                99,
                &sha2,
                Some("success"),
            ),
        ],
    );
    let out = sign(&t, http, &sha2, TEST_FILE).unwrap();
    assert!(
        out.contains(&format!("repro {f1}: unable: the reproduction passes on")),
        "{out}"
    );
    assert!(
        out.contains("it shows nothing; a member answers it"),
        "{out}"
    );
    let s = status(&t, &p2);
    assert_eq!(ci_results(&s, &f1), ["unable"]);
}

#[test]
fn a_run_of_another_workflow_or_head_signs_nothing() {
    let t = team();
    let a = &t.a;
    workflows(&t, &[]);
    intent(&t, "src/*");
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    let (p, sha) = agent_proposes(&t, "agent-work", &[("src/login.txt", "fixed\n")], false);
    let jobs = plan(&t, &sha);
    let all: Vec<Value> = jobs
        .iter()
        .map(|j| job(j["job"].as_str().unwrap(), 99, &sha, Some("success")))
        .collect();
    // The API says run 99 is another workflow's, though the payload said otherwise.
    let (http, log) = fake(".github/workflows/x.yml", &sha, all.clone());
    let err = sign(&t, http, &sha, TEST_FILE).unwrap_err();
    assert!(
        err.contains("it isn't the test workflow, and nothing was signed"),
        "{err}"
    );
    assert_eq!(common::sent(&log).len(), 1, "the jobs weren't read");
    // The payload says so.
    let (http, log) = fake(TEST_FILE, &sha, all.clone());
    let err = sign(&t, http, &sha, ".github/workflows/x.yml").unwrap_err();
    assert!(err.contains("nothing was signed"), "{err}");
    assert!(common::sent(&log).is_empty());
    // The run is for another commit.
    let main = common::git(a, &["rev-parse", "main"]);
    let (http, _) = fake(TEST_FILE, &main, all);
    let err = sign(&t, http, &sha, TEST_FILE).unwrap_err();
    assert!(err.contains("nothing was signed"), "{err}");
    let s = status(&t, &p);
    assert!(ci_results(&s, "C1").is_empty());
}

#[test]
fn a_changed_test_workflow_or_one_without_check_jobs_signs_unable() {
    let t = team();
    let a = &t.a;
    // The default branch's test workflow has no check jobs.
    workflows(&t, &["--no-checks"]);
    let test = std::fs::read_to_string(a.join(TEST_FILE)).unwrap();
    assert!(!test.contains("  check:\n"), "{test}");
    intent(&t, "*");
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    let (_, sha) = agent_proposes(&t, "agent-work", &[("src/login.txt", "fixed\n")], false);
    let jobs = plan(&t, &sha);
    let c1 = named(&jobs, "check C1 ")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let (http, log) = fake(TEST_FILE, &sha, vec![job(&c1, 99, &sha, Some("success"))]);
    let out = sign(&t, http, &sha, TEST_FILE).unwrap();
    assert!(
        out.contains("check C1: unable: .github/workflows/ratchet-test.yml on main has no `run: ratchet github checks"),
        "{out}"
    );
    assert!(
        out.contains("regenerate it with `ratchet github init-workflow --force`"),
        "{out}"
    );
    assert_eq!(common::sent(&log).len(), 1, "the jobs weren't read");

    // Regenerated on main; then a pull request that edits the test workflow, as to add a job of
    // its own named like C1's: every check is `unable`, and no job is read.
    common::git(a, &["checkout", "--quiet", "main"]);
    t.dev_a.ok(a, &["github", "init-workflow", "--force"]);
    common::git(a, &["commit", "--quiet", "-am", "check jobs"]);
    common::git(a, &["push", "--quiet", "origin", "main"]);
    t.dev_a.ok(a, &["observe", "--push", "origin"]);
    common::git(a, &["checkout", "--quiet", "-B", "agent-sneaky", "main"]);
    let yml = std::fs::read_to_string(a.join(TEST_FILE)).unwrap();
    let sneaky = format!(
        "{yml}\n  impostor:\n    name: {c1}\n    runs-on: ubuntu-latest\n    steps:\n      - run: \"true\"\n"
    );
    let (_, sha) = agent_proposes(
        &t,
        "agent-sneaky",
        &[("src/login.txt", "fixed\n"), (TEST_FILE, sneaky.as_str())],
        false,
    );
    let jobs = plan(&t, &sha);
    let c1 = named(&jobs, "check C1 ")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let (http, log) = fake(TEST_FILE, &sha, vec![job(&c1, 99, &sha, Some("success"))]);
    let out = sign(&t, http, &sha, TEST_FILE).unwrap();
    assert!(
        out.contains("guard: the pull request changes .github/workflows/ratchet-test.yml"),
        "{out}"
    );
    assert_eq!(
        out.matches(": unable: the pull request changes").count(),
        6,
        "{out}"
    );
    assert!(!out.contains(": pass"), "{out}");
    assert_eq!(common::sent(&log).len(), 1, "the jobs weren't read");
}
