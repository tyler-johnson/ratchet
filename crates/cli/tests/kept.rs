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

use client::cache::{Cached, Checks};
use client::state::State;
use client::store::{GitRefs, Listing, Pushed, Store, Update};
use common::ledger::grow;
use common::{Team, Who, binary};
use kernel::Digest;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
    assert!(meta.len() > HEAD as u64, "and holds the records");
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
        .set_len(HEAD as u64 + 65 * 1_600_000)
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

/// Every record of a records file, the later of two of one id standing, and an entry cut short passed over,
/// as a load reads them.
fn records(file: &Path) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let bytes = std::fs::read(file).unwrap();
    bytes[HEAD..]
        .as_chunks::<65>()
        .0
        .iter()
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
        let checks = Checks::at(&secret, file.clone());
        let cached = Cached::with_checks(&store, Some(&checks));
        State::load(&cached, None).unwrap()
    };
    let first = load();
    let good = records(&file);
    assert_eq!(good.len(), first.ledger.len());
    // Every record changed.
    let mut junk = std::fs::read(&file).unwrap();
    for at in (HEAD..junk.len()).step_by(65) {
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

// ---- Round 2 of kept checks: what a directory swapped meanwhile, a hard link, a rename refused, locks on both
// files and a small load could cost (decisions P340 to P344).

/// A records file's header: the MAC under the secret of its ledger, place and bound, then the bound.
const HEAD: usize = 40;

/// One entry of a records file: the id, then the record.
const ENTRY: usize = 65;

/// A directory link: a junction on Windows (no privilege needed), a symbolic link on Unix.
fn dir_link(link: &Path, target: &Path) {
    #[cfg(windows)]
    {
        let made = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// The git store, but whose first read moves the content cache's directory away and puts a link to another
/// directory in its place: whoever writes `.git/ratchet/` doing so while a load reads objects from git,
/// after the cache looked at its directory. Where the move is refused, as on Windows while a load holds the
/// directory open, nothing is put there.
struct Swapping<'a> {
    inner: &'a GitRefs,
    cache: PathBuf,
    elsewhere: PathBuf,
    armed: Cell<bool>,
    swapped: Cell<bool>,
}

impl Store for Swapping<'_> {
    fn local(&self) -> client::Result<Option<String>> {
        self.inner.local()
    }
    fn listing(&self, version: &str) -> client::Result<Listing> {
        self.inner.listing(version)
    }
    fn read(&self, ids: &[String]) -> client::Result<Vec<Vec<u8>>> {
        if self.armed.replace(false)
            && std::fs::rename(&self.cache, self.cache.with_extension("real")).is_ok()
        {
            dir_link(&self.cache, &self.elsewhere);
            self.swapped.set(true);
        }
        self.inner.read(ids)
    }
    fn put(&self, bytes: &[u8]) -> client::Result<String> {
        self.inner.put(bytes)
    }
    fn commit(&self, l: &Listing, p: &[String], m: &str) -> client::Result<String> {
        self.inner.commit(l, p, m)
    }
    fn advance(&self, new: &str, old: Option<&str>) -> client::Result<()> {
        self.inner.advance(new, old)
    }
    fn fetch(&self, remote: &str) -> client::Result<Option<String>> {
        self.inner.fetch(remote)
    }
    fn join(&self, a: Option<&str>, b: Option<&str>) -> client::Result<Option<String>> {
        self.inner.join(a, b)
    }
    fn push(&self, r: &str, v: &str, also: &[Update]) -> client::Result<Pushed> {
        self.inner.push(r, v, also)
    }
    fn has_remote(&self, remote: &str) -> client::Result<bool> {
        self.inner.has_remote(remote)
    }
    fn local_dir(&self) -> client::Result<PathBuf> {
        self.inner.local_dir()
    }
}

/// Round 2's A1: the content cache's directory swapped for a link to a directory of the user's while the load
/// reads git, after the cache looked at it. Draft 16 wrote the cache anew by path, through the link, replacing
/// the user's own file named `blobs`. Now the directory is opened again for the write: on Windows the move is
/// refused while the load holds it; elsewhere the link is refused. Deterministic: the swap is made in the
/// store's read, between the look and the write.
#[test]
fn a_content_cache_directory_swapped_during_the_git_read_writes_nothing_outside_it() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 300);
    let store = GitRefs::open(a);
    let cache = store.local_dir().unwrap().join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    let _ = std::fs::remove_file(cache.join("blobs"));
    let elsewhere = t.root.path().join("users-own-dir");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let precious = "the user's own file called blobs, nothing to do with ratchet\n";
    std::fs::write(elsewhere.join("blobs"), precious).unwrap();
    let swapping = Swapping {
        inner: &store,
        cache: cache.clone(),
        elsewhere: elsewhere.clone(),
        armed: Cell::new(true),
        swapped: Cell::new(false),
    };
    let state = State::load(&Cached::new(&swapping), None).unwrap();
    assert!(state.events.len() >= 300);
    assert!(
        swapping.swapped.get(),
        "the directory was swapped during the read"
    );
    assert_eq!(
        std::fs::read_to_string(elsewhere.join("blobs")).unwrap(),
        precious,
        "a file outside the cache was replaced through a link (swapped: {})",
        swapping.swapped.get()
    );
    assert_eq!(files_in(&elsewhere), vec!["blobs".to_string()]);
}

