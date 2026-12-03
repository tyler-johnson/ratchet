//! Kept checks' records file (formats §3, Kept checks; decisions P295, P328, P329), as whoever can write the
//! cache, but can't read the secret, would use it: round 1's attack on it, each through the real `ratchet`
//! binary. A link in the cache writes nothing outside it, a lock held on the file stalls no load, a long file
//! is read no further and written anew, a secret that doesn't read is made anew, and a record that doesn't
//! stand is replaced; each says so where it costs the user a check of every signature, and none changes an
//! answer.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

mod common;

use client::state::State;
use client::store::GitRefs;
use common::ledger::grow;
use common::{Team, Who, binary};
use kernel::Digest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A run of the binary: whether it exited well, and its output and errors, or none if it ran past `limit`
/// and was stopped.
fn run(who: &Who, dir: &Path, args: &[&str], limit: Duration) -> Option<(bool, String, String)> {
    let mut child = Command::new(binary("ratchet"))
        .env_clear()
        .envs(&who.env)
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let out = child.wait_with_output().unwrap();
            return Some((
                status.success(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// `status`, which must exit well within two minutes: its output and errors.
fn status(who: &Who, dir: &Path) -> (String, String) {
    match run(who, dir, &["status"], Duration::from_secs(120)) {
        Some((true, out, err)) => (out, err),
        other => panic!("status: {other:?}"),
    }
}

fn checks_dir(clone: &Path) -> PathBuf {
    clone
        .join(".git")
        .join("ratchet")
        .join("cache")
        .join("checks")
}

/// The records file of the one user who has run in a clone.
fn records_file(clone: &Path) -> PathBuf {
    let files: Vec<PathBuf> = std::fs::read_dir(checks_dir(clone))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files[0].clone()
}

/// What a plain load says: `status` checking every signature.
fn plainly(who: &Who, dir: &Path) -> String {
    status(&who.with("RATCHET_CHECK_ALL", "1"), dir).0
}

/// A1: the records file replaced by a link to another file of the user's (a symbolic link, or a hard link
/// where the system makes no symbolic one unprivileged). The load reads no file through it and writes none:
/// the file is written anew in the cache, and what the link named is as it was.
#[test]
fn a_link_for_the_records_file_writes_nothing_outside_the_cache() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 6);
    status(&t.dev_a, a);
    let file = records_file(a);
    let precious = t.root.path().join("victims-notes.txt");
    let text = "a file of the user's, far from the cache\n";
    std::fs::write(&precious, text).unwrap();
    std::fs::remove_file(&file).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_file(&precious, &file).is_err() {
        std::fs::hard_link(&precious, &file).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&precious, &file).unwrap();
    let (out, _) = status(&t.dev_a, a);
    assert_eq!(out, plainly(&t.dev_a, a));
    assert_eq!(std::fs::read_to_string(&precious).unwrap(), text);
    let meta = std::fs::symlink_metadata(&file).unwrap();
    assert!(
        meta.file_type().is_file(),
        "the records file is the cache's own again"
    );
    assert!(meta.len() > 32, "and holds the records");
}

/// A1: the checks directory replaced by a link to another directory (a junction on Windows, which needs no
/// privilege). The load refuses it, says so, and writes nothing there.
#[test]
fn a_link_for_the_checks_directory_is_refused() {
    let t = Team::new(|s| s);
    let a = &t.a;
    status(&t.dev_a, a);
    let dir = checks_dir(a);
    let name = records_file(a).file_name().unwrap().to_owned();
    let elsewhere = t.root.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join(&name), "was here first\n").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    #[cfg(windows)]
    {
        let made = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&dir)
            .arg(&elsewhere)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();
    grow(a, &[&t.dev_a, &t.dev_b], 4);
    let (out, err) = status(&t.dev_a, a);
    assert_eq!(out, plainly(&t.dev_a, a));
    assert!(err.contains("is a link"), "{err}");
    assert_eq!(
        std::fs::read_to_string(elsewhere.join(&name)).unwrap(),
        "was here first\n"
    );
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 1);
}

/// A2: whoever can open the records file takes a lock on it and holds it. A load waits at most a second
/// for it, checks every signature, says so, and writes the file anew, so the next load isn't held.
#[test]
fn a_lock_held_on_the_records_file_stalls_no_load() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 10);
    status(&t.dev_a, a);
    let file = records_file(a);
    let holder = std::fs::OpenOptions::new().read(true).open(&file).unwrap();
    holder.lock().unwrap();
    // New events, so the load has records to keep, and would wait to write them.
    grow(a, &[&t.dev_a, &t.dev_b], 4);
    let held = run(&t.dev_a, a, &["status"], Duration::from_secs(30));
    let Some((ok, out, err)) = held else {
        panic!("a load waited on the lock for 30 s");
    };
    assert!(ok, "{err}");
    assert!(err.contains("held by another process"), "{err}");
    assert_eq!(out, plainly(&t.dev_a, a));
    drop(holder);
    let (again, _) = status(&t.dev_a, a);
    assert_eq!(again, out);
}

