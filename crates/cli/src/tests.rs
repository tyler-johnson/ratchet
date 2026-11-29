//! Unit tests of the pieces the kernel reads: rules and capabilities as the kernel decodes them, the
//! default constitution as a genesis the kernel adopts, manifests of files, and the small parsers.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "tests"
)]

use crate::constitution::{Charter, Toml, template};
use crate::{commands, github, hex, keys, manifest, rules, store};
use kernel::cbor::Value;
use kernel::rule::Seats;
use kernel::{Genesis, Rule};

#[test]
fn rules_read_as_the_kernel_reads_them() {
    let text = "all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]";
    let value = rules::parse(text).unwrap();
    let rule = Rule::read(value).unwrap();
    assert_eq!(rules::display(&rule), text);
    let Rule::All(terms) = &rule else { panic!() };
    let Rule::Count {
        seats: Seats::Range(r),
        at_least,
        apart,
        ..
    } = &terms[1]
    else {
        panic!()
    };
    assert_eq!(
        (r.from(), r.to()),
        (b"dev/".as_slice(), Some(b"dev0".as_slice()))
    );
    assert_eq!(*at_least, 1);
    assert!(apart.author() && !apart.sponsors());
    for text in [
        "any[by(owner, approve), share-of(approve, *, 2/3, author+subjects)]",
        "changes(rule/*, all[count(approve, *, 2), none(veto, subjects, subjects)])",
        "certified(judges/*, 2, met)",
        "count(ratify, lead, 1)",
    ] {
        let rule = Rule::read(rules::parse(text).unwrap()).unwrap();
        assert_eq!(rules::display(&rule), text);
    }
    for bad in [
        "count(approve, *, 0)",
        "all[]",
        "count(waive, *, 1)",
        "share-of(a, *, 3/2)",
        "met met",
        "nope",
    ] {
        assert!(rules::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn patterns_and_capabilities() {
    assert_eq!(rules::pattern("*").unwrap(), (Vec::new(), None));
    assert_eq!(
        rules::pattern("ci").unwrap(),
        (b"ci".to_vec(), Some(b"ci\0".to_vec()))
    );
    assert_eq!(
        rules::pattern("src/*").unwrap(),
        (b"src/".to_vec(), Some(b"src0".to_vec()))
    );
    assert_eq!(
        rules::pattern("a..m").unwrap(),
        (b"a".to_vec(), Some(b"m".to_vec()))
    );
    assert!(rules::pattern("m..a").is_err());
    assert_eq!(rules::after_prefix(&[0x61, 0xff]), Some(vec![0x62]));
    assert_eq!(rules::after_prefix(&[0xff]), None);
    let cap = rules::cap("rule/* main src/*").unwrap();
    let Value::Array(parts) = cap else { panic!() };
    assert_eq!(parts[0], Value::Bytes(b"rule/".to_vec()));
    assert_eq!(parts[2], Value::Bytes(b"main".to_vec()));
    assert_eq!(rules::cap("order *").unwrap(), {
        Value::Array(vec![
            Value::Bytes(b"order".to_vec()),
            Value::Bytes(b"order\0".to_vec()),
            Value::Null,
            Value::Bytes(Vec::new()),
            Value::Null,
        ])
    });
    assert!(rules::cap("just-one-word").is_err());
}

fn filled(keys: &[String]) -> String {
    template(Some(&keys[0]), "00112233445566778899aabbccddeeff")
        .replace("ed25519:REPLACE-with-the-second-member-key", &keys[1])
        .replace("ed25519:REPLACE-with-the-ci-key", &keys[2])
}

fn some_keys() -> Vec<String> {
    (0..3)
        .map(|i| {
            keys::Key::generate(&format!("k{i}"))
                .unwrap()
                .public_text()
                .unwrap()
        })
        .collect()
}

#[test]
fn the_default_constitution_is_a_genesis_the_kernel_adopts() {
    let toml = Toml::parse(&filled(&some_keys())).unwrap();
    let (bytes, questions) = toml.genesis().unwrap();
    let genesis = Genesis::read(&bytes).unwrap();
    assert_eq!(questions.len(), 1);
    let charter = Charter::read(&genesis).unwrap();
    let names: Vec<&str> = charter.seats.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["ci", "dev/a", "dev/b"]);
    assert_eq!(charter.commons, ["main"]);
    let tests = charter.obligation("tests").unwrap();
    assert_eq!(tests.kinds, vec![b"ci".to_vec()]);
    assert!(tests.by.contains(b"ci") && !tests.by.contains(b"dev/a"));
    assert!(charter.rules.contains_key("main") && charter.rules.contains_key("charter"));
    // The same file always gives the same ledger.
    assert_eq!(
        Toml::parse(&filled(&some_keys()))
            .unwrap()
            .genesis()
            .unwrap()
            .0
            .len(),
        bytes.len()
    );
    assert_eq!(toml.genesis().unwrap().0, bytes);
}

#[test]
fn a_constitution_the_kernel_refuses_is_explained() {
    let keys = some_keys();
    // Nobody may order the charter, so it can never change.
    let text = filled(&keys).replace(", \"order charter\"", "");
    let toml = Toml::parse(&text).unwrap();
    let (bytes, _) = toml.genesis().unwrap();
    assert!(Genesis::read(&bytes).is_none());
    let template_keys = template(None, "00112233445566778899aabbccddeeff");
    assert!(
        Toml::parse(&template_keys)
            .unwrap()
            .genesis()
            .unwrap_err()
            .0
            .contains("has no key yet")
    );
    assert!(Toml::parse("[[seat]]\nname = 1\n").is_err());
}

#[test]
fn files_digest_with_their_mode() {
    let plain = manifest::file_digest("100644", b"x");
    assert_ne!(plain, manifest::file_digest("100755", b"x"));
    assert_ne!(plain, manifest::file_digest("100644", b"y"));
    let a: kernel::Manifest = [(b"a".to_vec(), plain)].into_iter().collect();
    let b: kernel::Manifest = [(b"b".to_vec(), plain)].into_iter().collect();
    let change = manifest::diff(&a, &b);
    assert_eq!(
        change,
        vec![
            (b"a".to_vec(), Some(plain), None),
            (b"b".to_vec(), None, Some(plain))
        ]
    );
    assert_eq!(
        a.apply(&change).unwrap().root(kernel::Root::Full),
        b.root(kernel::Root::Full)
    );
}

#[test]
fn small_parsers() {
    let teams = vec!["ENG".to_string(), "Ops".to_string()];
    assert_eq!(
        commands::issue_keys(
            "user/eng-12-fix and OPS-3, not ENG-x or XENG-4 or UTF-8",
            &teams
        ),
        vec!["ENG-12", "OPS-3"]
    );
    assert_eq!(
        github::slug_of_url("https://github.com/team/project.git").as_deref(),
        Some("team/project")
    );
    assert_eq!(
        github::slug_of_url("git@github.com:team/project").as_deref(),
        Some("team/project")
    );
    assert_eq!(github::slug_of_url("../remote.git"), None);
    assert_eq!(hex::decode("0aff"), Some(vec![10, 255]));
    assert_eq!(hex::decode("0g"), None);
    assert!(keys::parse_public("ed25519:00").is_err());
    let key = keys::Key::generate("t").unwrap();
    let back = keys::Key::parse(&key.file_text().unwrap(), "x").unwrap();
    assert_eq!(back.public_text().unwrap(), key.public_text().unwrap());
    assert_eq!(back.name, "t");
}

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
        crate::workflow::render_test("tests", &command),
        crate::workflow::render_main("main", "tests", "origin", "ratchet-ci"),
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
        crate::workflow::command_line(&["a b".into(), "c".into()]),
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
    // The guard stands before the signature.
    let sign = main.find("ratchet evidence record").unwrap();
    assert!(main[sign..].starts_with(
        "ratchet evidence record --obligation tests --result \"$RESULT\" --if-missing\n          --proposal \"$HEAD_SHA\" --guard-workflow .github/workflows/ratchet-test.yml"
    ));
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
    let other = crate::workflow::render_main("trunk", "tests", "origin", "ci-keys");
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
fn union_is_the_same_either_way() {
    let mut a = store::Listing::new();
    a.insert("genesis".into(), "g".into());
    a.insert("events/1".into(), "x".into());
    let mut b = store::Listing::new();
    b.insert("genesis".into(), "g".into());
    b.insert("events/1".into(), "w".into());
    b.insert("events/2".into(), "y".into());
    assert_eq!(store::union(&a, &b).unwrap(), store::union(&b, &a).unwrap());
    b.insert("genesis".into(), "other".into());
    assert!(store::union(&a, &b).is_err());
}
