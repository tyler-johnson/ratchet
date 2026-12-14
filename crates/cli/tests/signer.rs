//! `ratchet signer`: keys held by a process of their own, in a thread of this one on a temp directory's
//! socket. A member's approval signed through it, confirmed by a stand-in for a dialog, and published with
//! compare-and-swap; CI's signer signing evidence and nothing else, through a key file naming it; what it
//! refuses (a kind not allowed, another ledger, bytes it can't decode, a ruling nobody confirmed); its
//! socket's permissions; and a daemon proving itself to peers with a handshake the signer signed.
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

use cli::serve::peer::Session;
use client::constitution::fields;
use client::hex;
use client::keys::KeyHolder;
use client::signer::{Remote, call};
use common::{Team, Who, git, id_after, write};
use kernel::cbor::{self, Value};
use kernel::{Digest, Event};
use serde_json::{Value as Json, json};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(40);
    while Instant::now() < until {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("timed out waiting: {what}");
}

fn signer_status(who: &Who, dir: &Path) -> Json {
    serde_json::from_str(who.ok(dir, &["signer", "status", "--json"]).trim()).unwrap()
}

/// A signer in a thread of this process, up and answering.
fn start_signer(who: &Who, dir: &Path) -> JoinHandle<Result<String, String>> {
    let (w, d) = (who.clone(), dir.to_path_buf());
    let h = std::thread::spawn(move || w.run(&d, &["signer", "serve"]));
    wait("the signer to listen", || {
        h.is_finished() || signer_status(who, dir)["running"] == true
    });
    assert!(!h.is_finished(), "the signer stopped: {:?}", h.join());
    h
}

fn stop_signer(who: &Who, dir: &Path, h: JoinHandle<Result<String, String>>) -> String {
    who.ok(dir, &["signer", "stop"]);
    h.join().unwrap().unwrap()
}

fn socket(who: &Who) -> PathBuf {
    who.config.join("signer").join("socket")
}

/// Moves a member's key file out of `keys/`, where the core reads keys, to `held/<name>.key`, which
/// only the signer's config names.
fn hand_over(who: &Who, name: &str) -> String {
    let from = who.config.join("keys").join("default.key");
    let to = who.config.join("held").join(format!("{name}.key"));
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::rename(&from, &to).unwrap();
    format!("held/{name}.key")
}

/// A stand-in for a dialog: it writes what it was asked, and says yes only while `grant` exists.
fn confirmer(dir: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let script = dir.join("confirm.sh");
    let asked = dir.join("asked.log");
    let grant = dir.join("grant");
    write(
        &script,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$RATCHET_CONFIRM_SUBJECT\" >> '{}'\nprintf '%s\\n' \"$1\" > '{}.text'\ntest -f '{}'\n",
            asked.display(),
            asked.display(),
            grant.display()
        ),
    );
    (script, asked, grant)
}

fn asked(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn ledger_of(who: &Who, dir: &Path) -> String {
    who.ok(dir, &["log"])
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("ledger "))
        .unwrap()
        .trim()
        .to_string()
}

fn ci_passes(t: &Team, who: &Who, branch: &str, extra: &[&str]) -> Result<String, String> {
    let c = &t.c;
    git(
        c,
        &["fetch", "--quiet", "origin", &format!("+{branch}:{branch}")],
    );
    let mut args = vec![
        "evidence",
        "record",
        "--obligation",
        "tests",
        "--result",
        "pass",
        "--proposal",
        branch,
        "--push",
        "origin",
    ];
    args.extend_from_slice(extra);
    who.run(c, &args)
}

