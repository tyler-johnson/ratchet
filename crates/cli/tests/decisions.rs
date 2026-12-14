//! Questions that name what they decide, and answers checked where they reach (`docs/ready.md` §2 and
//! §3), end to end and offline: a finding names every site it is about; the author's decision carries a
//! rule and the names it reaches; the next round is due with cause `decision`, sized `rule` over the
//! delta and every name the rule takes, until a round says it checked it; and a later finding can say
//! which decided rule it breaks.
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

fn team(review: &str) -> Team {
    let review = review.to_string();
    Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\n",
        )
        .replace("\n[review]\n", &format!("\n[review]\n{review}\n"))
    })
}

fn json_line(out: &str) -> Value {
    serde_json::from_str(
        out.lines()
            .find(|l| l.starts_with('[') || l.starts_with('{'))
            .unwrap(),
    )
    .unwrap()
}

fn item(t: &Team, short: &str) -> Option<Value> {
    let out = t.dev_a.ok(&t.a, &["status", short, "--json"]);
    let full = serde_json::from_str::<Value>(&out).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let q = t.dev_a.ok(&t.a, &["review", "queue", "--json"]);
    json_line(&q)
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["proposal"].as_str() == Some(full.as_str()))
        .cloned()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn finding_name(out: &str) -> String {
    let at = out.find("finding F").unwrap();
    out[at + 8..].split_whitespace().next().unwrap().to_string()
}

fn waits(i: &Option<Value>) -> Vec<String> {
    i.as_ref().map(|i| strings(&i["waits"])).unwrap_or_default()
}

