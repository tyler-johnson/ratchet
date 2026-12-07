//! Where events are kept, behind a trait. A store holds versions; each version is a listing of paths to
//! content: `genesis`, every event's wire bytes at `events/<id>`, and the content behind digests events
//! carry at `details/<digest>`. Paths are names of content, so two versions join by the union of their
//! listings, in any order, to the same listing.
//!
//! The one backend so far, [`GitRefs`], keeps versions as commits under `refs/ratchet/events` of the
//! repository the team already has, and syncs with its remotes; it runs the `git` binary. It is
//! storage, as a shared folder would be: the core knows nothing else of what that repository holds.

use crate::{Error, Result, hex};
use kernel::Digest;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The genesis's path.
pub const GENESIS: &str = "genesis";

/// A version's contents: path to content id.
pub type Listing = BTreeMap<String, String>;

/// An event's path.
pub fn event_path(id: &Digest) -> String {
    format!("events/{}", hex::digest(id))
}

/// The path of content kept by digest.
pub fn detail_path(d: &Digest) -> String {
    format!("details/{}", hex::digest(d))
}

/// Something a domain asks the store to move with the events, all or nothing, as a git branch with a
/// landing. Opaque to the core: the domain names it and the store applies it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    /// What moves, as `refs/heads/main`.
    pub name: String,
    /// Where to.
    pub to: String,
}

/// What a push came to.
pub enum Pushed {
    /// Done.
    Done,
    /// The remote moved since it was read: fetch, join and try again.
    Rejected(String),
}

/// A place events are kept and synced.
pub trait Store {
    /// The current local version, if any.
    fn local(&self) -> Result<Option<String>>;
    /// A version's listing.
    fn listing(&self, version: &str) -> Result<Listing>;
    /// Contents by id, in order.
    fn read(&self, ids: &[String]) -> Result<Vec<Vec<u8>>>;
    /// Keeps content; returns its id.
    fn put(&self, bytes: &[u8]) -> Result<String>;
    /// Makes a version of a listing, after `parents`.
    fn commit(&self, listing: &Listing, parents: &[String], message: &str) -> Result<String>;
    /// Moves the local version, only if it is still `old` (none: only if there is none).
    fn advance(&self, new: &str, old: Option<&str>) -> Result<()>;
    /// Fetches a remote's version, if it has one.
    fn fetch(&self, remote: &str) -> Result<Option<String>>;
    /// Joins two versions: one, where it holds the other; else a version of their union.
    fn join(&self, a: Option<&str>, b: Option<&str>) -> Result<Option<String>>;
    /// Pushes a version, and the updates, atomically. Refused if the remote moved.
    fn push(&self, remote: &str, version: &str, also: &[Update]) -> Result<Pushed>;
    /// Whether a remote is known.
    fn has_remote(&self, remote: &str) -> Result<bool>;
    /// A local directory for caches and plugins' own state, never synced.
    fn local_dir(&self) -> Result<PathBuf>;
    /// Records of signature checks a load gives the kernel and keeps ([`crate::cache::Checks`]): none for a
    /// store read plainly, whose loads check every signature.
    fn checks(&self) -> Option<&crate::cache::Checks> {
        None
    }
    /// What a version adds to another, if that is all it does: each path it holds that `from` doesn't,
    /// with its content id. None when it changes or drops any path `from` holds.
    fn added(&self, from: &str, to: &str) -> Result<Option<Listing>> {
        let (a, b) = (self.listing(from)?, self.listing(to)?);
        if a.iter().any(|(p, id)| b.get(p) != Some(id)) {
            return Ok(None);
        }
        Ok(Some(
            b.into_iter().filter(|(p, _)| !a.contains_key(p)).collect(),
        ))
    }
}

/// The union of two listings, the lower content id where they differ at a path. One ledger only: two
/// different geneses are refused. A store that can read content joins with [`union_with`] and a
/// [`crate::copies::Judge`] instead, so a copy that proves itself is kept over one that doesn't.
pub fn union(a: &Listing, b: &Listing) -> Result<Listing> {
    union_with(a, b, &mut |_, x, y| {
        Ok(if x <= y { x.to_string() } else { y.to_string() })
    })
}

