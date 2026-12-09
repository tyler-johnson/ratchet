//! Keys, and what holds them. A [`KeyHolder`] signs as a key; the core signs only through one, so where
//! the key lives is the holder's business:
//!
//! - [`Key`], a file key: an Ed25519 seed in a file under the user's config directory. This is
//!   person-signing at its lowest grade (`docs/person-signing.md`, K0): whoever can read the file signs as
//!   its seat.
//! - [`crate::signer::Remote`], the signer process (`ratchet signer serve`): it holds the key, and signs
//!   only what its own policy allows.
//!
//! A hardware key (a Secure Enclave, a security key, a phone) is another holder, here or behind the
//! signer, with nothing else changing.

use crate::{Env, Error, Result, hex};
use kernel::id::{EVENT, pae};
use kernel::{PublicKey, Signature};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Something that signs as a key: a key file, the signer process, later hardware. It may refuse, as a
/// signer whose policy doesn't allow what it is asked, or a person who says no.
pub trait KeyHolder: Send + Sync {
    /// The key's name: its file's, or the signer's for it.
    fn name(&self) -> &str;

    /// Its public half.
    fn public(&self) -> Result<PublicKey>;

    /// Its public half, as text.
    fn public_text(&self) -> Result<String> {
        Ok(public_text(&self.public()?))
    }

    /// Signs an event's bytes (formats §1).
    fn sign_event(&self, body: &[u8]) -> Result<Signature>;

    /// Signs bytes for another purpose than an event, as a peer's handshake, so neither can stand for the
    /// other. [`PublicKey::verify`] checks it with the same purpose. Refuses the event purpose.
    fn sign_for(&self, purpose: &str, body: &[u8]) -> Result<Signature>;

    /// Where the key is held, for people: `a key file`, `the signer at <socket>`.
    fn held(&self) -> String;
}

/// A key that can sign events.
pub struct Key {
    /// Its name, as its file's.
    pub name: String,
    seed: [u8; 32],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyFile {
    name: Option<String>,
    secret: Option<String>,
    public: Option<String>,
    /// A key file that names a signer holds no secret: the signer at this socket (or `default`) holds it.
    signer: Option<String>,
    /// The key's name in the signer, if not `name`.
    key: Option<String>,
}

impl Key {
    /// A new key, from the system's randomness.
    pub fn generate(name: &str) -> Result<Key> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| Error::new(format!("no randomness: {e}")))?;
        Ok(Key {
            name: name.into(),
            seed,
        })
    }

    fn signing(&self) -> ed25519_zebra::SigningKey {
        ed25519_zebra::SigningKey::from(self.seed)
    }

    /// Its public half.
    pub fn public(&self) -> Result<PublicKey> {
        let public: [u8; 32] = self.signing().verification_key().into();
        PublicKey::ed25519(public).ok_or_else(|| Error::new("the key's public half isn't valid"))
    }

    /// Its public half, as text.
    pub fn public_text(&self) -> Result<String> {
        Ok(public_text(&self.public()?))
    }

    /// Signs an event's bytes (formats §1).
    pub fn sign(&self, body: &[u8]) -> Signature {
        self.signing().sign(&pae(EVENT, body)).to_bytes()
    }

    /// Signs bytes for another purpose than an event, as a peer's handshake, so neither can stand for
    /// the other. [`PublicKey::verify`] checks it with the same purpose. Refuses the event purpose: events
    /// are signed with [`Key::sign`].
    pub fn sign_for(&self, purpose: &str, body: &[u8]) -> Result<Signature> {
        if purpose == EVENT {
            return Err(Error::new("events are signed with `sign`, not `sign_for`"));
        }
        Ok(self.signing().sign(&pae(purpose, body)).to_bytes())
    }

    /// Its file's text.
    pub fn file_text(&self) -> Result<String> {
        Ok(format!(
            "# A ratchet signing key (Ed25519). Whoever holds this file signs as its seat.\n\
             # Keep it private, and never commit it.\n\
             name = \"{}\"\npublic = \"{}\"\nsecret = \"{}\"\n",
            self.name,
            self.public_text()?,
            hex::encode(&self.seed)
        ))
    }

    /// Reads a key file's text, or a bare 64-digit hex seed.
    pub fn parse(text: &str, fallback: &str) -> Result<Key> {
        let bare = text.trim();
        let (name, secret) = if bare.len() == 64 && hex::decode(bare).is_some() {
            (fallback.to_string(), bare.to_string())
        } else {
            let file: KeyFile = toml::from_str(text)
                .map_err(|e| Error::new(format!("not a ratchet key file: {e}")))?;
            if file.signer.is_some() {
                return Err(Error::new(
                    "this key file names a signer and holds no secret: the signer signs with it",
                ));
            }
            let secret = file
                .secret
                .ok_or_else(|| Error::new("a key file holds a `secret`, or names a `signer`"))?;
            (file.name.unwrap_or_else(|| fallback.into()), secret)
        };
        let seed: [u8; 32] = hex::decode(&secret)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| Error::new("a key's secret is 64 hex digits"))?;
        Ok(Key { name, seed })
    }
}