/// Round 2's A2: the same race for the records, between `keep`'s look at the three directories and its write.
/// A thread swaps `cache/checks` for a junction and back, as whoever writes the cache can, while loads keep
/// records. Probabilistic: the race is run for 200 loads or 90 s; draft 16 landed records in the junction's
/// directory within 1 to 32 loads in every run. Now the directory is held (Windows) or reached through its
/// handle (Linux) for the write, so no run can land one.
#[test]
fn a_records_directory_swapped_between_the_look_and_the_write_writes_nothing_outside_it() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 12);
    let store = GitRefs::open(a);
    let local = store.local_dir().unwrap();
    let checks = local.join("cache").join("checks");
    let config = t.root.path().join("race-config");
    std::fs::create_dir_all(&config).unwrap();
    {
        let c = Checks::open(&config, &store).unwrap();
        State::load(&Cached::with_checks(&store, Some(&c)), None).unwrap();
    }
    let elsewhere = t.root.path().join("attackers-pick");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let real = local.join("cache").join("checks.real");
    let jn = local.join("cache").join("checks.jn");
    dir_link(&jn, &elsewhere);
    let stop = Arc::new(AtomicBool::new(false));
    let flips = Arc::new(AtomicUsize::new(0));
    let flipper = {
        let (stop, flips) = (stop.clone(), flips.clone());
        let (checks, real, jn) = (checks.clone(), real.clone(), jn.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                if std::fs::rename(&checks, &real).is_err() {
                    continue;
                }
                if std::fs::rename(&jn, &checks).is_ok() {
                    flips.fetch_add(1, Ordering::Relaxed);
                    std::thread::yield_now();
                    while std::fs::rename(&checks, &jn).is_err() {
                        std::thread::yield_now();
                    }
                }
                // A load that found no `checks` while it was away made one, in the cache: it goes, so the
                // real one can come back.
                while std::fs::rename(&real, &checks).is_err() {
                    if std::fs::symlink_metadata(&checks)
                        .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
                    {
                        let _ = std::fs::remove_dir_all(&checks);
                    }
                    std::thread::yield_now();
                }
            }
        })
    };
    let (mut loads, mut hits) = (0, 0);
    let start = Instant::now();
    while loads < 200 && start.elapsed() < Duration::from_secs(90) {
        for f in files_in(&checks) {
            let _ = std::fs::remove_file(checks.join(f));
        }
        let c = Checks::open(&config, &store).unwrap();
        let _ = State::load(&Cached::with_checks(&store, Some(&c)), None);
        loads += 1;
        if !files_in(&elsewhere).is_empty() {
            hits += 1;
            break;
        }
    }
    stop.store(true, Ordering::Relaxed);
    flipper.join().unwrap();
    eprintln!(
        "{loads} loads, {} flips, written in the attacker's directory: {:?}",
        flips.load(Ordering::Relaxed),
        files_in(&elsewhere)
    );
    assert_eq!(hits, 0, "records written outside the cache through a link");
}

