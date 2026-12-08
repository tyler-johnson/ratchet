//! `ratchet-git`: the software domain. A commons is a git branch; a revision is a commit, and its
//! manifest the commit's tree: each name a file's path as git stores it, each value
//! `H(PAE("application/vnd.ratchet.git-file.v1", mode || 0x00 || content))`. It answers the core's
//! domain calls (`head`, `manifest`, `before-propose`, `checkout`, `release`, `prepare-landing`,
//! `apply-landing`, `blob`, `file`) and adds `ratchet git install-hooks`.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, VERSION};
use client::{Error, Result, hex};
use kernel::Digest;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The purpose of a file's digest.
pub const FILE: &str = "application/vnd.ratchet.git-file.v1";
/// What marks a pre-push hook as this plugin's.
pub const HOOK_MARK: &str = "# ratchet-git pre-push hook";

/// Serves one request.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    plugin::serve(io, env, handle);
}

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "git".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["domain".into()],
        commands: vec![CommandDef {
            name: "install-hooks".into(),
            about: "a pre-push hook that proposes and syncs what you push; never blocks a push"
                .into(),
        }],
        config: Some("git".into()),
        ..Default::default()
    })
}

fn handle(p: &mut Plugin) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "domain" => domain(p),
        "command" => match p.field("command") {
            Some("install-hooks") => install_hooks(p),
            other => Err(Error::new(format!("ratchet-git has no command {other:?}"))),
        },
        other => Err(Error::new(format!("ratchet-git doesn't answer `{other}`"))),
    }
}

/// A file's digest from its mode and content.
pub fn file_digest(mode: &str, content: &[u8]) -> Digest {
    let mut body = mode.as_bytes().to_vec();
    body.push(0);
    body.extend_from_slice(content);
    Digest::of(FILE, &body)
}

/// One file of a tree: mode, kind, object id and path.
type Entry = (String, String, String, Vec<u8>);

/// A repository, by a directory in it.
pub struct Git {
    dir: PathBuf,
}

impl Git {
    /// The repository at `dir`.
    pub fn new(dir: &Path) -> Git {
        Git {
            dir: dir.to_path_buf(),
        }
    }

    fn output(&self, args: &[&str], input: Option<&[u8]>) -> Result<Output> {
        self.output_with(args, input, &[])
    }

    fn output_with(
        &self,
        args: &[&str],
        input: Option<&[u8]>,
        env: &[(&str, &str)],
    ) -> Result<Output> {
        let mut c = Command::new("git");
        c.arg("-C")
            .arg(&self.dir)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .envs(env.iter().copied());
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        c.stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
        let mut child = c
            .spawn()
            .map_err(|e| Error::new(format!("can't run git: {e}")))?;
        let writer = match (input, child.stdin.take()) {
            (Some(bytes), Some(mut stdin)) => {
                let bytes = bytes.to_vec();
                Some(std::thread::spawn(move || stdin.write_all(&bytes)))
            }
            _ => None,
        };
        let out = child.wait_with_output()?;
        if let Some(w) = writer {
            w.join()
                .map_err(|_| Error::new("git's input writer failed"))??;
        }
        Ok(out)
    }

