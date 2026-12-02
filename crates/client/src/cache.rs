//! A cache of the store's content across processes: the bytes of what a load reads, by content id, in one
//! file under the store's local directory, so the next process's load reads one file rather than asking
//! git for every object. Each entry is checked against its id as it is read (git's own hash of a blob), so
//! the cache holds no trust of its own: an entry that doesn't match is passed over and read from the store.
//! Only large reads use it; a few objects come quicker from git than the whole file.
//!
//! The kernel's signature checks are most of a load and are not cached: the kernel has no way to admit an
//! event without checking it again (see "What is deliberately simplified" in `crates/cli/README.md`).

use crate::store::{Listing, Pushed, Store, Update};
use crate::{Result, hex};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

/// Reads this large or larger go through the cache.
const LARGE: usize = 256;

/// A store whose large reads go through the cache file.
pub struct Cached<'a> {
    inner: &'a dyn Store,
}

impl<'a> Cached<'a> {
    /// The store, its large reads through the cache in its local directory.
    pub fn new(inner: &'a dyn Store) -> Cached<'a> {
        Cached { inner }
    }

    fn cached_read(&self, file: &PathBuf, ids: &[String]) -> Result<Vec<Vec<u8>>> {
        let mut have = read_file(file);
        let missing: Vec<String> = ids
            .iter()
            .filter(|id| !have.contains_key(*id))
            .cloned()
            .collect();
        if !missing.is_empty() {
            let got = self.inner.read(&missing)?;
            let mut out = Vec::new();
            for (id, bytes) in missing.iter().zip(&got) {
                record(&mut out, id, bytes);
            }
            // Best effort: a cache that can't be written is read from the store next time.
            let _ = append(file, &out);
            for (id, bytes) in missing.into_iter().zip(got) {
                have.insert(id, bytes);
            }
        }
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            match have.get(id) {
                Some(b) => out.push(b.clone()),
                None => return self.inner.read(ids),
            }
        }
        Ok(out)
    }
}

/// One entry: the id's length, the id, the content's length, the content.
fn record(out: &mut Vec<u8>, id: &str, bytes: &[u8]) {
    let (Ok(n), Ok(len)) = (u8::try_from(id.len()), u32::try_from(bytes.len())) else {
        return;
    };
    out.push(n);
    out.extend_from_slice(id.as_bytes());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
}

fn append(file: &PathBuf, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?;
    // One writer at a time, so two processes' entries don't interleave.
    f.lock()?;
    f.write_all(bytes)?;
    f.flush()?;
    Ok(())
}

/// Every entry of the file that matches its id. One cut short, by a write still going on or one that
/// stopped, ends it.
fn read_file(file: &PathBuf) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let Ok(all) = std::fs::read(file) else {
        return out;
    };
    let mut rest = all.as_slice();
    while let Some((&n, after)) = rest.split_first() {
        let n = usize::from(n);
        let (Some(id), Some(len)) = (after.get(..n), after.get(n..n + 4)) else {
            break;
        };
        let len = u32::from_be_bytes(len.try_into().unwrap_or([0; 4]));
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        let Some(bytes) = after.get(n + 4..).and_then(|b| b.get(..len)) else {
            break;
        };
        let id = String::from_utf8_lossy(id).into_owned();
        if blob_id(&id, bytes) {
            out.insert(id, bytes.to_vec());
        }
        rest = after.get(n + 4 + len..).unwrap_or_default();
    }
    out
}

/// Whether bytes are git's blob of this id: SHA-1 of `blob <length>\0<bytes>`, or SHA-256 in a
/// repository of that format.
pub fn blob_id(id: &str, bytes: &[u8]) -> bool {
    let Some(want) = hex::decode(id) else {
        return false;
    };
    let head = format!("blob {}\0", bytes.len()).into_bytes();
    match want.len() {
        20 => {
            let mut framed = Vec::with_capacity(head.len() + bytes.len() + 72);
            framed.extend_from_slice(&head);
            framed.extend_from_slice(bytes);
            sha1(framed) == want.as_slice()
        }
        32 => {
            let mut h = Sha256::new();
            h.update(&head);
            h.update(bytes);
            let d: [u8; 32] = h.finalize().into();
            d == want.as_slice()
        }
        _ => false,
    }
}