#[test]
fn a_ruling_signed_through_the_signer_waits_for_a_person() {
    let t = Team::new(|s| s);
    let lid = ledger_of(&t.dev_a, &t.a);
    let (p, _) = t.propose_branch("feature", "src/two.txt");
    ci_passes(&t, &t.ci, "feature", &["--key-env", "RATCHET_CI_KEY"]).unwrap();
    t.dev_b.ok(&t.b, &["sync"]);

    // b's key leaves `keys/`: from now on only the signer reads it.
    let file = hand_over(&t.dev_b, "b");
    let (script, log, grant) = confirmer(t.root.path());
    write(
        &t.dev_b.config.join("signer.toml"),
        &format!(
            "confirm_command = [\"sh\", \"{}\"]\n\n[key.default]\nfile = \"{file}\"\nledgers = [\"{lid}\"]\n\
             allow = [\"*\"]\nconfirm = [\"ruling\", \"charter\", \"proposal/charter\"]\npeer = true\n",
            script.display()
        ),
    );
    let b = &t.b;
    let without = t.dev_b.fails(b, &["approve", &p]);
    assert!(without.contains("no key at"), "{without}");
    let h = start_signer(&t.dev_b, b);
    let dev_b = t.dev_b.with("RATCHET_SIGNER", "default");

    // Nobody confirmed: nothing is signed, nothing published.
    let err = dev_b.fails(b, &["approve", &p, "--push", "origin"]);
    assert!(
        err.contains("ruling/approve needs a person to confirm it, and they didn't"),
        "{err}"
    );
    let st = dev_b.ok(b, &["status", &p]);
    assert!(st.contains("1 more `approve`"), "{st}");
    let shown = std::fs::read_to_string(format!("{}.text", log.display())).unwrap();
    assert!(
        shown.contains(&format!("approve proposal {p}")) && shown.contains("Sign as `default`"),
        "{shown}"
    );

    // Confirmed: signed through the socket and pushed with compare-and-swap.
    write(&grant, "");
    let out = dev_b.ok(b, &["approve", &p, "--push", "origin"]);
    assert!(out.contains("approve"), "{out}");
    assert_eq!(asked(&log), ["ruling/approve", "ruling/approve"]);
    t.dev_a.ok(&t.a, &["sync"]);
    let st = t.dev_a.ok(&t.a, &["status", &p]);
    assert!(st.contains(": open"), "{st}");

    // Plain work needs no person: a proposal is signed without asking.
    git(b, &["checkout", "--quiet", "-B", "more", "origin/main"]);
    write(&b.join("src/three.txt"), "three\n");
    git(b, &["add", "."]);
    git(b, &["commit", "--quiet", "-m", "three"]);
    let out = dev_b.ok(b, &["propose", "--push", "origin"]);
    id_after(&out, "proposed ");
    assert_eq!(asked(&log).len(), 2);

    let s = signer_status(&dev_b, b);
    assert!(s["signed"].as_u64().unwrap() >= 2, "{s}");
    assert_eq!(s["refused"], 1, "{s}");
    let out = stop_signer(&dev_b, b, h);
    assert!(
        out.contains("refused ruling/approve for default")
            && out.contains("signed ruling/approve as default")
            && out.contains("signed proposal/main as default"),
        "{out}"
    );
    assert!(!socket(&t.dev_b).exists());
}

#[test]
fn ci_signs_evidence_and_nothing_else_through_a_key_file_naming_its_signer() {
    let t = Team::new(|s| s);
    let lid = ledger_of(&t.dev_a, &t.a);
    let (p, _) = t.propose_branch("feature", "src/two.txt");
    let public = t.ci.ok(&t.c, &["key", "show"]).trim().to_string();
    let file = hand_over(&t.ci, "ci");
    let policy = |allow: &str| {
        write(
            &t.ci.config.join("signer.toml"),
            &format!("[key.ci]\nfile = \"{file}\"\nledgers = [\"{lid}\"]\nallow = [\"{allow}\"]\n"),
        );
    };
    // Where the core looks for CI's key, a file that holds none and names the signer.
    let stub = t.ci.config.join("keys").join("default.key");
    write(
        &stub,
        &format!("name = \"ci\"\npublic = \"{public}\"\nsigner = \"default\"\n"),
    );
    let mut ci = t.ci.clone();
    ci.env.remove("RATCHET_CI_KEY");

    // A signer for reproductions only: CI's seat may sign `ci` evidence, but this signer won't.
    policy("evidence/repro");
    let h = start_signer(&ci, &t.c);
    assert_eq!(ci.ok(&t.c, &["key", "show"]).trim(), public);
    let err = ci_passes(&t, &ci, "feature", &[]).unwrap_err();
    assert!(
        err.contains("`ci` may not sign evidence/ci: its policy allows evidence/repro"),
        "{err}"
    );
    stop_signer(&ci, &t.c, h);

    // Evidence of any kind, and nothing else.
    policy("evidence");
    let h = start_signer(&ci, &t.c);
    ci_passes(&t, &ci, "feature", &[]).unwrap();
    t.dev_b.ok(&t.b, &["sync"]);
    let st = t.dev_b.ok(&t.b, &["status", &p]);
    assert!(st.contains("obligation tests: met"), "{st}");
    let s = signer_status(&ci, &t.c);
    assert_eq!(
        (s["signed"].as_u64(), s["refused"].as_u64()),
        (Some(1), Some(0)),
        "{s}"
    );

    // A key file naming a signer that holds another key is refused, not signed with.
    let other = t.dev_a.ok(&t.a, &["key", "show"]).trim().to_string();
    write(
        &stub,
        &format!("name = \"ci\"\npublic = \"{other}\"\nsigner = \"default\"\n"),
    );
    let err = ci.fails(&t.c, &["key", "show"]);
    assert!(
        err.contains(&format!("not the {other} its key file names")),
        "{err}"
    );
    stop_signer(&ci, &t.c, h);
}

