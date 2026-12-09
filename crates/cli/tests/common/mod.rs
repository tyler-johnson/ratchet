//! A team in temp directories: a bare local remote, member clones, and identities, each with its own
//! config directory. Remotes are local paths only. Plugins run in this process through the same protocol
//! messages, GitHub and Linear through fakes that record every request; nothing reaches the network but
//! localhost fakes some tests start.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test scaffolding"
)]

pub mod ledger;

use client::host::{InProcess, Launcher, Serve};
use ratchet_http::{Fake, Http, Log, Request, Response};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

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

/// The plugins, served in this process: GitHub and Linear through the given clients.
pub fn plugins(github: Arc<dyn Http>, linear: Arc<dyn Http>) -> InProcess {
    let gh: Serve = Arc::new(move |io, env| ratchet_github::serve_with(io, env, &*github));
    let li: Serve = Arc::new(move |io, env| ratchet_linear::serve_with(io, env, &*linear));
    let live: Serve = Arc::new(move |io, env| ratchet_live::serve_with(io, env, refusing()));
    InProcess::new()
        .serve("git", Arc::new(ratchet_git::serve))
        .serve("flow", Arc::new(ratchet_flow::serve))
        .serve("review", Arc::new(ratchet_review::serve))
        .serve("work", Arc::new(ratchet_work::serve))
        .serve("ops", Arc::new(ratchet_ops::serve))
        .serve("gate", Arc::new(ratchet_gate::serve))
        .serve("live", live)
        .serve("github", gh)
        .serve("linear", li)
}

/// A fake that refuses everything.
pub fn refusing() -> Arc<dyn Http> {
    Arc::new(Fake::refusing().0)
}

/// A fake answering with `handler`, and its log.
pub fn fake(
    handler: impl Fn(&Request) -> Response + Send + Sync + 'static,
) -> (Arc<dyn Http>, Log) {
    let (f, log) = Fake::new(Box::new(handler));
    (Arc::new(f), log)
}

