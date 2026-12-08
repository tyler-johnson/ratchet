//! A cache of the store's content across processes: the bytes of what a load reads, by content id, in one
//! file under the store's local directory, so the next process's load reads one file rather than asking
//! git for every object. Each entry is checked against its id as it is read (git's own hash of a blob), so
//! the cache holds no trust of its own: an entry that doesn't match is passed over and read from the store.
//! Only large reads use it; a few objects come quicker from git than the whole file. So whoever writes the
//! cache can make a load read the store from git, or read a long file of entries that match their ids, which
//! nothing bounds yet (decisions O113), and nothing else.
//!
//! The kernel's signature checks, most of a load, are kept too, as [`Checks`]: a keyed record of each check a
//! load made, under a secret in the user's config directory, which the next load gives the kernel in place of
//! checking the signature again (formats §3, Kept checks). A record the kernel finds isn't of the bytes and
//! their grant's key under that secret is passed over and the signature checked, so a file anyone wrote
//! never admits anything, and costs a load at most a bounded read, a second's wait and checking every
//! signature: only whoever can read the secret can make a record. The records a load reads are sealed under
//! the secret too, so whatever else is in the file is never taken for one.
//!
//! Both files are read and written in a [`Dir`]: the cache's directories, each opened through no link for one
//! read or write, with every file reached through the one opened, so a directory swapped for a link meanwhile
//! takes no read or write elsewhere (decisions P340). Every lock a load waits for shares one second ([`Wait`]).

use crate::store::{Listing, Pushed, Store, Update};
use crate::{Result, hex, hmac};
use kernel::{Digest, Ledger, Record, Secret, Verified};
use sha2::{Digest as _, Sha256};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Reads this large or larger go through the cache.
const LARGE: usize = 256;

/// The content cache's name, in the cache directory.
const BLOBS_FILE: &str = "blobs";

/// What the content cache starts with, so a load appends only to a file the cache made: one a link names,
/// which whoever made the link couldn't write, can't start with it.
const BLOBS: &[u8] = b"ratchet content cache v1\n";

/// A store whose large reads go through the cache file, and whose loads keep their checks.
pub struct Cached<'a> {
    inner: &'a dyn Store,
    checks: Option<&'a Checks>,
    /// What this load has waited for locks, where it keeps no checks; with checks, theirs.
    wait: Wait,
}

impl<'a> Cached<'a> {
    /// The store, its large reads through the cache in its local directory.
    pub fn new(inner: &'a dyn Store) -> Cached<'a> {
        Cached {
            inner,
            checks: None,
            wait: Wait::default(),
        }
    }

    /// The store, as [`Cached::new`], with the checks its loads give the kernel and keep. A load through it
    /// begins: every lock it waits for, of the records or the content cache, shares one second.
    pub fn with_checks(inner: &'a dyn Store, checks: Option<&'a Checks>) -> Cached<'a> {
        if let Some(c) = checks {
            c.wait.begin();
        }
        Cached {
            inner,
            checks,
            wait: Wait::default(),
        }
    }

    fn wait(&self) -> &Wait {
        self.checks.map_or(&self.wait, |c| &c.wait)
    }

