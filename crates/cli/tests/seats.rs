//! The seat a key speaks for, end to end (P439, P446 to P449): the setting belongs to a ledger and a key,
//! `RATCHET_SEAT` names it wherever the key signs or a sync reads it, the seats file reads as people write
//! it and loses nothing to writers at once, readying never fails after its share is published, and a share
//! from another seat is noted once in a clone, by whichever command first sees it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

mod common;

use common::{Team, Who};

fn with_flow(s: String) -> String {
    s.replace(
        "[plugins]\ngit = \"\"\n",
        "[plugins]\ngit = \"\"\nflow = \"\"\n",
    )
}

/// `intent ready <issue> --agent <key>`, pushed, with `events` events and a criterion.
fn ready_args<'a>(issue: &'a str, key: &'a str, events: &'a str) -> Vec<&'a str> {
    vec![
        "--push",
        "origin",
        "intent",
        "ready",
        issue,
        "--agent",
        key,
        "--names",
        "*",
        "--events",
        events,
        "--criteria",
        "Logging in works",
    ]
}

/// A commit on a branch of its own in a team's first clone, proposed by `who` and pushed: the proposal's
/// id, or the refusal.
fn tries(t: &Team, who: &Who, branch: &str, file: &str) -> Result<String, String> {
    let a = &t.a;
    common::git(a, &["checkout", "--quiet", "-B", branch, "main"]);
    common::write(&a.join(file), &format!("{branch}\n"));
    common::git(a, &["add", "."]);
    common::git(a, &["commit", "--quiet", "-m", &format!("change {file}")]);
    let out = who.run(a, &["--push", "origin", "propose"]);
    common::git(a, &["checkout", "--quiet", "main"]);
    let out = out?;
    common::git(a, &["push", "--quiet", "origin", branch]);
    Ok(common::id_after(&out, "proposed "))
}

fn cut(s: &str) -> String {
    s.chars().take(500).collect()
}

/// The ledger of a team's first clone, as the seats file names it: its genesis id in full hex.
fn ledger_of(t: &Team) -> String {
    let state = client::state::State::load(&client::store::GitRefs::open(&t.a), None).unwrap();
    client::hex::digest(&state.lid())
}

/// The agent's key made ready by dev/a for ENG-9, and by dev/b, synced, for ENG-10, so it holds a share
/// from each seat: unset, it is split by seat.
fn both_seats(t: &Team) -> (Who, String) {
    let (agent, key) = t.extra["agent"].clone();
    t.dev_a.ok(&t.a, &ready_args("ENG-9", &key, "20"));
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(&t.b, &ready_args("ENG-10", &key, "20"));
    t.dev_a.ok(&t.a, &["sync"]);
    (agent, key)
}

/// R9-3 of K1's ninth round, ported (P446): the seats file named a seat by name for a key on every ledger,
/// where a seat's name is its ledger's own. Set to dev/a for team one, the agent's key signed nothing on team
/// two, and once team two's dev/a, another member's key, made it a share, its work there went under that
/// share, though nobody on team two had set anything. Now the setting is the ledger's and the key's: on team
/// two the key names no seat, signs under dev/b's share, its only one, and once team two's dev/a makes it a
/// share is split by seat until someone on team two sets it; team one's setting stays. Outside a ledger,
/// `key seat` and `key new --seat` refuse, saying why, and make nothing.
#[test]
fn a_seat_setting_belongs_to_the_ledger_it_was_made_on() {
    let t1 = Team::new(with_flow);
    let t2 = Team::new(with_flow);
    let (agent, key) = t1.extra["agent"].clone();
    t1.dev_a.ok(&t1.a, &ready_args("ENG-9", &key, "20"));
    let set = agent.ok(&t1.a, &["key", "seat", "dev/a"]);
    assert!(set.contains("speaks for seat `dev/a`"), "{set}");
    assert!(tries(&t1, &agent, "one", "src/one.txt").is_ok());
    let unset = agent.ok(&t2.a, &["key", "seat"]);
    assert!(
        unset.contains("names no seat"),
        "team two's ledger has no setting: {unset}"
    );
    t2.dev_b.ok(&t2.b, &["sync"]);
    t2.dev_b.ok(&t2.b, &ready_args("ENG-9", &key, "20"));
    let before = tries(&t2, &agent, "two", "src/two.txt");
    assert!(
        before.is_ok(),
        "on team two, under dev/b's share: {before:?}"
    );
    t2.dev_a.ok(&t2.a, &["sync"]);
    t2.dev_a.ok(&t2.a, &ready_args("ENG-10", &key, "20"));
    let after = tries(&t2, &agent, "three", "src/three.txt").unwrap_err();
    assert!(
        after.contains("`ratchet key seat") && !after.contains("speaks for seat `dev/a`"),
        "split by seat on team two, where nothing is set: {}",
        cut(&after)
    );
    agent.ok(&t2.a, &["key", "seat", "dev/b"]);
    assert!(tries(&t2, &agent, "four", "src/four.txt").is_ok());
    let one = agent.ok(&t1.a, &["key", "seat"]);
    let two = agent.ok(&t2.a, &["key", "seat"]);
    assert!(one.contains("speaks for seat `dev/a`"), "{one}");
    assert!(two.contains("speaks for seat `dev/b`"), "{two}");
    // Outside a ledger.
    let r = t1.root.path();
    let outside = agent.fails(r, &["key", "seat", "dev/a"]);
    assert!(outside.contains("ledger"), "{outside}");
    let fresh = t1
        .dev_a
        .fails(r, &["key", "new", "--name", "bot", "--seat", "dev/a"]);
    assert!(fresh.contains("ledger"), "{fresh}");
    assert!(
        !t1.dev_a.config.join("keys").join("bot.key").exists(),
        "no key is made where its seat can't be set"
    );
    let nowhere = agent.fails(&t1.a, &["key", "seat", "dev/z"]);
    assert!(
        nowhere.contains("no seat") && nowhere.contains("dev/a"),
        "{nowhere}"
    );
}

