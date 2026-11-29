//! The rendered workflows: triggers, no secrets in the job that runs a pull request's code, the
//! environment on every job that reads one, the `workflow_run` wiring and its guards, and no expression
//! inside a script.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use ratchet_github::{slug_of_url, workflow};

/// The lines of every `run:` script: a `run:` line and those indented under it.
fn run_scripts(yml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside: Option<usize> = None;
    for line in yml.lines() {
        let indent = line.len() - line.trim_start().len();
        if let Some(at) = inside {
            if line.trim().is_empty() || indent > at {
                out.push(line.to_string());
                continue;
            }
            inside = None;
        }
        let t = line.trim_start().trim_start_matches("- ");
        if t.starts_with("run:") {
            out.push(line.to_string());
            inside = Some(indent);
        }
    }
    out
}

fn rendered() -> (String, String) {
    let command = vec!["cargo".to_string(), "test".to_string(), "--all".to_string()];
    (
        workflow::render_test("tests", &command),
        workflow::render_main("main", "tests", "origin", "ratchet-ci"),
    )
}

#[test]
fn the_test_workflow_runs_pull_requests_with_nothing_to_steal() {
    let (test, _) = rendered();
    assert!(test.contains("\non:\n  pull_request:\n"));
    for absent in [
        "workflow_run",
        "push:",
        "schedule",
        "secrets.",
        ": write",
        "run: ratchet",
    ] {
        assert!(!test.contains(absent), "{absent}");
    }
    assert!(test.contains("permissions:\n  contents: read"));
    assert!(test.contains("persist-credentials: false"));
    assert!(test.contains("name: ratchet-test\n"));
    assert!(test.contains("        run: cargo test --all\n"));
    assert_eq!(
        workflow::command_line(&["a b".into(), "c".into()]),
        "'a b' c"
    );
}

#[test]
fn the_signing_workflow_runs_from_the_default_branch_on_workflow_run() {
    let (_, main) = rendered();
    assert!(
        main.contains("  workflow_run:\n    workflows: [ratchet-test]\n    types: [completed]\n")
    );
    assert!(
        main.contains("  push:\n    branches: [main]\n")
            && main.contains("  schedule:")
            && main.contains("  workflow_dispatch:")
    );
    assert!(!main.contains("pull_request:\n") && !main.contains("pull_request_target"));
    // The pull request's facts come from the workflow_run payload, into env.
    for wired in [
        "HEAD_SHA: ${{ github.event.workflow_run.head_sha }}",
        "PR: ${{ github.event.workflow_run.pull_requests[0].number }}",
        "CONCLUSION: ${{ github.event.workflow_run.conclusion }}",
        "TITLE: ${{ github.event.workflow_run.display_title }}",
        "github.event_name == 'workflow_run' && github.event.workflow_run.event == 'pull_request' &&",
    ] {
        assert!(main.contains(wired), "{wired}");
    }
    // It checks out only the default branch, and never runs what it fetches.
    let checkouts: Vec<&str> = main.matches("ref: ").collect();
    assert_eq!(checkouts.len(), 1);
    assert!(main.contains("          ref: main\n"));
    assert!(!main.contains("cargo test"));
    // The guard stands before the signature, and the key goes to the core, never to a plugin.
    let sign = main.find("github sign").unwrap();
    assert!(main[sign..].starts_with(
        "github sign --obligation tests\n          --result \"$RESULT\" --sha \"$HEAD_SHA\" --guard-workflow .github/workflows/ratchet-test.yml"
    ));
    assert!(
        main.contains("ratchet --key-env RATCHET_CI_KEY --push \"$RATCHET_REMOTE\" github sign")
    );
    // Every plugin the jobs use is installed, at the same pinned revision.
    assert!(main.contains("cargo install --locked --git \"$RATCHET_GIT\" --rev \"$RATCHET_REV\" cli ratchet-git ratchet-github ratchet-linear"));
}

/// The jobs of a workflow by name, each with its lines: what sits under `jobs:` at two spaces.
fn jobs(yml: &str) -> Vec<(String, String)> {
    let Some(at) = yml.find("\njobs:\n") else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for line in yml[at + 7..].lines() {
        let is_head = line.starts_with("  ")
            && !line.starts_with("   ")
            && !line.trim_start().starts_with('#')
            && line.trim_end().ends_with(':');
        if is_head {
            out.push((line.trim().trim_end_matches(':').to_string(), String::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

#[test]
fn secrets_live_only_in_jobs_of_the_default_branch_environment() {
    let (test, main) = rendered();
    let at = main.find("\njobs:\n").unwrap();
    assert!(!main[..at].contains("secrets."), "no secret outside a job");
    let all = jobs(&main);
    let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["sign", "observe", "refresh"]);
    for (name, body) in &all {
        // Every job here reads a secret, so every one names the environment.
        assert!(body.contains("secrets."), "{name}");
        assert!(
            body.contains("    environment: ratchet-ci\n"),
            "{name} reads a secret outside the environment"
        );
    }
    assert!(main.contains(
        "an environment ratchet-ci with deployment branches \"Selected branches: main\""
    ));
    for (_, body) in jobs(&test) {
        assert!(!body.contains("environment:") && !body.contains("secrets."));
    }
    let other = workflow::render_main("trunk", "tests", "origin", "ci-keys");
    assert_eq!(other.matches("    environment: ci-keys\n").count(), 3);
    assert!(!other.contains("ratchet-ci"));
}

#[test]
fn sign_runs_only_for_the_test_workflow_at_its_path_and_the_pull_requests_head() {
    let (_, main) = rendered();
    let (_, sign) = jobs(&main).into_iter().find(|(n, _)| n == "sign").unwrap();
    let condition = &sign[..sign.find("runs-on").unwrap()];
    for needed in [
        "github.event.workflow_run.path == '.github/workflows/ratchet-test.yml'",
        "github.event.workflow_run.head_sha == github.event.workflow_run.pull_requests[0].head.sha",
        "github.event.workflow_run.event == 'pull_request'",
    ] {
        assert!(condition.contains(needed), "{needed} in {condition}");
    }
    assert!(sign.contains("RUN_PATH: ${{ github.event.workflow_run.path }}"));
    assert!(sign.contains("PR_HEAD: ${{ github.event.workflow_run.pull_requests[0].head.sha }}"));
    assert!(sign.contains("--guard-workflow .github/workflows/ratchet-test.yml --run-path \"$RUN_PATH\" --pr-head \"$PR_HEAD\""));
}

#[test]
fn no_expression_runs_inside_a_script() {
    let (test, main) = rendered();
    for yml in [&test, &main] {
        let scripts = run_scripts(yml);
        assert!(!scripts.is_empty());
        for line in scripts {
            assert!(
                !line.contains("${{"),
                "an expression inside a run script: {line}"
            );
        }
    }
    for field in ["display_title", "head_branch", "head_ref", ".title"] {
        for line in main.lines().chain(test.lines()) {
            if line.contains(field) {
                assert!(line.trim_start().starts_with("TITLE:"), "{line}");
            }
        }
    }
}

#[test]
fn remote_urls_name_their_repository() {
    assert_eq!(
        slug_of_url("https://github.com/team/project.git").as_deref(),
        Some("team/project")
    );
    assert_eq!(
        slug_of_url("git@github.com:team/project").as_deref(),
        Some("team/project")
    );
    assert_eq!(slug_of_url("../remote.git"), None);
}