// ---- the signer by hand

/// An event's signed bytes, as `Signer::sign` makes them.
fn event(ledger: &Digest, kind: &str, seq: i64, body: Value) -> Vec<u8> {
    let under = Digest::of("test", b"a grant");
    cbor::encode(&fields([
        (0, ledger.value()),
        (1, Value::Text(kind.into())),
        (2, under.value()),
        (3, Value::Int(seq)),
        (4, Value::Null),
        (5, Value::Array(Vec::new())),
        (6, Value::Array(vec![Value::Int(0), body])),
        (7, Value::Int(1_700_000_000_000 + seq)),
    ]))
}

fn ruling(action: &str, on: &Digest) -> Value {
    fields([
        (0, Value::Bytes(action.as_bytes().to_vec())),
        (1, Value::Array(vec![Value::Int(0), on.value()])),
        (2, Digest::of("test", b"why").value()),
    ])
}

fn handshake(ledger: &str, key: &str) -> Vec<u8> {
    format!(
        "ratchet peer v4\nrole dialer\nledger {ledger}\nkey {key}\ninstance {}\nsession {}\n",
        "ab".repeat(16),
        "cd".repeat(32)
    )
    .into_bytes()
}

const PEER: &str = "application/vnd.ratchet.peer-hello.v4+text";

