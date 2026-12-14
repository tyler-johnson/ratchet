//! GitHub approvals and the ledger, per team, offline: a fake GitHub holding one pull request's reviews,
//! and `ratchet github approvals` on each member's own machine. Mirrored, a member's own APPROVED review
//! at the exact head becomes their ledger approval, signed with their key, and the proposal lands by
//! `ratchet land`, a fast-forward GitHub reads as the pull request merged (the default landing). A review
//! on an older commit, by someone this machine doesn't mirror, or on the member's own voice's work counts
//! for nothing; a later request for changes is a veto, and a dismissal only says so. Off, nothing is read.
//! Reflected, ledger approvals show as a COMMENT review, never an approval. Through the signer, the
//! member's key waits on their yes, and a mirror key under their seat signs only approvals and vetoes. A
//! merge on GitHub onto a moved main is recorded as the landing only where the kernel matches it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use common::{Team, Who, git, write};
use ratchet_http::{Http, Log, Request, Response};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const API: &str = "https://api.github.com/repos/team/project";

/// What the fake GitHub holds: pull request 7's head, and its reviews; what was posted lands there too.
#[derive(Clone, Default)]
struct Hub {
    head: String,
    reviews: Vec<Value>,
    statuses: Vec<Value>,
}

fn serve(hub: &Arc<Mutex<Hub>>) -> (Arc<dyn Http>, Log) {
    let hub = hub.clone();
    common::fake(move |r: &Request| {
        let mut h = hub.lock().unwrap();
        let path = r.url.strip_prefix(API).unwrap_or(&r.url);
        let path = path.split_once('?').map_or(path, |(p, _)| p).to_string();
        let pr = json!({ "number": 7, "head": { "sha": h.head }, "base": { "ref": "main" } });
        let body = match (r.method.as_str(), path.as_str()) {
            ("GET", "/pulls") => json!([pr]),
            ("GET", "/pulls/7") => pr,
            ("GET", "/pulls/7/reviews") => json!(h.reviews),
            ("POST", "/pulls/7/reviews") => {
                let mut review = r.json().unwrap();
                review["id"] = json!(900 + h.reviews.len());
                review["state"] = json!("COMMENTED");
                h.reviews.push(review.clone());
                review
            }
            ("GET", p) if p.ends_with("/status") => json!({ "statuses": h.statuses }),
            ("POST", p) if p.starts_with("/statuses/") => {
                h.statuses.push(r.json().unwrap());
                json!({})
            }
            _ => {
                return Response {
                    status: 404,
                    body: "{}".into(),
                };
            }
        };
        Response {
            status: 200,
            body: body.to_string(),
        }
    })
}

fn review(id: u64, login: &str, state: &str, commit: &str) -> Value {
    json!({ "id": id, "user": { "login": login }, "state": state, "commit_id": commit, "body": "" })
}

/// A team whose `[github.approvals]` is `table`, each member's own login in a file of their own.
fn team(table: &str) -> Team {
    let table = table.to_string();
    let t = Team::new(move |s| {
        let s = s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nreview = \"\"\n",
        );
        format!("{s}\n[github.approvals]\n{table}\n")
    });
    write(
        &t.dev_a.config.join("github.toml"),
        "login = \"member-a\"\n",
    );
    write(
        &t.dev_b.config.join("github.toml"),
        "[repo.\"team/project\"]\nlogin = \"member-b\"\n",
    );
    t
}

fn github(who: &Who) -> Who {
    who.with("GITHUB_TOKEN", "placeholder-not-a-token")
        .with("GITHUB_REPOSITORY", "team/project")
}

fn approvals(
    who: &Who,
    dir: &std::path::Path,
    http: Arc<dyn Http>,
    extra: &[&str],
) -> Result<String, String> {
    let mut args = vec!["--push", "origin", "github", "approvals", "--once"];
    args.extend_from_slice(extra);
    github(who).run_with(
        dir,
        &args,
        Box::new(common::plugins(http, common::refusing())),
    )
}

