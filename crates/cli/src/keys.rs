//! File keys: an Ed25519 seed in a file under the user's config directory. This is person-signing at
//! its lowest grade (`docs/person-signing.md`, K0): whoever can read the file signs as its seat.

use crate::{Ctx, Error, Result, hex};
use kernel::id::{EVENT, pae};
use kernel::{PublicKey, Signature};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// A key that can sign events.
pub(crate) struct Key {
    pub(crate) name: String,
    seed: [u8; 32],
}

#[derive(Deserialize)]
struct KeyFile {
    name: Option<String>,
    secret: String,
}

impl Key {
    pub(crate) fn generate(name: &str) -> Result<Key> {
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

    pub(crate) fn public(&self) -> Result<PublicKey> {
        let public: [u8; 32] = self.signing().verification_key().into();
        PublicKey::ed25519(public).ok_or_else(|| Error::new("the key's public half isn't valid"))
    }

    pub(crate) fn public_text(&self) -> Result<String> {
        Ok(public_text(&self.public()?))
    }

    /// Signs an event's bytes (formats §1).
    pub(crate) fn sign(&self, body: &[u8]) -> Signature {
        self.signing().sign(&pae(EVENT, body)).to_bytes()
    }

    pub(crate) fn file_text(&self) -> Result<String> {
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
    pub(crate) fn parse(text: &str, fallback: &str) -> Result<Key> {
        let bare = text.trim();
        let (name, secret) = if bare.len() == 64 && hex::decode(bare).is_some() {
            (fallback.to_string(), bare.to_string())
        } else {
            let file: KeyFile = toml::from_str(text)
                .map_err(|e| Error::new(format!("not a ratchet key file: {e}")))?;
            (file.name.unwrap_or_else(|| fallback.into()), file.secret)
        };
        let seed: [u8; 32] = hex::decode(&secret)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| Error::new("a key's secret is 64 hex digits"))?;
        Ok(Key { name, seed })
    }
}

pub(crate) fn public_text(key: &PublicKey) -> String {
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
pub(crate) fn parse_public(text: &str) -> Result<PublicKey> {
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
pub(crate) fn config_dir(ctx: &Ctx) -> Result<PathBuf> {
    if let Some(dir) = ctx.var("RATCHET_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    if cfg!(windows)
        && let Some(dir) = ctx.var("APPDATA")
    {
        return Ok(Path::new(dir).join("ratchet"));
    }
    if let Some(dir) = ctx.var("XDG_CONFIG_HOME") {
        return Ok(Path::new(dir).join("ratchet"));
    }
    if let Some(home) = ctx.var("HOME") {
        return Ok(Path::new(home).join(".config").join("ratchet"));
    }
    Err(Error::new(
        "no config directory: set RATCHET_CONFIG_DIR, or HOME",
    ))
}

pub(crate) fn key_path(ctx: &Ctx, name: &str) -> Result<PathBuf> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(Error::new(format!(
            "`{name}` isn't a key name: use letters, digits, `-`, `_` and `.`"
        )));
    }
    Ok(config_dir(ctx)?.join("keys").join(format!("{name}.key")))
}

/// How a command picks its key.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pick {
    /// `--key`: a name in the config directory, or a path.
    pub(crate) key: Option<String>,
    /// `--key-env`: an environment variable holding the key file's text or the seed.
    pub(crate) env: Option<String>,
}

pub(crate) fn load(ctx: &Ctx, pick: &Pick) -> Result<Key> {
    if let Some(var) = &pick.env {
        let text = ctx
            .var(var)
            .ok_or_else(|| Error::new(format!("`--key-env {var}`, but {var} isn't set")))?;
        return Key::parse(text, var);
    }
    let chosen = pick
        .key
        .clone()
        .or_else(|| ctx.var("RATCHET_KEY").map(str::to_string))
        .unwrap_or_else(|| "default".into());
    let as_path = {
        let p = Path::new(&chosen);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            ctx.cwd.join(p)
        };
        (chosen.contains('/') || chosen.contains('\\') || chosen.ends_with(".key")).then_some(p)
    };
    let path = match as_path {
        Some(p) => p,
        None => key_path(ctx, &chosen)?,
    };
    let text = std::fs::read_to_string(&path).map_err(|_| {
        Error::new(format!(
            "no key at {}: make one with `ratchet key new --name {chosen}`",
            path.display()
        ))
    })?;
    Key::parse(&text, &chosen)
}

/// Writes a new key file, never over another and never inside the repository.
pub(crate) fn write_new(ctx: &Ctx, key: &Key, repo: Option<&Path>) -> Result<PathBuf> {
    let path = key_path(ctx, &key.name)?;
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
