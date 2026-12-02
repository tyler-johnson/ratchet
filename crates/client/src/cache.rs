//! A cache of the store's content across processes: the bytes of what a load reads, by content id, in one
//! file under the store's local directory, so the next process's load reads one file rather than asking
//! git for every object. Each entry is checked against its id as it is read (git's own hash of a blob), so
//! the cache holds no trust of its own: an entry that doesn't match is passed over and read from the store.
//! Only large reads use it; a few objects come quicker from git than the whole file.
//!
//!
//! The kernel's signature checks, most of a load, are kept too, as [`Checks`]: a keyed record of each check a
//! load made, under a secret in the user's config directory, which the next load gives the kernel in place of
//! checking the signature again (formats §3, Kept checks). A record the kernel finds isn't of the bytes and
//! their grant's key under that secret is passed over and the signature checked, so a file anyone wrote can
//! cost time and never admits anything: only whoever can read the secret can make a record.

use crate::store::{Listing, Pushed, Store, Update};
use crate::{Result, hex, hmac};
use kernel::{Digest, Ledger, Record, Secret, Verified};
use sha2::{Digest as _, Sha256};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Reads this large or larger go through the cache.
const LARGE: usize = 256;

/// A store whose large reads go through the cache file, and whose loads keep their checks.
pub struct Cached<'a> {
    inner: &'a dyn Store,
    checks: Option<&'a Checks>,
}