/// Round 2's A3: the store's local directory, `.git/ratchet`, a link. The records refuse it and say so, and
/// the content cache, which draft 16 read and wrote through it, refuses it too.
#[test]
fn a_link_for_the_local_directory_is_refused_by_the_content_cache_too() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 300);
    let local = a.join(".git").join("ratchet");
    if local.exists() {
        std::fs::remove_dir_all(&local).unwrap();
    }
    let elsewhere = t.root.path().join("users-own-dir");
    std::fs::create_dir_all(&elsewhere).unwrap();
    dir_link(&local, &elsewhere);
    let (out, err) = status(&t.dev_a, a);
    assert!(err.contains("is a link"), "the records refuse it: {err}");
    assert_eq!(out, plainly(&t.dev_a, a));
    assert!(
        files_in(&elsewhere).is_empty(),
        "written through a link at the local directory: {:?}",
        files_in(&elsewhere.join("cache"))
    );
}

/// Round 2's A4: whoever can open both cache files holds a lock on each. Draft 16 waited a second for each
/// lock, three in a load (the records' read, the content cache's read and its append). Every lock a load
/// waits for now shares one second.
#[test]
fn locks_held_on_both_cache_files_stall_a_load_a_second_in_all() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 300);
    status(&t.dev_a, a);
    let start = Instant::now();
    status(&t.dev_a, a);
    let plain = start.elapsed();
    let cache = a.join(".git").join("ratchet").join("cache");
    let hb = std::fs::OpenOptions::new()
        .read(true)
        .open(cache.join("blobs"))
        .unwrap();
    hb.lock().unwrap();
    let hr = std::fs::OpenOptions::new()
        .read(true)
        .open(records_file(a))
        .unwrap();
    hr.lock().unwrap();
    // A blob the cache lacks, so the load appends.
    grow(a, &[&t.dev_a, &t.dev_b], 2);
    let start = Instant::now();
    let (out, err) = status(&t.dev_a, a);
    let held = start.elapsed();
    drop((hb, hr));
    eprintln!("plain {plain:?}, held {held:?}; stderr: {err}");
    assert!(err.contains("held by another process"), "{err}");
    assert_eq!(out, plainly(&t.dev_a, a));
    assert!(
        held < plain + Duration::from_millis(1_500),
        "a load waited {:?} more than a plain one, on locks held",
        held.saturating_sub(plain)
    );
}

/// Round 2's A6: with two clones used by one user (one secret, so one file name and one header), clone a's
/// records file hard-linked to clone b's. Draft 16 appended a's records to b's file through the link; the
/// records are now only ever written anew, by a file renamed into place, so b's is as it was.
#[cfg(windows)]
#[test]
fn a_hard_link_for_the_records_file_is_not_written_through() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    grow(a, &[&t.dev_a, &t.dev_b], 6);
    status(&t.dev_a, a);
    status(&t.dev_a, b);
    let name = records_file(a).file_name().unwrap().to_owned();
    let theirs = checks_dir(b).join(&name);
    assert!(theirs.is_file());
    let before = std::fs::read(&theirs).unwrap();
    std::fs::remove_file(checks_dir(a).join(&name)).unwrap();
    std::fs::hard_link(&theirs, checks_dir(a).join(&name)).unwrap();
    grow(a, &[&t.dev_a, &t.dev_b], 4);
    let (out, _) = status(&t.dev_a, a);
    assert_eq!(out, plainly(&t.dev_a, a));
    assert_eq!(
        std::fs::read(&theirs).unwrap(),
        before,
        "a's load wrote into clone b's file through a hard link"
    );
    assert!(records(&checks_dir(a).join(&name)).len() > records(&theirs).len());
}