/// R9-4 of K1's ninth round, ported (P447): sync read the seats file alone, so on the agent's machine, where
/// only `RATCHET_SEAT` named its key's seat, the agent signed under dev/a's share while its own sync said the
/// key was split by seat and never noted dev/b's share. Now a sync reads `RATCHET_SEAT` for the key it signs
/// with as signing does: no split, and dev/b's share noted once as one it doesn't speak for (P449).
#[test]
fn ratchet_seat_names_the_seat_a_sync_reads_as_signing_does() {
    let t = Team::new(with_flow);
    let (agent, _) = both_seats(&t);
    let by_env = agent.with("RATCHET_SEAT", "dev/a");
    let synced = by_env.ok(&t.a, &["sync"]);
    assert!(
        !synced.contains("`ratchet key seat")
            && !synced.contains("split by seat")
            && synced.contains("which it doesn't speak for"),
        "the sync reads the key as dev/a's, and notes dev/b's share: {}",
        cut(&synced)
    );
    let p = tries(&t, &by_env, "env", "src/login.txt");
    assert!(
        p.is_ok(),
        "RATCHET_SEAT=dev/a signs under dev/a's share: {p:?}"
    );
    let again = by_env.ok(&t.a, &["sync"]);
    assert!(
        !again.contains("split by seat") && !again.contains("which it doesn't speak for"),
        "and notes it once: {}",
        cut(&again)
    );
}

/// R9-8 of K1's ninth round, ported (P448): the seats file as people write it. Each form is the agent's file,
/// with dev/a's and dev/b's shares for its key, so unset is split by seat. Plain, CRLF with a comment, a
/// UTF-8 byte-order mark and the key's hex in capitals read as dev/a, and the agent signs; UTF-16 (as
/// PowerShell 5's `Out-File` writes), a directory in its place and draft 9's flat form are errors naming the
/// file, never unset; a key named twice is an error for signing, which `key seat <seat>` and `key seat
/// --unset` repair by rewriting that key's entries.
#[test]
fn a_seats_file_reads_as_people_write_it() {
    let t = Team::new(with_flow);
    let (agent, key) = both_seats(&t);
    let lid = ledger_of(&t);
    let path = agent.config.join("seats.toml");
    let line = format!("\"{key}\" = \"dev/a\"");
    let head = format!("[ledger.{lid}]");
    let upper = format!(
        "{head}\n\"ed25519:{}\" = \"dev/a\"\n",
        key.trim_start_matches("ed25519:").to_uppercase()
    );
    let utf16: Vec<u8> = [0xFFu8, 0xFE]
        .into_iter()
        .chain(
            format!("{head}\r\n{line}\r\n")
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        )
        .collect();
    let reads: Vec<(&str, Vec<u8>)> = vec![
        ("plain", format!("{head}\n{line}\n").into_bytes()),
        (
            "crlf",
            format!("# mine\r\n{head}\r\n{line}\r\n").into_bytes(),
        ),
        ("bom", format!("\u{feff}{head}\n{line}\n").into_bytes()),
        ("upper", upper.into_bytes()),
    ];
    for (n, (name, bytes)) in reads.iter().enumerate() {
        std::fs::write(&path, bytes).unwrap();
        let shown = agent.run(&t.a, &["key", "seat"]);
        let p = tries(&t, &agent, &format!("form-{n}"), &format!("src/f{n}.txt"));
        eprintln!(
            "{name}: {}\n  propose {}",
            cut(&format!("{shown:?}")),
            cut(&format!("{p:?}"))
        );
        assert!(
            shown
                .as_ref()
                .is_ok_and(|s| s.contains("speaks for seat `dev/a`")),
            "{name}: {shown:?}"
        );
        assert!(p.is_ok(), "{name}: {p:?}");
    }
    let unread: Vec<(&str, Vec<u8>)> =
        vec![("utf16", utf16), ("flat", format!("{line}\n").into_bytes())];
    for (n, (name, bytes)) in unread.iter().enumerate() {
        std::fs::write(&path, bytes).unwrap();
        let shown = agent.fails(&t.a, &["key", "seat"]);
        let p = tries(&t, &agent, &format!("bad-{n}"), &format!("src/b{n}.txt")).unwrap_err();
        eprintln!("{name}: {}\n  propose {}", cut(&shown), cut(&p));
        assert!(shown.contains("seats.toml"), "{name}: {shown}");
        assert!(p.contains("seats.toml"), "{name}: {p}");
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir_all(&path).unwrap();
    let shown = agent.fails(&t.a, &["key", "seat"]);
    let p = tries(&t, &agent, "dir", "src/dir.txt").unwrap_err();
    assert!(
        shown.contains("seats.toml") && p.contains("seats.toml"),
        "{shown}\n{p}"
    );
    std::fs::remove_dir(&path).unwrap();
    // A key twice: an error for signing, repaired by setting it, or by unsetting it.
    for fix in [
        &["key", "seat", "dev/a"][..],
        &["key", "seat", "--unset"][..],
    ] {
        std::fs::write(&path, format!("{head}\n{line}\n\"{key}\" = \"dev/b\"\n")).unwrap();
        let p = tries(&t, &agent, "twice", "src/twice.txt").unwrap_err();
        assert!(p.contains("twice") && p.contains("seats.toml"), "{p}");
        let fixed = agent.ok(&t.a, fix);
        eprintln!("twice, then {fix:?}: {}", cut(&fixed));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.matches(key.as_str()).count() <= 1, "{text}");
        let p = tries(&t, &agent, "fixed", "src/fixed.txt");
        if fix.contains(&"--unset") {
            assert!(
                p.is_err_and(|e| e.contains("`ratchet key seat")),
                "unset, split by seat"
            );
        } else {
            assert!(p.is_ok(), "{p:?}");
        }
    }
}