fn ci_passes(t: &Team, branch: &str) {
    git(
        &t.c,
        &["fetch", "--quiet", "origin", &format!("+{branch}:{branch}")],
    );
    t.ci.ok(
        &t.c,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "pass",
            "--proposal",
            branch,
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
}

fn status(t: &Team, p: &str) -> String {
    t.dev_a.ok(&t.a, &["sync"]);
    t.dev_a.ok(&t.a, &["status", p])
}

#[test]
fn a_members_own_approval_at_the_head_is_their_voice_and_ratchet_lands_it() {
    let t = team("mode = \"mirror\"");
    let (p, sha) = t.propose_branch("feat", "feat.txt");
    ci_passes(&t, "feat");
    t.dev_b.ok(&t.b, &["sync"]);
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        reviews: vec![
            review(
                1,
                "member-b",
                "APPROVED",
                "0123456789abcdef0123456789abcdef01234567",
            ),
            review(2, "someone-else", "APPROVED", &sha),
            review(3, "member-a", "APPROVED", &sha),
        ],
        ..Hub::default()
    }));

    // b's only approval is of an older commit, and someone else's is nobody's voice here.
    let (http, log) = serve(&hub);
    let out = approvals(&t.dev_b, &t.b, http, &[]).unwrap();
    assert!(
        out.contains("not mirrored; approve again at the head"),
        "{out}"
    );
    assert!(status(&t, &p).contains("1 more `approve`"));
    assert!(common::sent(&log).iter().all(|r| r.method == "GET"));

    // a's own approval of a's own work: their voice's, so nothing is signed.
    let out = approvals(&t.dev_a, &t.a, serve(&hub).0, &[]).unwrap();
    assert!(out.contains("is your voice's work"), "{out}");

    // b approves the head on GitHub: b's machine signs b's approval with b's key.
    hub.lock()
        .unwrap()
        .reviews
        .push(review(4, "member-b", "APPROVED", &sha));
    let out = approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    assert!(
        out.contains(&format!("#7: mirror: approve {p} as dev/b")),
        "{out}"
    );
    assert!(
        out.contains("signing approve for `github` as dev/b"),
        "{out}"
    );
    let st = status(&t, &p);
    assert!(st.contains(": open"), "{st}");
    let out = approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    assert!(out.contains("approved already"), "{out}");

    // The default landing: ratchet lands, as a fast-forward of main to the pull request's head, which
    // GitHub reads as the pull request merged.
    let out = t.dev_a.ok(&t.a, &["land", &p]);
    assert!(out.contains("block"), "{out}");
    assert_eq!(common::git(&t.remote, &["rev-parse", "main"]), sha);
    assert!(status(&t, &p).contains(": landed"));
}

#[test]
fn a_later_request_for_changes_is_a_veto_and_a_dismissal_only_says_so() {
    let t = team("mode = \"mirror\"");
    let (p1, s1) = t.propose_branch("one", "one.txt");
    ci_passes(&t, "one");
    t.dev_b.ok(&t.b, &["sync"]);
    let hub = Arc::new(Mutex::new(Hub {
        head: s1.clone(),
        reviews: vec![review(1, "member-b", "APPROVED", &s1)],
        ..Hub::default()
    }));
    approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    assert!(status(&t, &p1).contains(": open"));
    hub.lock()
        .unwrap()
        .reviews
        .push(review(2, "member-b", "CHANGES_REQUESTED", &s1));
    let out = approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    assert!(
        out.contains("changes requested after your approval"),
        "{out}"
    );
    let st = status(&t, &p1);
    assert!(st.contains("veto") && !st.contains(": open"), "{st}");
    // Approving again on GitHub can't undo a veto: only a set-aside can.
    hub.lock()
        .unwrap()
        .reviews
        .push(review(3, "member-b", "APPROVED", &s1));
    let out = approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    assert!(
        out.contains("your veto on") && out.contains("stands"),
        "{out}"
    );

    // Anyone with write access can dismiss a review, so a dismissal is said, never signed.
    let (p2, s2) = t.propose_branch("two", "two.txt");
    ci_passes(&t, "two");
    t.dev_b.ok(&t.b, &["sync"]);
    {
        let mut h = hub.lock().unwrap();
        h.head = s2.clone();
        h.reviews = vec![review(5, "member-b", "APPROVED", &s2)];
    }
    approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    hub.lock().unwrap().reviews[0]["state"] = json!("DISMISSED");
    let out = approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    assert!(
        out.contains("was dismissed on GitHub, and stands on the ledger"),
        "{out}"
    );
    assert!(status(&t, &p2).contains(": open"));
}