    fn checked(&self, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>> {
        self.checked_with(args, input, &[])
    }

    fn checked_with(
        &self,
        args: &[&str],
        input: Option<&[u8]>,
        env: &[(&str, &str)],
    ) -> Result<Vec<u8>> {
        let out = self.output_with(args, input, env)?;
        if !out.status.success() {
            return Err(Error::new(format!(
                "git {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(out.stdout)
    }

    /// Runs and returns stdout, trimmed.
    pub fn run(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8(self.checked(args, None)?)?
            .trim()
            .to_string())
    }

    fn ok(&self, args: &[&str]) -> Result<bool> {
        Ok(self.output(args, None)?.status.success())
    }

    /// The commit a revision names, if it names one.
    pub fn commit(&self, rev: &str) -> Result<Option<String>> {
        let spec = format!("{rev}^{{commit}}");
        let out = self.output(&["rev-parse", "--verify", "--quiet", &spec], None)?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
    }

    fn has_object(&self, oid: &str) -> Result<bool> {
        self.ok(&["cat-file", "-e", oid])
    }

    fn is_ancestor(&self, low: &str, high: &str) -> Result<bool> {
        self.ok(&["merge-base", "--is-ancestor", low, high])
    }

    fn current_branch(&self) -> Result<Option<String>> {
        let out = self.output(&["symbolic-ref", "--quiet", "--short", "HEAD"], None)?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
    }

    fn blobs(&self, oids: &[String]) -> Result<Vec<Vec<u8>>> {
        if oids.is_empty() {
            return Ok(Vec::new());
        }
        let input: String = oids.iter().map(|o| format!("{o}\n")).collect();
        let raw = self.checked(&["cat-file", "--batch"], Some(input.as_bytes()))?;
        let mut out = Vec::with_capacity(oids.len());
        let mut rest = raw.as_slice();
        for oid in oids {
            let nl = rest
                .iter()
                .position(|b| *b == b'\n')
                .ok_or_else(|| Error::new("git cat-file ended early"))?;
            let (header, after) = rest.split_at(nl);
            let header = String::from_utf8_lossy(header).to_string();
            let size: usize = header
                .rsplit(' ')
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| Error::new(format!("git has no object {oid}: {header}")))?;
            let after = after.get(1..).unwrap_or_default();
            out.push(
                after
                    .get(..size)
                    .ok_or_else(|| Error::new("git cat-file ended early"))?
                    .to_vec(),
            );
            rest = after.get(size + 1..).unwrap_or_default();
        }
        Ok(out)
    }

    fn cache_path(&self) -> Result<PathBuf> {
        let dir = PathBuf::from(self.run(&["rev-parse", "--git-common-dir"])?);
        let dir = if dir.is_absolute() {
            dir
        } else {
            self.dir.join(dir)
        };
        Ok(dir.join("ratchet").join("digests"))
    }

    /// A commit's tree, every file: `(mode, kind, object id, path)`.
    fn entries(&self, commit: &str) -> Result<Vec<Entry>> {
        let raw = self.checked(&["ls-tree", "-r", "-z", "--full-tree", commit], None)?;
        let mut entries = Vec::new();
        for record in raw.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let tab = record
                .iter()
                .position(|b| *b == b'\t')
                .ok_or_else(|| Error::new("git ls-tree gave a line without a tab"))?;
            let (head, path) = record.split_at(tab);
            let head = String::from_utf8_lossy(head).to_string();
            let mut parts = head.split(' ');
            let (Some(mode), Some(kind), Some(oid)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(Error::new("git ls-tree gave a line it shouldn't"));
            };
            entries.push((
                mode.to_string(),
                kind.to_string(),
                oid.to_string(),
                path.get(1..).unwrap_or_default().to_vec(),
            ));
        }
        Ok(entries)
    }

    /// A commit's tree as `(name, digest)` pairs, digests cached by object id and mode.
    pub fn manifest(&self, commit: &str) -> Result<Vec<(Vec<u8>, Digest)>> {
        let entries = self.entries(commit)?;
        let path = self.cache_path()?;
        let mut cache: BTreeMap<(String, String), Digest> = BTreeMap::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines() {
                let mut p = line.split(' ');
                if let (Some(o), Some(m), Some(d)) = (p.next(), p.next(), p.next())
                    && let Some(d) = hex::parse_digest(d)
                {
                    cache.insert((o.to_string(), m.to_string()), d);
                }
            }
        }
        let missing: Vec<String> = entries
            .iter()
            .filter(|(m, k, o, _)| k == "blob" && !cache.contains_key(&(o.clone(), m.clone())))
            .map(|(_, _, o, _)| o.clone())
            .collect();
        let contents = self.blobs(&missing)?;
        let by_oid: BTreeMap<&String, &Vec<u8>> = missing.iter().zip(contents.iter()).collect();
        let mut fresh = String::new();
        let mut out = Vec::new();
        for (mode, kind, oid, name) in &entries {
            let key = (oid.clone(), mode.clone());
            let d = match cache.get(&key) {
                Some(d) => *d,
                None if kind == "commit" => file_digest(mode, oid.as_bytes()),
                None => {
                    let content = by_oid
                        .get(oid)
                        .ok_or_else(|| Error::new(format!("git has no blob {oid}")))?;
                    let d = file_digest(mode, content);
                    fresh.push_str(&format!("{oid} {mode} {}\n", hex::digest(&d)));
                    cache.insert(key, d);
                    d
                }
            };
            out.push((name.clone(), d));
        }
        if !fresh.is_empty() {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)?
                .write_all(fresh.as_bytes())?;
        }
        Ok(out)
    }
}