impl KeyHolder for Key {
    fn name(&self) -> &str {
        &self.name
    }

    fn public(&self) -> Result<PublicKey> {
        Key::public(self)
    }

    fn sign_event(&self, body: &[u8]) -> Result<Signature> {
        Ok(self.sign(body))
    }

    fn sign_for(&self, purpose: &str, body: &[u8]) -> Result<Signature> {
        Key::sign_for(self, purpose, body)
    }

    fn held(&self) -> String {
        "a key file".into()
    }
}

/// What holds the key in a key file's text: the key itself, or the signer a file names, as
///
/// ```toml
/// name = "default"
/// public = "ed25519:..."   # checked against what the signer answers
/// signer = "default"       # <config>/signer/socket, or a socket's path
/// key = "default"          # its name in the signer, if not `name`
/// ```
pub fn from_text(env: &Env, text: &str, fallback: &str) -> Result<Box<dyn KeyHolder>> {
    let stub = toml::from_str::<KeyFile>(text)
        .ok()
        .filter(|f| f.signer.is_some());
    let Some(stub) = stub else {
        return Ok(Box::new(Key::parse(text, fallback)?));
    };
    if stub.secret.is_some() {
        return Err(Error::new(
            "a key file holds a `secret` or names a `signer`, not both",
        ));
    }
    let socket = crate::signer::socket_path(env, stub.signer.as_deref())?;
    let name = stub.key.or(stub.name).unwrap_or_else(|| fallback.into());
    let remote = crate::signer::Remote::connect(&socket, Some(&name))?;
    if let Some(want) = &stub.public {
        let want = public_text(&parse_public(want)?);
        let got = remote.public_text()?;
        if got != want {
            return Err(Error::new(format!(
                "the signer at {} holds `{name}` as {got}, not the {want} its key file names",
                socket.display()
            )));
        }
    }
    Ok(Box::new(remote))
}

/// A public key as `ed25519:<hex>`.
pub fn public_text(key: &PublicKey) -> String {
    match key.value() {
        kernel::cbor::Value::Array(parts) => match parts.as_slice() {
            [kernel::cbor::Value::Int(1), kernel::cbor::Value::Bytes(b)] => {
                format!("ed25519:{}", hex::encode(b))
            }
            [kernel::cbor::Value::Int(2), kernel::cbor::Value::Bytes(b)] => {
                format!("p256:{}", hex::encode(b))
            }
            _ => "unknown".into(),
        },
        _ => "unknown".into(),
    }
}

/// Reads `ed25519:<64 hex>` or `p256:<66 hex>`.
pub fn parse_public(text: &str) -> Result<PublicKey> {
    let bad = || {
        Error::new(format!(
            "`{text}` isn't a public key: write `ed25519:` and 64 hex digits, from `ratchet key new`"
        ))
    };
    let (alg, hexed) = text.trim().split_once(':').ok_or_else(bad)?;
    let bytes = hex::decode(hexed).ok_or_else(bad)?;
    let alg = match alg {
        "ed25519" => 1,
        "p256" => 2,
        _ => return Err(bad()),
    };
    PublicKey::from_parts(alg, &bytes).ok_or_else(bad)
}