/// Round 2's A7: whoever can open the records file holds it open without sharing delete, after cutting its
/// last entry short. Draft 16's rename then failed without a word, and left its new file beside the records.
/// Now the load says so, and removes the new file.
#[cfg(windows)]
#[test]
fn a_rename_refused_is_said_and_leaves_nothing_beside_the_records() {
    use std::io::Write as _;
    use std::os::windows::fs::OpenOptionsExt;
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 6);
    status(&t.dev_a, a);
    let file = records_file(a);
    std::fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .unwrap()
        .write_all(&[0])
        .unwrap();
    // FILE_SHARE_READ | FILE_SHARE_WRITE: no FILE_SHARE_DELETE, so the file can't be renamed over.
    let holder = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(&file)
        .unwrap();
    grow(a, &[&t.dev_a, &t.dev_b], 4);
    let (out, err) = status(&t.dev_a, a);
    let left = files_in(&checks_dir(a));
    drop(holder);
    assert!(err.contains("can't be replaced"), "{err}");
    assert_eq!(out, plainly(&t.dev_a, a));
    assert_eq!(
        left.len(),
        1,
        "a new file left beside the records: {left:?}"
    );
    // Once let go, the next load keeps the records.
    let before = records(&file).len();
    let (_, quiet) = status(&t.dev_a, a);
    assert!(!quiet.contains("records"), "{quiet}");
    assert!(records(&file).len() > before);
}

/// Round 2's A8: draft 16's bound counted the events of the version loaded, so a first load of a small version
/// (`snapshot_at`, the daemon's `state_at(Some(h))`) passed over and dropped a large ledger's records, and the
/// next load of the head checked every signature again. A file now carries the bound it was written with,
/// under the secret, and a load reads up to it. Here a first load as of a ledger of 30,000 events writes the
/// file, and 70,000 records in the file's own format, each of an id that reads as one, stand in for that
/// ledger's. Each load after has an event more, so it writes the file anew, and keeps them all.
#[test]
fn a_small_load_keeps_a_large_ledgers_records() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 10);
    let store = GitRefs::open(a);
    let ledger = State::load(&store, None).unwrap().ledger.genesis().id;
    let dir = t.root.path().join("records");
    let file = dir.join("checks");
    let secret = [8u8; 32];
    {
        let checks = Checks::at(&secret, file.clone());
        checks.load(&ledger, 30_000);
        State::load(&Cached::with_checks(&store, Some(&checks)), None).unwrap();
    }
    let mut bytes = std::fs::read(&file).unwrap();
    let own = (bytes.len() - HEAD) / ENTRY;
    for k in 0u32..70_000 {
        // SHA-256's number, then the hash: an id that reads as one, of no event held.
        let mut id = [0u8; 33];
        id[0] = 1;
        id[1..5].copy_from_slice(&k.to_be_bytes());
        id[5] = 0xa8;
        bytes.extend_from_slice(&id);
        bytes.extend_from_slice(&[0x5a; 32]);
    }
    assert!(
        bytes[HEAD..]
            .chunks(ENTRY)
            .all(|e| Digest::from_bytes(&e[..33]).is_some()),
        "every entry's id reads as one"
    );
    std::fs::write(&file, &bytes).unwrap();
    let mut events = own;
    for _ in 0..2 {
        grow(a, &[&t.dev_a, &t.dev_b], 1);
        let checks = Checks::at(&secret, file.clone());
        let state = State::load(&Cached::with_checks(&store, Some(&checks)), None).unwrap();
        let notes = checks.notes();
        assert!(notes.is_empty(), "{notes:?}");
        let checked = state
            .events
            .iter()
            .filter(|l| state.ledger.verified(&l.id).is_some())
            .count();
        assert_eq!(
            checked,
            state.events.len() - events,
            "every earlier record stood"
        );
        assert_eq!(
            checks.len(),
            70_000 + state.events.len(),
            "the load holds every record"
        );
        events = state.events.len();
    }
    let left = (std::fs::read(&file).unwrap().len() - HEAD) / ENTRY;
    assert_eq!(
        left,
        events + 70_000,
        "a load of {events} events dropped records"
    );
}

