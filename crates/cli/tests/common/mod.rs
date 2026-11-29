//! A team in temp directories: a bare local remote, member clones, and identities, each with its own
//! config directory. Remotes are local paths only; nothing reaches the network.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test scaffolding"
)]

use cli::http::{Fake, Http, Request};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

/// Output written to a shared buffer.
#[derive(Clone, Default)]
pub struct Buffer(pub Rc<RefCell<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=tester",
            "-c",
            "user.email=tester",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Someone who runs ratchet: a config directory, and extra environment.
#[derive(Clone)]
pub struct Who {
    pub config: PathBuf,
    pub env: BTreeMap<String, String>,
}

impl Who {
    pub fn new(root: &Path, name: &str) -> Who {
        let config = root.join(format!("config-{name}"));
        std::fs::create_dir_all(&config).unwrap();
        let mut env = BTreeMap::new();
        env.insert(
            "RATCHET_CONFIG_DIR".to_string(),
            config.to_string_lossy().into_owned(),
        );
        Who { config, env }
    }

    /// Runs `ratchet` in `dir` with an HTTP client; returns its output, or the error.
    pub fn run_with(
        &self,
        dir: &Path,
        args: &[&str],
        http: Box<dyn Http>,
    ) -> Result<String, String> {
        let out = Buffer::default();
        let mut ctx = cli::Ctx {
            cwd: dir.to_path_buf(),
            env: self.env.clone(),
            http,
            out: Box::new(out.clone()),
        };
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let result = cli::run(&args, &mut ctx);
        let text = String::from_utf8_lossy(&out.0.borrow()).into_owned();
        match result {
            Ok(()) => Ok(text),
            Err(e) => Err(format!("{text}{e}")),
        }
    }

    /// Runs `ratchet` with a client that sends nothing.
    pub fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        self.run_with(dir, args, Box::new(Fake::refusing().0))
    }

    pub fn ok(&self, dir: &Path, args: &[&str]) -> String {
        match self.run(dir, args) {
            Ok(text) => text,
            Err(e) => panic!("ratchet {args:?} in {} failed: {e}", dir.display()),
        }
    }

    pub fn fails(&self, dir: &Path, args: &[&str]) -> String {
        match self.run(dir, args) {
            Ok(text) => panic!("ratchet {args:?} should have failed: {text}"),
            Err(e) => e,
        }
    }

    /// Makes this one's key and returns its public half.
    pub fn new_key(&self, dir: &Path) -> String {
        let out = self.ok(dir, &["key", "new"]);
        out.lines()
            .find_map(|l| l.strip_prefix("public key: "))
            .unwrap()
            .trim()
            .to_string()
    }

    pub fn key_text(&self) -> String {
        std::fs::read_to_string(self.config.join("keys").join("default.key")).unwrap()
    }
}

/// The id a command printed after a word, as `proposed 1a2b3c4d5e on ...`.
pub fn id_after(text: &str, word: &str) -> String {
    let at = text
        .find(word)
        .unwrap_or_else(|| panic!("`{word}` not in: {text}"));
    text[at + word.len()..]
        .split_whitespace()
        .next()
        .unwrap()
        .trim_matches(|c: char| !c.is_ascii_hexdigit())
        .to_string()
}

/// A team: a bare remote, a first member's clone with a ledger, a second's, and CI's.
pub struct Team {
    pub root: tempfile::TempDir,
    pub remote: PathBuf,
    pub a: PathBuf,
    pub b: PathBuf,
    pub c: PathBuf,
    pub dev_a: Who,
    pub dev_b: Who,
    pub ci: Who,
}

pub fn write(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(path, text).unwrap();
}

impl Team {
    /// Everything up to an initialized, synced ledger in all three clones. `edit` changes the template.
    pub fn new(edit: impl Fn(String) -> String) -> Team {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let remote = r.join("remote.git");
        git(
            r,
            &["init", "--quiet", "--bare", "-b", "main", "remote.git"],
        );
        let a = r.join("a");
        git(r, &["init", "--quiet", "-b", "main", "a"]);
        write(&a.join("README.md"), "a project\n");
        write(&a.join("src/lib.txt"), "one\n");
        git(&a, &["add", "."]);
        git(&a, &["commit", "--quiet", "-m", "start"]);
        // Relative, so the whole team can be copied.
        git(&a, &["remote", "add", "origin", "../remote.git"]);
        let dev_a = Who::new(r, "a");
        let dev_b = Who::new(r, "b");
        let mut ci = Who::new(r, "ci");
        dev_a.new_key(r);
        let key_b = dev_b.new_key(r);
        let key_ci = ci.new_key(r);
        ci.env.insert("RATCHET_CI_KEY".into(), ci.key_text());
        dev_a.ok(&a, &["init", "--template"]);
        let path = a.join("ratchet.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        let text = text
            .replace("ed25519:REPLACE-with-the-second-member-key", &key_b)
            .replace("ed25519:REPLACE-with-the-ci-key", &key_ci);
        std::fs::write(&path, edit(text)).unwrap();
        git(&a, &["add", "ratchet.toml"]);
        git(&a, &["commit", "--quiet", "-m", "constitution"]);
        git(&a, &["push", "--quiet", "origin", "main"]);
        let init = dev_a.ok(&a, &["init"]);
        assert!(init.contains("imported"), "{init}");
        dev_a.ok(&a, &["sync"]);
        let b = r.join("b");
        let c = r.join("c");
        git(r, &["clone", "--quiet", "remote.git", "b"]);
        git(r, &["clone", "--quiet", "remote.git", "c"]);
        for dir in [&b, &c] {
            git(dir, &["remote", "set-url", "origin", "../remote.git"]);
        }
        dev_b.ok(&b, &["sync"]);
        ci.ok(&c, &["sync"]);
        Team {
            root,
            remote,
            a,
            b,
            c,
            dev_a,
            dev_b,
            ci,
        }
    }

    pub fn store_tree(dir: &Path) -> String {
        git(dir, &["rev-parse", "refs/ratchet/events^{tree}"])
    }
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// A request's shape, for comparing: method and URL.
pub fn line(r: &Request) -> String {
    format!("{} {}", r.method, r.url)
}

impl Team {
    /// A commit on a new branch in a's clone, pushed, and proposed by a. Returns `(proposal, commit)`.
    pub fn propose_branch(&self, branch: &str, file: &str) -> (String, String) {
        let a = &self.a;
        git(a, &["checkout", "--quiet", "-B", branch, "main"]);
        write(&a.join(file), "content\n");
        git(a, &["add", "."]);
        git(a, &["commit", "--quiet", "-m", &format!("add {file}")]);
        let out = self.dev_a.ok(a, &["propose"]);
        let p = id_after(&out, "proposed ");
        git(a, &["push", "--quiet", "origin", branch]);
        self.dev_a.ok(a, &["sync"]);
        (p, git(a, &["rev-parse", "HEAD"]))
    }

    /// CI passes it and b approves it, both published; a syncs.
    pub fn open_up(&self, branch: &str, p: &str) {
        let c = &self.c;
        git(
            c,
            &["fetch", "--quiet", "origin", &format!("+{branch}:{branch}")],
        );
        self.ci.ok(
            c,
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
        self.dev_b.ok(&self.b, &["sync"]);
        self.dev_b.ok(&self.b, &["approve", p, "--push", "origin"]);
        self.dev_a.ok(&self.a, &["sync"]);
    }
}
