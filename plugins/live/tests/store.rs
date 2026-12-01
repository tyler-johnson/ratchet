//! Artifact stores, offline: a local directory; a local bare repository pushed to, one branch a month,
//! the same bytes committed once, and another clone's push in between kept; a forge's contents API
//! through the HTTP fake, its branch made when missing and a file already there found by its commit;
//! and a team's command.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

use ratchet_http::{Fake, Http, Response};
use ratchet_live::store::{Store, today};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

fn env(dir: &Path) -> BTreeMap<String, String> {
    let mut e = BTreeMap::new();
    for k in ["PATH", "HOME", "SYSTEMROOT", "TEMP", "TMP"] {
        if let Ok(v) = std::env::var(k) {
            e.insert(k.to_string(), v);
        }
    }
    e.insert(
        "RATCHET_ARTIFACTS_CACHE".into(),
        dir.join("cache").display().to_string(),
    );
    e
}

fn refusing() -> Arc<dyn Http> {
    Arc::new(Fake::refusing().0)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn month() -> String {
    let (y, m, _) = today();
    format!("{y:04}-{m:02}")
}

#[test]
fn a_directory_keeps_files_by_their_digest() {
    let t = tempfile::tempdir().unwrap();
    let shot = t.path().join("login page.png");
    std::fs::write(&shot, b"png bytes").unwrap();
    let store = Store::from_config(
        &json!({ "store": "dir", "dir": "kept", "link": "https://evidence.example.org/{path}" }),
        &env(t.path()),
        t.path(),
        refusing(),
    )
    .unwrap()
    .unwrap();
    let a = store.put(&shot).unwrap();
    assert!(a.digest.starts_with("sha256:"));
    let hex = a.digest.trim_start_matches("sha256:");
    assert_eq!(a.path, format!("{hex}/login_page.png"));
    assert_eq!(
        a.link,
        format!("https://evidence.example.org/{hex}/login_page.png")
    );
    assert_eq!(
        std::fs::read(t.path().join("kept").join(&a.path)).unwrap(),
        b"png bytes"
    );
    assert!(
        Store::from_config(
            &json!({ "store": "dir", "dir": "kept", "path": "../{name}" }),
            &env(t.path()),
            t.path(),
            refusing()
        )
        .unwrap()
        .unwrap()
        .put(&shot)
        .is_err(),
        "a path out of the store is refused"
    );
    assert!(
        Store::from_config(
            &json!({ "store": "s3" }),
            &env(t.path()),
            t.path(),
            refusing()
        )
        .is_err()
    );
    assert!(
        Store::from_config(&json!({}), &env(t.path()), t.path(), refusing())
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_git_repository_gets_a_commit_on_this_month_s_branch_once() {
    let t = tempfile::tempdir().unwrap();
    git(t.path(), &["init", "--quiet", "--bare", "evidence.git"]);
    let repo = t.path().join("evidence.git");
    let shot = t.path().join("shot.png");
    std::fs::write(&shot, b"first").unwrap();
    let cfg = json!({
        "store": "git", "repo": repo.display().to_string(), "branch": "evidence/{yyyy}-{mm}",
        "link": "https://forge.example.org/evidence/blob/{commit}/{path}", "author": "tester <tester@localhost>",
    });
    let store = Store::from_config(&cfg, &env(t.path()), t.path(), refusing())
        .unwrap()
        .unwrap();
    let a = store.put(&shot).unwrap();
    let branch = format!("evidence/{}", month());
    let head = git(&repo, &["rev-parse", &branch]);
    assert_eq!(
        a.link,
        format!("https://forge.example.org/evidence/blob/{head}/{}", a.path)
    );
    assert_eq!(
        git(&repo, &["show", &format!("{head}:{}", a.path)]),
        "first"
    );
    // The same bytes again: no new commit, and the link names the commit that holds them.
    let again = store.put(&shot).unwrap();
    assert_eq!(again.link, a.link);
    assert_eq!(git(&repo, &["rev-list", "--count", &branch]), "1");
    // Someone else pushed in between: the next file lands on top of theirs.
    let other = t.path().join("other");
    git(
        t.path(),
        &["clone", "--quiet", repo.to_str().unwrap(), "other"],
    );
    git(&other, &["checkout", "--quiet", &branch]);
    std::fs::write(other.join("theirs.txt"), "theirs").unwrap();
    git(&other, &["add", "."]);
    git(
        &other,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x",
            "commit",
            "--quiet",
            "-m",
            "theirs",
        ],
    );
    git(&other, &["push", "--quiet", "origin", &branch]);
    std::fs::write(&shot, b"second").unwrap();
    let b = store.put(&shot).unwrap();
    let head = git(&repo, &["rev-parse", &branch]);
    assert!(b.link.contains(&head));
    assert_eq!(git(&repo, &["rev-list", "--count", &branch]), "3");
    assert_eq!(
        git(&repo, &["show", &format!("{head}:theirs.txt")]),
        "theirs",
        "theirs kept"
    );
    assert_eq!(
        git(&repo, &["log", "-1", "--format=%an", &branch]),
        "tester"
    );
}

#[test]
fn a_forge_api_makes_the_branch_and_finds_a_file_already_there() {
    let t = tempfile::tempdir().unwrap();
    let shot = t.path().join("shot.png");
    std::fs::write(&shot, b"pixels").unwrap();
    let state = Arc::new(std::sync::Mutex::new(0u32));
    let st = state.clone();
    let (fake, log) = Fake::new(Box::new(move |r| {
        let mut n = st.lock().unwrap();
        let (status, body): (u16, Json) = match (r.method.as_str(), *n) {
            ("PUT", 0) => {
                *n = 1;
                (404, json!({ "message": "Branch evidence/x not found" }))
            }
            ("GET", _) if r.url.contains("/git/ref/heads/main") => {
                (200, json!({ "object": { "sha": "base0" } }))
            }
            ("POST", _) => (201, json!({ "ref": "refs/heads/x" })),
            ("PUT", 1) => {
                *n = 2;
                (201, json!({ "commit": { "sha": "c0ffee" } }))
            }
            ("PUT", _) => (
                422,
                json!({ "message": "Invalid request.\n\n\"sha\" wasn't supplied." }),
            ),
            ("GET", _) if r.url.contains("/commits?") => (200, json!([{ "sha": "c0ffee" }])),
            _ => (500, json!({})),
        };
        Response {
            status,
            body: body.to_string(),
        }
    }));
    let mut e = env(t.path());
    e.insert("EVIDENCE_TOKEN".into(), "t0ken".into());
    let cfg = json!({
        "store": "github", "api": "https://forge.example.org/api/v3", "repo": "team/evidence",
        "branch": "evidence/{yyyy}-{mm}", "token_env": "EVIDENCE_TOKEN", "web": "https://forge.example.org",
    });
    let store = Store::from_config(&cfg, &e, t.path(), Arc::new(fake))
        .unwrap()
        .unwrap();
    let a = store.put(&shot).unwrap();
    assert_eq!(
        a.link,
        format!(
            "https://forge.example.org/team/evidence/blob/c0ffee/{}",
            a.path
        )
    );
    let sent = ratchet_http::sent(&log);
    let lines: Vec<String> = sent
        .iter()
        .map(|r| format!("{} {}", r.method, r.url))
        .collect();
    let base = "https://forge.example.org/api/v3/repos/team/evidence";
    assert_eq!(
        lines,
        vec![
            format!("PUT {base}/contents/{}", a.path),
            format!("GET {base}/git/ref/heads/main"),
            format!("POST {base}/git/refs"),
            format!("PUT {base}/contents/{}", a.path),
        ]
    );
    let put = sent[0].json().unwrap();
    assert_eq!(put["content"], "cGl4ZWxz");
    assert_eq!(put["branch"], format!("evidence/{}", month()));
    assert_eq!(sent[0].header("Authorization"), Some("Bearer t0ken"));
    assert_eq!(
        sent[2].json().unwrap()["ref"],
        format!("refs/heads/evidence/{}", month())
    );
    // Already there: the path is its content's, so the commit that has it is the link.
    let again = store.put(&shot).unwrap();
    assert_eq!(again.link, a.link);
    assert!(
        ratchet_http::sent(&log)
            .last()
            .unwrap()
            .url
            .contains("/commits?sha=evidence/")
    );
}

#[cfg(unix)]
#[test]
fn a_command_prints_the_link() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("upload");
    std::fs::write(
        &up,
        "#!/bin/sh\necho \"https://files.example.org/$RATCHET_ARTIFACT_NAME?d=$2\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&up, std::fs::Permissions::from_mode(0o755)).unwrap();
    let shot = t.path().join("shot.png");
    std::fs::write(&shot, b"x").unwrap();
    let cfg =
        json!({ "store": "command", "command": [up.display().to_string(), "{file}", "{short}"] });
    let store = Store::from_config(&cfg, &env(t.path()), t.path(), refusing())
        .unwrap()
        .unwrap();
    let a = store.put(&shot).unwrap();
    let short = &a.digest.trim_start_matches("sha256:")[..12];
    assert_eq!(
        a.link,
        format!("https://files.example.org/shot.png?d={short}")
    );
}