/// R9-8's race, ported (P448): the seats file was read, changed and written whole, with no lock and no
/// rename, so eight writers at once, each setting its own key, lost 140 of 160 lines, and a reader of a key
/// set before saw it unset in 14 of 800 reads. Now each write is made under a lock, to a file renamed into
/// place: no line is lost, and no read sees the set key unset.
#[test]
fn eight_writers_at_once_lose_no_seat_and_no_reader_sees_one_unset() {
    let t = Team::new(with_flow);
    let root = t.root.path();
    let who = Who::new(root, "racer");
    let keys: Vec<String> = (0..8)
        .map(|i| Who::new(root, &format!("k{i}")).new_key(root))
        .collect();
    let fixed = Who::new(root, "fixed").new_key(root);
    who.ok(&t.a, &["key", "seat", "dev/a", "--public", &fixed]);
    let rounds = std::env::var("SEAT_RACE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6usize);
    let (mut lost, mut unset, mut reads, mut failed) = (0usize, 0usize, 0usize, 0usize);
    for _ in 0..rounds {
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(keys.len() + 1));
        let mut hands = Vec::new();
        for k in &keys {
            let (who, k, barrier, dir) = (who.clone(), k.clone(), barrier.clone(), t.a.clone());
            hands.push(std::thread::spawn(move || {
                barrier.wait();
                who.run(&dir, &["key", "seat", "dev/b", "--public", &k])
                    .is_ok()
            }));
        }
        let (reader, dir, f, b2) = (who.clone(), t.a.clone(), fixed.clone(), barrier.clone());
        let read = std::thread::spawn(move || {
            b2.wait();
            let mut out = (0usize, 0usize, 0usize);
            for _ in 0..16 {
                match reader.run(&dir, &["key", "seat", "--public", &f]) {
                    Ok(s) => {
                        out.0 += 1;
                        if !s.contains("speaks for seat `dev/a`") {
                            out.1 += 1;
                        }
                    }
                    Err(_) => out.2 += 1,
                }
            }
            out
        });
        let wrote = hands
            .into_iter()
            .map(|h| h.join().unwrap())
            .filter(|ok| !ok)
            .count();
        let (r, u, e) = read.join().unwrap();
        reads += r;
        unset += u;
        failed += e + wrote;
        let text = std::fs::read_to_string(who.config.join("seats.toml")).unwrap_or_default();
        lost += keys.iter().filter(|k| !text.contains(k.as_str())).count();
        for k in &keys {
            who.ok(&t.a, &["key", "seat", "--unset", "--public", k]);
        }
    }
    eprintln!(
        "{rounds} rounds: lines lost {lost}; reads {reads}, unset {unset}; commands failed {failed}"
    );
    assert_eq!((lost, unset, failed), (0, 0, 0));
}