#[test]
fn off_reads_nothing_and_reflect_shows_ledger_approvals_as_a_comment() {
    let t = team("mode = \"off\"");
    let (p, sha) = t.propose_branch("feat", "feat.txt");
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        reviews: vec![review(1, "member-b", "APPROVED", &sha)],
        ..Hub::default()
    }));
    let (http, log) = serve(&hub);
    let err = approvals(&t.dev_b, &t.b, http, &[]).unwrap_err();
    assert!(err.contains("mode is `off`"), "{err}");
    assert!(common::sent(&log).is_empty());

    // Another team reflects: b approves on the ledger, and CI's token shows it as a COMMENT review.
    let toml = t.a.join("ratchet.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    std::fs::write(
        &toml,
        text.replace("mode = \"off\"", "mode = \"reflect\"\nreflect = \"review\""),
    )
    .unwrap();
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(&t.b, &["approve", &p, "--push", "origin"]);
    t.dev_a.ok(&t.a, &["sync"]);
    let (http, log) = serve(&hub);
    let out = approvals(&t.dev_a, &t.a, http.clone(), &[]).unwrap();
    assert!(out.contains("#7: reflect: commented: dev/b"), "{out}");
    let out = approvals(&t.dev_a, &t.a, http, &[]).unwrap();
    assert!(out.contains("shown already"), "{out}");
    let posted: Vec<Value> = common::sent(&log)
        .iter()
        .filter(|r| r.method == "POST")
        .map(|r| r.json().unwrap())
        .collect();
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert_eq!(posted[0]["event"], "COMMENT");
    assert!(posted[0]["body"].as_str().unwrap().contains("`dev/b`"));
    assert!(
        common::sent(&log)
            .iter()
            .all(|r| !r.body.as_deref().unwrap_or("").contains("\"APPROVE\""))
    );
}

#[test]
fn a_merge_on_github_onto_a_moved_main_lands_only_where_the_kernel_matches_it() {
    // A team that merges on GitHub: CI's narrowed pass carries onto a moved main.
    let t = team("mode = \"mirror\"");
    let toml = t.a.join("ratchet.toml");
    assert!(
        std::fs::read_to_string(&toml)
            .unwrap()
            .contains("[github.approvals]")
    );
    let (p, sha) = t.propose_branch("feat", "src/feat.txt");
    // Main moves under it: a change to the README lands first.
    let (d, _) = t.propose_branch("docs", "README.md");
    t.open_up("docs", &d);
    t.dev_a.ok(&t.a, &["land", &d]);
    // b approves feat on GitHub, mirrored; CI passed it on its own tree only.
    ci_passes(&t, "feat");
    t.dev_b.ok(&t.b, &["sync"]);
    let hub = Arc::new(Mutex::new(Hub {
        head: sha.clone(),
        reviews: vec![review(1, "member-b", "APPROVED", &sha)],
        ..Hub::default()
    }));
    approvals(&t.dev_b, &t.b, serve(&hub).0, &[]).unwrap();
    // GitHub's merge button makes a merge commit onto the moved main.
    let a = &t.a;
    git(a, &["fetch", "--quiet", "origin"]);
    git(a, &["checkout", "--quiet", "-B", "merged", "origin/main"]);
    git(
        a,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge pull request #7",
            &sha,
        ],
    );
    git(a, &["push", "--quiet", "origin", "merged:main"]);
    let c = &t.c;
    git(c, &["fetch", "--quiet", "origin"]);
    let observe = [
        "observe",
        "origin/main",
        "--key-env",
        "RATCHET_CI_KEY",
        "--push",
        "origin",
    ];
    // CI's pass named feat's own tree, so on the merged tree the decision is closed: the block names
    // feat, whose change makes that tree, and is unmatched, not its landing.
    let out = t.ci.ok(c, &observe);
    assert!(out.contains(&format!("naming {p}")), "{out}");
    assert!(
        out.contains("wasn't open, so the block is unmatched"),
        "{out}"
    );
    assert!(!status(&t, &p).contains(": landed"));
}