/// The user's config directory for ratchet: `RATCHET_CONFIG_DIR`, else the platform's.
pub fn config_dir(env: &Env) -> Result<PathBuf> {
    if let Some(dir) = env.var("RATCHET_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    if cfg!(windows)
        && let Some(dir) = env.var("APPDATA")
    {
        return Ok(Path::new(dir).join("ratchet"));
    }
    if let Some(dir) = env.var("XDG_CONFIG_HOME") {
        return Ok(Path::new(dir).join("ratchet"));
    }
    if let Some(home) = env.var("HOME") {
        return Ok(Path::new(home).join(".config").join("ratchet"));
    }
    Err(Error::new(
        "no config directory: set RATCHET_CONFIG_DIR, or HOME",
    ))
}

/// Where a named key lives.
pub fn key_path(env: &Env, name: &str) -> Result<PathBuf> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(Error::new(format!(
            "`{name}` isn't a key name: use letters, digits, `-`, `_` and `.`"
        )));
    }
    Ok(config_dir(env)?.join("keys").join(format!("{name}.key")))
}

/// How a command picks its key.
#[derive(Clone, Debug, Default)]
pub struct Pick {
    /// `--key`: a name in the config directory, or a path; with a signer, its name in the signer.
    pub key: Option<String>,
    /// `--key-env`: an environment variable holding the key file's text or the seed.
    pub env: Option<String>,
    /// `--signer`: the signer's socket, or `default`. `RATCHET_SIGNER` when not given.
    pub signer: Option<String>,
}

impl Pick {
    /// The signer this pick signs through, if any: `--signer`, else `RATCHET_SIGNER` unless `--key-env`
    /// picked a key of its own.
    pub fn signer<'a>(&'a self, env: &'a Env) -> Option<&'a str> {
        if let Some(s) = &self.signer {
            return Some(s);
        }
        if self.env.is_some() {
            return None;
        }
        env.var("RATCHET_SIGNER")
    }
}

fn is_path(name: &str) -> bool {
    name.contains('/') || name.contains('\\') || name.ends_with(".key")
}

/// What holds the key a command picked: `--key-env`'s; else the signer, with `--signer` or
/// `RATCHET_SIGNER`, holding the key `--key` or `RATCHET_KEY` names; else that key's file, or
/// `default`'s, which may itself name a signer.
pub fn load(env: &Env, pick: &Pick) -> Result<Box<dyn KeyHolder>> {
    if let (Some(_), Some(s)) = (&pick.env, &pick.signer) {
        return Err(Error::new(format!(
            "`--key-env` and `--signer {s}` each pick a key: use one"
        )));
    }
    if let Some(var) = &pick.env {
        let text = env
            .var(var)
            .ok_or_else(|| Error::new(format!("`--key-env {var}`, but {var} isn't set")))?;
        return from_text(env, text, var);
    }
    let named = pick
        .key
        .clone()
        .or_else(|| env.var("RATCHET_KEY").map(str::to_string));
    if let Some(signer) = pick.signer(env) {
        let socket = crate::signer::socket_path(env, Some(signer))?;
        if let Some(n) = named.as_deref().filter(|n| is_path(n)) {
            return Err(Error::new(format!(
                "`{n}` is a key file's path, but the signer at {} is set: name a key it holds",
                socket.display()
            )));
        }
        let remote = crate::signer::Remote::connect(&socket, named.as_deref())?;
        return Ok(Box::new(remote));
    }
    let chosen = named.unwrap_or_else(|| "default".into());
    let as_path = {
        let p = Path::new(&chosen);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            env.cwd.join(p)
        };
        is_path(&chosen).then_some(p)
    };
    let path = match as_path {
        Some(p) => p,
        None => key_path(env, &chosen)?,
    };
    let text = std::fs::read_to_string(&path).map_err(|_| {
        Error::new(format!(
            "no key at {}: make one with `ratchet key new --name {chosen}`",
            path.display()
        ))
    })?;
    from_text(env, &text, &chosen)
}