/// A proposal of dev/a's touching `src/a.txt`, with `src/lib.txt` and `README.md` in the tree, a
/// question on it naming three sites, and a full round putting it to the author.
fn asked(t: &Team) -> (String, String) {
    let (p, _) = t.propose_branch("work", "src/a.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    let out = t.dev_b.ok(
        &t.b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p,
            "--severity",
            "medium",
            "--category",
            "question",
            "--summary",
            "do expired tokens still sign a user in?",
            "--path",
            "src/a.txt",
            "--lines",
            "1",
            "--site",
            "src/lib.txt:1",
            "--site=README.md",
            "--site",
            "src/a.txt:1",
        ],
    );
    let f = finding_name(&out);
    t.dev_b.ok(
        &t.b,
        &[
            "--push", "origin", "review", "done", &p, "--scope", "full", "--asks", &f,
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    (p, f)
}

#[test]
fn a_question_names_its_sites_and_a_decided_rule_is_checked_where_it_reaches() {
    let t = team("");
    let (p, f) = asked(&t);

    // Its sites: its own path first, each once, in the order given.
    let list = json_line(&t.dev_a.ok(&t.a, &["finding", "list", &p, "--json"]));
    let sites = &list[0]["sites"];
    assert_eq!(sites.as_array().unwrap().len(), 3, "{sites}");
    assert_eq!(sites[0]["path"], "src/a.txt");
    assert_eq!(sites[0]["lines"], "1");
    assert_eq!(sites[1]["path"], "src/lib.txt");
    assert_eq!(sites[2]["path"], "README.md");
    assert!(sites[2].get("lines").is_none(), "{sites}");
    assert!(!waits(&item(&t, &p)).contains(&"review".to_string()));

    // A rule's reach needs the rule.
    let err = t.dev_a.fails(
        &t.a,
        &[
            "finding",
            "decide",
            &f,
            "wontfix",
            "--reason",
            "x",
            "--applies-to",
            "src/*",
        ],
    );
    assert!(err.contains("--applies-to needs --rule"), "{err}");
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "finding",
            "decide",
            &f,
            "fix",
            "--rule",
            "expired tokens never sign anyone in",
            "--applies-to",
            "src/*",
        ],
    );

    // The next round is due for it: cause `decision`, sized `rule`, over every name `src/*` takes.
    let i = item(&t, &p).unwrap();
    assert!(
        waits(&Some(i.clone())).contains(&"review".to_string()),
        "{i}"
    );
    assert_eq!(i["size"], "rule", "{i}");
    assert!(
        strings(&i["cause"]).contains(&"decision".to_string()),
        "{i}"
    );
    assert_eq!(i["decisions"][0]["finding"], f.as_str(), "{i}");
    assert_eq!(
        i["decisions"][0]["rule"],
        "expired tokens never sign anyone in"
    );
    let names = strings(&i["rule_names"]);
    assert!(
        names.contains(&"src/a.txt".to_string()) && names.contains(&"src/lib.txt".to_string()),
        "{i}"
    );
    assert!(!names.contains(&"README.md".to_string()), "{i}");
    assert_eq!(i["delta"], names.len(), "{i}");
    let findings = t.dev_a.ok(&t.a, &["finding", "list", &p]);
    assert!(findings.contains(&f), "{findings}");

    // A round that checked it: nothing more is due. A finding against it says so.
    t.dev_b.ok(&t.b, &["sync"]);
    let out = t.dev_b.ok(
        &t.b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p,
            "--severity",
            "medium",
            "--summary",
            "src/lib.txt still accepts an expired token",
            "--path",
            "src/lib.txt",
            "--lines",
            "1",
            "--decision",
            &f,
        ],
    );
    let broken = finding_name(&out);
    t.dev_b.ok(
        &t.b,
        &[
            "--push",
            "origin",
            "review",
            "done",
            &p,
            "--scope",
            "rule",
            "--cause",
            "decision",
            "--decisions",
            &f,
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let i = item(&t, &p);
    assert!(!waits(&i).contains(&"review".to_string()), "{i:?}");
    let list = json_line(&t.dev_a.ok(&t.a, &["finding", "list", &p, "--json"]));
    assert!(
        list.as_array()
            .unwrap()
            .iter()
            .any(|x| x["name"] == broken.as_str()),
        "{list}"
    );
}

#[test]
fn decision_scope_sizes_or_only_lists() {
    // `full`: the round for a decided rule is a full one.
    let t = team("decision_scope = \"full\"");
    let (p, f) = asked(&t);
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "finding",
            "decide",
            &f,
            "defer",
            "--reason",
            "later",
            "--rule",
            "expired tokens never sign anyone in",
            "--applies-to",
            "src/*",
        ],
    );
    let i = item(&t, &p).unwrap();
    assert_eq!(i["size"], "full", "{i}");
    assert!(waits(&Some(i)).contains(&"review".to_string()));

    // `delta`: listed, and no round is due for it.
    let t = team("decision_scope = \"delta\"");
    let (p, f) = asked(&t);
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "finding",
            "decide",
            &f,
            "fix",
            "--rule",
            "expired tokens never sign anyone in",
            "--applies-to",
            "src/*",
        ],
    );
    let i = item(&t, &p);
    assert!(!waits(&i).contains(&"review".to_string()), "{i:?}");

    // A rule with no reach makes no round.
    let t = team("");
    let (p, f) = asked(&t);
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "finding",
            "decide",
            &f,
            "fix",
            "--rule",
            "expired tokens never sign anyone in",
        ],
    );
    let i = item(&t, &p);
    assert!(!waits(&i).contains(&"review".to_string()), "{i:?}");

    // A bad setting says so.
    let t = team("decision_scope = \"everywhere\"");
    let (p, f) = asked(&t);
    t.dev_a.ok(
        &t.a,
        &[
            "--push",
            "origin",
            "finding",
            "decide",
            &f,
            "fix",
            "--rule",
            "r",
            "--applies-to",
            "src/*",
        ],
    );
    let err = t.dev_a.fails(&t.a, &["review", "queue"]);
    assert!(err.contains("decision_scope"), "{err}");
    assert!(item_exists(&t, &p));
}

fn item_exists(t: &Team, short: &str) -> bool {
    t.dev_a.ok(&t.a, &["status", short]).contains(short)
}