/// A3: a records file made long, with the right header and then zeros (sparse where the system allows, so
/// it costs whoever made it no disk). A load reads none of it past the bound, says so, and writes it anew
/// with the records it keeps, so the next load pays nothing for it.
#[test]
fn a_long_records_file_is_read_no_further_and_written_anew() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 10);
    status(&t.dev_a, a);
    let file = records_file(a);
    let whole = std::fs::read(&file).unwrap().len();
    // About 100 MiB of records, past the bound of 65,536 for a ledger this small.
    std::fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .unwrap()
        .set_len(32 + 65 * 1_600_000)
        .unwrap();
    let (out, err) = status(&t.dev_a, a);
    assert!(err.contains("hold more than"), "{err}");
    assert_eq!(out, plainly(&t.dev_a, a));
    let len = std::fs::metadata(&file).unwrap().len();
    assert_eq!(
        usize::try_from(len).unwrap(),
        whole,
        "written anew, the records alone"
    );
}

/// A6: a secret file left empty, as by a first load that stopped while making it, or holding what isn't a
/// secret. A load makes it anew, says so, and keeps records under the new one.
#[test]
fn a_secret_that_doesnt_read_is_made_anew() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 4);
    status(&t.dev_a, a);
    let fresh = Who::new(t.root.path(), "fresh");
    let secret = fresh.config.join("checks.secret");
    for bad in ["", "not hex\n"] {
        std::fs::write(&secret, bad).unwrap();
        let before = std::fs::read_dir(checks_dir(a)).unwrap().count();
        let (_, err) = status(&fresh, a);
        assert!(err.contains("doesn't hold a secret"), "{err}");
        let text = std::fs::read_to_string(&secret).unwrap();
        assert_eq!(text.lines().next().unwrap().len(), 64, "{text}");
        assert_eq!(
            std::fs::read_dir(checks_dir(a)).unwrap().count(),
            before + 1,
            "records kept under the new secret"
        );
        let (_, quiet) = status(&fresh, a);
        assert!(!quiet.contains("secret"), "{quiet}");
    }
}

/// Every record of a records file, the later of two of one id standing, as a load reads them.
fn records(file: &Path) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let bytes = std::fs::read(file).unwrap();
    bytes[32..]
        .chunks(65)
        .map(|e| (e[..33].to_vec(), e[33..].to_vec()))
        .collect()
}

/// A5: a record that doesn't stand for the copy the store holds, as one kept of a P-256 copy before the
/// store took its twin (`s` and `n - s`, one id), or junk. The load checks that signature, and keeps the
/// record of the copy it admitted in its place, so the next load checks none.
#[test]
fn a_record_that_doesnt_stand_is_replaced() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 20);
    let store = GitRefs::open(a);
    let dir = std::env::temp_dir().join(format!("ratchet-kept-replace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("checks");
    let secret = [8u8; 32];
    let load = || {
        let checks = client::cache::Checks::at(&secret, file.clone());
        let cached = client::cache::Cached::with_checks(&store, Some(&checks));
        State::load(&cached, None).unwrap()
    };
    let first = load();
    let good = records(&file);
    assert_eq!(good.len(), first.ledger.len());
    // Every record changed.
    let mut junk = std::fs::read(&file).unwrap();
    for at in (32..junk.len()).step_by(65) {
        junk[at + 40] ^= 0xff;
    }
    std::fs::write(&file, &junk).unwrap();
    let checked = load();
    assert_eq!(checked.ledger.len(), first.ledger.len());
    assert_eq!(
        records(&file),
        good,
        "each record that didn't stand is replaced"
    );
    // So the next load checks no signature: the ledger has a check of none of its events.
    let again = load();
    let ids: Vec<Digest> = again.events.iter().map(|l| l.id).collect();
    assert_eq!(ids.len(), first.ledger.len());
    assert!(ids.iter().all(|id| again.ledger.verified(id).is_none()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The content cache beside the records (round 1's A1 on its sibling): `cache/blobs` replaced by a link to
/// another file of the user's. A load that reads through the cache neither reads through the link nor
/// appends to what it names: it writes the cache anew in its place.
#[test]
fn a_link_for_the_content_cache_writes_nothing_outside_it() {
    let t = Team::new(|s| s);
    let a = &t.a;
    // Enough events that a load reads them through the cache.
    grow(a, &[&t.dev_a, &t.dev_b], 300);
    status(&t.dev_a, a);
    let blobs = a.join(".git").join("ratchet").join("cache").join("blobs");
    assert!(blobs.is_file());
    let precious = t.root.path().join("victims-notes.txt");
    let text = "a file of the user's, far from the cache\n";
    std::fs::write(&precious, text).unwrap();
    std::fs::remove_file(&blobs).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_file(&precious, &blobs).is_err() {
        std::fs::hard_link(&precious, &blobs).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&precious, &blobs).unwrap();
    let (out, _) = status(&t.dev_a, a);
    assert_eq!(out, plainly(&t.dev_a, a));
    assert_eq!(std::fs::read_to_string(&precious).unwrap(), text);
    assert!(
        std::fs::symlink_metadata(&blobs)
            .unwrap()
            .file_type()
            .is_file()
    );
}
