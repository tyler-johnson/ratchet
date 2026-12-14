//! The author's ready and answers only a person gives (`docs/ready.md` §4 and §5), end to end and
//! offline: with `[review] person_answers`, an agent working under the author's share can't decide a
//! question put to its person, and the queue gives that ask to the person (`answer`); with
//! `[review] ready = true`, a line whose rounds are done waits on `ready` until its seat says so, by its
//! own key, after what `[review] ready_requires` names is settled; a new proposal drops it unless
//! `[review] ready_on_push` keeps it; and with `[review] ready_obligation`, landing waits on it in the
//! kernel.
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

fn team(review: &str, caps: &str) -> Team {
    let review = review.to_string();
    let caps = caps.to_string();
    Team::new(move |s| {
        let s = s
            .replace(
                "[plugins]\ngit = \"\"\n",
                "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\n",
            )
            .replace("\n[review]\n", &format!("\n[review]\n{review}\n"));
        if caps.is_empty() {
            s
        } else {
            s.replace(
                "\"refine main\", \"oblige main\",",
                &format!("\"refine main\", \"oblige main\", {caps},"),
            )
        }
    })
}

fn queue(t: &Team) -> Vec<Value> {
    let out = t.dev_a.ok(&t.a, &["review", "queue", "--json"]);
    let line = out.lines().find(|l| l.starts_with('[')).unwrap();
    serde_json::from_str::<Value>(line)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn item(t: &Team, short: &str) -> Value {
    let full = full_id(t, short);
    queue(t)
        .into_iter()
        .find(|i| i["proposal"].as_str() == Some(full.as_str()))
        .unwrap_or_else(|| panic!("no queue item for {short}"))
}

fn full_id(t: &Team, short: &str) -> String {
    let out = t.dev_a.ok(&t.a, &["status", short, "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    v["id"].as_str().unwrap().to_string()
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

#[test]
fn a_question_is_the_persons_and_the_line_waits_on_their_ready() {
    let t = team(
        "person_answers = [\"question\"]\nready = true\nready_requires = [\"asks\", \"blocking\"]",
        "",
    );
    let (a, b) = (&t.a, &t.b);
    let (agent, agent_key) = t.extra["agent"].clone();

    // An intent, and the agent's proposal under it.
    t.dev_a.ok(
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
        ],
    );
    common::git(a, &["checkout", "--quiet", "-b", "agent-work"]);
    common::write(&a.join("src/login.txt"), "fixed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "fix the login crash"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    let p1 = common::id_after(&out, "proposed ");
    common::git(a, &["push", "--quiet", "origin", "agent-work"]);

    // dev/b reviews it: a question only the person answers, and a note the agent may decide.
    t.dev_b.ok(b, &["sync"]);
    let out = t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p1,
            "--severity",
            "medium",
            "--category",
            "question",
            "--summary",
            "should an expired token still sign a user in here?",
        ],
    );
    let fq = finding_name(&out);
    let out = t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p1,
            "--severity",
            "low",
            "--category",
            "worth-a-look",
            "--summary",
            "a name could be clearer",
        ],
    );
    let fw = finding_name(&out);
    t.dev_b.ok(
        b,
        &[
            "--push",
            "origin",
            "review",
            "done",
            &p1,
            "--scope",
            "full",
            "--asks",
            &format!("{fq},{fw}"),
        ],
    );

    // The question is the person's; the note is the agent's; the line waits on its ready.
    t.dev_a.ok(a, &["sync"]);
    let i = item(&t, &p1);
    let waits = strings(&i["waits"]);
    assert!(waits.contains(&"answer".to_string()), "{i}");
    assert_eq!(strings(&i["answer"]), std::slice::from_ref(&fq), "{i}");
    assert!(
        strings(&i["respond"]).contains(&format!("ask:{fw}"))
            && !strings(&i["respond"]).contains(&format!("ask:{fq}")),
        "{i}"
    );
    assert!(waits.contains(&"ready".to_string()), "{i}");
    assert_eq!(i["ready"], false, "{i}");
    let open = strings(&i["ready_open"]);
    assert!(
        open.contains(&format!("asks:{fq}")) && open.contains(&format!("asks:{fw}")),
        "{i}"
    );
    let text = t.dev_a.ok(a, &["review", "queue"]);
    assert!(text.contains(&format!("answer ({fq})")), "{text}");

    // The agent can't decide the person's question, and can decide its own.
    let err = agent.fails(
        a,
        &[
            "finding",
            "decide",
            &fq,
            "wontfix",
            "--reason",
            "not needed",
        ],
    );
    assert!(err.contains("person_answers"), "{err}");
    agent.ok(a, &["--push", "origin", "finding", "decide", &fw, "fix"]);

    // Ready waits on the question; only the line's seat says it, never its agent or another member.
    let err = t.dev_a.fails(a, &["ready", &p1]);
    assert!(
        err.contains(&format!("asks:{fq}")) && !err.contains(&format!("asks:{fw}")),
        "{err}"
    );
    let err = agent.fails(a, &["ready", &p1]);
    assert!(err.contains("a share can't say"), "{err}");
    t.dev_b.ok(b, &["sync"]);
    let err = t.dev_b.fails(b, &["ready", &p1]);
    assert!(err.contains("only they say it's ready"), "{err}");

    // The person answers, then says ready.
    t.dev_a.ok(
        a,
        &[
            "--push",
            "origin",
            "finding",
            "decide",
            &fq,
            "wontfix",
            "--reason",
            "they never count; out of scope here",
        ],
    );
    let i = item(&t, &p1);
    assert!(!strings(&i["waits"]).contains(&"answer".to_string()), "{i}");
    let out = t.dev_a.ok(
        a,
        &["--push", "origin", "ready", &p1, "--note", "both answered"],
    );
    assert!(out.contains(": ready"), "{out}");
    let i = item(&t, &p1);
    assert!(!strings(&i["waits"]).contains(&"ready".to_string()), "{i}");
    assert_eq!(i["ready"], true, "{i}");
    let again = t.dev_a.ok(a, &["ready", &p1]);
    assert!(again.contains("ready already"), "{again}");
    let findings: Value = {
        let out = t.dev_a.ok(a, &["finding", "list", &p1, "--json"]);
        serde_json::from_str(out.lines().find(|l| l.starts_with('[')).unwrap()).unwrap()
    };
    assert_eq!(findings.as_array().unwrap().len(), 2);

    // The agent revises: by default the new proposal needs its own ready, once its round is done.
    common::write(&a.join("src/fix.txt"), "renamed\n");
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", "a clearer name"]);
    let out = agent.ok(a, &["--push", "origin", "propose"]);
    let p2 = common::id_after(&out, "proposed ");
    common::git(a, &["push", "--quiet", "--force", "origin", "agent-work"]);
    t.dev_a.ok(a, &["sync"]);
    let i = item(&t, &p2);
    assert_eq!(i["ready"], false, "{i}");
    assert!(!strings(&i["waits"]).contains(&"ready".to_string()), "{i}");
    let err = t.dev_a.fails(a, &["ready", &p1]);
    assert!(err.contains("isn't its line's latest proposal"), "{err}");
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(
        b,
        &[
            "--push", "origin", "review", "done", &p2, "--scope", "scoped",
        ],
    );
    t.dev_a.ok(a, &["sync"]);
    let i = item(&t, &p2);
    assert!(strings(&i["waits"]).contains(&"ready".to_string()), "{i}");
    let list = t.dev_a.ok(a, &["ready", "--list"]);
    assert!(list.contains("waits on your ready"), "{list}");
    let none = t.dev_b.ok(b, &["ready", "--list"]);
    assert!(none.contains("nothing waits on your ready"), "{none}");

    // Undone, it waits again.
    t.dev_a.ok(a, &["--push", "origin", "ready", &p2]);
    let out = t.dev_a.ok(a, &["--push", "origin", "ready", &p2, "--undo"]);
    assert!(out.contains("no longer ready"), "{out}");
    let i = item(&t, &p2);
    assert!(strings(&i["waits"]).contains(&"ready".to_string()), "{i}");
    let out = t.dev_a.ok(a, &["ready", &p2, "--undo"]);
    assert!(out.contains("nothing to take back"), "{out}");
}

