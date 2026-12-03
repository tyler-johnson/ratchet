//! A cache of the store's content across processes: the bytes of what a load reads, by content id, in one
//! file under the store's local directory, so the next process's load reads one file rather than asking
//! git for every object. Each entry is checked against its id as it is read (git's own hash of a blob), so
//! the cache holds no trust of its own: an entry that doesn't match is passed over and read from the store.
//! Only large reads use it; a few objects come quicker from git than the whole file. It is read and written
//! through no link, in a cache directory that is none, and a process waits at most a second for another's
//! lock on it, so whoever writes the cache can make a load read the store from git, and nothing else.
//!
//!
//! The kernel's signature checks, most of a load, are kept too, as [`Checks`]: a keyed record of each check a
//! load made, under a secret in the user's config directory, which the next load gives the kernel in place of
//! checking the signature again (formats §3, Kept checks). A record the kernel finds isn't of the bytes and
//! their grant's key under that secret is passed over and the signature checked, so a file anyone wrote
//! never admits anything, and costs a load at most a bounded read, a second's wait and checking every
//! signature: only whoever can read the secret can make a record.

use crate::store::{Listing, Pushed, Store, Update};
use crate::{Error, Result, hex, hmac};
use kernel::{Digest, Ledger, Record, Secret, Verified};
use sha2::{Digest as _, Sha256};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Reads this large or larger go through the cache.
const LARGE: usize = 256;

