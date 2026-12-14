//! Signal sources, with the Python example `examples/feedback-source/ratchet_feedback.py` against a fake
//! feedback API on localhost: pulls that make no duplicates, a draft the schema refuses, a signal from a
//! seat no source names that readers ignore, a push checked by its HMAC, and `signal-added` hooks in order.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{binary, items, serve_http, sourced, with_source};
use serde_json::json;

macro_rules! need_python {
    ($e:expr) => {
        match $e {
            Some(t) => t,
            None => {
                eprintln!("no Python 3 here: the source tests need it");
                return;
            }
        }
    };
}

#[test]
fn pulling_twice_makes_no_duplicates_and_keeps_customer_text_out() {
    let (api, got) = serve_http(|g| match g.method.as_str() {
        "GET" => (200, items().to_string()),
        _ => (200, "{}".into()),
    });
    let t = need_python!(sourced(&api, ""));
    let a = with_source(&t, &t.dev_a);
    let out = a.ok(&t.a, &["feedback", "pull"]);
    assert!(
        out.contains("2 new signal(s)")
            && out.contains("signing signal for `feedback` as src/feedback"),
        "{out}"
    );
    let again = a.ok(&t.a, &["feedback", "pull"]);
    assert!(
        again.contains("0 new signal(s), 2 already in the ledger"),
        "{again}"
    );
    // The plugin kept its cursor, and asked from it.
    let asked: Vec<String> = got.lock().unwrap().iter().map(|g| g.path.clone()).collect();
    assert_eq!(
        asked,
        ["/feedback?since=", "/feedback?since=2026-11-29T11:00:00Z"]
    );
    let list = t.dev_a.ok(&t.a, &["signal", "list"]);
    assert_eq!(list.lines().count(), 2, "{list}");
    assert!(
        list.contains("crash feedback, app 2.3") && list.contains("high"),
        "{list}"
    );
    // Only an id, a digest and the plugin's own summary: never the customer's words.
    let all = t.dev_a.ok(&t.a, &["log", "--all"]);
    assert_eq!(all.matches(" signal ").count(), 2, "{all}");
    let show = t.dev_a.ok(
        &t.a,
        &["signal", "show", list.split_whitespace().next().unwrap()],
    );
    assert!(
        show.contains("sha256:")
            && show.contains("fb-")
            && !show.contains("Pat")
            && !show.contains("Dark mode"),
        "{show}"
    );
}

#[test]
fn a_draft_the_schema_refuses_signs_nothing() {
    let (api, _) = serve_http(|_| {
        (200, json!([{ "id": "fb-9", "category": "crash", "severity": "urgent", "text": "x", "created": "t" }]).to_string())
    });
    let t = need_python!(sourced(&api, ""));
    let a = with_source(&t, &t.dev_a);
    let err = a.fails(&t.a, &["feedback", "pull"]);
    assert!(
        err.contains("refused `feedback`'s draft of `signal`: body.severity is \"urgent\""),
        "{err}"
    );
    assert!(!t.dev_a.ok(&t.a, &["log", "--all"]).contains(" signal "));
    // Without its key the source signs nothing either.
    let err = t.dev_a.fails(&t.a, &["feedback", "pull"]);
    assert!(
        err.contains("RATCHET_SOURCE_FEEDBACK_KEY, which isn't set"),
        "{err}"
    );
}

#[test]
fn a_signal_from_a_seat_no_source_names_is_ignored_by_readers() {
    let (api, _) = serve_http(|_| (200, items().to_string()));
    let t = need_python!(sourced(&api, ""));
    // The same plugin, in a clone whose ratchet.toml names no source: a member's key signs it.
    let toml = t.a.join("ratchet.toml");
    let kept = std::fs::read_to_string(&toml).unwrap();
    let cut = kept.find("\n[source.feedback]").unwrap();
    std::fs::write(
        &toml,
        format!("{}\n[feedback]\napi = \"{api}\"\n", &kept[..cut]),
    )
    .unwrap();
    let out = t.dev_a.ok(&t.a, &["feedback", "pull"]);
    assert!(
        out.contains("signing signal for `feedback` as dev/a"),
        "{out}"
    );
    std::fs::write(&toml, kept).unwrap();
    // The kernel admitted them: unknown kinds are kept, at no level. Readers trust only the source's seat.
    assert_eq!(
        t.dev_a
            .ok(&t.a, &["log", "--all"])
            .matches(" signal ")
            .count(),
        2
    );
    let list = t.dev_a.ok(&t.a, &["signal", "list"]);
    assert!(
        list.contains("no signals from a configured source"),
        "{list}"
    );
    let all = t.dev_a.ok(&t.a, &["signal", "list", "--all"]);
    assert!(
        all.contains("(untrusted: signed by dev/a, no source of it)"),
        "{all}"
    );
}

#[test]
fn a_push_is_signed_only_with_a_good_hmac_and_signal_hooks_fire_in_order() {
    let (api, _) = serve_http(|_| (200, "[]".into()));
    let fake = binary("ratchet-fake").to_string_lossy().replace('\\', "/");
    let more =
        format!("alpha = ['{fake}', '--name', 'alpha']\nbeta = ['{fake}', '--name', 'beta']\n");
    let t = need_python!(sourced(&api, &more));
    let log = t.root.path().join("hooks.log");
    let server = with_source(&t, &t.dev_a)
        .with("RATCHET_INTAKE_SECRET", "shared-secret")
        .with("FAKE_LOG", &log.to_string_lossy());
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let listen = format!("127.0.0.1:{port}");
    let dir = t.a.clone();
    let args = listen.clone();
    let handle = std::thread::spawn(move || {
        server.run(
            &dir,
            &[
                "intake",
                "serve",
                "--source",
                "feedback",
                "--listen",
                &args,
                "--secret-env",
                "RATCHET_INTAKE_SECRET",
                "--max",
                "2",
            ],
        )
    });
    for _ in 0..200 {
        if std::net::TcpStream::connect(&listen).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let body =
        json!({ "id": "fb-7", "category": "crash", "app_version": "2.4", "severity": "critical",
                       "text": "private words", "created": "2026-11-29T12:00:00Z" })
        .to_string();
    let url = format!("http://{listen}/intake/feedback");
    let (status, answer) = common::post(&url, &[("X-Ratchet-Signature", "sha256=00")], &body);
    assert_eq!(status, 401, "{answer}");
    let mac = client::hex::encode(&client::hmac::sha256(b"shared-secret", body.as_bytes()));
    let (status, answer) = common::post(
        &url,
        &[("X-Ratchet-Signature", &format!("sha256={mac}"))],
        &body,
    );
    assert_eq!(status, 202, "{answer}");
    let out = handle.join().unwrap().unwrap();
    assert!(out.contains("intake for `feedback` listening"), "{out}");
    let list = t.dev_a.ok(&t.a, &["signal", "list"]);
    assert!(
        list.contains("crash feedback, app 2.4") && list.contains("critical"),
        "{list}"
    );
    // One new trusted signal: each hook plugin hears it, in name order.
    let hooks = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = hooks
        .lines()
        .filter(|l| l.starts_with("signal-added"))
        .collect();
    assert_eq!(lines, ["signal-added alpha", "signal-added beta"]);
}