// ---- Round 3 of kept checks: what whoever writes the cache could do to the header's bound, a header of another
// file or ledger, junk where a file is written only in place, and what a held directory says (P380 to P383).

/// The bound a records file's header carries.
fn bound(bytes: &[u8]) -> u64 {
    u64::from_be_bytes(bytes[32..HEAD].try_into().unwrap())
}

/// `n` entries of ids no ledger holds, numbered from `from`: what whoever writes the cache can put in the
/// file, without the secret.
fn junk(from: u64, n: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(usize::try_from(n).unwrap() * ENTRY);
    for k in from..from + n {
        let mut id = [0u8; 33];
        id[0] = 1;
        id[1..9].copy_from_slice(&k.to_be_bytes());
        id[9] = 0xa7;
        out.extend_from_slice(&id);
        out.extend_from_slice(&[0x5a; 32]);
    }
    out
}

/// The ledger a clone holds.
fn ledger_of(clone: &Path) -> Digest {
    State::load(&GitRefs::open(clone), None)
        .unwrap()
        .ledger
        .genesis()
        .id
}

/// Round 3's B1. P344: "Only the secret's holder can raise the bound, so whoever writes the cache can make a load
/// read no more than the user's own largest load would". But draft 17's header carried at least every record a
/// load held, and a load held every entry it read, junk included. So whoever writes the cache keeps the user's
/// own header, fills the file to its bound with junk ids (dropping the real records), and each load signed a
/// bound larger by the events it checked: the bound, the file and a load's memory grew without end, one
/// ledger's worth per load. Now a load signs only a bound its ledger justifies, and past it drops the records
/// of events its ledger doesn't hold (P380).
#[test]
fn r3_b1_junk_records_raise_the_signed_bound_every_load() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 40);
    let store = GitRefs::open(a);
    let file = t.root.path().join("records").join("checks");
    let secret = [8u8; 32];
    let load = || {
        let checks = Checks::at(&secret, file.clone());
        let state = State::load(&Cached::with_checks(&store, Some(&checks)), None).unwrap();
        (state.events.len(), checks.notes())
    };
    let (events, _) = load();
    let first = bound(&std::fs::read(&file).unwrap());
    let promised = u64::try_from((events * 4).max(1 << 16)).unwrap();
    let mut next = 0u64;
    let rounds = 6;
    for _ in 0..rounds {
        let bytes = std::fs::read(&file).unwrap();
        let b = bound(&bytes);
        let mut out = bytes[..HEAD].to_vec();
        out.extend_from_slice(&junk(next, b));
        next += b;
        std::fs::write(&file, &out).unwrap();
        let (_, notes) = load();
        assert!(
            notes.is_empty(),
            "the junk was read, not passed over: {notes:?}"
        );
    }
    let bytes = std::fs::read(&file).unwrap();
    let last = bound(&bytes);
    let held = (bytes.len() - HEAD) / ENTRY;
    eprintln!(
        "{events} events; largest load allows {promised}; header's bound {first} after the user's load, {last} \
         after {rounds} loads of junk; the file holds {held} entries ({} bytes)",
        bytes.len(),
    );
    assert!(
        last <= promised,
        "whoever writes the cache raised the signed bound from {first} to {last}, past {promised}, the most the \
         user's own largest load allows"
    );
    assert!(
        u64::try_from(held).unwrap() <= last,
        "the file holds more than its bound"
    );
}