/// The file naming the seat each key speaks for on each ledger, on this machine (P439, P446): `seats.toml`
/// in the config directory, a table for each ledger, by its genesis id in full hex, each line in it a key's
/// public half to the name of one of that ledger's seats:
///
/// ```toml
/// [ledger.01ab...]
/// "ed25519:..." = "dev/a"
/// ```
///
/// A seat's name is its ledger's own, so a setting is read only on its ledger: there, the client signs the
/// key's work only under its shares from that seat, never another's, and notes another seat's once (P449).
pub fn seats_path(env: &Env) -> Result<PathBuf> {
    Ok(config_dir(env)?.join("seats.toml"))
}

/// One line of the seats file: a key's seat on a ledger, and the line's number.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SeatLine {
    ledger: kernel::Digest,
    key: String,
    seat: String,
    line: usize,
}

/// The seats file, as read ([`seats`]): each line naming a key's seat on a ledger.
#[derive(Clone, Debug, Default)]
pub struct Seats {
    path: PathBuf,
    lines: Vec<SeatLine>,
}

impl Seats {
    /// Whether it names no seat for any key.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The seat a key speaks for on a ledger, by name; none where no line names one. Refused where two lines
    /// name one, even the same: which was meant isn't known, and `ratchet key seat` rewrites the key's lines
    /// (P448).
    pub fn get(&self, ledger: &kernel::Digest, key: &PublicKey) -> Result<Option<String>> {
        let text = public_text(key);
        let mine: Vec<&SeatLine> = self
            .lines
            .iter()
            .filter(|l| l.ledger == *ledger && l.key == text)
            .collect();
        match mine.as_slice() {
            [] => Ok(None),
            [one] => Ok(Some(one.seat.clone())),
            [first, second, ..] => Err(Error::new(format!(
                "{} names key {text}'s seat on this ledger twice, on lines {} and {}: the client signs nothing \
                 for the key until one line does. `ratchet key seat <seat>`, or `ratchet key seat --unset`, in \
                 this ledger's repository rewrites the key's lines (decisions P448)",
                self.path.display(),
                first.line,
                second.line
            ))),
        }
    }
}

/// The seats file ([`seats_path`]), read: empty where there is none. Any other error reading it names the
/// file, as does a line that isn't a ledger's table or a key's seat, a key that isn't one, and the earlier
/// form, by key alone; so a file that can't be read is never read as naming no seat (P448).
pub fn seats(env: &Env) -> Result<Seats> {
    read_seats(&seats_path(env)?)
}

fn read_seats(path: &Path) -> Result<Seats> {
    let shown = path.display();
    let mut tries = 0u32;
    let bytes = loop {
        match std::fs::read(path) {
            Ok(bytes) => break bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Seats {
                    path: path.to_path_buf(),
                    lines: Vec::new(),
                });
            }
            Err(_) if path.is_dir() => {
                return Err(Error::new(format!(
                    "{shown} is a directory, where the seats file goes: the client signs nothing for a key \
                     while it can't read the seat it speaks for. Remove the directory, then set each key's seat \
                     with `ratchet key seat <seat>` (decisions P448)"
                )));
            }
            // A writer renaming a new file into place, on systems whose rename can hold the name a moment.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && tries < 20 => {
                tries = tries.saturating_add(1);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => {
                return Err(Error::new(format!(
                    "can't read {shown}: {e}. The client signs nothing for a key while it can't read the seat \
                     it speaks for: make the file readable, or remove it and set each key's seat again with \
                     `ratchet key seat <seat>` (decisions P448)"
                )));
            }
        }
    };
    let text = String::from_utf8(bytes).map_err(|_| {
        Error::new(format!(
            "{shown} isn't UTF-8 text (an editor, or PowerShell's `Out-File`, may have written it as UTF-16): \
             write it as UTF-8, or remove it and set each key's seat again with `ratchet key seat <seat>` \
             (decisions P448)"
        ))
    })?;
    Ok(Seats {
        path: path.to_path_buf(),
        lines: parse_seats(path, &text)?,
    })
}

