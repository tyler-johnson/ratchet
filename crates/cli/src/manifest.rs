//! A commit's tree as a manifest (foundations §5): each name is a file's path as git stores it, and each
//! value is `H(PAE("application/vnd.ratchet.git-file.v1", mode || 0x00 || content))`, SHA-256 over the
//! file's git mode in ASCII octal, a zero byte, and the blob's bytes. For a symlink the content is its
//! target, as git stores it, and for a submodule the commit id in ASCII hex.
//!
//! Content is hashed again rather than reusing git's object id, which is SHA-1 in most repositories:
//! the ledger's digests stay SHA-256 throughout, and a manifest doesn't depend on how a repository is
//! configured. Mode is included because an executable bit changes what a file does. Digests are cached
//! by object id and mode in `.git/ratchet/digests`.

use crate::git::Git;
use crate::{Error, Result, hex};
use kernel::{Digest, Manifest};
use std::collections::BTreeMap;
use std::io::Write;

pub(crate) const FILE: &str = "application/vnd.ratchet.git-file.v1";

/// A file's digest from its mode and content.
pub(crate) fn file_digest(mode: &str, content: &[u8]) -> Digest {
    let mut body = mode.as_bytes().to_vec();
    body.push(0);
    body.extend_from_slice(content);
    Digest::of(FILE, &body)
}

fn cache_path(git: &Git) -> Result<std::path::PathBuf> {
    Ok(git.common_dir()?.join("ratchet").join("digests"))
}

fn read_cache(git: &Git) -> Result<BTreeMap<(String, String), Digest>> {
    let path = cache_path(git)?;
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(BTreeMap::new());
    };
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split(' ');
        if let (Some(oid), Some(mode), Some(d)) = (parts.next(), parts.next(), parts.next())
            && let Some(d) = hex::parse_digest(d)
        {
            out.insert((oid.to_string(), mode.to_string()), d);
        }
    }
    Ok(out)
}

fn append_cache(git: &Git, new: &[(String, String, Digest)]) -> Result<()> {
    if new.is_empty() {
        return Ok(());
    }
    let path = cache_path(git)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    let mut text = String::new();
    for (oid, mode, d) in new {
        text.push_str(&format!("{oid} {mode} {}\n", hex::digest(d)));
    }
    file.write_all(text.as_bytes())?;
    Ok(())
}

/// The manifest of a commit's tree.
pub(crate) fn of_commit(git: &Git, commit: &str) -> Result<Manifest> {
    let entries = git.ls_tree(commit)?;
    let mut cache = read_cache(git)?;
    let missing: Vec<String> = entries
        .iter()
        .filter(|e| e.kind == "blob" && !cache.contains_key(&(e.oid.clone(), e.mode.clone())))
        .map(|e| e.oid.clone())
        .collect();
    let contents = git.blobs(&missing)?;
    let by_oid: BTreeMap<&String, &Vec<u8>> = missing.iter().zip(contents.iter()).collect();
    let mut fresh = Vec::new();
    let mut manifest = Manifest::new();
    for e in &entries {
        if e.path.len() > kernel::event::MAX_NAME {
            return Err(Error::new(format!(
                "{} is longer than a name may be (1 KiB)",
                String::from_utf8_lossy(&e.path)
            )));
        }
        let key = (e.oid.clone(), e.mode.clone());
        let digest = match cache.get(&key) {
            Some(d) => *d,
            None => {
                let d = if e.kind == "commit" {
                    file_digest(&e.mode, e.oid.as_bytes())
                } else {
                    let content = by_oid
                        .get(&e.oid)
                        .ok_or_else(|| Error::new(format!("git has no blob {}", e.oid)))?;
                    file_digest(&e.mode, content)
                };
                if e.kind == "blob" {
                    fresh.push((e.oid.clone(), e.mode.clone(), d));
                    cache.insert(key, d);
                }
                d
            }
        };
        manifest = manifest.with(&e.path, Some(digest));
    }
    append_cache(git, &fresh)?;
    Ok(manifest)
}

/// The change that takes one manifest to another, names rising (formats §5).
pub(crate) fn diff(from: &Manifest, to: &Manifest) -> Vec<kernel::event::Change> {
    let a: BTreeMap<Vec<u8>, Digest> = from.entries().into_iter().collect();
    let b: BTreeMap<Vec<u8>, Digest> = to.entries().into_iter().collect();
    let mut names: Vec<&Vec<u8>> = a.keys().chain(b.keys()).collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter_map(|n| {
            let (x, y) = (a.get(n).copied(), b.get(n).copied());
            (x != y).then(|| (n.clone(), x, y))
        })
        .collect()
}
