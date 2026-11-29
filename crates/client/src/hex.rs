//! Lowercase hex.

use kernel::Digest;

/// Hex of bytes.
pub fn encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Bytes of hex.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let digits: Option<Vec<u8>> = text
        .bytes()
        .map(|c| match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        })
        .collect();
    let digits = digits?;
    Some(
        digits
            .chunks(2)
            .map(|p| p.iter().fold(0u8, |acc, d| acc * 16 + d))
            .collect(),
    )
}

/// A digest's full hex, its algorithm's number first.
pub fn digest(d: &Digest) -> String {
    encode(d.as_bytes())
}

/// The short form people type and read: ten hex digits of the hash, after the algorithm's number.
pub fn short(d: &Digest) -> String {
    let bytes = d.as_bytes();
    encode(bytes.get(1..6).unwrap_or_default())
}

/// The hash part of a digest in hex, for prefix matching.
pub fn hash_part(d: &Digest) -> String {
    encode(d.as_bytes().get(1..).unwrap_or_default())
}

/// A digest from its full hex.
pub fn parse_digest(text: &str) -> Option<Digest> {
    Digest::from_bytes(&decode(text)?)
}