#[test]
fn the_signer_signs_only_what_its_policy_allows() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let who = Who::new(r, "s");
    who.ok(r, &["key", "new", "--name", "member"]);
    who.ok(r, &["key", "new", "--name", "ci"]);
    let ours = Digest::of("test", b"our ledger");
    let theirs = Digest::of("test", b"another ledger");
    let (script, log, grant) = confirmer(r);
    write(
        &who.config.join("signer.toml"),
        &format!(
            "confirm_command = [\"sh\", \"{}\"]\nconfirm_timeout = 1\n\n\
             [key.member]\nfile = \"keys/member.key\"\nledgers = [\"{}\"]\nallow = [\"*\"]\n\
             confirm = [\"ruling\", \"charter\", \"proposal/charter\"]\npeer = true\n\n\
             [key.ci]\nfile = \"keys/ci.key\"\nledgers = [\"{}\"]\nallow = [\"evidence\"]\n",
            script.display(),
            hex::digest(&ours),
            hex::digest(&ours)
        ),
    );
    let h = start_signer(&who, r);
    let sock = socket(&who);

    // The socket: in a directory only this user opens, and only this user may write it.
    let dir_mode = std::fs::metadata(sock.parent().unwrap())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(dir_mode & 0o777, 0o700);
    let m = std::fs::symlink_metadata(&sock).unwrap();
    assert!(m.file_type().is_socket());
    assert_eq!(m.permissions().mode() & 0o777, 0o600);
    let again = who.fails(r, &["signer", "serve"]);
    assert!(again.contains("already listens"), "{again}");

    // Several keys, and none named `default`: a name is needed.
    let err = Remote::connect(&sock, None).err().unwrap();
    assert!(err.0.contains("several keys (ci, member)"), "{err}");
    let ci = Remote::connect(&sock, Some("ci")).unwrap();
    let member = Remote::connect(&sock, Some("member")).unwrap();
    assert!(Remote::connect(&sock, Some("nobody")).is_err());

    // A kind its policy doesn't allow.
    let signal = event(&ours, "signal", 0, fields([(0, Value::Text("x".into()))]));
    let err = ci.sign_event(&signal).unwrap_err();
    assert!(err.0.contains("`ci` may not sign signal"), "{err}");
    let p = Digest::of("test", b"a proposal");
    let err = ci
        .sign_event(&event(&ours, "ruling", 0, ruling("approve", &p)))
        .unwrap_err();
    assert!(err.0.contains("may not sign ruling/approve"), "{err}");
    // Another ledger.
    let err = member
        .sign_event(&event(&theirs, "signal", 0, fields([])))
        .unwrap_err();
    assert!(err.0.contains("doesn't sign for ledger"), "{err}");
    // Bytes it can't decode, even ones that are nearly an event.
    for junk in [b"not an event".to_vec(), {
        let mut e = signal.clone();
        e.push(0);
        e
    }] {
        let err = member.sign_event(&junk).unwrap_err();
        assert!(err.0.contains("signs nothing it can't decode"), "{err}");
    }
    // Another purpose than events and handshakes.
    let err = member
        .sign_for("application/x-anything", b"hello")
        .unwrap_err();
    assert!(err.0.contains("events and peer handshakes"), "{err}");
    // An allowed kind is signed, and the signature holds.
    let sig = member.sign_event(&signal).unwrap();
    assert!(
        member
            .public()
            .unwrap()
            .verify(kernel::id::EVENT, &signal, &sig)
    );
    assert!(Event::read(&signal).is_some());

    // A ruling waits on a person: refused while nobody says yes.
    let approve = event(&ours, "ruling", 1, ruling("approve", &p));
    let err = member.sign_event(&approve).unwrap_err();
    assert!(err.0.contains("they didn't"), "{err}");
    write(&grant, "");
    member.sign_event(&approve).unwrap();
    // The same decision signed again on a newer chain, as a refused push does, is not asked twice.
    member
        .sign_event(&event(&ours, "ruling", 2, ruling("approve", &p)))
        .unwrap();
    assert_eq!(asked(&log), ["ruling/approve", "ruling/approve"]);
    // Another decision is.
    let q = Digest::of("test", b"another proposal");
    member
        .sign_event(&event(&ours, "ruling", 3, ruling("veto", &q)))
        .unwrap();
    assert_eq!(asked(&log).len(), 3);
    // A person who doesn't answer is a no.
    std::fs::remove_file(&grant).unwrap();
    write(
        &script,
        &format!(
            "#!/bin/sh\nprintf 'slow\\n' >> '{}'\nsleep 5\n",
            log.display()
        ),
    );
    let err = member
        .sign_event(&event(&ours, "ruling", 4, ruling("approve", &q)))
        .unwrap_err();
    assert!(err.0.contains("nobody answered in 1 seconds"), "{err}");

    // Handshakes: its own key, on its own ledgers, and only for a key whose policy says `peer`.
    let mine = member.public_text().unwrap();
    let sig = member
        .sign_for(PEER, &handshake(&hex::digest(&ours), &mine))
        .unwrap();
    assert!(
        member
            .public()
            .unwrap()
            .verify(PEER, &handshake(&hex::digest(&ours), &mine), &sig)
    );
    let err = member
        .sign_for(PEER, &handshake(&hex::digest(&theirs), &mine))
        .unwrap_err();
    assert!(
        err.0.contains("doesn't prove itself to peers of ledger"),
        "{err}"
    );
    let err = member
        .sign_for(
            PEER,
            &handshake(&hex::digest(&ours), &ci.public_text().unwrap()),
        )
        .unwrap_err();
    assert!(err.0.contains("not `member`'s key"), "{err}");
    let err = member.sign_for(PEER, &approve).unwrap_err();
    assert!(err.0.contains("aren't a peer's handshake"), "{err}");
    let err = ci
        .sign_for(
            PEER,
            &handshake(&hex::digest(&ours), &ci.public_text().unwrap()),
        )
        .unwrap_err();
    assert!(err.0.contains("needs `peer = true`"), "{err}");

    // What isn't the protocol is told so.
    let err = call(&sock, &json!({ "v": 9, "op": "status" })).unwrap_err();
    assert!(err.0.contains("version 1"), "{err}");

    let out = stop_signer(&who, r, h);
    assert!(out.contains("refused signal for ci"), "{out}");
    assert!(!sock.exists());
}

