//! Findings that keep coming back (decisions O130), end to end and offline: a category found on three
//! lines of work is offered as a check, with its latest finding; one found on a single line, one whose
//! findings were refuted, and findings with no category are not.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::Team;
use serde_json::Value;

fn finding(t: &Team, p: &str, category: &str, verdict: &str, summary: &str) {
    let mut args = vec![
        "--push",
        "origin",
        "finding",
        "add",
        p,
        "--severity",
        "low",
        "--verdict",
        verdict,
        "--no-block",
        "--summary",
        summary,
    ];
    if !category.is_empty() {
        args.extend(["--category", category]);
    }
    t.dev_b.ok(&t.b, &args);
}

#[test]
fn a_category_found_across_lines_of_work_is_offered_as_a_check() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        )
    });
    let none = t.dev_a.ok(&t.a, &["finding", "recurring"]);
    assert!(none.contains("no category recurs"), "{none}");

    let (p1, _) = t.propose_branch("one", "src/one.txt");
    let (p2, _) = t.propose_branch("two", "src/two.txt");
    let (p3, _) = t.propose_branch("three", "src/three.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    finding(
        &t,
        &p1,
        "timers",
        "confirmed",
        "a setTimeout patches over a render race",
    );
    finding(
        &t,
        &p2,
        "timers",
        "unverified",
        "requestAnimationFrame as a quick fix",
    );
    finding(
        &t,
        &p3,
        "timers",
        "confirmed",
        "another timer instead of the root cause",
    );
    // Three on one line of work only, refuted ones, and none with no category.
    for _ in 0..3 {
        finding(&t, &p1, "naming", "confirmed", "a name that says nothing");
    }
    finding(&t, &p1, "flaky", "refuted", "not flaky after all");
    finding(&t, &p2, "flaky", "refuted", "not flaky either");
    finding(&t, &p3, "flaky", "refuted", "still not flaky");
    finding(&t, &p2, "", "confirmed", "no category");
    t.dev_a.ok(&t.a, &["sync"]);

    let out = t.dev_a.ok(&t.a, &["finding", "recurring"]);
    assert!(
        out.contains("timers: 3 finding(s) on 3 lines of work"),
        "{out}"
    );
    assert!(
        out.contains("another timer instead of the root cause"),
        "{out}"
    );
    assert!(out.contains("ratchet charter propose"), "{out}");
    assert!(!out.contains("naming") && !out.contains("flaky"), "{out}");

    let json = t.dev_a.ok(&t.a, &["finding", "recurring", "--json"]);
    let rows: Value = serde_json::from_str(json.lines().last().unwrap()).unwrap();
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 1, "{json}");
    assert_eq!(rows[0]["category"], "timers");
    assert_eq!(rows[0]["findings"], 3);
    assert_eq!(rows[0]["lines"], 3);

    // `[review] recurring_min` raises the bar.
    let path = t.a.join("ratchet.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let text = text.replace("# recurring_min = 3", "recurring_min = 4");
    std::fs::write(&path, text).unwrap();
    let out = t.dev_a.ok(&t.a, &["finding", "recurring"]);
    assert!(out.contains("no category recurs"), "{out}");
}