/// R9-8's readying, ported (P448): readying set the key's seat after its share was published, so where the
/// seats file couldn't be written (here a directory in its place) the command failed after the share was
/// signed and pushed. Now readying sets the seat before it publishes; where it can't, it publishes and notes
/// why, naming the command that sets it.
#[test]
fn readying_never_fails_after_its_share_is_published() {
    let t = Team::new(with_flow);
    let (a, r) = (&t.a, t.root.path());
    let made = t.dev_a.ok(r, &["key", "new", "--name", "bot"]);
    let bot = made
        .lines()
        .find_map(|l| l.strip_prefix("public key: "))
        .unwrap()
        .trim()
        .to_string();
    std::fs::create_dir_all(t.dev_a.config.join("seats.toml")).unwrap();
    let out = t.dev_a.run(a, &ready_args("ENG-9", &bot, "20"));
    let state = client::state::State::load(&client::store::GitRefs::open(a), None).unwrap();
    let view = state.view().unwrap();
    let held = state
        .key_shares(&view, &client::keys::parse_public(&bot).unwrap())
        .len();
    eprintln!(
        "readying: {}\nthe key's live shares after: {held}",
        cut(&format!("{out:?}"))
    );
    assert_eq!(held, 1);
    let out = out.unwrap();
    assert!(
        out.contains("seats.toml") && out.contains("ratchet key seat dev/a --name bot"),
        "{out}"
    );
    // Set where it can be: before publishing.
    std::fs::remove_dir(t.dev_a.config.join("seats.toml")).unwrap();
    let made = t.dev_a.ok(r, &["key", "new", "--name", "bot2"]);
    let bot2 = made
        .lines()
        .find_map(|l| l.strip_prefix("public key: "))
        .unwrap()
        .trim()
        .to_string();
    let out = t.dev_a.ok(a, &ready_args("ENG-10", &bot2, "20"));
    let set = out.find("speaks for seat `dev/a`").unwrap_or(usize::MAX);
    let signing = out.find("signing share").unwrap_or(0);
    assert!(
        set < signing,
        "the seat is set before the share is signed: {out}"
    );
}

/// Whether a command's output notes a share from a seat the key doesn't speak for.
fn noted(s: &str) -> bool {
    s.contains("which it doesn't speak for")
}

/// R9-2 of K1's ninth round, ported (P449): "noted once, at the sync that brings it" never happened where
/// another command brought the share, as every `--push` pulls first. dev/a's machine names the agent key's
/// seat, dev/a; dev/b makes the key a share. dev/a's next command to touch the remote is a ready for another
/// key, pushed: it notes dev/b's share. The syncs after it, each a new process, note nothing, as what was
/// noted is kept beside the clone's store. A fresh clone of the same remote notes it once again, at its first
/// sync, and never after.
#[test]
fn a_share_from_another_seat_is_noted_once_whichever_command_brings_it() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    t.dev_a.ok(a, &ready_args("ENG-9", &agent_key, "20"));
    t.dev_a
        .ok(a, &["key", "seat", "dev/a", "--public", &agent_key]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &ready_args("ENG-10", &agent_key, "20"));
    let other = Who::new(t.root.path(), "other").new_key(t.root.path());
    let readied = t.dev_a.ok(a, &ready_args("ENG-11", &other, "20"));
    let first = t.dev_a.ok(a, &["sync"]);
    let second = t.dev_a.ok(a, &["sync"]);
    eprintln!(
        "the ready, pushed: {}\nfirst sync after: {}\nsecond: {}",
        cut(&readied),
        cut(&first),
        cut(&second)
    );
    assert!(
        noted(&readied),
        "noted by the push that brought it: {readied}"
    );
    assert!(
        !noted(&first) && !noted(&second),
        "and never again: {first}\n{second}"
    );
    let d = t.root.path().join("d");
    common::git(t.root.path(), &["clone", "--quiet", "remote.git", "d"]);
    common::git(&d, &["remote", "set-url", "origin", "../remote.git"]);
    let fresh = t.dev_a.ok(&d, &["sync"]);
    let again = t.dev_a.ok(&d, &["sync"]);
    eprintln!(
        "a fresh clone's first sync: {}\nits second: {}",
        cut(&fresh),
        cut(&again)
    );
    assert!(noted(&fresh), "a fresh clone notes it once again: {fresh}");
    assert!(!noted(&again), "{again}");
}

