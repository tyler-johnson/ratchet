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

/// The file naming the seat each key speaks for on this machine (P439): `seats.toml` in the config
/// directory, one line per key, its public key to a seat's name:
///
/// ```toml
/// "ed25519:..." = "dev/a"
/// ```
///
/// The ledger names no seat for a key, so this is the key's own, local: where it names one, the client signs
/// the key's work only under its shares from that seat, never another's, and a sync notes another seat's.
pub fn seats_path(env: &Env) -> Result<PathBuf> {
    Ok(config_dir(env)?.join("seats.toml"))
}

/// Every key's seat on this machine, by public key's text ([`seats_path`]); none where the file is missing.
pub fn seats(env: &Env) -> Result<std::collections::BTreeMap<String, String>> {
    let path = seats_path(env)?;
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(std::collections::BTreeMap::new());
    };
    toml::from_str(&text).map_err(|e| {
        Error::new(format!(
            "{} isn't a seats file, each line a key's public half to a seat's name: {e}",
            path.display()
        ))
    })
}

/// Where a key's seat is set: `RATCHET_SEAT`, for the key a command signs with, or the seats file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatFrom {
    /// The environment's `RATCHET_SEAT`.
    Env,
    /// The seats file, at this path.
    File(PathBuf),
}

/// The seat a key speaks for on this machine, by name, and where that is set (P439): for the key a command
/// signs with (`own`), `RATCHET_SEAT` where set; else the seats file's line for it. None where neither names
/// one.
pub fn seat_of(env: &Env, key: &PublicKey, own: bool) -> Result<Option<(String, SeatFrom)>> {
    if own && let Some(seat) = env.var("RATCHET_SEAT") {
        return Ok(Some((seat.to_string(), SeatFrom::Env)));
    }
    let text = public_text(key);
    Ok(seats(env)?
        .remove(&text)
        .map(|seat| (seat, SeatFrom::File(seats_path(env).unwrap_or_default()))))
}

/// Names the seat a key speaks for in the seats file, or with none, takes its line out. The file's path.
pub fn set_seat(env: &Env, key: &PublicKey, seat: Option<&str>) -> Result<PathBuf> {
    let path = seats_path(env)?;
    let mut all = seats(env)?;
    let text = public_text(key);
    match seat {
        Some(name) => {
            if name.is_empty() || name.chars().any(|c| c.is_control() || c == '"' || c == '\\') {
                return Err(Error::new(format!("`{name}` isn't a seat's name")));
            }
            all.insert(text, name.to_string());
        }
        None => {
            all.remove(&text);
        }
    }
    let mut out = String::from(
        "# The seat each key speaks for on this machine (decisions P439): the client signs a key's work only\n\
         # under its shares from that seat, never another seat's. `ratchet key seat` sets and shows it.\n",
    );
    for (k, v) in &all {
        out.push_str(&format!("\"{k}\" = \"{v}\"\n"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, out)?;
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