/// The seats file's lines: comments and blank lines skipped, a `[ledger.<id>]` header starting each ledger's
/// table, and each line in one a key's public half, in any form [`parse_public`] reads, to a seat's name.
fn parse_seats(path: &Path, text: &str) -> Result<Vec<SeatLine>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let bad = |n: usize, why: &str| {
        Error::new(format!(
            "{}, line {n}, isn't a line of the seats file: {why}. Each ledger's table starts `[ledger.<its genesis \
             id>]`, and each line in it is a key's public half to a seat's name, as `\"ed25519:...\" = \"dev/a\"`; \
             `ratchet key seat` writes it (decisions P446, P448)",
            path.display()
        ))
    };
    let mut ledger: Option<kernel::Digest> = None;
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let n = i.saturating_add(1);
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let table: toml::Table = toml::from_str(line).map_err(|e| bad(n, e.message()))?;
        if line.starts_with('[') {
            let id = match table.get("ledger") {
                Some(toml::Value::Table(t)) if table.len() == 1 => match t.iter().collect::<Vec<_>>().as_slice() {
                    [(id, toml::Value::Table(empty))] if empty.is_empty() => id.to_string(),
                    _ => return Err(bad(n, "a header names one ledger, `[ledger.<id>]`")),
                },
                _ => return Err(bad(n, "a header names one ledger, `[ledger.<id>]`")),
            };
            ledger = Some(
                hex::parse_digest(&id)
                    .ok_or_else(|| bad(n, &format!("`{id}` isn't a ledger's genesis id in full hex")))?,
            );
            continue;
        }
        let (key, seat) = match table.iter().collect::<Vec<_>>().as_slice() {
            [(key, toml::Value::String(seat))] => ((*key).clone(), seat.clone()),
            _ => return Err(bad(n, "a line names one key's seat, as text")),
        };
        let Some(ledger) = ledger else {
            return Err(Error::new(format!(
                "{} names seats by key alone, in the earlier form (line {n}), but a seat's name belongs to its \
                 ledger: each key's seat is now set on a ledger, in the ledger's repository. Remove the file, \
                 then in each ledger's repository set each key's seat again with `ratchet key seat <seat>` \
                 (`--name N` or `--public P` for another key than the command's) (decisions P446)",
                path.display()
            )));
        };
        let key = parse_public(&key).map_err(|e| bad(n, &e.0))?;
        out.push(SeatLine {
            ledger,
            key: public_text(&key),
            seat,
            line: n,
        });
    }
    Ok(out)
}

/// Where a key's seat is set: `RATCHET_SEAT`, for the key a command signs with, or the seats file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatFrom {
    /// The environment's `RATCHET_SEAT`.
    Env,
    /// The seats file, at this path.
    File(PathBuf),
}

/// The seat a key speaks for on a ledger, on this machine, by name, and where that is set (P439, P446,
/// P447): for the key a command signs with (`own`), `RATCHET_SEAT` where set, which names it on whichever
/// ledger the command runs in; else the seats file's line for the key on the ledger. None where neither
/// names one.
pub fn seat_of(
    env: &Env,
    ledger: &kernel::Digest,
    key: &PublicKey,
    own: bool,
) -> Result<Option<(String, SeatFrom)>> {
    if own && let Some(seat) = env.var("RATCHET_SEAT") {
        return Ok(Some((seat.to_string(), SeatFrom::Env)));
    }
    let seats = seats(env)?;
    Ok(seats
        .get(ledger, key)?
        .map(|seat| (seat, SeatFrom::File(seats.path.clone()))))
}