/// The union of two listings, with `choose` picking between two different copies at a path (path, then
/// the two content ids). For the union not to depend on order, `choose` must pick the same copy whichever
/// side each came from.
pub fn union_with(
    a: &Listing,
    b: &Listing,
    choose: &mut dyn FnMut(&str, &str, &str) -> Result<String>,
) -> Result<Listing> {
    if let (Some(x), Some(y)) = (a.get(GENESIS), b.get(GENESIS))
        && x != y
    {
        return Err(Error::new(
            "the two stores hold different geneses: they are different ledgers, and aren't joined",
        ));
    }
    let mut out = a.clone();
    for (path, id) in b {
        match out.get(path) {
            None => {
                out.insert(path.clone(), id.clone());
            }
            Some(have) if have == id => {}
            Some(have) => {
                // The same event can carry another signature (formats §2), a valid one or not.
                let keep = choose(path, have, id)?;
                out.insert(path.clone(), keep);
            }
        }
    }
    Ok(out)
}

/// Adds content at a path.
pub fn add(store: &dyn Store, listing: &mut Listing, path: String, bytes: &[u8]) -> Result<()> {
    let id = store.put(bytes)?;
    listing.insert(path, id);
    Ok(())
}

/// The ref every clone keeps its events under.
pub const REF: &str = "refs/ratchet/events";

/// Events in a git repository's objects, under [`REF`].
pub struct GitRefs {
    dir: PathBuf,
}

