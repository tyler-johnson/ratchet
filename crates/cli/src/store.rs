//! Events kept in git objects: a commit under `refs/ratchet/events` whose tree holds `genesis`, every
//! event as its wire bytes at `events/<id>`, and the content behind digests events carry (reasons,
//! evidence details, questions) at `details/<digest>`. Paths are names of content, so two stores join
//! by the union of their trees, in any order, to the same tree.

use crate::git::Git;
use crate::{Error, Result, hex};
use kernel::Digest;
use std::collections::BTreeMap;

/// The ref every clone keeps its events under, and pushes to and fetches from its remote.
pub(crate) const REF: &str = "refs/ratchet/events";
pub(crate) const GENESIS: &str = "genesis";

/// A tree's blobs: path to object id.
pub(crate) type Listing = BTreeMap<String, String>;

pub(crate) fn event_path(id: &Digest) -> String {
    format!("events/{}", hex::digest(id))
}

pub(crate) fn detail_path(d: &Digest) -> String {
    format!("details/{}", hex::digest(d))
}

/// Where a remote's events are fetched to.
pub(crate) fn remote_ref(remote: &str) -> String {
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

pub(crate) fn head(git: &Git) -> Result<Option<String>> {
    git.commit(REF)
}

pub(crate) fn listing(git: &Git, commit: &str) -> Result<Listing> {
    Ok(git
        .ls_tree(commit)?
        .into_iter()
        .filter(|e| e.kind == "blob")
        .map(|e| (String::from_utf8_lossy(&e.path).into_owned(), e.oid))
        .collect())
}

/// Adds content at a path. Content-addressed paths never change, so adding twice is harmless.
pub(crate) fn add(git: &Git, listing: &mut Listing, path: String, bytes: &[u8]) -> Result<()> {
    let oid = git.hash_object(bytes)?;
    listing.insert(path, oid);
    Ok(())
}

#[derive(Default)]
struct Dir {
    blobs: BTreeMap<String, String>,
    dirs: BTreeMap<String, Dir>,
}

fn write_dir(git: &Git, dir: &Dir) -> Result<String> {
    let mut entries: Vec<(&str, &str, String, String)> = Vec::new();
    for (name, oid) in &dir.blobs {
        entries.push(("100644", "blob", oid.clone(), name.clone()));
    }
    for (name, sub) in &dir.dirs {
        entries.push(("040000", "tree", write_dir(git, sub)?, name.clone()));
    }
    git.mktree(&entries)
}

pub(crate) fn tree(git: &Git, listing: &Listing) -> Result<String> {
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
    write_dir(git, &root)
}

pub(crate) fn commit(
    git: &Git,
    listing: &Listing,
    parents: &[String],
    message: &str,
) -> Result<String> {
    let tree = tree(git, listing)?;
    git.commit_tree(&tree, parents, message)
}

/// The union of two stores. One ledger only: two different geneses are refused.
pub(crate) fn union(a: &Listing, b: &Listing) -> Result<Listing> {
    if let (Some(x), Some(y)) = (a.get(GENESIS), b.get(GENESIS))
        && x != y
    {
        return Err(Error::new(
            "the two stores hold different geneses: they are different ledgers, and aren't joined",
        ));
    }
    let mut out = a.clone();
    for (path, oid) in b {
        match out.get(path) {
            // The same event can carry another valid signature (formats §2). Keep one, the same one
            // whichever side joins which, so the union doesn't depend on order.
            Some(have) if have <= oid => {}
            _ => {
                out.insert(path.clone(), oid.clone());
            }
        }
    }
    Ok(out)
}

/// Fetches a remote's events, if it has any, to `remote_ref`.
pub(crate) fn fetch(git: &Git, remote: &str) -> Result<Option<String>> {
    let listed = git.run(&["ls-remote", remote, REF])?;
    if listed.trim().is_empty() {
        return Ok(None);
    }
    let local = remote_ref(remote);
    let spec = format!("+{REF}:{local}");
    git.run(&["fetch", "--no-tags", "--quiet", remote, &spec])?;
    git.commit(&local)
}

/// Joins two heads of the store: a fast-forward where one has the other, else a merge commit of the
/// union of their trees.
pub(crate) fn merge(git: &Git, local: Option<&str>, other: Option<&str>) -> Result<Option<String>> {
    match (local, other) {
        (None, x) | (x, None) => Ok(x.map(str::to_string)),
        (Some(a), Some(b)) if a == b => Ok(Some(a.into())),
        (Some(a), Some(b)) => {
            if git.is_ancestor(b, a)? {
                return Ok(Some(a.into()));
            }
            if git.is_ancestor(a, b)? {
                return Ok(Some(b.into()));
            }
            let joined = union(&listing(git, a)?, &listing(git, b)?)?;
            let parents = vec![a.to_string(), b.to_string()];
            Ok(Some(commit(
                git,
                &joined,
                &parents,
                "ratchet: union of events",
            )?))
        }
    }
}

/// What a push came to.
pub(crate) enum Pushed {
    Done,
    /// The remote moved since we read it: fetch, join and try again.
    Rejected(String),
}

/// Pushes refspecs atomically: all move, or none.
pub(crate) fn push(git: &Git, remote: &str, specs: &[String]) -> Result<Pushed> {
    let mut args = vec!["push", "--atomic", "--porcelain", "--quiet", remote];
    args.extend(specs.iter().map(String::as_str));
    let out = git.output(&args, None)?;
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
    if !text.contains("[remote rejected]") && moved.iter().any(|m| text.contains(m)) {
        return Ok(Pushed::Rejected(text.trim().to_string()));
    }
    Err(Error::new(format!(
        "git push to {remote} failed: {}",
        text.trim()
    )))
}
