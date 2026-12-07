//! HMAC-SHA256 (RFC 2104), for the push intake's signature header and the records of kept checks.

use sha2::{Digest, Sha256};

const BLOCK: usize = 64;

/// The MAC of a message under a key.
pub fn sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    sha256_parts(key, &[message])
}

/// The MAC of a message given in parts, as of the parts one after another, read once each without copying.
pub fn sha256_parts(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut k = [0u8; BLOCK];
    if key.len() > BLOCK {
        let hashed = Sha256::digest(key);
        for (dst, src) in k.iter_mut().zip(hashed.iter()) {
            *dst = *src;
        }
    } else {
        for (dst, src) in k.iter_mut().zip(key.iter()) {
            *dst = *src;
        }
    }
    let mut inner = Sha256::new();
    inner.update(k.map(|b| b ^ 0x36));
    for part in parts {
        inner.update(part);
    }
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(k.map(|b| b ^ 0x5c));
    outer.update(inner);
    outer.finalize().into()
}

/// Whether two byte strings are equal, taking the same time wherever they differ.
pub fn equal(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// SHA-256 of bytes, as `sha256:<hex>`: how plugins name content they keep out of the ledger.
pub fn content_digest(data: &[u8]) -> String {
    format!("sha256:{}", crate::hex::encode(&Sha256::digest(data)))
}