    /// The ids' content through the cache in `local`'s `cache/`. Its directory is opened for the read, and
    /// again for the write after git is read, each time through no link, so one swapped for a link while git
    /// is read is refused, not written through: then the content comes from git alone.
    fn cached_read(&self, local: &Path, ids: &[String]) -> Result<Vec<Vec<u8>>> {
        let wait = self.wait();
        let mut have = match Dir::open(local, &["cache"], false) {
            Ok(Some(dir)) => read_file(&dir, wait),
            Ok(None) => BTreeMap::new(),
            Err(_) => return self.inner.read(ids),
        };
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
            if let Ok(Some(dir)) = Dir::open(local, &["cache"], true) {
                let _ = append(&dir, &out, wait);
            }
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

/// Appends entries to the content cache, one writer at a time so two processes' entries don't interleave;
/// makes it where there is none, and writes it anew, never writing through it, where it is a link, no plain
/// file, or doesn't start as the cache's own.
fn append(dir: &Dir, bytes: &[u8], wait: &Wait) -> std::result::Result<(), String> {
    let anew = || {
        dir.write_new(
            BLOBS_FILE,
            &[BLOBS, bytes].concat(),
            &|head| head.starts_with(BLOBS),
            wait,
        )
    };
    let mut f = match dir.file(BLOBS_FILE, true) {
        Ok(Some(f)) => f,
        Ok(None) | Err(_) => return anew(),
    };
    if !hold(&f, true, wait) {
        return Err("is held by another process".into());
    }
    let mut head = [0u8; BLOBS.len()];
    if f.read_exact(&mut head).is_err() || head != BLOBS {
        drop(f);
        return anew();
    }
    f.seek(SeekFrom::End(0))
        .and_then(|_| f.write_all(bytes))
        .and_then(|()| f.flush())
        .map_err(|e| format!("can't be written ({e})"))
}

/// Every entry of the content cache that matches its id. One cut short, by a write still going on or one
/// that stopped, ends it.
fn read_file(dir: &Dir, wait: &Wait) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let Ok(Some(mut f)) = dir.file(BLOBS_FILE, false) else {
        return out;
    };
    let mut all = Vec::new();
    if !hold(&f, false, wait) || f.read_to_end(&mut all).is_err() {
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

/// What the records file's name is the MAC of, under the secret, so each secret has its own file: draft 16's
/// header, which a file of this secret written then still starts with.
const NAME: &[u8] = b"ratchet kept checks file v1";

/// What a file of records starts with: the MAC under the secret of this, the ledger's id, the file's place and its
/// bound, then the bound; so a file of another secret, another ledger or another place is read as none, and nobody
/// without the secret can raise the bound (decisions P344, P381). Draft 4's files, `v3`, read as none once.
const HEADER: &[u8] = b"ratchet kept checks file v4\0";

/// What the seal is the MAC of, under the secret, with the header's MAC and bound, the count of records and the
/// records: so only records a load of the secret's holder wrote are read, and whatever else is in the file is
/// never taken for one (decisions P397).
const SEAL: &[u8] = b"ratchet kept checks records v4\0";

/// The part of the header its MAC signs: the MAC, then the bound as eight bytes, big-endian.
const SIGNED: usize = 32 + 8;

/// The header's length: the MAC and the bound, the count of records as eight bytes, big-endian, then the seal.
const HEAD: usize = SIGNED + 8 + 32;

/// One record in the file: the event's id, then the record.
const ENTRY: usize = 33 + 32;

/// The fewest records a load reads before it calls a file too long: 4 MiB of them.
const LEAST: usize = 1 << 16;

/// How long a load waits, for every lock it waits for together, before it reads past them: the records
/// checking every signature, the content cache reading from git.
const WAIT: Duration = Duration::from_secs(1);

/// Keyed records of the signature checks loads made, kept across processes in a file under the store's
/// local directory (formats §3, Kept checks). A load gives the kernel each event's record in place of checking
/// its signature, and keeps a record of each event it admitted whose signature the kernel checked: one that
/// had none, or whose record didn't stand, as one of another copy of the id.
///
/// What it trusts: the secret, which is the user's, in their config directory, never in the repository.
/// The records are sealed under it: a file whose records the seal doesn't match, as one whoever writes the cache
/// changed or a write that stopped cut short, is read as none, said, and written anew; bytes after the records
/// are never read, and the file is written anew without them. So whoever can write the cache but can't read the
/// secret can add nothing a load reads: they can remove the file or change it, each of which costs a check of
/// every signature, once, or put back an older file of the user's, which costs a check of each record it lacks,
/// once; and they can cost nothing else. The file is read and written in its directory opened through no link ([`Dir`]),
/// refusing a checks directory, or one above it, that is one; it is written anew, never appended to, so no
/// other name for it is written through; a load waits at most a second for locks in all, and reads at most
/// the bound the file's header carries, four records for each event of the largest load that wrote it, and
/// at least 65,536. A load signs only a bound its own ledger justifies, and past it drops the records of events
/// its ledger doesn't hold, by id, so neither the bound nor the file grows past what the user's own loads
/// allow, and whoever holds the file costs a load at most a second, then every signature checked, and says
/// so. Something at the file's name that can't be written over, a directory, or where the file is written in
/// place a link, turns records off until the user removes it, and every load says so (decisions P398).
pub struct Checks {
    secret: Secret,
    /// The secret's bytes, which the file's header is the MAC under.
    key: [u8; 32],
    /// The MAC of [`NAME`]: the file's name.
    tag: [u8; 32],
    /// The directory the file is in: the top, then each directory below it, in the one before.
    top: PathBuf,
    below: Vec<&'static str>,
    name: String,
    /// Where the file is, as its header's MAC names it ([`place`]).
    place: Vec<u8>,
    /// Whether its directory may be confined ([`Dir`]): false, for tests, to write as where none can be.
    confined: bool,
    kept: RefCell<Kept>,
    /// What a user should be told: why records were passed over, or a secret made anew.
    notes: RefCell<Vec<String>>,
    /// What the load under way has waited for locks.
    wait: Wait,
}

/// The records held, read from the file at the first load.
#[derive(Default)]
struct Kept {
    read: bool,
    /// Records are neither read nor kept: a directory the file is in is a link, or no directory, or what is at
    /// the file's name can't be written over.
    off: bool,
    /// The file is to be written anew though no record is new: it holds what no load wrote, after the records
    /// or in their place.
    stale: bool,
    /// The ledger read for, whose id the header's MAC names.
    ledger: Option<Digest>,
    have: BTreeMap<Digest, Record>,
    /// The bound the file is written with: the largest of the one its header carried, this process's first
    /// load's and four for each event its ledger holds; never raised by the records held (decisions P380).
    most: usize,
}

impl Checks {
    /// The records in a store's local directory, under the secret in `config` (made there if there is none,
    /// or none that reads): in `cache/checks/`, a file for each secret, named by the MAC of [`NAME`], so
    /// users who share a clone each keep their own. An error, to tell the user, where the secret can't be
    /// read or made: then every signature is checked.
    pub fn open(config: &Path, store: &dyn Store) -> std::result::Result<Checks, String> {
        let mut notes = Vec::new();
        let secret = secret(&config.join(SECRET_FILE), &mut notes)?;
        let local = store.local_dir().map_err(|e| e.to_string())?;
        let mut checks = Checks::at(&secret, local.join("cache").join("checks").join("-"));
        checks.name = hex::encode(checks.tag.get(..8).unwrap_or_default());
        checks.place = place(&local, &["cache", "checks"], &checks.name);
        checks.top = local;
        checks.below = vec!["cache", "checks"];
        checks.notes.borrow_mut().extend(notes);
        Ok(checks)
    }

    /// The records in a file, under a secret, the file's directory no link. Nothing is read until a load
    /// asks for a record.
    pub fn at(secret: &[u8; 32], file: PathBuf) -> Checks {
        let top = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Checks {
            secret: Secret::new(secret),
            key: *secret,
            tag: hmac::sha256(secret, NAME),
            place: place(&top, &[], &name),
            top,
            below: Vec::new(),
            name,
            confined: true,
            kept: RefCell::new(Kept::default()),
            notes: RefCell::new(Vec::new()),
            wait: Wait::default(),
        }
    }

    /// Where the file is, to tell the user.
    fn file(&self) -> PathBuf {
        let mut file = self.top.clone();
        file.extend(&self.below);
        file.join(&self.name)
    }

    /// For tests: the file written as where no directory is reached by its handle (decisions O120), in place.
    #[doc(hidden)]
    #[must_use]
    pub fn in_place(mut self) -> Checks {
        self.confined = false;
        self
    }

    /// The signed part of this file's header, for this ledger, written with this bound.
    fn header(&self, ledger: &Digest, most: u64) -> [u8; SIGNED] {
        let most = most.to_be_bytes();
        let place = u64::try_from(self.place.len())
            .unwrap_or(u64::MAX)
            .to_be_bytes();
        let signed = [HEADER, ledger.as_bytes(), &place, &self.place, &most].concat();
        let mac = hmac::sha256(&self.key, &signed);
        let mut out = [0u8; SIGNED];
        for (o, b) in out.iter_mut().zip(mac.iter().chain(&most)) {
            *o = *b;
        }
        out
    }

    /// The bound a header carries, where it is this secret's, for this ledger and this file.
    fn bound_of(&self, ledger: &Digest, head: &[u8]) -> Option<usize> {
        let most: [u8; 8] = head.get(32..SIGNED)?.try_into().ok()?;
        let most = u64::from_be_bytes(most);
        let want = self.header(ledger, most);
        hmac::equal(head.get(..SIGNED)?, &want).then(|| usize::try_from(most).unwrap_or(usize::MAX))
    }

    /// The seal over records: the MAC under the secret of [`SEAL`], the header's signed part and count, and the
    /// records.
    fn seal(&self, signed: &[u8], records: &[u8]) -> [u8; 32] {
        hmac::sha256_parts(&self.key, &[SEAL, signed, records])
    }

    /// For tests: the file a load of the secret's holder writes for this ledger, under this bound, of these
    /// records, each an id's 33 bytes and then a record's 32. So a test can stand in for records a load of
    /// another version kept, which only the secret's holder can write.
    #[doc(hidden)]
    #[must_use]
    pub fn sealed(&self, ledger: &Digest, most: u64, records: &[u8]) -> Vec<u8> {
        let count = u64::try_from(records.len() / ENTRY).unwrap_or(u64::MAX);
        let mut signed = self.header(ledger, most).to_vec();
        signed.extend_from_slice(&count.to_be_bytes());
        let seal = self.seal(&signed, records);
        [&signed[..], &seal, records].concat()
    }

    /// Reads the file, once, for a load of this ledger of this many events (every event file the store holds,
    /// admitted or not): at most the bound its header carries, four records for each of these, and 65,536,
    /// whichever is most. A file whose header isn't this secret's for this ledger and this file, or whose
    /// records its seal doesn't match, is read as none and written anew with the records this load keeps;
    /// bytes after the records are never read, and the file is written anew without them.
    pub fn load(&self, ledger: &Digest, events: usize) {
        if self.kept.borrow().read {
            return;
        }
        let bound = events.saturating_mul(4).max(LEAST);
        let kept = self.read(ledger, bound);
        *self.kept.borrow_mut() = kept;
    }

    fn read(&self, ledger: &Digest, bound: usize) -> Kept {
        let mut kept = Kept {
            read: true,
            ledger: Some(*ledger),
            most: bound,
            ..Kept::default()
        };
        let dir = match Dir::open(&self.top, &self.below, false) {
            Ok(Some(dir)) => dir,
            Ok(None) => return kept,
            Err(why) => {
                kept.off = self.blocked(&why);
                return kept;
            }
        };
        let mut f = match dir.file(&self.name, false) {
            Ok(Some(f)) => f,
            Ok(None) => return kept,
            Err(why) => {
                if let Some(what) = self.not_a_file(&dir, dir.confined && self.confined) {
                    kept.off = self.blocked(&Blocked::Lasting(what));
                    return kept;
                }
                self.note(format!(
                    "the records of signature checks in {} {why}: this load checks every signature, and writes \
                     the file anew where it can",
                    self.file().display()
                ));
                return kept;
            }
        };
        if !hold(&f, false, &self.wait) {
            self.note(format!(
                "the records of signature checks in {} are held by another process: this load checks every \
                 signature, and writes the file anew where it can",
                self.file().display()
            ));
            return kept;
        }
        let mut head = Vec::new();
        if (&mut f).take(HEAD as u64).read_to_end(&mut head).is_err() {
            return kept;
        }
        let Some(theirs) = self.bound_of(ledger, &head) else {
            // Another secret's, ledger's or file's, an earlier draft's, cut short or junk: read as none.
            return kept;
        };
        let bound = bound.max(theirs);
        kept.most = bound;
        // The count of records, then the seal over them. Only the secret's holder writes a count, never past
        // its bound, so a load reads at most the bound, whatever the file holds after them.
        let count = head
            .get(SIGNED..SIGNED + 8)
            .and_then(|c| <[u8; 8]>::try_from(c).ok())
            .map(u64::from_be_bytes)
            .and_then(|c| usize::try_from(c).ok())
            .filter(|c| *c <= bound);
        let mut all = Vec::new();
        let read = count.is_some_and(|count| {
            let want = count.saturating_mul(ENTRY);
            (&mut f)
                .take(u64::try_from(want).unwrap_or(u64::MAX))
                .read_to_end(&mut all)
                .is_ok()
                && all.len() == want
        });
        let sealed = read
            && head.get(SIGNED + 8..HEAD).is_some_and(|seal| {
                hmac::equal(
                    seal,
                    &self.seal(head.get(..SIGNED + 8).unwrap_or_default(), &all),
                )
            });
        let len = f.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
        drop(f);
        if !sealed {
            self.note(format!(
                "the records of signature checks in {} aren't those a load wrote under this user's secret: changed \
                 since, or cut short by a write that stopped. They are passed over, so this load checks every \
                 signature, and the file is written anew",
                self.file().display()
            ));
            kept.stale = true;
            return kept;
        }
        // Bytes after the records, which no load wrote, are never read: the file is written anew without them.
        kept.stale = len > u64::try_from(all.len().saturating_add(HEAD)).unwrap_or(u64::MAX);
        for entry in all.as_chunks::<ENTRY>().0 {
            let (id, record) = entry.split_at(33);
            if let (Some(id), Ok(record)) = (Digest::from_bytes(id), <[u8; 32]>::try_from(record)) {
                kept.have.insert(id, Record::from_bytes(record));
            }
        }
        kept
    }

    /// Says why a directory of the file can't be worked in, once; whether records are off for good.
    fn blocked(&self, why: &Blocked) -> bool {
        match why {
            Blocked::Lasting(why) => {
                self.note(format!(
                    "{why}, so no records of signature checks are read or kept through it, and every \
                     signature is checked; remove it to keep them again"
                ));
                true
            }
            Blocked::Now(why) => {
                self.note(format!(
                    "{why}, so this load reads and keeps no records of signature checks through it, and checks \
                     every signature; a load that can open it reads and keeps them"
                ));
                false
            }
        }
    }

    fn note(&self, note: String) {
        let mut notes = self.notes.borrow_mut();
        if !notes.contains(&note) {
            notes.push(note);
        }
    }

    /// What the user should be told since this was last asked: records passed over, and why.
    pub fn notes(&self) -> Vec<String> {
        std::mem::take(&mut *self.notes.borrow_mut())
    }

    /// The record of an event's check, to give the kernel, if one is held: none before a load reads the file.
    pub fn given(&self, id: &Digest) -> Option<Verified> {
        let record = *self.kept.borrow().have.get(id)?;
        Some(Verified::recorded(&self.secret, record))
    }

    /// How many records are held: none before a load reads the file.
    pub fn len(&self) -> usize {
        self.kept.borrow().have.len()
    }

    /// Whether none is.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Keeps a record of each of these events the ledger admitted whose signature it checked: the ledger
    /// gives a check of no other (`Ledger::verified`). So an event with no record gets one, and one whose
    /// record didn't stand, as a record of another copy of its id or junk, gets its own in its place. The
    /// file is written anew with every record held, under a header that keeps its bound, so a later load of
    /// a smaller version reads them all. The bound is raised only by the ledger: to four for each event it
    /// holds. Past it, records of events the ledger doesn't hold are dropped, by id, until they fit, so neither
    /// the file nor its bound grows with what the file held (decisions P380); the records it holds are only ever
    /// those loads of the secret's holder kept, since the seal passes over any other (P397). Best effort:
    /// records that can't be written are made again by a later load that can write them, and the user is told
    /// why.
    pub fn keep(&self, ledger: &Ledger, ids: &[Digest]) {
        let of = ledger.genesis().id;
        self.load(&of, ledger.len());
        let mut kept = self.kept.borrow_mut();
        if kept.off {
            return;
        }
        if kept.ledger != Some(of) {
            // Read for another ledger: its records and its bound are that one's.
            *kept = Kept {
                read: true,
                ledger: Some(of),
                most: LEAST,
                ..Kept::default()
            };
        }
        let mut new = kept.stale;
        for id in ids {
            let Some(record) = ledger.record_of(id, &self.secret) else {
                continue;
            };
            if kept.have.get(id) != Some(&record) {
                kept.have.insert(*id, record);
                new = true;
            }
        }
        if !new {
            return;
        }
        let most = kept.most.max(ledger.len().saturating_mul(4));
        kept.most = most;
        if kept.have.len() > most {
            let held = kept
                .have
                .keys()
                .filter(|id| ledger.event(id).is_some())
                .count();
            let mut room = most.saturating_sub(held);
            kept.have.retain(|id, _| {
                if ledger.event(id).is_some() {
                    return true;
                }
                let keep = room > 0;
                room = room.saturating_sub(1);
                keep
            });
        }
        let mut records = Vec::with_capacity(kept.have.len().saturating_mul(ENTRY));
        for (id, record) in &kept.have {
            records.extend_from_slice(id.as_bytes());
            records.extend_from_slice(&record.to_bytes());
        }
        let all = self.sealed(&of, u64::try_from(most).unwrap_or(u64::MAX), &records);
        let mut dir = match Dir::open(&self.top, &self.below, true) {
            Ok(Some(dir)) => dir,
            Ok(None) => return,
            Err(why) => {
                kept.off = self.blocked(&why);
                return;
            }
        };
        dir.confined &= self.confined;
        // Written in place, where it must be, whatever it starts with: its name is the MAC of a label under the
        // secret, so no file of that name is anyone's but a records file's or whoever read the name and made it
        // (decisions P382).
        match dir.write_new(&self.name, &all, &|_| true, &self.wait) {
            Ok(()) => kept.stale = false,
            Err(why) => {
                // What no write replaces, as a directory at its name, stays until the user removes it.
                if let Some(what) = self.not_a_file(&dir, false) {
                    kept.off = self.blocked(&Blocked::Lasting(what));
                    return;
                }
                self.note(format!(
                    "the records of signature checks in {} {why}: this load's aren't kept, and a load that can \
                     write the file keeps them",
                    self.file().display()
                ));
            }
        }
    }

    /// What is at the file's name, with its path, where it is no plain file and no write replaces it: a
    /// directory, or on Windows a link to one; or, unless the file is renamed into place (`renamed`), a link, a
    /// file with another name, or anything else that isn't a plain file. None where there is nothing there, or a plain file, or what a
    /// rename replaces (decisions P398).
    fn not_a_file(&self, dir: &Dir, renamed: bool) -> Option<String> {
        let meta = std::fs::symlink_metadata(dir.base.join(&self.name)).ok()?;
        let kind = meta.file_type();
        // On Windows a link to a directory, as a junction, is itself a directory, which no rename replaces.
        #[cfg(windows)]
        let (link, dir) = {
            use std::os::windows::fs::MetadataExt;
            let attributes = meta.file_attributes();
            (
                kind.is_symlink() || attributes & REPARSE_POINT != 0,
                attributes & DIRECTORY != 0,
            )
        };
        #[cfg(not(windows))]
        let (link, dir) = (kind.is_symlink(), kind.is_dir());
        #[cfg(unix)]
        let names = std::os::unix::fs::MetadataExt::nlink(&meta);
        #[cfg(not(unix))]
        let names = 1;
        let what = if dir && !link {
            "is a directory"
        } else if dir {
            "is a link"
        } else if renamed {
            return None;
        } else if link {
            "is a link"
        } else if !kind.is_file() {
            "isn't a plain file"
        } else if names != 1 {
            "has another name, a hard link"
        } else {
            return None;
        };
        Some(format!("{} {what}", self.file().display()))
    }
}

/// Where a file is, as its header's MAC names it: the canonical path of the nearest of its directories that is
/// there, then the rest of its path. So the same file is named alike by every path to it that canonicalizes to
/// one, through a link, a junction, a `subst` drive, another case or a short name; and a file moved, or another
/// clone's, otherwise. A path through a share, as `\\localhost\C$\...`, canonicalizes to the share, so the file
/// reached so reads as none, and two such paths used in turn write it anew at each switch (decisions P381).
fn place(top: &Path, below: &[&str], name: &str) -> Vec<u8> {
    let mut rest: Vec<std::ffi::OsString> = below.iter().map(Into::into).collect();
    rest.push(name.into());
    let mut at = top.to_path_buf();
    let mut base = loop {
        if let Ok(found) = std::fs::canonicalize(&at) {
            break found;
        }
        match (at.file_name().map(ToOwned::to_owned), at.parent()) {
            (Some(last), Some(up)) => {
                rest.insert(0, last);
                at = up.to_path_buf();
            }
            _ => break at,
        }
    };
    base.extend(rest);
    base.into_os_string().into_encoded_bytes()
}

/// What a load has waited for locks, so all it waits for together is at most [`WAIT`]: a load begins with
/// [`Cached::with_checks`], or a new [`Cached`].
#[derive(Default)]
struct Wait(Cell<Duration>);

impl Wait {
    fn begin(&self) {
        self.0.set(Duration::ZERO);
    }
}

/// Takes a lock on a file, shared to read or alone to write, trying while the load has waited less than
/// [`WAIT`] in all.
fn hold(f: &File, alone: bool, wait: &Wait) -> bool {
    let start = Instant::now();
    let got = loop {
        let got = if alone {
            f.try_lock()
        } else {
            f.try_lock_shared()
        };
        match got {
            Ok(()) => break true,
            Err(std::fs::TryLockError::WouldBlock)
                if wait.0.get().saturating_add(start.elapsed()) < WAIT =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => break false,
        }
    };
    wait.0.set(wait.0.get().saturating_add(start.elapsed()));
    got
}

/// A directory of the cache, opened for one read or write: the top one given, then each below it, each
/// opened in the one before, through no link, and each a directory. Every file is reached through the one
/// opened, so a directory swapped for a link meanwhile takes no read or write elsewhere (decisions P340):
///
/// - On Windows each is held open, without sharing delete, so none can be renamed or removed while held,
///   and NTFS renames no directory with one open below it: every path through them names the same ones.
/// - On Linux each is held open and reached through its handle, `/proc/self/fd/<n>`, as `openat` would,
///   whatever is renamed meanwhile.
/// - Elsewhere, and on Linux without `/proc`, std offers no way to work in a directory by its handle, so a
///   file is never renamed into place: it is written anew in place, a plain file with one name and no link, and
///   made where there is none. The content cache, whose name is common, is written in place only where it
///   starts as the cache's own; the records file whatever it starts with, since its name is the MAC of a label
///   under the secret. A directory swapped between the look and the open can then make a load make a file of
///   the cache's name where there was none, or write the records into a file of their name, which only another
///   records file of the secret, or a file whoever swapped it made, has; never write into, empty or replace a
///   file of the user's named `blobs` that isn't a content cache (decisions O120, P382).
struct Dir {
    /// Where its files are reached: on Linux its handle's path; elsewhere its own.
    base: PathBuf,
    /// Its path, to tell the user.
    path: PathBuf,
    /// The handles held, from the top down.
    held: Vec<File>,
    /// Whether a file reached through `base` is in this directory whatever is swapped meanwhile, so a new
    /// one may be renamed into place.
    confined: bool,
}

/// Why a directory of the cache can't be worked in, with its path.
#[derive(Debug)]
enum Blocked {
    /// It is a link, or no directory: so until the user removes it.
    Lasting(String),
    /// It can't be opened or made now, as one another process holds.
    Now(String),
}

impl Blocked {
    fn at(self, path: &Path) -> Blocked {
        match self {
            Blocked::Lasting(why) => Blocked::Lasting(format!("{} {why}", path.display())),
            Blocked::Now(why) => Blocked::Now(format!("{} {why}", path.display())),
        }
    }
}

impl Dir {
    /// `top`, then each of `below`, made where `make` and there is none. None where one isn't there; why,
    /// with its path, where one is a link or no directory, or can't be opened.
    fn open(top: &Path, below: &[&str], make: bool) -> std::result::Result<Option<Dir>, Blocked> {
        if make {
            let _ = std::fs::create_dir_all(top);
        }
        let mut dir = Dir {
            base: PathBuf::new(),
            path: PathBuf::new(),
            held: Vec::new(),
            confined: cfg!(any(windows, target_os = "linux")),
        };
        let Some(f) = open_dir(top).map_err(|why| why.at(top))? else {
            return Ok(None);
        };
        dir.step(top.to_path_buf(), f);
        for name in below {
            let at = dir.base.join(name);
            let shown = dir.path.join(name);
            if make {
                match std::fs::create_dir(&at) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => {
                        return Err(Blocked::Now(format!(
                            "{} can't be made ({e})",
                            shown.display()
                        )));
                    }
                }
            }
            let Some(f) = open_dir(&at).map_err(|why| why.at(&shown))? else {
                return Ok(None);
            };
            dir.step(shown, f);
        }
        Ok(Some(dir))
    }

    /// Goes into a directory opened in this one.
    fn step(&mut self, path: PathBuf, f: File) {
        #[cfg(target_os = "linux")]
        match through(&f).filter(|_| self.confined) {
            Some(at) => self.base = at,
            None => {
                self.confined = false;
                self.base = path.clone();
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.base = path.clone();
        }
        self.path = path;
        self.held.push(f);
    }

    /// A file in it, opened as [`open_plain`] opens one.
    fn file(&self, name: &str, write: bool) -> std::result::Result<Option<File>, String> {
        open_plain(&self.base.join(name), write)
    }

    /// Writes a file in it anew. Where the directory is confined, a new file beside it renamed into its place,
    /// so what was there, a link or another file, is replaced and never emptied or written through; a new
    /// file that isn't renamed is removed. Elsewhere in place, under its lock, only where it starts as `own`
    /// says the cache's own do, and made only where there is none. Why not, where it isn't written.
    fn write_new(
        &self,
        name: &str,
        bytes: &[u8],
        own: &dyn Fn(&[u8]) -> bool,
        wait: &Wait,
    ) -> std::result::Result<(), String> {
        let file = self.base.join(name);
        if !self.confined {
            return write_in_place(&file, bytes, own, wait);
        }
        let new = beside(&file);
        let made = (|| -> std::io::Result<()> {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&new)?;
            f.write_all(bytes)?;
            f.flush()?;
            drop(f);
            std::fs::rename(&new, &file)
        })();
        if let Err(e) = made {
            let _ = std::fs::remove_file(&new);
            return Err(format!("can't be replaced ({e})"));
        }
        Ok(())
    }
}

/// Where std works in a directory by no handle: the file opened through no link, with one name, written over
/// under its lock where `own` says what it starts with may be; made where there is none; left otherwise.
fn write_in_place(
    file: &Path,
    bytes: &[u8],
    own: &dyn Fn(&[u8]) -> bool,
    wait: &Wait,
) -> std::result::Result<(), String> {
    let mut f = match open_plain(file, true)? {
        Some(f) => f,
        None => {
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::custom_flags(
                &mut options,
                libc::O_NOFOLLOW | libc::O_NONBLOCK,
            );
            let mut f = options
                .open(file)
                .map_err(|e| format!("can't be made ({e})"))?;
            return f
                .write_all(bytes)
                .and_then(|()| f.flush())
                .map_err(|e| format!("can't be written ({e})"));
        }
    };
    if !hold(&f, true, wait) {
        return Err("are held by another process".into());
    }
    let mut head = Vec::new();
    if (&mut f).take(64).read_to_end(&mut head).is_err() || !own(&head) {
        return Err("aren't the cache's own, so they are left as they are".into());
    }
    f.set_len(0)
        .and_then(|()| f.seek(SeekFrom::Start(0)))
        .and_then(|_| f.write_all(bytes))
        .and_then(|()| f.flush())
        .map_err(|e| format!("can't be written ({e})"))
}

/// The path that reaches a directory through its handle, where `/proc` names this one.
#[cfg(target_os = "linux")]
fn through(f: &File) -> Option<PathBuf> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::MetadataExt;
    let at = PathBuf::from(format!("/proc/self/fd/{}", f.as_raw_fd()));
    let (a, b) = (std::fs::metadata(&at).ok()?, f.metadata().ok()?);
    ((a.dev(), a.ino()) == (b.dev(), b.ino())).then_some(at)
}

/// Opens a directory as itself, never what a link names: none where there is none; why it isn't one to
/// work in otherwise.
#[cfg(windows)]
fn open_dir(path: &Path) -> std::result::Result<Option<File>, Blocked> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let opened = std::fs::OpenOptions::new()
        .read(true)
        // FILE_SHARE_READ | FILE_SHARE_WRITE, not FILE_SHARE_DELETE: while held it can't be renamed or removed.
        .share_mode(0x1 | 0x2)
        // FILE_FLAG_BACKUP_SEMANTICS, to open a directory; FILE_FLAG_OPEN_REPARSE_POINT, a link as itself.
        .custom_flags(0x0200_0000 | 0x0020_0000)
        .open(path);
    let f = match opened {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Blocked::Now(format!("can't be opened ({e})"))),
    };
    let meta = f
        .metadata()
        .map_err(|e| Blocked::Now(format!("can't be read ({e})")))?;
    if meta.file_attributes() & REPARSE_POINT != 0 {
        return Err(Blocked::Lasting("is a link".into()));
    }
    if !meta.is_dir() {
        return Err(Blocked::Lasting("isn't a directory".into()));
    }
    Ok(Some(f))
}