/// The share `intent show` names for an intent.
fn share_of(t: &Team, issue: &str) -> String {
    let shown = t.dev_a.ok(&t.a, &["intent", "show", issue]);
    shown
        .split(": share ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .to_string()
}

/// R9-5 of K1's ninth round, ported (P450): `Me::find_as` signs a key holding a seat under it whatever the
/// setting says, but `ratchet unshare` read the setting anyway: with `RATCHET_SEAT=dev/b`, dev/a's unshare of
/// its own seat's share was refused as not above it, and with `nobody`, as no seat here. Now a member's
/// unshare signs under its seat with each setting: `RATCHET_SEAT` naming another seat or none of the
/// ledger's, the seats file naming another seat for the member's own key, and nothing set.
#[test]
fn a_members_unshare_signs_under_its_seat_whatever_the_setting_says() {
    let t = Team::new(with_flow);
    let a = &t.a;
    let mut cases: Vec<(&str, Who)> = vec![
        ("RATCHET_SEAT=dev/b", t.dev_a.with("RATCHET_SEAT", "dev/b")),
        (
            "RATCHET_SEAT=nobody",
            t.dev_a.with("RATCHET_SEAT", "nobody"),
        ),
    ];
    t.dev_a.ok(a, &["key", "seat", "dev/b"]);
    cases.push(("the file, dev/b", t.dev_a.clone()));
    for (n, (setting, who)) in cases.iter().enumerate() {
        let key = Who::new(t.root.path(), &format!("unshare{n}")).new_key(t.root.path());
        let issue = format!("ENG-{}", 20 + n);
        t.dev_a.ok(a, &ready_args(&issue, &key, "20"));
        let share = share_of(&t, &issue);
        let out = who.run(a, &["--push", "origin", "unshare", &share]);
        eprintln!("{setting}: {}", cut(&format!("{out:?}")));
        assert!(out.is_ok(), "{setting}: {out:?}");
    }
    t.dev_a.ok(a, &["key", "seat", "--unset"]);
    let key = Who::new(t.root.path(), "unshare-unset").new_key(t.root.path());
    t.dev_a.ok(a, &ready_args("ENG-30", &key, "20"));
    let share = share_of(&t, "ENG-30");
    let out = t.dev_a.run(a, &["--push", "origin", "unshare", &share]);
    assert!(out.is_ok(), "unset: {out:?}");
}

const CHECKS: &str = "# Acceptance checks: ENG-10\n\n\
    - **C1** (unit test) The login fix is in the tree, run: `git ls-files --error-unmatch src/login.txt`\n\
    - **C2** (inspection) The login page reads well on a narrow window\n";

/// R9-10 (a) of K1's ninth round (P414, P439, P452): the summary's other shares read every seat's, so where
/// dev/b's share for the agent key named dev/a's and listed C1 and C2, the agent's proposal under dev/a's
/// share, on a machine where the key speaks for dev/a, was said on a member's sync to be "bound to none of
/// ENG-10's check(s) C1, C2", as if that share were newer. Now another seat's share is never newer and never
/// makes a proposal bound to none of its checks: the note says it is another seat's, which never takes the
/// key's work, and that where nothing names the key's seat the key is split by seat.
#[test]
fn a_members_sync_never_reads_another_seats_share_as_one_a_proposal_sheds() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (agent, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    t.dev_a.ok(a, &ready_args("ENG-9", &agent_key, "20"));
    t.dev_b.ok(b, &["sync"]);
    let mut ten = ready_args("ENG-10", &agent_key, "20");
    ten.extend(["--checks", checks.to_str().unwrap()]);
    t.dev_b.ok(b, &ten);
    t.dev_a.ok(a, &["sync"]);
    agent.ok(a, &["key", "seat", "dev/a"]);
    let p = tries(&t, &agent, "agent-work", "src/login.txt").unwrap();
    // A member's sync that brings the proposal: dev/b's, in its own clone.
    let synced = t.dev_b.ok(b, &["sync"]);
    eprintln!(
        "dev/b's sync after the agent's proposal {p}: {}",
        cut(&synced)
    );
    assert!(!synced.contains("is bound to none"), "{synced}");
    assert!(
        synced.contains("from seat dev/b") && synced.contains("split by seat"),
        "the note says it is another seat's: {synced}"
    );
}

/// P455 (A905): the summary showed another seat's share only where it was live with events left, so where
/// dev/b's share for the agent key, listing C1 and C2, was cut and dev/a's share named it, a member's sync
/// said nothing of the checks the agent's proposal under dev/a's share leaves behind, though the draft of
/// dev/a's share noted them as left behind (P421, B54). Now the newest of every seat's shares the
/// proposal's share names, run out or cut, is shown, and the sync says the proposal is bound to none of
/// ENG-10's checks, as that share was cut.
#[test]
fn a_members_sync_says_what_another_seats_cut_share_leaves_behind() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (agent, agent_key) = t.extra["agent"].clone();
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    t.dev_b.ok(b, &["sync"]);
    let mut ten = ready_args("ENG-10", &agent_key, "20");
    ten.extend(["--checks", checks.to_str().unwrap()]);
    t.dev_b.ok(b, &ten);
    t.dev_a.ok(a, &["sync"]);
    let share = share_of(&t, "ENG-10");
    t.dev_b.ok(b, &["--push", "origin", "unshare", &share]);
    t.dev_a.ok(a, &["sync"]);
    let readied = t.dev_a.ok(a, &ready_args("ENG-9", &agent_key, "20"));
    eprintln!("dev/a readies ENG-9: {}", cut(&readied));
    agent.ok(a, &["key", "seat", "dev/a"]);
    let p = tries(&t, &agent, "agent-work", "src/login.txt").unwrap();
    let synced = t.dev_b.ok(b, &["sync"]);
    eprintln!(
        "dev/b's sync after the agent's proposal {p}: {}",
        cut(&synced)
    );
    assert!(
        synced.contains("is bound to none of ENG-10's check(s) C1, C2")
            && synced.contains("was cut"),
        "the sync says what the cut share leaves behind: {synced}"
    );
}

/// A key made in `who`'s config by name: its public half.
fn named_key(t: &Team, who: &Who, name: &str) -> String {
    let made = who.ok(t.root.path(), &["key", "new", "--name", name]);
    made.lines()
        .find_map(|l| l.strip_prefix("public key: "))
        .unwrap()
        .trim()
        .to_string()
}

