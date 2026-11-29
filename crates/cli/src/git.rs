//! The `git` binary, run as a subprocess. No libgit2.

use crate::{Error, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A repository, by any directory inside it.
#[derive(Clone, Debug)]
pub(crate) struct Git {
    pub(crate) dir: PathBuf,
}

/// One entry of `git ls-tree -r`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) mode: String,
    pub(crate) kind: String,
    pub(crate) oid: String,
    pub(crate) path: Vec<u8>,
}

impl Git {
    pub(crate) fn new(dir: &Path) -> Git {
        Git {
            dir: dir.to_path_buf(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.arg("-C").arg(&self.dir).args(args);
        // Never prompt, and write our own commits under a fixed, impersonal identity.
        c.env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_AUTHOR_NAME", "ratchet")
            .env("GIT_AUTHOR_EMAIL", "ratchet")
            .env("GIT_COMMITTER_NAME", "ratchet")
            .env("GIT_COMMITTER_EMAIL", "ratchet");
        c
    }

    pub(crate) fn output(&self, args: &[&str], input: Option<&[u8]>) -> Result<Output> {
        let mut c = self.command(args);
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

    /// Runs and returns stdout, trimmed.
    pub(crate) fn run(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8(self.checked(args, None)?)?
            .trim()
            .to_string())
    }

    pub(crate) fn run_bytes(&self, args: &[&str]) -> Result<Vec<u8>> {
        self.checked(args, None)
    }

    pub(crate) fn run_input(&self, args: &[&str], input: &[u8]) -> Result<String> {
        Ok(String::from_utf8(self.checked(args, Some(input))?)?
            .trim()
            .to_string())
    }

    /// Whether it succeeds.
    pub(crate) fn ok(&self, args: &[&str]) -> Result<bool> {
        Ok(self.output(args, None)?.status.success())
    }

    pub(crate) fn toplevel(&self) -> Result<PathBuf> {
        let top = self
            .run(&["rev-parse", "--show-toplevel"])
            .map_err(|_| Error::new(format!("{} isn't in a git repository", self.dir.display())))?;
        Ok(PathBuf::from(top))
    }

    /// The common git directory, absolute: where ratchet keeps its caches.
    pub(crate) fn common_dir(&self) -> Result<PathBuf> {
        let dir = PathBuf::from(self.run(&["rev-parse", "--git-common-dir"])?);
        Ok(if dir.is_absolute() {
            dir
        } else {
            self.dir.join(dir)
        })
    }

    /// The commit a revision names, if it names one.
    pub(crate) fn commit(&self, rev: &str) -> Result<Option<String>> {
        let spec = format!("{rev}^{{commit}}");
        let out = self.output(&["rev-parse", "--verify", "--quiet", &spec], None)?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
    }

    /// The blob at a path in a commit's tree, by object id, if there is one.
    pub(crate) fn blob_at(&self, rev: &str, path: &str) -> Result<Option<String>> {
        let spec = format!("{rev}:{path}");
        let out = self.output(&["rev-parse", "--verify", "--quiet", &spec], None)?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
    }

    pub(crate) fn has_object(&self, oid: &str) -> Result<bool> {
        self.ok(&["cat-file", "-e", oid])
    }

    pub(crate) fn is_ancestor(&self, low: &str, high: &str) -> Result<bool> {
        self.ok(&["merge-base", "--is-ancestor", low, high])
    }

    pub(crate) fn hash_object(&self, bytes: &[u8]) -> Result<String> {
        self.run_input(&["hash-object", "-w", "--stdin"], bytes)
    }

    /// Every blob and gitlink under a tree, recursively.
    pub(crate) fn ls_tree(&self, rev: &str) -> Result<Vec<Entry>> {
        let raw = self.run_bytes(&["ls-tree", "-r", "-z", "--full-tree", rev])?;
        let mut out = Vec::new();
        for record in raw.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let tab = record
                .iter()
                .position(|b| *b == b'\t')
                .ok_or_else(|| Error::new("git ls-tree gave a line without a tab"))?;
            let (head, path) = record.split_at(tab);
            let head = String::from_utf8_lossy(head);
            let mut parts = head.split(' ');
            let (Some(mode), Some(kind), Some(oid)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(Error::new("git ls-tree gave a line it shouldn't"));
            };
            out.push(Entry {
                mode: mode.into(),
                kind: kind.into(),
                oid: oid.into(),
                path: path.get(1..).unwrap_or_default().to_vec(),
            });
        }
        Ok(out)
    }

    /// Reads blobs' contents, in order, in one `cat-file --batch`.
    pub(crate) fn blobs(&self, oids: &[String]) -> Result<Vec<Vec<u8>>> {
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
            let content = after
                .get(..size)
                .ok_or_else(|| Error::new("git cat-file ended early"))?;
            out.push(content.to_vec());
            rest = after.get(size + 1..).unwrap_or_default();
        }
        Ok(out)
    }

    /// Makes a tree of one level from `(mode, kind, oid, name)` entries.
    pub(crate) fn mktree(&self, entries: &[(&str, &str, String, String)]) -> Result<String> {
        let mut input = Vec::new();
        for (mode, kind, oid, name) in entries {
            input.extend_from_slice(format!("{mode} {kind} {oid}\t{name}").as_bytes());
            input.push(0);
        }
        self.run_input(&["mktree", "-z"], &input)
    }

    pub(crate) fn commit_tree(
        &self,
        tree: &str,
        parents: &[String],
        message: &str,
    ) -> Result<String> {
        let mut args = vec!["commit-tree", tree];
        for p in parents {
            args.push("-p");
            args.push(p);
        }
        args.push("-m");
        args.push(message);
        self.run(&args)
    }

    /// Moves a ref, only if it still points where we read it (`old` none: only if it doesn't exist).
    pub(crate) fn update_ref(&self, name: &str, new: &str, old: Option<&str>) -> Result<()> {
        // An empty old value means the ref must not exist yet.
        self.run(&["update-ref", name, new, old.unwrap_or("")])
            .map(|_| ())
    }

    pub(crate) fn current_branch(&self) -> Result<Option<String>> {
        let out = self.output(&["symbolic-ref", "--quiet", "--short", "HEAD"], None)?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
    }

    pub(crate) fn has_remote(&self, remote: &str) -> Result<bool> {
        let remotes = self.run(&["remote"])?;
        Ok(remotes.lines().any(|r| r.trim() == remote)
            || remote.contains("://")
            || Path::new(remote).exists())
    }
}