/// Opens a directory as itself, never what a link names: the one looked at, opened without following a
/// link or waiting. None where there is none; why it isn't one to work in otherwise.
#[cfg(unix)]
fn open_dir(path: &Path) -> std::result::Result<Option<File>, Blocked> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let before = match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => return Err(Blocked::Lasting("is a link".into())),
        Ok(m) if m.is_dir() => m,
        Ok(_) => return Err(Blocked::Lasting("isn't a directory".into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Blocked::Now(format!("can't be read ({e})"))),
    };
    let f = match std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Blocked::Now(format!("can't be opened ({e})"))),
    };
    let meta = f
        .metadata()
        .map_err(|e| Blocked::Now(format!("can't be read ({e})")))?;
    if (meta.dev(), meta.ino()) != (before.dev(), before.ino()) {
        return Err(Blocked::Lasting("is a link".into()));
    }
    Ok(Some(f))
}

#[cfg(windows)]
const REPARSE_POINT: u32 = 0x400;

/// `FILE_ATTRIBUTE_DIRECTORY`.
#[cfg(windows)]
const DIRECTORY: u32 = 0x10;

/// Opens a file the cache made, for reading and, with `write`, writing, without following a link and
/// without waiting on what isn't a plain file: none where there is none, and why it isn't one to read
/// otherwise. On Unix a hard link is refused, by the file's count of names; on Windows std gives no such
/// count (decisions O121), so the records file is never appended to, and the content cache appended to only
/// where it starts as the cache's own.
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
        // O_NONBLOCK, so a pipe put in the file's place between the look above and the open can't hold it;
        // O_NOFOLLOW, so a link put there is refused.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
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