impl Git {
    /// The landing of a revision's change onto another commit: a commit whose tree is `onto`'s with each
    /// of `names` as `revision` has it (or removed, where `revision` has no such file), and nothing else,
    /// and whose parents are `onto`, first, and `revision`. So the branch moves forward from `onto`, the
    /// proposal's own commits stay in its history, and its tree is exactly the head with the change.
    pub fn land_onto(
        &self,
        onto: &str,
        revision: &str,
        names: &[Vec<u8>],
        message: &str,
    ) -> Result<String> {
        let theirs: BTreeMap<Vec<u8>, (String, String)> = self
            .entries(revision)?
            .into_iter()
            .map(|(mode, _, oid, path)| (path, (mode, oid)))
            .collect();
        let zero = "0".repeat(onto.len());
        let mut input = Vec::new();
        for name in names {
            match theirs.get(name) {
                Some((mode, oid)) => input.extend_from_slice(format!("{mode} {oid}\t").as_bytes()),
                None => input.extend_from_slice(format!("0 {zero}\t").as_bytes()),
            }
            input.extend_from_slice(name);
            input.push(0);
        }
        let mut tag = [0u8; 6];
        getrandom_fill(&mut tag);
        let dir = self.cache_path()?.with_file_name("landing");
        std::fs::create_dir_all(&dir)?;
        let index = dir.join(format!("{}.index", hex::encode(&tag)));
        let index_text = index.to_string_lossy().into_owned();
        let env = [("GIT_INDEX_FILE", index_text.as_str())];
        let tree = (|| -> Result<String> {
            self.checked_with(&["read-tree", onto], None, &env)?;
            self.checked_with(&["update-index", "-z", "--index-info"], Some(&input), &env)?;
            Ok(
                String::from_utf8(self.checked_with(&["write-tree"], None, &env)?)?
                    .trim()
                    .to_string(),
            )
        })();
        let _ = std::fs::remove_file(&index);
        let tree = tree?;
        // The author is the proposal's; the committer whoever lands it, or `ratchet` where git knows no one.
        let who = self.run(&["log", "-1", "--format=%an%x00%ae%x00%aI", revision])?;
        let mut parts = who.split('\0');
        let (name, email, date) = (
            parts.next().unwrap_or("ratchet").to_string(),
            parts.next().unwrap_or("ratchet").to_string(),
            parts.next().unwrap_or_default().to_string(),
        );
        let mut env: Vec<(&str, &str)> = vec![
            ("GIT_AUTHOR_NAME", name.as_str()),
            ("GIT_AUTHOR_EMAIL", email.as_str()),
        ];
        if !date.is_empty() {
            env.push(("GIT_AUTHOR_DATE", date.as_str()));
        }
        if !self.ok(&["var", "GIT_COMMITTER_IDENT"])? {
            env.extend([
                ("GIT_COMMITTER_NAME", "ratchet"),
                ("GIT_COMMITTER_EMAIL", "ratchet"),
            ]);
        }
        let out = self.checked_with(
            &[
                "commit-tree",
                &tree,
                "-p",
                onto,
                "-p",
                revision,
                "-m",
                message,
            ],
            None,
            &env,
        )?;
        Ok(String::from_utf8(out)?.trim().to_string())
    }
}

fn repo(p: &Plugin) -> Result<Git> {
    p.field("repo")
        .map(|r| Git::new(Path::new(r)))
        .ok_or_else(|| Error::new("the request names no repository"))
}