/// What the content cache starts with, so a load appends only to a file the cache made: one a link names,
/// which whoever made the link couldn't write, can't start with it.
const BLOBS: &[u8] = b"ratchet content cache v1\n";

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

    fn cached_read(&self, file: &Path, ids: &[String]) -> Result<Vec<Vec<u8>>> {
        if file.parent().is_some_and(is_link) {
            return self.inner.read(ids);
        }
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

/// Appends entries to the file through no link, one writer at a time so two processes' entries don't
/// interleave, waiting at most [`WAIT`] for another; makes it where there is none, and replaces it, never
/// writing through it, where it is a link or no plain file.
fn append(file: &Path, bytes: &[u8]) -> Result<()> {
    let anew = || write_new(file, &[BLOBS, bytes].concat());
    let mut f = match open_plain(file, true) {
        Ok(Some(f)) => f,
        Ok(None) | Err(_) => return anew(),
    };
    if !hold(&f, true) {
        return Err(Error::new("the cache is held by another process"));
    }
    let mut head = [0u8; BLOBS.len()];
    if f.read_exact(&mut head).is_err() || head != BLOBS {
        drop(f);
        return anew();
    }
    f.seek(SeekFrom::End(0))?;
    f.write_all(bytes)?;
    f.flush()?;
    Ok(())
}

/// Every entry of the file that matches its id. One cut short, by a write still going on or one that
/// stopped, ends it. Read through no link, waiting at most [`WAIT`] for a writer.
fn read_file(file: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let Ok(Some(mut f)) = open_plain(file, false) else {
        return out;
    };
    let mut all = Vec::new();
    if !hold(&f, false) || f.read_to_end(&mut all).is_err() {
        return out;
    }
    drop(f);
    let Some(mut rest) = all.strip_prefix(BLOBS) else {
        return out;
    };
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

/// The fewest records a load reads before it calls a file too long: 4 MiB of them.
const LEAST: usize = 1 << 16;

/// How long a load waits for another process's hold on the records file, as one appending, before it
/// checks every signature instead.
const WAIT: Duration = Duration::from_secs(1);

/// Keyed records of the signature checks loads made, kept across processes in a file under the store's
/// local directory (formats §3, Kept checks). A load gives the kernel each event's record in place of checking
/// its signature, and keeps a record of each event it admitted whose signature the kernel checked: one that
/// had none, or whose record didn't stand, as one of another copy of the id.
///
/// What it trusts: the secret, which is the user's, in their config directory, never in the repository.
/// Whoever can write the cache but can't read the secret can drop records, keep stale ones or write junk:
/// each costs one signature check, once, since the record kept in its place stands the next time; and they
/// can cost nothing else. A load reads the file only through no link, and refuses a checks directory that is
/// one; it writes a file anew only by renaming a new one into place, so it never empties or writes through
/// a file that isn't the cache's own; it waits at most a second for a lock, and reads at most four records
/// for each event it loads (at least 65,536), so whoever holds the file or makes it long costs a load at most
/// those, then every signature checked, and says so.
pub struct Checks {
    secret: Secret,
    header: [u8; 32],
    file: PathBuf,
    /// The directories the file is in, from the store's local one down: none may be a link.
    dirs: Vec<PathBuf>,
    kept: RefCell<Kept>,
    /// What a user should be told: why records were passed over, or a secret made anew.
    notes: RefCell<Vec<String>>,
}

/// The records held, read from the file at the first load.
#[derive(Default)]
struct Kept {
    read: bool,
    /// Records are neither read nor kept: the checks directory is a link.
    off: bool,
    have: BTreeMap<Digest, Record>,
    /// Whether the file is of this secret, whole and within the bound, so records are appended to it; else
    /// it is written anew.
    ours: bool,
}

impl Checks {
    /// The records in a store's local directory, under the secret in `config` (made there if there is none,
    /// or none that reads): in `cache/checks/`, a file for each secret, named by its header's first bytes, so
    /// users who share a clone each keep their own. An error, to tell the user, where the secret can't be
    /// read or made: then every signature is checked.
    pub fn open(config: &Path, store: &dyn Store) -> std::result::Result<Checks, String> {
        let mut notes = Vec::new();
        let secret = secret(&config.join(SECRET_FILE), &mut notes)?;
        let name = hex::encode(hmac::sha256(&secret, HEADER).get(..8).unwrap_or_default());
        let local = store.local_dir().map_err(|e| e.to_string())?;
        let cache = local.join("cache");
        let dir = cache.join("checks");
        let mut checks = Checks::at(&secret, dir.join(name));
        checks.dirs = vec![local, cache, dir];
        checks.notes.borrow_mut().extend(notes);
        Ok(checks)
    }

    /// The records in a file, under a secret. Nothing is read until a load asks for a record.
    pub fn at(secret: &[u8; 32], file: PathBuf) -> Checks {
        let dirs = file.parent().map(Path::to_path_buf).into_iter().collect();
        Checks {
            secret: Secret::new(secret),
            header: hmac::sha256(secret, HEADER),
            file,
            dirs,
            kept: RefCell::new(Kept::default()),
            notes: RefCell::new(Vec::new()),
        }
    }

    /// Reads the file, once, for a load of this many events: at most four records for each, and at least
    /// 65,536. A file longer than that is read as none and written anew with the records this load keeps.
    pub fn load(&self, events: usize) {
        if self.kept.borrow().read {
            return;
        }
        let bound = events.saturating_mul(4).max(LEAST);
        let kept = self.read(bound);
        *self.kept.borrow_mut() = kept;
    }

    fn read(&self, bound: usize) -> Kept {
        let mut kept = Kept {
            read: true,
            ..Kept::default()
        };
        if let Some(dir) = self.dirs.iter().find(|d| is_link(d)) {
            self.note(format!(
                "{} is a link, so no records of signature checks are read or kept through it, and every \
                 signature is checked; remove it to keep them again",
                dir.display()
            ));
            kept.off = true;
            return kept;
        }
        let mut f = match open_plain(&self.file, false) {
            Ok(Some(f)) => f,
            Ok(None) => return kept,
            Err(why) => {
                self.note(format!(
                    "the records of signature checks in {} {why}: every signature is checked, and the file \
                     written anew",
                    self.file.display()
                ));
                return kept;
            }
        };
        if !hold(&f, false) {
            self.note(format!(
                "the records of signature checks in {} are held by another process: every signature is checked, \
                 and the file written anew",
                self.file.display()
            ));
            return kept;
        }
        let limit =
            u64::try_from(bound.saturating_mul(ENTRY).saturating_add(32)).unwrap_or(u64::MAX);
        let len = f.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
        if len > limit {
            self.note(format!(
                "the records of signature checks in {} hold more than {bound}, four for each event loaded: \
                 they are passed over, and the file written anew",
                self.file.display()
            ));
            return kept;
        }
        let mut all = Vec::new();
        if (&mut f).take(limit).read_to_end(&mut all).is_err() {
            return kept;
        }
        drop(f);
        let mine = all.get(..32) == Some(self.header.as_slice());
        let entries = all.get(32..).unwrap_or_default();
        // An entry cut short, by a write still going on or one that stopped, ends it; the next records kept
        // write the file anew, since one appended after it wouldn't be read. Of two records of one id, the
        // later stands: it was kept in place of one that didn't.
        let (whole, cut) = entries.as_chunks::<ENTRY>();
        kept.ours = mine && cut.is_empty();
        if mine {
            for entry in whole {
                let (id, record) = entry.split_at(33);
                if let (Some(id), Ok(record)) =
                    (Digest::from_bytes(id), <[u8; 32]>::try_from(record))
                {
                    kept.have.insert(id, Record::from_bytes(record));
                }
            }
        }
        kept
    }

    fn note(&self, note: String) {
        self.notes.borrow_mut().push(note);
    }

    /// What the user should be told since this was last asked: records passed over, and why.
    pub fn notes(&self) -> Vec<String> {
        std::mem::take(&mut *self.notes.borrow_mut())
    }

    /// The record of an event's check, to give the kernel, if one is kept.
    pub fn given(&self, id: &Digest) -> Option<Verified> {
        self.load(0);
        let record = *self.kept.borrow().have.get(id)?;
        Some(Verified::recorded(&self.secret, record))
    }

    /// How many records are kept.
    pub fn len(&self) -> usize {
        self.load(0);
        self.kept.borrow().have.len()
    }

    /// Whether none is.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Keeps a record of each of these events the ledger admitted whose signature it checked: the ledger
    /// gives a check of no other (`Ledger::verified`). So an event with no record gets one, and one whose
    /// record didn't stand, as a record of another copy of its id or junk, gets its own in its place. Best
    /// effort: records that can't be written are made again by a later load.
    pub fn keep(&self, ledger: &Ledger, ids: &[Digest]) {
        self.load(ids.len());
        let mut kept = self.kept.borrow_mut();
        if kept.off {
            return;
        }
        let mut out = Vec::new();
        for id in ids {
            let Some(record) = ledger.record_of(id, &self.secret) else {
                continue;
            };
            if kept.have.get(id) == Some(&record) {
                continue;
            }
            kept.have.insert(*id, record);
            out.extend_from_slice(id.as_bytes());
            out.extend_from_slice(&record.to_bytes());
        }
        if out.is_empty() {
            return;
        }
        if self.dirs.iter().any(|d| is_link(d)) {
            return;
        }
        if kept.ours {
            match self.append(&out) {
                Ok(true) => return,
                Ok(false) => {}
                Err(_) => {
                    self.note(format!(
                        "the records of signature checks in {} are held by another process: they are kept by a \
                         later load",
                        self.file.display()
                    ));
                    return;
                }
            }
        }
        // Another secret's file, none, or one passed over: written anew, with every record held.
        let mut all = self.header.to_vec();
        for (id, record) in &kept.have {
            all.extend_from_slice(id.as_bytes());
            all.extend_from_slice(&record.to_bytes());
        }
        kept.ours = write_new(&self.file, &all).is_ok();
    }

    /// Appends records to the file, if it is still this secret's and no link: false where it isn't, or the
    /// write failed, so the file is written anew; an error where it is held too long.
    fn append(&self, bytes: &[u8]) -> Result<bool> {
        let Ok(Some(mut f)) = open_plain(&self.file, true) else {
            return Ok(false);
        };
        if !hold(&f, true) {
            return Err(Error::new("held"));
        }
        let mut head = [0u8; 32];
        if f.read_exact(&mut head).is_err() || head != self.header {
            return Ok(false);
        }
        // A write that fails part way leaves an entry cut short: the file is written anew instead.
        let wrote = f
            .seek(SeekFrom::End(0))
            .and_then(|_| f.write_all(bytes))
            .and_then(|()| f.flush());
        Ok(wrote.is_ok())
    }
}

/// Whether a path is a link: a symbolic one, or on Windows a junction or any other reparse point.
fn is_link(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

#[cfg(windows)]
const REPARSE_POINT: u32 = 0x400;

/// Opens a file the cache made, for reading and, with `write`, appending, without following a link and
/// without waiting on what isn't a plain file: none where there is none, and why it isn't one to read
/// otherwise. A hard link, which a plain file can be, is refused where the system says how many names it
/// has.
fn open_plain(file: &Path, write: bool) -> std::result::Result<Option<File>, String> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(write);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: a link is opened itself, not what it names.
        options.custom_flags(0x0020_0000);
    }
    #[cfg(unix)]
    let before = match std::fs::symlink_metadata(file) {
        Ok(m) if m.file_type().is_file() => m,
        Ok(_) => return Err("aren't a plain file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("can't be read ({e})")),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK, so a pipe put in the file's place between the look above and the open can't hold it.
        #[cfg(target_os = "linux")]
        options.custom_flags(0o4000);
        #[cfg(target_os = "macos")]
        options.custom_flags(0x4);
    }
    let f = match options.open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("can't be read ({e})")),
    };
    let meta = f.metadata().map_err(|e| format!("can't be read ({e})"))?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return Err("are a link".into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (meta.dev(), meta.ino()) != (before.dev(), before.ino()) {
            return Err("are a link".into());
        }
        if meta.nlink() != 1 {
            return Err("have another name, a hard link".into());
        }
    }
    if !meta.is_file() {
        return Err("aren't a plain file".into());
    }
    Ok(Some(f))
}

