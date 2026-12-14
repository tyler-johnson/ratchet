//! The plugin protocol through a real process: `examples/ratchet-fake.rs`, built with the tests. The
//! describe handshake and its version check, a missing plugin and a slow one, declared commands, drafts
//! the schema or the constitution refuses, keys kept from plugins, and the order hooks fire in.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, binary};
use std::path::Path;

/// A team with fake plugins named in `[plugins]`, each `(name, extra arguments)`.
fn team(fakes: &[(&str, &str)]) -> Team {
    let exe = binary("ratchet-fake").to_string_lossy().replace('\\', "/");
    let lines: String = fakes
        .iter()
        .map(|(n, more)| format!("{n} = ['{exe}', '--name', '{n}'{more}]\n"))
        .collect();
    Team::new(move |s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            &format!("[plugins]\ngit = \"\"\n{lines}"),
        )
    })
}

fn logged(who: &Who) -> Vec<String> {
    let path = &who.env["FAKE_LOG"];
    let text = std::fs::read_to_string(path).unwrap_or_default();
    std::fs::write(path, "").unwrap();
    text.lines().map(str::to_string).collect()
}

fn logging(who: &Who, root: &Path) -> Who {
    who.with("FAKE_LOG", &root.join("hooks.log").to_string_lossy())
}

#[test]
fn describe_and_its_version_are_checked() {
    let t = team(&[
        ("alpha", ""),
        ("gamma", ", '--mode', 'v2'"),
        ("delta", ", '--mode', 'wrong-kind'"),
    ]);
    let out = t.dev_a.ok(&t.a, &["plugins"]);
    assert!(
        out.contains("alpha") && out.contains("protocol 1") && out.contains("9.9.9"),
        "{out}"
    );
    assert!(
        out.contains("gamma") && out.contains("speaks protocol 2"),
        "{out}"
    );
    assert!(
        out.contains("delta") && out.contains("may not define the kind `signal`"),
        "{out}"
    );
    assert!(out.contains("git") && out.contains("domain"), "{out}");
    let err = t.dev_a.fails(&t.a, &["gamma", "note"]);
    assert!(err.contains("speaks protocol 2"), "{err}");
}

#[test]
fn missing_and_slow_plugins_fail_clearly() {
    let t = Team::new(|s| {
        let exe = binary("ratchet-fake").to_string_lossy().replace('\\', "/");
        s.replace(
            "[plugins]\ngit = \"\"\n",
            &format!("[plugins]\ngit = \"\"\nalpha = ['{exe}', '--name', 'alpha']\nghost = 'no-such-plugin-here'\n"),
        )
    });
    let err = t.dev_a.fails(&t.a, &["nothing-here", "go"]);
    assert!(
        err.contains("no command `nothing-here`, and no plugin `ratchet-nothing-here`"),
        "{err}"
    );
    let slow = t.dev_a.with("RATCHET_PLUGIN_TIMEOUT", "1");
    let err = slow.fails(&t.a, &["alpha", "sleep"]);
    assert!(err.contains("said nothing for 1s"), "{err}");
    // A hook plugin that can't be started is passed over; the core command goes on.
    common::git(&t.a, &["checkout", "--quiet", "-b", "x"]);
    common::write(&t.a.join("x.txt"), "x\n");
    common::git(&t.a, &["add", "."]);
    common::git(&t.a, &["commit", "--quiet", "-m", "x"]);
    let out = slow.ok(&t.a, &["propose"]);
    assert!(
        out.contains("proposed") && out.contains("hook plugin `ghost` is unavailable"),
        "{out}"
    );
}

#[test]
fn drafts_are_checked_against_the_schema_and_the_constitution() {
    let t = team(&[("alpha", "")]);
    // A declared command, by its name.
    let out = t.dev_a.ok(&t.a, &["alpha-cmd", "note"]);
    assert!(
        out.contains("signing x-test.alpha-note for `alpha` as dev/a: {\"text\":\"fine\"}"),
        "{out}"
    );
    let all = t.dev_a.ok(&t.a, &["log", "--all"]);
    assert!(all.contains("x-test.alpha-note"), "{all}");
    let err = t.dev_a.fails(&t.a, &["alpha", "too-long"]);
    assert!(
        err.contains("refused `alpha`'s draft of `x-test.alpha-note`")
            && err.contains("at most 20"),
        "{err}"
    );
    let err = t.dev_a.fails(&t.a, &["alpha", "extra"]);
    assert!(err.contains("body.secret isn't in the schema"), "{err}");
    let err = t.dev_a.fails(&t.a, &["alpha", "undeclared"]);
    assert!(err.contains("doesn't declare that it emits it"), "{err}");
    // The kind asks its signer to hold `refine`: CI doesn't, a member does.
    let err =
        t.ci.fails(&t.c, &["--key-env", "RATCHET_CI_KEY", "alpha", "gated"]);
    assert!(
        err.contains("`ci` doesn't hold `refine` on `main`"),
        "{err}"
    );
    let out = t.dev_a.ok(&t.a, &["alpha", "gated"]);
    assert!(out.contains("signing x-test.alpha-gated"), "{out}");
    // Refused drafts left nothing behind.
    let after = t.dev_a.ok(&t.a, &["log", "--all"]);
    assert_eq!(after.matches("x-test.alpha-note").count(), 1, "{after}");
}

#[test]
fn a_key_given_to_the_core_never_reaches_a_plugin() {
    let t = team(&[("alpha", "")]);
    let out =
        t.ci.ok(&t.c, &["--key-env", "RATCHET_CI_KEY", "alpha", "env"]);
    assert!(
        out.contains("keys in my environment") && !out.contains("RATCHET_CI_KEY"),
        "{out}"
    );
    let out = t.ci.ok(&t.c, &["alpha", "ask"]);
    assert!(
        out.contains("ledger seats") && out.contains("dev/a"),
        "{out}"
    );
}

#[test]
fn hooks_fire_in_order_after_each_command() {
    let t = team(&[("beta", ""), ("alpha", "")]);
    let r = t.root.path();
    let a = logging(&t.dev_a, r);
    logged(&a);
    common::git(&t.a, &["checkout", "--quiet", "-b", "feat"]);
    common::write(&t.a.join("feat.txt"), "x\n");
    common::git(&t.a, &["add", "."]);
    common::git(&t.a, &["commit", "--quiet", "-m", "feat"]);
    let p = common::id_after(&a.ok(&t.a, &["propose"]), "proposed ");
    // A new proposal changed state: each plugin hears it, in name order.
    assert_eq!(logged(&a), ["status-changed alpha", "status-changed beta"]);
    common::git(&t.a, &["push", "--quiet", "origin", "feat"]);
    a.ok(&t.a, &["sync"]);
    assert_eq!(logged(&a), ["after-sync alpha", "after-sync beta"]);
    t.open_up("feat", &p);
    logged(&a);
    a.ok(&t.a, &["land", &p]);
    assert_eq!(
        logged(&a),
        [
            "after-land alpha",
            "after-land beta",
            "status-changed alpha",
            "status-changed beta"
        ]
    );
}