/// Issue keys like `ENG-123` for the given prefixes, in any case, uppercased.
pub fn issue_keys(text: &str, prefixes: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let upper = text.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    for team in prefixes {
        let pat = format!("{}-", team.to_ascii_uppercase());
        let mut from = 0;
        while let Some(at) = upper.get(from..).and_then(|s| s.find(&pat)) {
            let start = from + at;
            let digits_at = start + pat.len();
            let digits: String = upper
                .get(digits_at..)
                .unwrap_or_default()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            let before_ok =
                start == 0 || !bytes.get(start - 1).is_some_and(u8::is_ascii_alphanumeric);
            let after_ok = !bytes
                .get(digits_at + digits.len())
                .is_some_and(u8::is_ascii_alphanumeric);
            if !digits.is_empty() && before_ok && after_ok {
                let key = format!("{}-{digits}", team.to_ascii_uppercase());
                if !out.contains(&key) {
                    out.push(key);
                }
            }
            from = digits_at;
        }
    }
    out
}

fn domain(p: &mut Plugin) -> Result<Json> {
    let git = repo(p)?;
    let method = p.field("method").unwrap_or("").to_string();
    let params = p.request.get("params").cloned().unwrap_or(json!({}));
    let settings = p.request.get("settings").cloned().unwrap_or(json!({}));
    let commons = p.field("commons").unwrap_or("main").to_string();
    let branch = settings
        .get("branch")
        .and_then(Json::as_str)
        .unwrap_or(&commons)
        .to_string();
    let remote = p.field("remote").unwrap_or("origin").to_string();
    let s = |k: &str| params.get(k).and_then(Json::as_str).map(str::to_string);
    match method.as_str() {
        "head" => Ok(json!({ "revision": git.commit(&format!("refs/heads/{branch}"))? })),
        "manifest" => {
            let rev = s("revision").unwrap_or_default();
            let mut commit = git.commit(&rev)?;
            if commit.is_none() && rev.len() >= 7 && rev.chars().all(|c| c.is_ascii_hexdigit()) {
                let _ = git.run(&["fetch", "--no-tags", "--quiet", &remote, &rev]);
                commit = git.commit(&rev)?;
            }
            let Some(commit) = commit else {
                return Ok(json!({ "revision": null }));
            };
            let entries: Vec<Json> = git
                .manifest(&commit)?
                .into_iter()
                .map(|(n, d)| json!([hex::encode(&n), hex::digest(&d)]))
                .collect();
            Ok(json!({ "revision": commit, "entries": entries }))
        }
        "before-propose" => {
            let rev = s("revision").unwrap_or_else(|| "HEAD".into());
            let commit = git
                .commit(&rev)?
                .ok_or_else(|| Error::new(format!("`{rev}` isn't a commit here")))?;
            let mut text = String::new();
            let mut base = None;
            if let Some(head) = s("head")
                && git.has_object(&head)?
            {
                // The newest block the commit descends from: the head, or for a branch that hasn't
                // caught up, an earlier block. `bases` is the chain's revisions, newest first.
                let bases: Vec<String> = params
                    .get("bases")
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let found = newest_ancestor(&git, &commit, &head, &bases)?.ok_or_else(|| {
                    Error::new(format!(
                        "{} doesn't descend from {}, the head of `{commons}`, or any block before it: \
                         rebase onto it, then propose",
                        short(&commit),
                        short(&head)
                    ))
                })?;
                text.push_str(
                    &git.run(&["log", "--format=%B", &format!("{found}..{commit}")])
                        .unwrap_or_default(),
                );
                base = Some(found);
            }
            let named = if rev == "HEAD" {
                git.current_branch()?
            } else if git.commit(&format!("refs/heads/{rev}"))?.is_some() {
                Some(rev.clone())
            } else {
                None
            };
            if let Some(b) = &named {
                text.push('\n');
                text.push_str(b);
            }
            if let Some(t) = s("title") {
                text.push('\n');
                text.push_str(&t);
            }
            let prefixes: Vec<String> = p
                .config()
                .get("issue_prefixes")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let mut context = json!({});
            if let (Some(b), Some(o)) = (&named, context.as_object_mut()) {
                o.insert("branch".into(), json!(b));
            }
            Ok(json!({
                "revision": commit, "base": base, "context": context,
                "issues": issue_keys(&text, &prefixes),
            }))
        }
        "checkout" => {
            let rev = s("revision").unwrap_or_default();
            let mut tag = [0u8; 6];
            getrandom_fill(&mut tag);
            let dir = std::env::temp_dir().join(format!("ratchet-checkout-{}", hex::encode(&tag)));
            let d = dir.to_string_lossy().into_owned();
            git.run(&["worktree", "add", "--detach", "--quiet", &d, &rev])?;
            Ok(json!({ "dir": d }))
        }
        "release" => {
            if let Some(d) = s("dir") {
                let _ = git.run(&["worktree", "remove", "--force", &d]);
                let _ = std::fs::remove_dir_all(&d);
            }
            Ok(json!({}))
        }
        "prepare-landing" => {
            let rev = s("revision").unwrap_or_default();
            let local = params.get("local").and_then(Json::as_bool) == Some(true);
            let remote = s("remote").unwrap_or(remote);
            let fetched = !local && git.ok(&["fetch", "--no-tags", "--quiet", &remote, &branch])?;
            // Onto a head that moved since the proposal's base: a new commit, the head's tree with
            // exactly the proposal's change. Otherwise the proposal's own commit fast-forwards.
            let landing = match s("onto") {
                None => rev.clone(),
                Some(onto) => {
                    let onto = git.commit(&onto)?.ok_or_else(|| {
                        Error::new(format!(
                            "{} (the head of `{commons}`) isn't here: fetch {branch}",
                            short(&onto)
                        ))
                    })?;
                    let names: Vec<Vec<u8>> = params
                        .get("names")
                        .and_then(Json::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Json::as_str)
                                .filter_map(hex::decode)
                                .collect()
                        })
                        .unwrap_or_default();
                    let subject = git
                        .run(&["log", "-1", "--format=%s", &rev])
                        .unwrap_or_default();
                    let message = format!(
                        "{subject}\n\nLanded onto {} by ratchet: exactly the change of {}{}.",
                        short(&onto),
                        short(&rev),
                        s("proposal")
                            .map(|p| format!(", proposal {}", short(&p)))
                            .unwrap_or_default()
                    );
                    git.land_onto(&onto, &rev, &names, &message)?
                }
            };
            if local {
                return Ok(json!({ "revision": landing, "updates": [] }));
            }
            // As the remote has the branch: the landing must fast-forward it.
            if fetched
                && let Some(theirs) = git.commit("FETCH_HEAD")?
                && !git.is_ancestor(&theirs, &landing)?
            {
                return Err(Error::new(format!(
                    "{remote}'s {branch} has commits the landing doesn't: it can't fast-forward. \
                     If they were pushed past ratchet, `ratchet observe` reports them first"
                )));
            }
            Ok(
                json!({ "revision": landing, "updates": [ { "name": format!("refs/heads/{branch}"), "to": landing } ] }),
            )
        }
        "apply-landing" => {
            let rev = s("revision").unwrap_or_default();
            move_branch(&git, &branch, &rev)?;
            Ok(json!({ "said": format!("{branch} is at {}", short(&rev)) }))
        }
        "blob" => {
            let (rev, path) = (
                s("revision").unwrap_or_default(),
                s("path").unwrap_or_default(),
            );
            let spec = format!("{rev}:{path}");
            let out = git.output(&["rev-parse", "--verify", "--quiet", &spec], None)?;
            let id = out
                .status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string());
            Ok(json!({ "id": id }))
        }
        "file" => {
            let (rev, path) = (
                s("revision").unwrap_or_default(),
                s("path").unwrap_or_default(),
            );
            let text = git.run(&["show", &format!("{rev}:{path}")]).ok();
            Ok(json!({ "text": text }))
        }
        other => Err(Error::new(format!(
            "ratchet-git has no domain method `{other}`"
        ))),
    }
}