/// A pre-receive hook on the team's remote that, where `reject-once` is beside it, renames it `rejecting`,
/// waits `secs` and declines the push; else accepts.
fn declining_hook(t: &Team, secs: u32) {
    let hook = t.remote.join("hooks").join("pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        format!(
            "#!/bin/sh\nif mv reject-once rejecting 2>/dev/null; then sleep {secs}; echo declined >&2; exit 1; fi\nexit 0\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn wait_for(path: &std::path::Path) -> bool {
    for _ in 0..600 {
        if path.exists() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

fn live_shares(t: &Team, key: &str) -> usize {
    let state = client::state::State::load(&client::store::GitRefs::open(&t.a), None).unwrap();
    let view = state.view().unwrap();
    state
        .key_shares(&view, &client::keys::parse_public(key).unwrap())
        .len()
}

/// R10-2 of K1's tenth round, ported (P457): where publishing failed, readying took the key's seat back
/// whatever its line said by then. (A) dev/a readies ENG-9 for its key `bot`; while the push waits on the
/// remote, which then declines it, dev/a sets bot's seat to dev/b by hand: the failed ready took that
/// setting away. (B) dev/a readies ENG-10 for `bot2`, declined after a wait; meanwhile a second ready, ENG-11
/// for bot2, finds the seat set and publishes: the first's take-back left bot2's published share with no
/// seat set on the machine that holds it. Now the line is taken back only where it still names the seat the
/// ready set and nothing has written it or relied on it since: (A) keeps dev/b, (B) keeps dev/a and says
/// so, naming `ratchet key seat --unset`; and (C), a ready declined with nothing else run, takes it back.
#[test]
fn readying_takes_back_only_the_seat_it_set_and_nothing_relied_on() {
    let t = Team::new(with_flow);
    let a = t.a.clone();
    declining_hook(&t, 6);
    let reject = t.remote.join("reject-once");
    let rejecting = t.remote.join("rejecting");
    // (A)
    let bot = named_key(&t, &t.dev_a, "bot");
    std::fs::write(&reject, "").unwrap();
    let (who, dir, k) = (t.dev_a.clone(), a.clone(), bot.clone());
    let first = std::thread::spawn(move || who.run(&dir, &ready_args("ENG-9", &k, "20")));
    assert!(wait_for(&rejecting), "the push reached the hook");
    t.dev_a.ok(&a, &["key", "seat", "dev/b", "--name", "bot"]);
    let failed = first.join().unwrap();
    let after = t.dev_a.ok(&a, &["key", "seat", "--name", "bot"]);
    std::fs::remove_file(&rejecting).unwrap();
    eprintln!(
        "(A) the ready: {}\n  after: {}",
        cut(&format!("{failed:?}")),
        cut(&after)
    );
    assert!(failed.is_err(), "the push was declined");
    assert!(
        after.contains("speaks for seat `dev/b`"),
        "the hand-made setting stays: {after}"
    );
    // (B)
    let bot2 = named_key(&t, &t.dev_a, "bot2");
    std::fs::write(&reject, "").unwrap();
    let (who, dir, k) = (t.dev_a.clone(), a.clone(), bot2.clone());
    let first = std::thread::spawn(move || who.run(&dir, &ready_args("ENG-10", &k, "20")));
    assert!(wait_for(&rejecting), "the push reached the hook");
    let second = t.dev_a.run(&a, &ready_args("ENG-11", &bot2, "20"));
    let failed = first.join().unwrap();
    let after = t.dev_a.ok(&a, &["key", "seat", "--name", "bot2"]);
    std::fs::remove_file(&rejecting).unwrap();
    t.dev_a.ok(&a, &["sync"]);
    let held = live_shares(&t, &bot2);
    eprintln!(
        "(B) the second ready: {}\n  the first: {}\n  bot2's seat after: {}\n  bot2's live shares: {held}",
        cut(&format!("{second:?}")),
        cut(&format!("{failed:?}")),
        cut(&after)
    );
    assert!(second.is_ok(), "the second ready publishes");
    assert_eq!(held, 1);
    assert!(
        after.contains("speaks for seat `dev/a`"),
        "the published share's seat stays: {after}"
    );
    let failed = failed.unwrap_err();
    assert!(
        failed.contains("stays set") && failed.contains("ratchet key seat --unset --name bot2"),
        "{failed}"
    );
    // (C)
    let bot3 = named_key(&t, &t.dev_a, "bot3");
    std::fs::write(&reject, "").unwrap();
    let failed = t.dev_a.run(&a, &ready_args("ENG-12", &bot3, "20"));
    let after = t.dev_a.ok(&a, &["key", "seat", "--name", "bot3"]);
    eprintln!(
        "(C) the ready: {}\n  after: {}",
        cut(&format!("{failed:?}")),
        cut(&after)
    );
    assert!(failed.unwrap_err().contains("taken back"));
    assert!(after.contains("names no seat"), "{after}");
}

/// R10-4 of K1's tenth round, ported (P459): the seats file was rewritten with each seat's name written raw,
/// so a hand-written line naming a seat by an escape, a backslash, a newline or a quote, read; the next
/// `ratchet key seat` for another key wrote it unescaped, and the file no longer read, so every key needing
/// a setting signed nothing until it was fixed by hand. Now every string is written TOML-escaped: around each
/// line the file is rewritten, still reads, and names the same seats.
#[test]
fn a_seats_file_rewritten_around_a_hand_written_line_still_reads() {
    let t = Team::new(with_flow);
    let (agent, key) = both_seats(&t);
    let lid = ledger_of(&t);
    let path = agent.config.join("seats.toml");
    let other = Who::new(t.root.path(), "other").new_key(t.root.path());
    let third = Who::new(t.root.path(), "third").new_key(t.root.path());
    let lines = [
        ("backslash", "\"dev\\\\x\"", "dev\\x"),
        ("newline", "\"dev\\nx\"", "dev\nx"),
        ("quote", "'dev\"x'", "dev\"x"),
        ("unicode escape", "\"dev\\u002Fb\"", "dev/b"),
    ];
    for (n, (name, written, seat)) in lines.iter().enumerate() {
        std::fs::write(
            &path,
            format!("[ledger.{lid}]\n\"{key}\" = \"dev/a\"\n\"{other}\" = {written}\n"),
        )
        .unwrap();
        let shown = agent.ok(&t.a, &["key", "seat", "--public", &other]);
        assert!(shown.contains(&format!("seat `{seat}`")), "{name}: {shown}");
        tries(&t, &agent, &format!("hw-a{n}"), &format!("src/hwa{n}.txt")).unwrap();
        agent.ok(&t.a, &["key", "seat", "dev/b", "--public", &third]);
        let text = std::fs::read_to_string(&path).unwrap();
        let after = tries(&t, &agent, &format!("hw-b{n}"), &format!("src/hwb{n}.txt"));
        eprintln!(
            "{name}: the file rewritten:\n{text}\n  the agent after: {}",
            cut(&format!("{after:?}"))
        );
        assert!(after.is_ok(), "{name}: the agent signs after the rewrite");
        let shown = agent.ok(&t.a, &["key", "seat", "--public", &other]);
        assert!(shown.contains(&format!("seat `{seat}`")), "{name}: {shown}");
        let mine = agent.ok(&t.a, &["key", "seat"]);
        assert!(mine.contains("seat `dev/a`"), "{name}: {mine}");
        let theirs = agent.ok(&t.a, &["key", "seat", "--public", &third]);
        assert!(theirs.contains("seat `dev/b`"), "{name}: {theirs}");
        std::fs::remove_file(&path).unwrap();
    }
}

/// R10-5 of K1's tenth round, ported (P460): a torn last line in `noted-shares`, as a crash mid-append
/// leaves, joined the next append to it, so that share was noted at one more sync. Now a newline is written
/// first where the file doesn't end in one: after a torn line the share is noted once, at the first sync,
/// and never after.
#[test]
fn a_torn_line_in_noted_shares_notes_a_share_once() {
    let t = Team::new(with_flow);
    let (a, b) = (&t.a, &t.b);
    let (_, agent_key) = t.extra["agent"].clone();
    t.dev_a.ok(a, &ready_args("ENG-9", &agent_key, "20"));
    t.dev_a
        .ok(a, &["key", "seat", "dev/a", "--public", &agent_key]);
    t.dev_b.ok(b, &["sync"]);
    t.dev_b.ok(b, &ready_args("ENG-10", &agent_key, "20"));
    assert!(noted(&t.dev_a.ok(a, &["sync"])));
    let dir = common::git(a, &["rev-parse", "--git-common-dir"]);
    let file = {
        let d = std::path::PathBuf::from(dir.trim());
        let d = if d.is_absolute() { d } else { a.join(d) };
        d.join("ratchet").join("noted-shares")
    };
    let text = std::fs::read_to_string(&file).unwrap();
    let torn: String = text.lines().next().unwrap().chars().take(70).collect();
    std::fs::write(&file, &torn).unwrap();
    let first = noted(&t.dev_a.ok(a, &["sync"]));
    let second = noted(&t.dev_a.ok(a, &["sync"]));
    let third = noted(&t.dev_a.ok(a, &["sync"]));
    let text = std::fs::read_to_string(&file).unwrap();
    eprintln!("after a torn line: noted {first} {second} {third}; the file:\n{text}");
    assert!(first && !second && !third, "noted {first} {second} {third}");
    assert!(text.starts_with(&format!("{torn}\n")), "{text}");
}

/// A third member seat, dev/c, beside dev/a and dev/b, held by the key the template had no seat for (`src`).
fn with_dev_c(s: String) -> String {
    let at = "[[seat]]\nname = \"ci\"\n";
    assert!(s.contains(at), "the template's CI seat");
    with_flow(s).replace(
        at,
        &format!(
            "[[seat]]\nname = \"dev/c\"\nkey = \"@SRC@\"\nmay_share = true\ncaps = [\"propose main\", \
             \"rule/approve main\", \"refine main\", \"oblige main\"]\n\n{at}"
        ),
    )
}

/// GONESEAT of K1's tenth-round compare (seed 1, world 87; P439, P455, P462): the summary read the newest of
/// the shares a proposal's share names across seats, so a seat's share run out, named by another seat's,
/// wasn't shown, and a member's sync never said the proposal was bound to none of its checks. dev/a readies
/// ENG-10 for the agent key with C1 and C2 and two events, which the agent's proposal signs; dev/c readies
/// ENG-11 for it with two events, which the agent's next proposal signs; dev/b readies ENG-12 for it, and the
/// agent proposes under that share. dev/b's sync says the proposal is bound to none of ENG-10's C1 and C2, its
/// share having run out: dev/a's newest of the shares dev/b's names, though dev/c's names it.
#[test]
fn a_members_sync_reads_each_seats_newest_share_before_a_proposals() {
    let t = Team::new(with_dev_c);
    let (a, b) = (&t.a, &t.b);
    let (agent, agent_key) = t.extra["agent"].clone();
    let dev_c = t.extra["src"].0.clone();
    let d = t.root.path().join("d");
    common::git(t.root.path(), &["clone", "--quiet", "remote.git", "d"]);
    common::git(&d, &["remote", "set-url", "origin", "../remote.git"]);
    common::write(&t.root.path().join("checks.md"), CHECKS);
    let checks = t.root.path().join("checks.md");
    let mut ten = ready_args("ENG-10", &agent_key, "2");
    ten.extend(["--checks", checks.to_str().unwrap()]);
    t.dev_a.ok(a, &ten);
    let first = tries(&t, &agent, "under-eng-10", "src/one.txt");
    assert!(first.is_ok(), "under ENG-10's share: {first:?}");
    dev_c.ok(&d, &["sync"]);
    let eleven = dev_c.ok(&d, &ready_args("ENG-11", &agent_key, "2"));
    eprintln!("dev/c readies ENG-11: {}", cut(&eleven));
    let second = tries(
        &t,
        &agent.with("RATCHET_SEAT", "dev/c"),
        "under-eng-11",
        "src/two.txt",
    );
    assert!(second.is_ok(), "under ENG-11's share: {second:?}");
    let more = tries(
        &t,
        &agent.with("RATCHET_SEAT", "dev/c"),
        "more-eng-11",
        "src/three.txt",
    );
    assert!(more.is_err(), "ENG-11's share has run out: {more:?}");
    t.dev_b.ok(b, &["sync"]);
    let twelve = t.dev_b.ok(b, &ready_args("ENG-12", &agent_key, "20"));
    eprintln!("dev/b readies ENG-12: {}", cut(&twelve));
    let p = tries(
        &t,
        &agent.with("RATCHET_SEAT", "dev/b"),
        "under-eng-12",
        "src/login.txt",
    )
    .unwrap();
    let synced = t.dev_b.ok(b, &["sync"]);
    let flow: Vec<&str> = synced.lines().filter(|l| l.starts_with("flow:")).collect();
    eprintln!("dev/b's sync after the agent's proposal {p}: {flow:#?}");
    assert!(
        synced.contains("is bound to none of ENG-10's check(s) C1, C2")
            && synced.contains("has run out"),
        "the sync says what dev/a's share, run out, leaves behind: {synced}"
    );
}

/// ENVFILE of K1's tenth-round compare (seed 1, world 2; P447, P448, P463): `RATCHET_SEAT` named the seat the
/// agent's key signed under without the seats file being read, but a sync read the file first, so with a bad
/// line in it the sync noted the file and read no key's choice, the variable's key included. The agent's file
/// has a bad line and names dev/a for its key; `RATCHET_SEAT=dev/b`. Now the sync notes the file and reads the
/// key's choice under dev/b, noting dev/a's share as one it doesn't speak for, and saying nothing of a split;
/// the agent signs under dev/b's share, as before. Without the variable the sync notes the file alone, and
/// signing refuses, naming it.
#[test]
fn ratchet_seat_is_read_at_a_sync_over_a_seats_file_that_cant_be_read() {
    let t = Team::new(with_flow);
    let (agent, key) = both_seats(&t);
    let lid = ledger_of(&t);
    let path = agent.config.join("seats.toml");
    std::fs::write(
        &path,
        format!("[ledger.{lid}]\n\"{key}\" = \"dev/a\"\nthis is no seat's line\n"),
    )
    .unwrap();
    let plain = agent.ok(&t.a, &["sync"]);
    eprintln!("unset: {}", cut(&plain));
    assert!(
        plain.contains("seats.toml") && !noted(&plain),
        "the file noted, and no key's choice read: {plain}"
    );
    let refused = tries(&t, &agent, "unset", "src/unset.txt").unwrap_err();
    assert!(refused.contains("seats.toml"), "{}", cut(&refused));
    let by_env = agent.with("RATCHET_SEAT", "dev/b");
    let synced = by_env.ok(&t.a, &["sync"]);
    eprintln!("RATCHET_SEAT=dev/b: {}", cut(&synced));
    assert!(
        synced.contains("seats.toml"),
        "the file is still noted: {synced}"
    );
    assert!(
        noted(&synced) && synced.contains("from seat dev/a") && !synced.contains("split by seat"),
        "the key's choice read under dev/b, dev/a's share noted: {synced}"
    );
    let p = tries(&t, &by_env, "env", "src/env.txt");
    assert!(p.is_ok(), "RATCHET_SEAT=dev/b signs: {p:?}");
}