/// Takes a lock on a file, shared to read or alone to write, trying for at most [`WAIT`].
fn hold(f: &File, alone: bool) -> bool {
    let start = Instant::now();
    loop {
        let got = if alone {
            f.try_lock()
        } else {
            f.try_lock_shared()
        };
        match got {
            Ok(()) => return true,
            Err(std::fs::TryLockError::WouldBlock) if start.elapsed() < WAIT => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return false,
        }
    }
}

/// A name for a new file beside another, no other process's: the process and the time.
fn beside(file: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.{nanos}.new", std::process::id()));
    file.with_file_name(name)
}

/// Writes a file anew: a new file beside it, renamed into its place, so what was there, a link or another
/// file, is replaced and never emptied or written through.
fn write_new(file: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = beside(file);
    let made = (|| -> Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&new)?;
        f.write_all(bytes)?;
        f.flush()?;
        drop(f);
        std::fs::rename(&new, file)?;
        Ok(())
    })();
    if made.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    made
}

/// The secret in a file, made there if there is none, or none that reads: 32 bytes from the system's
/// randomness, as hex, readable only by the user where the system says who may read a file. A secret is
/// written beside the file and then linked or renamed into its place, so no load reads one half written;
/// one that doesn't read is replaced, and the user told. An error where none can be made.
fn secret(file: &Path, notes: &mut Vec<String>) -> std::result::Result<[u8; 32], String> {
    let read = |file: &Path| -> std::result::Result<Option<[u8; 32]>, String> {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("can't be read ({e})")),
        };
        let bytes = text.lines().next().map(str::trim).and_then(hex::decode);
        match bytes.and_then(|b| <[u8; 32]>::try_from(b).ok()) {
            Some(bytes) => Ok(Some(bytes)),
            None => Err("doesn't hold a secret".into()),
        }
    };
    let bad = match read(file) {
        Ok(Some(bytes)) => return Ok(bytes),
        Ok(None) => false,
        Err(why) => {
            notes.push(format!(
                "the secret for records of signature checks, {}, {why}: a new one is made there, so every \
                 signature is checked once more",
                file.display()
            ));
            true
        }
    };
    let cant = |e: &dyn std::fmt::Display| {
        format!(
            "no secret for records of signature checks can be made at {} ({e}): every signature is checked",
            file.display()
        )
    };
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| cant(&e))?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| cant(&e))?;
    }
    let new = beside(file);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let text = format!(
        "{}\n# The secret this user's ratchet keeps records of signature checks under. Keep it private: \
         whoever reads it can make a record the kernel takes.\n",
        hex::encode(&bytes)
    );
    let written = options
        .open(&new)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.flush()));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&new);
        return Err(cant(&e));
    }
    // Where there was none, a link that fails if another process made one first: then that one is the
    // secret. Where one didn't read, or the system makes no links, a rename that replaces it.
    let placed = if bad {
        std::fs::rename(&new, file)
    } else {
        match std::fs::hard_link(&new, file) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(_) => std::fs::rename(&new, file),
            Ok(()) => Ok(()),
        }
    };
    let _ = std::fs::remove_file(&new);
    if let Err(e) = placed {
        return Err(cant(&e));
    }
    match read(file) {
        Ok(Some(bytes)) => Ok(bytes),
        Ok(None) => Err(cant(&"it is gone")),
        Err(why) => Err(cant(&why)),
    }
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
        let mut notes = Vec::new();
        let made = secret(&file, &mut notes).unwrap();
        assert_eq!(secret(&file, &mut notes), Ok(made));
        assert_ne!(made, [0; 32]);
        assert!(notes.is_empty(), "{notes:?}");
        // One that doesn't read, as one left empty by a write that stopped, is made anew, and the user told.
        for bad in ["not hex\n", ""] {
            std::fs::write(&file, bad).unwrap();
            let again = secret(&file, &mut notes).unwrap();
            assert_ne!(again, made);
            assert_eq!(secret(&file, &mut Vec::new()), Ok(again));
            assert_eq!(notes.len(), 1, "{notes:?}");
            notes.clear();
        }
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            1,
            "no file left beside it"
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