fn getrandom_fill(buf: &mut [u8]) {
    // A name for a temporary directory: the time and the process are enough.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
        ^ u128::from(std::process::id());
    for (i, b) in buf.iter_mut().enumerate() {
        *b = seed.to_le_bytes().get(i % 16).copied().unwrap_or(0);
    }
}

/// The newest of the head and then `bases` (newest first) that `commit` descends from, if any is here.
fn newest_ancestor(
    git: &Git,
    commit: &str,
    head: &str,
    bases: &[String],
) -> Result<Option<String>> {
    // Histories that share nothing with the head share nothing with a block before it either.
    if !git.ok(&["merge-base", head, commit])? {
        return Ok(None);
    }
    let mut seen = std::collections::BTreeSet::new();
    for rev in std::iter::once(head).chain(bases.iter().map(String::as_str)) {
        if !seen.insert(rev) || !git.has_object(rev)? {
            continue;
        }
        if git.is_ancestor(rev, commit)? {
            return Ok(Some(rev.to_string()));
        }
    }
    Ok(None)
}

fn short(c: &str) -> &str {
    c.get(..10).unwrap_or(c)
}

/// Fast-forwards a local branch to a commit: by merge if it is checked out, else by ref.
fn move_branch(git: &Git, branch: &str, commit: &str) -> Result<()> {
    let full = format!("refs/heads/{branch}");
    let old = git.commit(&full)?;
    if let Some(old) = &old {
        if old == commit {
            return Ok(());
        }
        if !git.is_ancestor(old, commit)? {
            return Err(Error::new(format!(
                "local {branch} has commits the landing doesn't; it wasn't moved"
            )));
        }
    }
    if git.current_branch()?.as_deref() == Some(branch) {
        git.run(&["merge", "--ff-only", "--quiet", commit])
            .map(|_| ())
    } else {
        git.run(&["update-ref", &full, commit, old.as_deref().unwrap_or("")])
            .map(|_| ())
    }
}