/// SHA-1, for checking git's ids; never for anything Ratchet itself names.
#[allow(
    clippy::indexing_slicing,
    reason = "fixed-size arrays at constant places"
)]
fn sha1(mut msg: Vec<u8>) -> [u8; 20] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let bits = (msg.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (slot, word) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *slot = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..20 => ((b & c) | (!b & d), 0x5A82_7999),
                20..40 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..60 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (chunk, x) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *chunk = x.to_be_bytes();
    }
    out
}

impl Store for Cached<'_> {
    fn local(&self) -> Result<Option<String>> {
        self.inner.local()
    }
    fn listing(&self, version: &str) -> Result<Listing> {
        self.inner.listing(version)
    }
    fn read(&self, ids: &[String]) -> Result<Vec<Vec<u8>>> {
        let file = (ids.len() >= LARGE)
            .then(|| self.inner.local_dir().ok())
            .flatten()
            .map(|d| d.join("cache").join("blobs"));
        match file {
            Some(file) => self.cached_read(&file, ids),
            None => self.inner.read(ids),
        }
    }
    fn put(&self, bytes: &[u8]) -> Result<String> {
        self.inner.put(bytes)
    }
    fn commit(&self, listing: &Listing, parents: &[String], message: &str) -> Result<String> {
        self.inner.commit(listing, parents, message)
    }
    fn advance(&self, new: &str, old: Option<&str>) -> Result<()> {
        self.inner.advance(new, old)
    }
    fn fetch(&self, remote: &str) -> Result<Option<String>> {
        self.inner.fetch(remote)
    }
    fn join(&self, a: Option<&str>, b: Option<&str>) -> Result<Option<String>> {
        self.inner.join(a, b)
    }
    fn push(&self, remote: &str, version: &str, also: &[Update]) -> Result<Pushed> {
        self.inner.push(remote, version, also)
    }
    fn has_remote(&self, remote: &str) -> Result<bool> {
        self.inner.has_remote(remote)
    }
    fn local_dir(&self) -> Result<PathBuf> {
        self.inner.local_dir()
    }
    fn added(&self, from: &str, to: &str) -> Result<Option<Listing>> {
        self.inner.added(from, to)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn git_ids_check_out() {
        assert_eq!(
            hex::encode(&sha1(b"abc".to_vec())),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex::encode(&sha1(vec![b'a'; 1000])),
            "291e9a6c66994949b57ba5e650361e98fc36b1ba"
        );
        // The empty blob, as every git names it.
        assert!(blob_id("e69de29bb2d1d6434b8b29ae775ad8c2e48c5391", b""));
        assert!(!blob_id("e69de29bb2d1d6434b8b29ae775ad8c2e48c5391", b"x"));
    }

    #[test]
    fn an_entry_that_doesnt_match_its_id_or_is_cut_short_is_passed_over() {
        let dir = std::env::temp_dir().join(format!("ratchet-cache-test-{}", std::process::id()));
        let file = dir.join("blobs");
        let _ = std::fs::remove_dir_all(&dir);
        let mut out = Vec::new();
        record(&mut out, "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391", b"");
        record(
            &mut out,
            "e69de29bb2d1d6434b8b29ae775ad8c2e48c5392",
            b"forged",
        );
        record(
            &mut out,
            "ce013625030ba8dba906f756967f9e9ca394464a",
            b"hello\n",
        );
        append(&file, &out).unwrap();
        append(&file, &[40, b'0']).unwrap();
        let got = read_file(&file);
        assert_eq!(got.len(), 2);
        assert_eq!(
            got.get("ce013625030ba8dba906f756967f9e9ca394464a")
                .map(Vec::as_slice),
            Some(&b"hello\n"[..])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