/// A `PATH` without the directories of this build. Cargo puts them on a test's `PATH` on Windows, where
/// the `PATH` is also where libraries are found, and the workspace's every plugin is built there: a team
/// would find `ratchet-session` and the rest there, which no test named. A test runs only the plugins it
/// serves in this process or names.
pub fn without_the_build(path: &str) -> String {
    let Some(built) = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.to_path_buf()))
        .and_then(|dir| std::fs::canonicalize(dir).ok())
    else {
        return path.to_string();
    };
    let kept: Vec<PathBuf> = std::env::split_paths(path)
        .filter(|d| !std::fs::canonicalize(d).is_ok_and(|d| d.starts_with(&built)))
        .collect();
    std::env::join_paths(kept)
        .map_or_else(|_| path.to_string(), |p| p.to_string_lossy().into_owned())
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
        let mut env: BTreeMap<String, String> = BTreeMap::new();
        for k in [
            "PATH",
            "Path",
            "SYSTEMROOT",
            "SystemRoot",
            "TEMP",
            "TMP",
            "HOME",
            "USERPROFILE",
            "APPDATA",
        ] {
            if let Ok(v) = std::env::var(k) {
                let v = if k.eq_ignore_ascii_case("PATH") {
                    without_the_build(&v)
                } else {
                    v
                };
                env.insert(k.to_string(), v);
            }
        }
        env.insert(
            "RATCHET_CONFIG_DIR".to_string(),
            config.to_string_lossy().into_owned(),
        );
        // Every state a command advances is compared with a load of the same version.
        env.insert("RATCHET_CHECK_STATE".to_string(), "1".to_string());
        Who { config, env }
    }

    pub fn with(&self, k: &str, v: &str) -> Who {
        let mut w = self.clone();
        w.env.insert(k.into(), v.into());
        w
    }

    /// Runs `ratchet` in `dir` with a launcher; returns its output, or the error.
    pub fn run_with(
        &self,
        dir: &Path,
        args: &[&str],
        launcher: Box<dyn Launcher>,
    ) -> Result<String, String> {
        let out = Buffer::default();
        let mut ctx = cli::Ctx {
            env: client::Env {
                vars: self.env.clone(),
                cwd: dir.to_path_buf(),
            },
            launcher,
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

    /// Runs `ratchet` with the plugins in this process, GitHub and Linear refusing everything.
    pub fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        self.run_with(dir, args, Box::new(plugins(refusing(), refusing())))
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
    /// Keys the template had no seat for, by name: `src` and `agent`.
    pub extra: BTreeMap<String, (Who, String)>,
}

pub fn write(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(path, text).unwrap();
}

impl Team {
    /// Everything up to an initialized, synced ledger in all three clones. `edit` changes the template,
    /// with `@SRC@` replaced by a source's public key, whose holder is `extra["src"]`.
    pub fn new(edit: impl Fn(String) -> String) -> Team {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        git(
            r,
            &["init", "--quiet", "--bare", "-b", "main", "remote.git"],
        );
        let remote = r.join("remote.git");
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
        let src = Who::new(r, "src");
        let agent = Who::new(r, "agent");
        dev_a.new_key(r);
        let key_b = dev_b.new_key(r);
        let key_ci = ci.new_key(r);
        let key_src = src.new_key(r);
        let key_agent = agent.new_key(r);
        ci.env.insert("RATCHET_CI_KEY".into(), ci.key_text());
        dev_a.ok(&a, &["init", "--template"]);
        let path = a.join("ratchet.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        let text = text
            .replace("ed25519:REPLACE-with-the-second-member-key", &key_b)
            .replace("ed25519:REPLACE-with-the-ci-key", &key_ci);
        let text = edit(text).replace("@SRC@", &key_src);
        std::fs::write(&path, text).unwrap();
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
        let mut extra = BTreeMap::new();
        extra.insert("src".to_string(), (src, key_src));
        extra.insert("agent".to_string(), (agent, key_agent));
        Team {
            root,
            remote,
            a,
            b,
            c,
            dev_a,
            dev_b,
            ci,
            extra,
        }
    }

    pub fn store_tree(dir: &Path) -> String {
        git(dir, &["rev-parse", "refs/ratchet/events^{tree}"])
    }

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

/// What a fake was sent so far.
pub fn sent(log: &Log) -> Vec<Request> {
    ratchet_http::sent(log)
}

/// A binary of the workspace, built beside this test: `ratchet`, `ratchet-git`, ..., or an example.
pub fn binary(name: &str) -> PathBuf {
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let deps = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let target = deps.parent().unwrap().to_path_buf();
    for p in [
        target.join(format!("{name}{exe}")),
        target.join("examples").join(format!("{name}{exe}")),
    ] {
        if p.is_file() {
            return p;
        }
    }
    panic!(
        "{name} isn't built in {}: run the workspace's tests (`cargo test --release` at the root), which build every plugin",
        target.display()
    );
}

/// A Python 3 to run the example and templates with, if there is one.
pub fn python() -> Option<String> {
    for p in ["python3", "python"] {
        let ok = Command::new(p)
            .arg("-c")
            .arg("import sys; assert sys.version_info >= (3, 8)")
            .output()
            .is_ok_and(|o| o.status.success());
        if ok {
            return Some(p.to_string());
        }
    }
    None
}

/// A stand-in for a program the code under test starts by its path alone (`RATCHET_SELF`,
/// `RATCHET_TAILSCALE`): `script` in Python 3, at `<dir>/<name>.py`, behind a program that runs it with
/// its arguments. A shell script on Unix; a `.cmd` file on Windows, which starts no script without an
/// extension it knows. None without Python 3.
pub fn python_program(dir: &Path, name: &str, script: &str) -> Option<PathBuf> {
    let py = python()?;
    let source = dir.join(format!("{name}.py"));
    write(&source, script);
    #[cfg(windows)]
    {
        let program = dir.join(format!("{name}.cmd"));
        write(
            &program,
            &format!("@\"{py}\" \"{}\" %*\r\n", source.display()),
        );
        Some(program)
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let program = dir.join(name);
        write(
            &program,
            &format!("#!/bin/sh\nexec '{py}' '{}' \"$@\"\n", source.display()),
        );
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        Some(program)
    }
}

/// The repository's root, for paths to the example and the SDKs.
pub fn repo_root() -> PathBuf {
    // Not canonicalized: on Windows that gives a verbatim path, which other programs misread.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

/// A request a fake HTTP server got.
#[derive(Clone, Debug)]
pub struct Got {
    pub method: String,
    pub path: String,
    pub body: String,
}

/// A tiny HTTP server on localhost: answers each request with `answer`, and records it. Returns its base
/// URL and the record.
pub fn serve_http(
    answer: impl Fn(&Got) -> (u16, String) + Send + 'static,
) -> (String, Arc<Mutex<Vec<Got>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let got: Arc<Mutex<Vec<Got>>> = Arc::new(Mutex::new(Vec::new()));
    let record = got.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            if reader.read_line(&mut first).is_err() {
                continue;
            }
            let mut parts = first.split_whitespace();
            let (method, path) = (
                parts.next().unwrap_or("").to_string(),
                parts.next().unwrap_or("").to_string(),
            );
            let mut length = 0;
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some((k, v)) = h.split_once(':')
                    && k.trim().eq_ignore_ascii_case("content-length")
                {
                    length = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body).unwrap();
            let g = Got {
                method,
                path,
                body: String::from_utf8_lossy(&body).into_owned(),
            };
            let (status, text) = answer(&g);
            record.lock().unwrap().push(g);
            let _ = write!(
                stream,
                "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    (url, got)
}

/// Posts a body to a URL with headers, and returns the status and body.
pub fn post(url: &str, headers: &[(&str, &str)], body: &str) -> (u16, String) {
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest
        .split_once('/')
        .map_or((rest, "/".to_string()), |(h, p)| (h, format!("/{p}")));
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    let mut req = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    stream.write_all(req.as_bytes()).unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    let status = text
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0);
    let body = text.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status, body)
}

/// The fake feedback system's items: customer text the ledger must not hold, and a key two share.
pub fn items() -> serde_json::Value {
    json!([
        { "id": "fb-1", "category": "crash", "app_version": "2.3", "severity": "high",
          "text": "My name is Pat and it crashed when I logged in", "created": "2026-11-29T10:00:00Z", "key": "crash:login" },
        { "id": "fb-2", "category": "idea", "app_version": "2.3", "severity": "low",
          "text": "Dark mode please", "created": "2026-11-29T11:00:00Z" }
    ])
}

/// A team with a feedback source, the flow plugin, and whatever `more` adds to `[plugins]`.
pub fn sourced(api: &str, more: &str) -> Option<Team> {
    sourced_with(api, more, |s| s)
}

/// The same, with a further edit to the constitution.
pub fn sourced_with(
    api: &str,
    more: &str,
    edit: impl Fn(String) -> String + 'static,
) -> Option<Team> {
    let py = python()?;
    let script = repo_root().join("examples/feedback-source/ratchet_feedback.py");
    let script = script.to_string_lossy().replace('\\', "/");
    let (api, more) = (api.to_string(), more.to_string());
    Some(Team::new(move |s| {
        edit(s).replace(
            "# A commons is something",
            "[[seat]]\nname = \"src/feedback\"\nkey = \"@SRC@\"\nroot = false\ncaps = [\"emit/signal *\"]\n\n# A commons is something",
        )
        .replace(
            "[plugins]\ngit = \"\"\n",
            &format!("[plugins]\ngit = \"\"\nflow = \"\"\nfeedback = ['{py}', '{script}']\n{more}"),
        )
            + &format!(
                "\n[source.feedback]\nseat = \"src/feedback\"\nkey_env = \"RATCHET_SOURCE_FEEDBACK_KEY\"\nkinds = [\"signal\"]\n\n[feedback]\napi = \"{api}\"\n"
            )
    }))
}

/// Someone with the source's key in the environment, as a scheduled job has it.
pub fn with_source(t: &Team, who: &Who) -> Who {
    who.with("RATCHET_SOURCE_FEEDBACK_KEY", &t.extra["src"].0.key_text())
}