/// The pre-push hook: proposes each branch pushed and syncs, once, and never blocks the push.
pub fn hook_script() -> String {
    format!(
        r#"#!/bin/sh
{HOOK_MARK}: installed by `ratchet git install-hooks`.
# Proposes each branch you push and syncs the ledger. It never blocks a push: whatever fails is
# written to .git/ratchet/hook.log and the push goes on.
[ -n "$RATCHET_IN_HOOK" ] && exit 0
command -v ratchet >/dev/null 2>&1 || exit 0
RATCHET_IN_HOOK=1
export RATCHET_IN_HOOK
log="$(git rev-parse --git-common-dir)/ratchet/hook.log"
mkdir -p "$(dirname "$log")" 2>/dev/null
zero=0000000000000000000000000000000000000000
while read -r local_ref local_sha remote_ref remote_sha; do
  case "$local_ref" in refs/heads/*) ;; *) continue ;; esac
  [ "$local_sha" = "$zero" ] && continue
  ratchet propose "$local_sha" >>"$log" 2>&1 || true
done
ratchet sync >>"$log" 2>&1 || true
exit 0
"#
    )
}

fn install_hooks(p: &mut Plugin) -> Result<Json> {
    let git = repo(p)?;
    let (_, opts) = plugin::flags(&p.args(), &["force"]);
    let path = PathBuf::from(git.run(&["rev-parse", "--git-path", "hooks/pre-push"])?);
    let path = if path.is_absolute() {
        path
    } else {
        git.dir.join(path)
    };
    let script = hook_script();
    match std::fs::read_to_string(&path) {
        Ok(text) if text == script => {
            p.say(format!(
                "the pre-push hook is installed already: {}",
                path.display()
            ))?;
            return Ok(json!({ "installed": false }));
        }
        Ok(text) if !text.contains(HOOK_MARK) && !opts.contains_key("force") => {
            return Err(Error::new(format!(
                "{} is another hook; it wasn't replaced. Call `ratchet propose` and `ratchet sync` from it, or pass --force",
                path.display()
            )));
        }
        _ => {}
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    }
    p.say(format!("installed the pre-push hook: {}", path.display()))?;
    Ok(json!({ "installed": true }))
}