#[test]
fn a_signer_refuses_a_directory_others_may_open() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let who = Who::new(r, "s");
    who.ok(r, &["key", "new"]);
    let ledger = hex::digest(&Digest::of("test", b"l"));
    let dir = who.config.join("signer");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    write(
        &who.config.join("signer.toml"),
        &format!(
            "[key.default]\nfile = \"keys/default.key\"\nledgers = [\"{ledger}\"]\nallow = [\"*\"]\n"
        ),
    );
    let err = who.fails(r, &["signer", "serve"]);
    assert!(err.contains("may be opened by others (mode 755)"), "{err}");

    // A policy that asks for confirmation with no way to ask, or allows nothing, doesn't start.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    for (policy, why) in [
        (
            "allow = [\"*\"]\nconfirm = [\"ruling\"]\n",
            "no `confirm_command`",
        ),
        ("allow = []\n", "allows nothing"),
        ("allow = [\"*\"]\nalow = [\"x\"]\n", "unknown field"),
    ] {
        write(
            &who.config.join("signer.toml"),
            &format!(
                "[key.default]\nfile = \"keys/default.key\"\nledgers = [\"{ledger}\"]\n{policy}"
            ),
        );
        let err = who.fails(r, &["signer", "serve"]);
        assert!(err.contains(why), "{err}");
    }
    let st = who.ok(r, &["signer", "status"]);
    assert!(st.contains("not running"), "{st}");
}

// ---- the daemon's handshake

fn serve_status(who: &Who, dir: &Path) -> Json {
    serde_json::from_str(who.ok(dir, &["serve", "status", "--json"]).trim()).unwrap()
}

fn peers(who: &Who, dir: &Path) -> Vec<String> {
    serve_status(who, dir)["peers"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| p["seat"].as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_daemon_proves_itself_with_a_handshake_the_signer_signed() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let lid = ledger_of(&t.dev_a, a);
    let file = hand_over(&t.dev_b, "b");
    write(
        &t.dev_b.config.join("signer.toml"),
        &format!(
            "[key.default]\nfile = \"{file}\"\nledgers = [\"{lid}\"]\nallow = [\"proposal\", \"evidence\"]\npeer = true\n"
        ),
    );
    let hs = start_signer(&t.dev_b, b);
    let dev_b = t.dev_b.with("RATCHET_SIGNER", "default");

    let (w, d) = (t.dev_a.clone(), a.clone());
    let ha = std::thread::spawn(move || {
        w.run(
            &d,
            &[
                "serve",
                "--listen",
                "127.0.0.1:0",
                "--remote",
                "",
                "--for",
                "120",
            ],
        )
    });
    let mut addr = String::new();
    wait("a's daemon to listen", || {
        let s = serve_status(&t.dev_a, a);
        if s["running"] == true
            && let Some(l) = s["listen"].as_str()
        {
            addr = l.to_string();
            return true;
        }
        false
    });

    // By hand: a session proved with the signer's key.
    let held = Remote::connect(&socket(&t.dev_b), None).unwrap();
    let session = Session::connect(&addr, held, &lid).unwrap();
    assert_eq!(session.peer, t.dev_a.ok(a, &["key", "show"]).trim());
    drop(session);

    // b's daemon, its key only in the signer: a takes it as dev/b.
    let (w, d, to) = (dev_b.clone(), b.clone(), addr.clone());
    let hb = std::thread::spawn(move || {
        w.run(
            &d,
            &["serve", "--peer", &to, "--remote", "", "--for", "120"],
        )
    });
    wait("both ends to connect", || {
        peers(&t.dev_a, a) == ["dev/b"] && peers(&dev_b, b) == ["dev/a"]
    });
    let s = signer_status(&dev_b, b);
    assert!(s["signed"].as_u64().unwrap() >= 2, "{s}");
    assert!(
        s["recent"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r.as_str().unwrap().starts_with("signed a peer handshake")),
        "{s}"
    );
    t.dev_a.ok(a, &["serve", "stop"]);
    dev_b.ok(b, &["serve", "stop"]);
    ha.join().unwrap().unwrap();
    hb.join().unwrap().unwrap();
    stop_signer(&dev_b, b, hs);
}