impl<'a> Cached<'a> {
    /// The store, its large reads through the cache in its local directory.
    pub fn new(inner: &'a dyn Store) -> Cached<'a> {
        Cached {
            inner,
            checks: None,
        }
    }

    /// The store, as [`Cached::new`], with the checks its loads give the kernel and keep.
    pub fn with_checks(inner: &'a dyn Store, checks: Option<&'a Checks>) -> Cached<'a> {
        Cached { inner, checks }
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

fn append(file: &Path, bytes: &[u8]) -> Result<()> {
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

/// The secret records are made under, in the user's config directory.
pub const SECRET_FILE: &str = "checks.secret";

/// What a file of records starts with: the MAC of this under the secret, so a file made under another
/// secret is read as empty, and replaced.
const HEADER: &[u8] = b"ratchet kept checks file v1";

/// One record in the file: the event's id, then the record.
const ENTRY: usize = 33 + 32;

/// Keyed records of the signature checks loads made, kept across processes in a file under the store's
/// local directory (formats §3, Kept checks). A load gives the kernel each event's record in place of checking
/// its signature, and keeps records of what it admitted that had none.
///
/// What it trusts: the secret, which is the user's, in their config directory, never in the repository. A
/// writer of the records file who can't read the secret can drop records, keep stale ones or write junk: each
/// costs a signature check, and changes no answer of the kernel's. A record that is junk is passed over and
/// not made again, so a file written to slow loads stays slow until it is removed.
pub struct Checks {
    secret: Secret,
    header: [u8; 32],
    file: PathBuf,
    /// The records read, and those kept since.
    have: RefCell<BTreeMap<Digest, Record>>,
    /// Whether the file is of this secret, so records are appended to it; else it is written anew.
    ours: RefCell<bool>,
}

impl Checks {
    /// The records in a store's local directory, under the secret in `config` (made there if there is none):
    /// in `cache/checks/`, a file for each secret, named by its header's first bytes, so users who share a
    /// clone each keep their own. None where the secret can't be read or made: then every signature is checked.
    pub fn open(config: &Path, store: &dyn Store) -> Option<Checks> {
        let secret = secret(&config.join(SECRET_FILE))?;
        let name = hex::encode(hmac::sha256(&secret, HEADER).get(..8)?);
        let file = store
            .local_dir()
            .ok()?
            .join("cache")
            .join("checks")
            .join(name);
        Some(Checks::at(&secret, file))
    }

    /// The records in a file, under a secret.
    pub fn at(secret: &[u8; 32], file: PathBuf) -> Checks {
        let header = hmac::sha256(secret, HEADER);
        let mut have = BTreeMap::new();
        let all = std::fs::read(&file).unwrap_or_default();
        let mine = all.get(..32) == Some(header.as_slice());
        let entries = all.get(32..).unwrap_or_default();
        // An entry cut short, by a write still going on or one that stopped, ends it; the next records kept
        // write the file anew, since one appended after it wouldn't be read.
        let (whole, cut) = entries.as_chunks::<ENTRY>();
        let ours = mine && cut.is_empty();
        if mine {
            for entry in whole {
                let (id, record) = entry.split_at(33);
                if let (Some(id), Ok(record)) =
                    (Digest::from_bytes(id), <[u8; 32]>::try_from(record))
                {
                    have.insert(id, Record::from_bytes(record));
                }
            }
        }
        Checks {
            secret: Secret::new(secret),
            header,
            file,
            have: RefCell::new(have),
            ours: RefCell::new(ours),
        }
    }

    /// The record of an event's check, to give the kernel, if one is kept.
    pub fn given(&self, id: &Digest) -> Option<Verified> {
        let record = *self.have.borrow().get(id)?;
        Some(Verified::recorded(&self.secret, record))
    }

    /// How many records are kept.
    pub fn len(&self) -> usize {
        self.have.borrow().len()
    }

    /// Whether none is.
    pub fn is_empty(&self) -> bool {
        self.have.borrow().is_empty()
    }

    /// Keeps a record of each of these events the ledger admitted that has none. Best effort: records that
    /// can't be written are made again by a later load.
    pub fn keep(&self, ledger: &Ledger, ids: &[Digest]) {
        let mut out = Vec::new();
        {
            let mut have = self.have.borrow_mut();
            for id in ids {
                if have.contains_key(id) {
                    continue;
                }
                if let Some(record) = ledger.record_of(id, &self.secret) {
                    have.insert(*id, record);
                    out.extend_from_slice(id.as_bytes());
                    out.extend_from_slice(&record.to_bytes());
                }
            }
        }
        if out.is_empty() {
            return;
        }
        let mut ours = self.ours.borrow_mut();
        if *ours {
            let _ = append(&self.file, &out);
            return;
        }
        // Another secret's file, or none: written anew, with every record held.
        let mut all = self.header.to_vec();
        for (id, record) in self.have.borrow().iter() {
            all.extend_from_slice(id.as_bytes());
            all.extend_from_slice(&record.to_bytes());
        }
        *ours = write_new(&self.file, &all).is_ok();
    }
}

/// The secret in a file, made there if there is none: 32 bytes from the system's randomness, as hex, readable
/// only by the user where the system says who may read a file.
fn secret(file: &Path) -> Option<[u8; 32]> {
    let read = |file: &Path| -> Option<[u8; 32]> {
        let text = std::fs::read_to_string(file).ok()?;
        hex::decode(text.lines().next()?.trim())?.try_into().ok()
    };
    if file.exists() {
        return read(file);
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    std::fs::create_dir_all(file.parent()?).ok()?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(file) {
        Ok(mut f) => {
            let text = format!(
                "{}\n# The secret this user's ratchet keeps records of signature checks under. Keep it \
                 private: whoever reads it can make a record the kernel takes.\n",
                hex::encode(&bytes)
            );
            f.write_all(text.as_bytes()).ok()?;
            Some(bytes)
        }
        // Another process made it first: its secret is the one.
        Err(_) => read(file),
    }
}

fn write_new(file: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(file)?;
    // One writer at a time; the file is emptied only once this one holds it.
    f.lock()?;
    f.set_len(0)?;
    f.write_all(bytes)?;
    f.flush()?;
    Ok(())
}

impl Store for Cached<'_> {
    fn checks(&self) -> Option<&Checks> {
        self.checks
    }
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
    fn a_secret_is_made_once_and_read_back() {
        let dir = std::env::temp_dir().join(format!("ratchet-secret-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(SECRET_FILE);
        let made = secret(&file).unwrap();
        assert_eq!(secret(&file), Some(made));
        assert_ne!(made, [0; 32]);
        std::fs::write(&file, "not hex\n").unwrap();
        assert_eq!(
            secret(&file),
            None,
            "a secret that doesn't read is none, never replaced"
        );
        let _ = std::fs::remove_dir_all(&dir);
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