#[test]
fn ready_is_off_by_default_and_its_settings_are_checked() {
    let t = team("", "");
    let (p, _) = t.propose_branch("work", "src/a.txt");
    let err = t.dev_a.fails(&t.a, &["ready", &p]);
    assert!(err.contains("[review] ready is off"), "{err}");
    let i = item(&t, &p);
    assert!(i.get("ready").is_none(), "{i}");

    let t = team("ready = true\nready_on_push = \"sometimes\"", "");
    let (p, _) = t.propose_branch("work", "src/a.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(
        &t.b,
        &["--push", "origin", "review", "done", &p, "--scope", "full"],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let err = t.dev_a.fails(&t.a, &["ready", &p]);
    assert!(err.contains("ready_on_push"), "{err}");
}

#[test]
fn keep_holds_a_ready_over_later_proposals() {
    let t = team("ready = true\nready_on_push = \"keep\"", "");
    let (p1, _) = t.propose_branch("work", "src/a.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(
        &t.b,
        &["--push", "origin", "review", "done", &p1, "--scope", "full"],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    t.dev_a.ok(&t.a, &["--push", "origin", "ready", &p1]);
    // A second commit on the same branch: the same line of work.
    common::write(&t.a.join("src/b.txt"), "more\n");
    common::git(&t.a, &["add", "."]);
    common::git(&t.a, &["commit", "--quiet", "-m", "more"]);
    let out = t.dev_a.ok(&t.a, &["propose"]);
    let p2 = common::id_after(&out, "proposed ");
    let i = item(&t, &p2);
    assert_eq!(i["revisions"], 2, "{i}");
    assert_eq!(i["ready"], true, "{i}");
}

#[test]
fn ready_as_an_obligation_closes_landing_until_the_author_says_it() {
    let t = team(
        "ready = true\nready_obligation = true",
        "\"evidence/ready main\"",
    );
    let (p, _) = t.propose_branch("work", "src/a.txt");
    let status = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(status.contains("obligation ready: unmet"), "{status}");
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(
        &t.b,
        &["--push", "origin", "review", "done", &p, "--scope", "full"],
    );
    // Another member's `ready` evidence doesn't meet it: `by` is the line's seat alone.
    t.dev_b.ok(
        &t.b,
        &[
            "--push",
            "origin",
            "evidence",
            "record",
            "--obligation",
            "ready",
            "--result",
            "pass",
            "--proposal",
            &p,
        ],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let status = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(status.contains("obligation ready: unmet"), "{status}");
    let out = t.dev_a.ok(&t.a, &["--push", "origin", "ready", &p]);
    assert!(out.contains(": ready"), "{out}");
    let status = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(status.contains("obligation ready: met"), "{status}");
}

/// A stand-in for the command that opens a session: it writes down its arguments.
const RECORD: &str =
    "import sys\nopen(sys.argv[1], 'a', newline='').write(' '.join(sys.argv[2:]) + '\\n')\n";

#[test]
fn a_seat_is_told_its_line_waits_on_its_ready_and_a_session_can_open_for_it() {
    let Some(py) = common::python() else {
        eprintln!("no Python 3 here: the session's stand-in needs it");
        return;
    };
    let opened = tempfile::tempdir().unwrap();
    let file = opened.path().join("opened.txt");
    let script = opened.path().join("record.py");
    common::write(&script, RECORD);
    // Forward slashes, in literal strings: a Windows path's backslashes are escapes in TOML's others.
    let (file_s, script_s) = (
        file.to_string_lossy().replace('\\', "/"),
        script.to_string_lossy().replace('\\', "/"),
    );
    let t = Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nops = \"\"\n",
        )
        .replace("\n[review]\n", "\n[review]\nready = true\n")
            + &format!(
                "\n[ops.notify]\nopen = [\"ready\"]\nratchet = ['{py}', '{script_s}', '{file_s}']\n"
            )
    });
    let (p, _) = t.propose_branch("work", "src/a.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(
        &t.b,
        &["--push", "origin", "review", "done", &p, "--scope", "full"],
    );
    t.dev_a.ok(&t.a, &["sync"]);
    let out = t.dev_a.ok(&t.a, &["notify", "--dry-run"]);
    assert!(
        out.contains("would send ratchet: ready") && out.contains("waits on your ready"),
        "{out}"
    );
    assert!(!file.exists());
    // Sent once: and the session is opened, once.
    let out = t.dev_a.ok(&t.a, &["notify"]);
    assert!(out.contains("opened a session"), "{out}");
    let full = full_id(&t, &p);
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.trim(), format!("answer --open {full}"));
    t.dev_a.ok(&t.a, &["notify"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    // dev/b isn't told: it isn't dev/b's line.
    let out = t.dev_b.ok(&t.b, &["notify", "--dry-run"]);
    assert!(!out.contains("waits on your ready"), "{out}");
}