/// Round 3's B2. P344: the bound is "four records for each event of the largest load that wrote it". Draft 17's
/// header was the MAC of a label and the bound alone, so one user's header was good in every file of theirs:
/// whoever writes one clone's cache and can read another's (a large one's) copies its header, and a load of the
/// small clone read that clone's bound in junk. Now the MAC names the file's place, and the ledger (P381).
#[test]
fn r3_b2_a_header_from_another_file_of_the_users_is_taken() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 10);
    let store = GitRefs::open(a);
    let ledger = ledger_of(a);
    let secret = [9u8; 32];
    let big = t.root.path().join("big").join("checks");
    let small = t.root.path().join("small").join("checks");
    // The user's large ledger elsewhere: a load of 100,000 events writes its file.
    {
        let checks = Checks::at(&secret, big.clone());
        checks.load(&ledger, 100_000);
        State::load(&Cached::with_checks(&store, Some(&checks)), None).unwrap();
    }
    let events = {
        let checks = Checks::at(&secret, small.clone());
        State::load(&Cached::with_checks(&store, Some(&checks)), None)
            .unwrap()
            .events
            .len()
    };
    let theirs = std::fs::read(&big).unwrap();
    let own = std::fs::read(&small).unwrap();
    let b = bound(&theirs);
    let mut out = theirs[..HEAD].to_vec();
    out.extend_from_slice(&own[HEAD..]);
    out.extend_from_slice(&junk(
        0,
        b - u64::try_from((own.len() - HEAD) / ENTRY).unwrap(),
    ));
    std::fs::write(&small, &out).unwrap();
    let checks = Checks::at(&secret, small.clone());
    checks.load(&ledger, events);
    let read = checks.len();
    let promised = (events * 4).max(1 << 16).max((own.len() - HEAD) / ENTRY);
    eprintln!(
        "small clone: {events} events, its own header's bound {}, the big file's {b}; one load read {read}",
        bound(&own)
    );
    assert!(
        read <= promised,
        "a load of a {events}-event ledger, whose file only loads of it wrote, read {read} records, past {promised}"
    );
}

/// Round 3's B2, by ledger: one file written by a load of a large ledger, then read for another ledger. The
/// header names the ledger it was written for, so for another it reads as none.
#[test]
fn a_header_of_another_ledger_is_read_as_none() {
    let t = Team::new(|s| s);
    let other = Team::new(|s| s);
    grow(&t.a, &[&t.dev_a, &t.dev_b], 6);
    grow(&other.a, &[&other.dev_a, &other.dev_b], 6);
    let (mine, theirs) = (ledger_of(&t.a), ledger_of(&other.a));
    assert_ne!(mine, theirs);
    let file = t.root.path().join("records").join("checks");
    let secret = [10u8; 32];
    {
        let checks = Checks::at(&secret, file.clone());
        checks.load(&theirs, 100_000);
        State::load(
            &Cached::with_checks(&GitRefs::open(&other.a), Some(&checks)),
            None,
        )
        .unwrap();
        assert!(!checks.is_empty());
    }
    let same = Checks::at(&secret, file.clone());
    same.load(&theirs, 0);
    assert!(!same.is_empty(), "the ledger it was written for reads it");
    let checks = Checks::at(&secret, file.clone());
    checks.load(&mine, 0);
    assert!(
        checks.is_empty(),
        "another ledger's header was taken: {} records read",
        checks.len()
    );
}