/// A name for a new file beside another, no other process's: the process and the time.
fn beside(file: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.{nanos}.new", std::process::id()));
    file.with_file_name(name)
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
        let local = (ids.len() >= LARGE)
            .then(|| self.inner.local_dir().ok())
            .flatten();
        match local {
            Some(local) => self.cached_read(&local, ids),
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
        let dir = Dir::open(&dir, &[], true).unwrap().unwrap();
        let wait = Wait::default();
        append(&dir, &out, &wait).unwrap();
        append(&dir, &[40, b'0'], &wait).unwrap();
        let got = read_file(&dir, &wait);
        assert_eq!(got.len(), 2);
        assert_eq!(
            got.get("ce013625030ba8dba906f756967f9e9ca394464a")
                .map(Vec::as_slice),
            Some(&b"hello\n"[..])
        );
        drop(dir);
        let _ = std::fs::remove_dir_all(
            std::env::temp_dir().join(format!("ratchet-cache-test-{}", std::process::id())),
        );
    }

    /// Where a file can't be renamed into a directory's place (decisions O120), it is written anew in place
    /// only where it starts as the cache's own, made where there is none, and left, with why, otherwise.
    #[test]
    fn written_in_place_only_where_the_file_is_the_caches_own() {
        let top =
            std::env::temp_dir().join(format!("ratchet-in-place-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let mut dir = Dir::open(&top, &[], true).unwrap().unwrap();
        dir.confined = false;
        let wait = Wait::default();
        let own = |head: &[u8]| head.starts_with(BLOBS);
        let file = top.join(BLOBS_FILE);
        let first = [BLOBS, b"first, and longer than the second"].concat();
        dir.write_new(BLOBS_FILE, &first, &own, &wait).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), first);
        let second = [BLOBS, b"second"].concat();
        dir.write_new(BLOBS_FILE, &second, &own, &wait).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), second);
        std::fs::write(&file, b"the user's own words\n").unwrap();
        let why = dir.write_new(BLOBS_FILE, &second, &own, &wait).unwrap_err();
        assert!(why.contains("aren't the cache's own"), "{why}");
        assert_eq!(std::fs::read(&file).unwrap(), b"the user's own words\n");
        assert_eq!(
            std::fs::read_dir(&top).unwrap().count(),
            1,
            "no file beside it"
        );
        drop(dir);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// Where it is confined, a new file renamed into place replaces what was there, whatever it starts with;
    /// a rename refused leaves no new file beside it.
    #[test]
    fn written_anew_by_a_rename_where_the_directory_is_confined() {
        let top = std::env::temp_dir().join(format!("ratchet-rename-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let dir = Dir::open(&top, &[], true).unwrap().unwrap();
        if !dir.confined {
            return;
        }
        let wait = Wait::default();
        let file = top.join(BLOBS_FILE);
        std::fs::write(&file, b"junk").unwrap();
        dir.write_new(BLOBS_FILE, BLOBS, &|_| false, &wait).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), BLOBS);
        // A directory where the file would go: the rename is refused, and the new file removed.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(dir.write_new(BLOBS_FILE, BLOBS, &|_| true, &wait).is_err());
        assert_eq!(
            std::fs::read_dir(&top).unwrap().count(),
            1,
            "no file beside it"
        );
        drop(dir);
        let _ = std::fs::remove_dir_all(&top);
    }
}