#[test]
fn a_merge_on_github_onto_a_moved_main_is_the_landing_when_evidence_carries() {
    let t = Team::new(|s| {
        s.replace(
            "caps = [\"evidence/ci main\", \"evidence/repro main\", \"oblige main\", \"order main\"]",
            "caps = [\"evidence/ci main\", \"narrow/ci main\", \"evidence/repro main\", \"oblige main\", \"order main\"]",
        )
    });
    let (p, sha) = t.propose_branch("feat", "src/feat.txt");
    git(&t.c, &["fetch", "--quiet", "origin", "+feat:feat"]);
    t.ci.ok(
        &t.c,
        &[
            "evidence",
            "record",
            "--obligation",
            "tests",
            "--result",
            "pass",
            "--proposal",
            "feat",
            "--reads",
            "src/*",
            "--key-env",
            "RATCHET_CI_KEY",
            "--push",
            "origin",
        ],
    );
    t.dev_b.ok(&t.b, &["sync"]);
    t.dev_b.ok(&t.b, &["approve", &p, "--push", "origin"]);
    let (d, _) = t.propose_branch("docs", "README.md");
    t.open_up("docs", &d);
    t.dev_a.ok(&t.a, &["land", &d]);
    let a = &t.a;
    git(a, &["fetch", "--quiet", "origin"]);
    git(a, &["checkout", "--quiet", "-B", "merged", "origin/main"]);
    git(
        a,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge pull request #7",
            &sha,
        ],
    );
    git(a, &["push", "--quiet", "origin", "merged:main"]);
    let c = &t.c;
    git(c, &["fetch", "--quiet", "origin"]);
    let observe = [
        "observe",
        "origin/main",
        "--key-env",
        "RATCHET_CI_KEY",
        "--push",
        "origin",
    ];
    let out = t.ci.ok(c, &observe);
    assert!(
        out.contains(&format!("naming {p}, onto a head that moved")),
        "{out}"
    );
    let log = t.ci.ok(c, &["log"]);
    assert!(log.contains("matched"), "{log}");
    assert!(status(&t, &p).contains(": landed"));
}

#[cfg(unix)]
mod through_the_signer {
    use super::*;
    use std::path::Path;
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

    fn running(who: &Who, dir: &Path) -> bool {
        let s: Value =
            serde_json::from_str(who.ok(dir, &["signer", "status", "--json"]).trim()).unwrap();
        s["running"] == true
    }

    fn start(who: &Who, dir: &Path) -> JoinHandle<Result<String, String>> {
        let (w, d) = (who.clone(), dir.to_path_buf());
        let h = std::thread::spawn(move || w.run(&d, &["signer", "serve"]));
        wait("the signer to listen", || {
            h.is_finished() || running(who, dir)
        });
        assert!(!h.is_finished(), "the signer stopped: {:?}", h.join());
        h
    }

    fn hand_over(who: &Who, key: &str, name: &str) -> String {
        let from = who.config.join("keys").join(format!("{key}.key"));
        let to = who.config.join("held").join(format!("{name}.key"));
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::rename(&from, &to).unwrap();
        format!("held/{name}.key")
    }