/// Names the seat a key speaks for on a ledger in the seats file, or with none, takes its lines out, every
/// one of them, so a key named twice is repaired. The file's path. Written under a lock, `seats.toml.lock`
/// beside it, to a file then renamed into place, so writers at once lose nothing and a reader never finds a
/// key set before read as unset (P448).
pub fn set_seat(
    env: &Env,
    ledger: &kernel::Digest,
    key: &PublicKey,
    seat: Option<&str>,
) -> Result<PathBuf> {
    if let Some(name) = seat
        && (name.is_empty() || name.chars().any(|c| c.is_control() || c == '"' || c == '\\'))
    {
        return Err(Error::new(format!("`{name}` isn't a seat's name")));
    }
    let path = seats_path(env)?;
    let dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir)?;
    let lock_path = dir.join("seats.toml.lock");
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| Error::new(format!("can't open {}: {e}", lock_path.display())))?;
    let started = std::time::Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock)
                if started.elapsed() < std::time::Duration::from_secs(30) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(e) => {
                return Err(Error::new(format!(
                    "can't lock {}: {e}; another ratchet may be writing the seats file",
                    lock_path.display()
                )));
            }
        }
    }
    let mut all = read_seats(&path)?.lines;
    let text = public_text(key);
    all.retain(|l| !(l.ledger == *ledger && l.key == text));
    if let Some(name) = seat {
        all.push(SeatLine {
            ledger: *ledger,
            key: text,
            seat: name.to_string(),
            line: 0,
        });
    }
    all.sort_by(|x, y| (x.ledger, &x.key).cmp(&(y.ledger, &y.key)));
    let mut out = String::from(
        "# The seat each key speaks for on this machine, on each ledger (decisions P439, P446): on a ledger, the\n\
         # client signs a key's work only under its shares from that seat, never another seat's. `ratchet key\n\
         # seat`, run in the ledger's repository, sets and shows it.\n",
    );
    let mut at: Option<kernel::Digest> = None;
    for l in &all {
        if at != Some(l.ledger) {
            out.push_str(&format!("\n[ledger.{}]\n", hex::digest(&l.ledger)));
            at = Some(l.ledger);
        }
        out.push_str(&format!("\"{}\" = \"{}\"\n", l.key, l.seat));
    }
    let tmp = dir.join("seats.toml.tmp");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)
            .map_err(|e| Error::new(format!("can't write {}: {e}", tmp.display())))?;
        f.write_all(out.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, &path).map_err(|e| {
        Error::new(format!(
            "can't move {} into place as {}: {e}",
            tmp.display(),
            path.display()
        ))
    })?;
    drop(lock);
    Ok(path)
}

/// The names of the key files in the config directory whose public half is this key's: the keys this machine
/// holds it as, for setting its seat where a member readies it (P439).
pub fn held_as(env: &Env, key: &PublicKey) -> Vec<String> {
    let Ok(dir) = config_dir(env).map(|d| d.join("keys")) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let want = public_text(key);
    let mut out: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().strip_suffix(".key")?.to_string();
            let text = std::fs::read_to_string(e.path()).ok()?;
            let file: KeyFile = toml::from_str(&text).ok()?;
            let public = match (&file.public, &file.secret) {
                (Some(p), _) => parse_public(p).ok().map(|k| public_text(&k)),
                (None, Some(_)) => Key::parse(&text, &name).ok()?.public_text().ok(),
                (None, None) => None,
            };
            (public.as_deref() == Some(want.as_str())).then_some(name)
        })
        .collect();
    out.sort();
    out
}

/// Writes a new key file, never over another and never inside the repository.
pub fn write_new(env: &Env, key: &Key, repo: Option<&Path>) -> Result<PathBuf> {
    let path = key_path(env, &key.name)?;
    let dir = path
        .parent()
        .ok_or_else(|| Error::new("a key path has a directory"))?
        .to_path_buf();
    std::fs::create_dir_all(&dir)?;
    if let Some(repo) = repo {
        let dir = dir.canonicalize()?;
        if dir.starts_with(repo.canonicalize()?) {
            return Err(Error::new(format!(
                "{} is inside the repository; keys never go in a repository. Set RATCHET_CONFIG_DIR elsewhere",
                dir.display()
            )));
        }
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            Error::new(format!("{} exists; pick another `--name`", path.display()))
        } else {
            Error::from(e)
        }
    })?;
    std::io::Write::write_all(&mut file, key.file_text()?.as_bytes())?;
    Ok(path)
}