impl GitRefs {
    /// The store of the repository at `dir`.
    pub fn open(dir: &Path) -> GitRefs {
        GitRefs {
            dir: dir.to_path_buf(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.arg("-C").arg(&self.dir).args(args);
        c.env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_AUTHOR_NAME", "ratchet")
            .env("GIT_AUTHOR_EMAIL", "ratchet")
            .env("GIT_COMMITTER_NAME", "ratchet")
            .env("GIT_COMMITTER_EMAIL", "ratchet");
        c
    }

    fn output(&self, args: &[&str], input: Option<&[u8]>) -> Result<Output> {
        let mut c = self.command(args);
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        c.stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
        let mut child = c
            .spawn()
            .map_err(|e| Error::new(format!("can't run git for the store: {e}")))?;
        let writer = match (input, child.stdin.take()) {
            (Some(bytes), Some(mut stdin)) => {
                let bytes = bytes.to_vec();
                Some(std::thread::spawn(move || stdin.write_all(&bytes)))
            }
            _ => None,
        };
        let out = child.wait_with_output()?;
        if let Some(writer) = writer {
            writer
                .join()
                .map_err(|_| Error::new("git's input writer failed"))??;
        }
        Ok(out)
    }

    fn checked(&self, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>> {
        let out = self.output(args, input)?;
        if !out.status.success() {
            return Err(Error::new(format!(
                "git {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(out.stdout)
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8(self.checked(args, None)?)?
            .trim()
            .to_string())
    }

    fn run_input(&self, args: &[&str], input: &[u8]) -> Result<String> {
        Ok(String::from_utf8(self.checked(args, Some(input))?)?
            .trim()
            .to_string())
    }

    fn commit_of(&self, rev: &str) -> Result<Option<String>> {
        let spec = format!("{rev}^{{commit}}");
        let out = self.output(&["rev-parse", "--verify", "--quiet", &spec], None)?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
    }

    /// Whether a later version changes or drops anything an earlier one held: a union, which only adds and
    /// keeps the better copy, can't be taken on trust from it.
    fn rewrites(&self, low: &str, high: &str) -> Result<bool> {
        let out = self.checked(
            &[
                "diff-tree",
                "-r",
                "--name-only",
                "--diff-filter=MDT",
                low,
                high,
            ],
            None,
        )?;
        Ok(out.iter().any(|b| !b.is_ascii_whitespace()))
    }

    fn is_ancestor(&self, low: &str, high: &str) -> Result<bool> {
        Ok(self
            .output(&["merge-base", "--is-ancestor", low, high], None)?
            .status
            .success())
    }

    fn mktree(&self, entries: &[(&str, &str, String, String)]) -> Result<String> {
        let mut input = Vec::new();
        for (mode, kind, oid, name) in entries {
            input.extend_from_slice(format!("{mode} {kind} {oid}\t{name}").as_bytes());
            input.push(0);
        }
        self.run_input(&["mktree", "-z"], &input)
    }

    fn write_dir(&self, dir: &Dir) -> Result<String> {
        let mut entries: Vec<(&str, &str, String, String)> = Vec::new();
        for (name, oid) in &dir.blobs {
            entries.push(("100644", "blob", oid.clone(), name.clone()));
        }
        for (name, sub) in &dir.dirs {
            entries.push(("040000", "tree", self.write_dir(sub)?, name.clone()));
        }
        self.mktree(&entries)
    }

    /// Where a remote's events are fetched to.
    pub fn remote_ref(remote: &str) -> String {
        let safe: String = remote
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("refs/ratchet/remotes/{safe}/events")
    }
}

#[derive(Default)]
struct Dir {
    blobs: BTreeMap<String, String>,
    dirs: BTreeMap<String, Dir>,
}

impl Store for GitRefs {
    fn local(&self) -> Result<Option<String>> {
        self.commit_of(REF)
    }

    fn listing(&self, version: &str) -> Result<Listing> {
        let raw = self.checked(&["ls-tree", "-r", "-z", "--full-tree", version], None)?;
        let mut out = Listing::new();
        for record in raw.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let tab = record
                .iter()
                .position(|b| *b == b'\t')
                .ok_or_else(|| Error::new("git ls-tree gave a line without a tab"))?;
            let (head, path) = record.split_at(tab);
            let head = String::from_utf8_lossy(head);
            let mut parts = head.split(' ');
            let (Some(_), Some(kind), Some(oid)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(Error::new("git ls-tree gave a line it shouldn't"));
            };
            if kind == "blob" {
                let path = String::from_utf8_lossy(path.get(1..).unwrap_or_default()).into_owned();
                out.insert(path, oid.to_string());
            }
        }
        Ok(out)
    }

    fn read(&self, ids: &[String]) -> Result<Vec<Vec<u8>>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let input: String = ids.iter().map(|o| format!("{o}\n")).collect();
        let raw = self.checked(&["cat-file", "--batch"], Some(input.as_bytes()))?;
        let mut out = Vec::with_capacity(ids.len());
        let mut rest = raw.as_slice();
        for id in ids {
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
                .ok_or_else(|| Error::new(format!("the store has no object {id}: {header}")))?;
            let after = after.get(1..).unwrap_or_default();
            let content = after
                .get(..size)
                .ok_or_else(|| Error::new("git cat-file ended early"))?;
            out.push(content.to_vec());
            rest = after.get(size + 1..).unwrap_or_default();
        }
        Ok(out)
    }

    fn put(&self, bytes: &[u8]) -> Result<String> {
        self.run_input(&["hash-object", "-w", "--stdin"], bytes)
    }

    fn commit(&self, listing: &Listing, parents: &[String], message: &str) -> Result<String> {
        let mut root = Dir::default();
        for (path, oid) in listing {
            let mut at = &mut root;
            let mut parts: Vec<&str> = path.split('/').collect();
            let Some(file) = parts.pop() else { continue };
            for part in parts {
                at = at.dirs.entry(part.to_string()).or_default();
            }
            at.blobs.insert(file.to_string(), oid.clone());
        }
        let tree = self.write_dir(&root)?;
        let mut args = vec!["commit-tree", tree.as_str()];
        for p in parents {
            args.push("-p");
            args.push(p);
        }
        args.push("-m");
        args.push(message);
        self.run(&args)
    }

    fn advance(&self, new: &str, old: Option<&str>) -> Result<()> {
        // An empty old value means the ref must not exist yet.
        self.run(&["update-ref", REF, new, old.unwrap_or("")])
            .map(|_| ())
    }

    fn fetch(&self, remote: &str) -> Result<Option<String>> {
        let listed = self.run(&["ls-remote", remote, REF])?;
        if listed.trim().is_empty() {
            return Ok(None);
        }
        let local = Self::remote_ref(remote);
        let spec = format!("+{REF}:{local}");
        self.run(&["fetch", "--no-tags", "--quiet", remote, &spec])?;
        self.commit_of(&local)
    }

    fn join(&self, a: Option<&str>, b: Option<&str>) -> Result<Option<String>> {
        match (a, b) {
            (None, x) | (x, None) => Ok(x.map(str::to_string)),
            (Some(a), Some(b)) if a == b => Ok(Some(a.into())),
            (Some(a), Some(b)) => {
                // A later version is taken as it is only if it holds everything the earlier one did as
                // it was; one that changed or dropped anything is joined like any other.
                let b_under_a = self.is_ancestor(b, a)?;
                if b_under_a && !self.rewrites(b, a)? {
                    return Ok(Some(a.into()));
                }
                let a_under_b = !b_under_a && self.is_ancestor(a, b)?;
                if a_under_b && !self.rewrites(a, b)? {
                    return Ok(Some(b.into()));
                }
                let (la, lb) = (self.listing(a)?, self.listing(b)?);
                let mut judge = crate::copies::Judge::new(self, &la, &lb)?;
                let joined = union_with(&la, &lb, &mut |p, x, y| judge.choose(p, x, y))?;
                let parents: Vec<String> = if b_under_a {
                    vec![a.to_string()]
                } else if a_under_b {
                    vec![b.to_string()]
                } else {
                    vec![a.to_string(), b.to_string()]
                };
                Ok(Some(self.commit(
                    &joined,
                    &parents,
                    "ratchet: union of events",
                )?))
            }
        }
    }

    fn push(&self, remote: &str, version: &str, also: &[Update]) -> Result<Pushed> {
        let mut specs = vec![format!("{version}:{REF}")];
        specs.extend(also.iter().map(|u| format!("{}:{}", u.to, u.name)));
        // No hooks: a pre-push hook that syncs must not run again for the store's own pushes.
        let mut args = vec![
            "push",
            "--atomic",
            "--porcelain",
            "--quiet",
            "--no-verify",
            remote,
        ];
        args.extend(specs.iter().map(String::as_str));
        let out = self.output(&args, None)?;
        if out.status.success() {
            return Ok(Pushed::Done);
        }
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let moved = [
            "fetch first",
            "non-fast-forward",
            "stale info",
            "atomic push failed",
        ];
        // Two pushes at once: the remote checked both against the old value, and the second lost the
        // race for the ref's lock. That is the remote moving too, though it says `[remote rejected]`.
        let raced = text.contains("cannot lock ref") && text.contains("but expected");
        if raced || (!text.contains("[remote rejected]") && moved.iter().any(|m| text.contains(m)))
        {
            return Ok(Pushed::Rejected(text.trim().to_string()));
        }
        Err(Error::new(format!(
            "pushing to {remote} failed: {}",
            text.trim()
        )))
    }

    fn has_remote(&self, remote: &str) -> Result<bool> {
        let remotes = self.run(&["remote"])?;
        Ok(remotes.lines().any(|r| r.trim() == remote)
            || remote.contains("://")
            || self.dir.join(remote).exists()
            || Path::new(remote).exists())
    }

    fn added(&self, from: &str, to: &str) -> Result<Option<Listing>> {
        self.added_paths(from, to)
    }

    fn local_dir(&self) -> Result<PathBuf> {
        let dir = PathBuf::from(self.run(&["rev-parse", "--git-common-dir"])?);
        let dir = if dir.is_absolute() {
            dir
        } else {
            self.dir.join(dir)
        };
        Ok(dir.join("ratchet"))
    }
}

impl GitRefs {
    /// [`Store::added`] from git's own comparison of the two trees, which skips what they share: on a
    /// large store, much less than listing both.
    fn added_paths(&self, from: &str, to: &str) -> Result<Option<Listing>> {
        let raw = self.checked(
            &["diff-tree", "-r", "-z", "--raw", "--no-renames", from, to],
            None,
        )?;
        let mut out = Listing::new();
        let mut fields = raw.split(|b| *b == 0);
        while let Some(head) = fields.next() {
            if head.is_empty() {
                continue;
            }
            let path = fields
                .next()
                .ok_or_else(|| Error::new("git diff-tree gave a change without a path"))?;
            // `:<old mode> <new mode> <old id> <new id> <status>`
            let head = String::from_utf8_lossy(head);
            let parts: Vec<&str> = head.trim_start_matches(':').split(' ').collect();
            let [_, mode, _, oid, status] = parts.as_slice() else {
                return Err(Error::new("git diff-tree gave a line it shouldn't"));
            };
            if *status != "A" {
                return Ok(None);
            }
            // A listing holds blobs only, as `ls-tree` names them.
            if *mode == "160000" {
                continue;
            }
            out.insert(
                String::from_utf8_lossy(path).into_owned(),
                (*oid).to_string(),
            );
        }
        Ok(Some(out))
    }
}