    #[test]
    fn the_members_key_waits_on_their_yes_and_a_mirror_key_signs_only_approvals_and_vetoes() {
        let t = team("mode = \"mirror\"");
        let lid = t
            .dev_a
            .ok(&t.a, &["log"])
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("ledger "))
            .unwrap()
            .trim()
            .to_string();
        let (p, sha) = t.propose_branch("feat", "feat.txt");
        ci_passes(&t, "feat");
        let b = &t.b;
        t.dev_b.ok(b, &["sync"]);
        let hub = Arc::new(Mutex::new(Hub {
            head: sha.clone(),
            reviews: vec![review(1, "member-b", "APPROVED", &sha)],
            ..Hub::default()
        }));

        // b makes a mirror key, and grants it, under b's own seat, approvals and vetoes alone.
        let made = t.dev_b.ok(b, &["key", "new", "--name", "mirror"]);
        let public = made
            .lines()
            .find_map(|l| l.strip_prefix("public key: "))
            .unwrap()
            .trim()
            .to_string();
        let out = approvals(&t.dev_b, b, serve(&hub).0, &["grant", "--key", &public]).unwrap();
        assert!(
            out.contains("rule/approve main") && out.contains("signing share"),
            "{out}"
        );

        // Both keys go to the signer: b's asks b first for every ruling; the mirror's asks nobody, and
        // signs nothing but approvals and vetoes.
        let member = hand_over(&t.dev_b, "default", "b");
        let mirror = hand_over(&t.dev_b, "mirror", "mirror");
        let asked = t.root.path().join("asked.log");
        let script = t.root.path().join("confirm.sh");
        write(
            &script,
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$RATCHET_CONFIRM_SUBJECT\" >> '{}'\nexit 1\n",
                asked.display()
            ),
        );
        write(
            &t.dev_b.config.join("signer.toml"),
            &format!(
                "confirm_command = [\"sh\", \"{}\"]\n\n[key.default]\nfile = \"{member}\"\nledgers = [\"{lid}\"]\n\
                 allow = [\"*\"]\nconfirm = [\"ruling\", \"charter\", \"proposal/charter\"]\n\n\
                 [key.mirror]\nfile = \"{mirror}\"\nledgers = [\"{lid}\"]\nallow = [\"ruling/approve\", \"ruling/veto\"]\n",
                script.display()
            ),
        );
        let h = start(&t.dev_b, b);
        let dev_b = t.dev_b.with("RATCHET_SIGNER", "default");

        // Mirrored with b's own key, the approval waits on b, who says no: nothing is signed.
        let err = approvals(&dev_b, b, serve(&hub).0, &[]).unwrap_err();
        assert!(
            err.contains("ruling/approve needs a person to confirm it"),
            "{err}"
        );
        assert!(status(&t, &p).contains("1 more `approve`"));
        assert_eq!(
            std::fs::read_to_string(&asked).unwrap().trim(),
            "ruling/approve"
        );

        // With the mirror key, no question: b's voice, so it counts as b's approval.
        let out = github(&dev_b)
            .run_with(
                b,
                &[
                    "--key",
                    "mirror",
                    "--push",
                    "origin",
                    "github",
                    "approvals",
                    "--once",
                ],
                Box::new(common::plugins(serve(&hub).0, common::refusing())),
            )
            .unwrap();
        assert!(out.contains("approve") && out.contains("as dev/b"), "{out}");
        assert!(status(&t, &p).contains(": open"));
        assert_eq!(
            std::fs::read_to_string(&asked).unwrap().trim(),
            "ruling/approve"
        );

        // Its grant holds nothing else: a proposal with it is refused before anything is signed.
        let a2 = &t.b;
        git(a2, &["checkout", "--quiet", "-B", "other", "origin/main"]);
        write(&a2.join("other.txt"), "other\n");
        git(a2, &["add", "."]);
        git(a2, &["commit", "--quiet", "-m", "other"]);
        let err = dev_b.fails(a2, &["--key", "mirror", "propose"]);
        assert!(err.contains("outside its grant"), "{err}");

        dev_b.ok(b, &["signer", "stop"]);
        h.join().unwrap().unwrap();
    }
}