/// Round 3's B7. P344: "Only the secret's holder can raise the bound." A header whose bound is a writer's own,
/// 1,000,000, under a MAC they made without the secret, over 100,000 junk entries: the load reads none of them.
/// (Draft 17's tests passed with the header's MAC unchecked, mutant `bound_unsigned`.)
#[test]
fn r3_b7_a_bound_raised_without_the_secret_is_not_taken() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 10);
    let store = GitRefs::open(a);
    let file = t.root.path().join("records").join("checks");
    let secret = [6u8; 32];
    let (events, ledger) = {
        let checks = Checks::at(&secret, file.clone());
        let state = State::load(&Cached::with_checks(&store, Some(&checks)), None).unwrap();
        (state.events.len(), state.ledger.genesis().id)
    };
    let mut out = client::hmac::sha256(&[0x77; 32], b"not the user's secret").to_vec();
    out.extend_from_slice(&1_000_000u64.to_be_bytes());
    out.extend_from_slice(&junk(0, 100_000));
    std::fs::write(&file, &out).unwrap();
    let checks = Checks::at(&secret, file.clone());
    checks.load(&ledger, events);
    let read = checks.len();
    eprintln!("a forged bound of 1,000,000 over 100,000 junk entries: the load read {read}");
    assert!(
        read <= (events * 4).max(1 << 16),
        "read {read} records under a bound the secret never made"
    );
}

/// Round 3's B9: where no directory is reached by its handle (other Unixes, Linux without `/proc`), draft 17
/// wrote the records file only in place, and only where it started as this secret's: junk there was never
/// written anew, so every load checked every signature until the user removed it, against P295. Now it is
/// written over in place whatever it starts with, a plain file with one name and no link, so the junk costs one
/// check of each signature, once (P382).
#[test]
fn junk_in_the_records_file_is_written_over_where_files_are_written_in_place() {
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 10);
    let store = GitRefs::open(a);
    let file = t.root.path().join("records").join("checks");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"junk, as whoever writes the cache can leave").unwrap();
    let secret = [4u8; 32];
    let load = || {
        let checks = Checks::at(&secret, file.clone()).in_place();
        let state = State::load(&Cached::with_checks(&store, Some(&checks)), None).unwrap();
        let checked = state
            .events
            .iter()
            .filter(|l| state.ledger.verified(&l.id).is_some())
            .count();
        (checked, state.events.len(), checks.notes())
    };
    let (checked, events, notes) = load();
    assert_eq!(checked, events);
    assert!(notes.is_empty(), "{notes:?}");
    let (again, _, notes) = load();
    assert_eq!(
        again, 0,
        "the junk made the next load check every signature again: {notes:?}"
    );
    assert_eq!(
        files_in(file.parent().unwrap()),
        vec!["checks".to_string()],
        "written in place, nothing beside it"
    );
}

/// Round 3's note: a directory of the cache that another process holds, sharing nothing, can't be opened, and
/// draft 17 told the user to remove it to keep records again, though it was only held. Now the load says it
/// checks every signature while it can't open it, and once it is let go the next load keeps records, saying
/// nothing (P383).
#[cfg(windows)]
#[test]
fn a_directory_held_is_said_as_held_not_to_be_removed() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Team::new(|s| s);
    let a = &t.a;
    grow(a, &[&t.dev_a, &t.dev_b], 6);
    status(&t.dev_a, a);
    grow(a, &[&t.dev_a, &t.dev_b], 2);
    // FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, sharing nothing.
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(0x0200_0000 | 0x0020_0000)
        .open(checks_dir(a))
        .unwrap();
    let (out, err) = status(&t.dev_a, a);
    drop(held);
    assert_eq!(out, plainly(&t.dev_a, a));
    assert!(err.contains("can't be opened"), "{err}");
    assert!(
        !err.contains("remove it"),
        "a directory only held was said to need removing: {err}"
    );
    let before = records(&records_file(a)).len();
    let (_, quiet) = status(&t.dev_a, a);
    assert!(!quiet.contains("records"), "{quiet}");
    assert!(records(&records_file(a)).len() > before);
}
