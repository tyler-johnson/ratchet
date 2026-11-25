//! Deterministic CBOR, strictly read (§1).
//!
//! [`decode`] accepts exactly one encoding of each value and rejects everything else, so
//! `encode(decode(bytes)) == bytes` whenever decoding succeeds.

use std::collections::BTreeMap;
use std::fmt;

/// Arrays and maps may nest this deep.
pub const MAX_DEPTH: usize = 32;

/// A value the protocol can carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// A signed 64-bit integer.
    Int(i64),
    /// A byte string.
    Bytes(Vec<u8>),
    /// UTF-8 text, compared as bytes.
    Text(String),
    /// An array.
    Array(Vec<Value>),
    /// A map.
    Map(Map),
    /// True or false.
    Bool(bool),
    /// Null.
    Null,
}

/// A map, ordered by its keys' encodings. Keys are integers, byte strings or text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Map(BTreeMap<Vec<u8>, (Value, Value)>);

impl Map {
    /// An empty map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an entry. Returns false, and changes nothing, if the key is there already or can't be a key.
    pub fn insert(&mut self, key: Value, value: Value) -> bool {
        if !is_key(&key) {
            return false;
        }
        let encoded = encode(&key);
        if self.0.contains_key(&encoded) {
            return false;
        }
        self.0.insert(encoded, (key, value));
        true
    }

    /// Takes out the value at an integer key.
    pub fn take(&mut self, key: i64) -> Option<Value> {
        self.0
            .remove(&encode(&Value::Int(key)))
            .map(|(_, value)| value)
    }

    /// Entries, in order.
    pub fn into_entries(self) -> impl Iterator<Item = (Value, Value)> {
        self.0.into_values()
    }

    /// How many entries there are.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn is_key(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Bytes(_) | Value::Text(_))
}

/// Why bytes aren't a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Ended early.
    Truncated,
    /// Bytes after the value.
    Trailing,
    /// A length or integer not in its shortest form.
    NotShortest,
    /// An indefinite length, or a reserved length code.
    BadLength,
    /// A tag, a float, or a simple value other than true, false and null.
    Forbidden,
    /// An integer outside signed 64 bits.
    IntRange,
    /// Text that isn't UTF-8.
    NotUtf8,
    /// Nested too deep.
    TooDeep,
    /// Map keys out of order or repeated.
    KeyOrder,
    /// A map key that isn't an integer, byte string or text.
    KeyType,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Truncated => "ended early",
            Error::Trailing => "bytes after the value",
            Error::NotShortest => "a length or integer not in its shortest form",
            Error::BadLength => "an indefinite or reserved length",
            Error::Forbidden => "a tag, float or other simple value",
            Error::IntRange => "an integer outside signed 64 bits",
            Error::NotUtf8 => "text that isn't UTF-8",
            Error::TooDeep => "nested too deep",
            Error::KeyOrder => "map keys out of order or repeated",
            Error::KeyType => "a map key of the wrong type",
        })
    }
}

impl std::error::Error for Error {}

/// Encodes a value. There is only one way to.
pub fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    write(&mut out, value);
    out
}

fn write(out: &mut Vec<u8>, value: &Value) {
    match value {
        Value::Int(n) => match u64::try_from(*n) {
            Ok(n) => head(out, 0, n),
            // -1 - n, which is the bitwise complement.
            Err(_) => head(out, 1, (!*n).cast_unsigned()),
        },
        Value::Bytes(b) => {
            head(out, 2, b.len() as u64);
            out.extend_from_slice(b);
        }
        Value::Text(t) => {
            head(out, 3, t.len() as u64);
            out.extend_from_slice(t.as_bytes());
        }
        Value::Array(items) => {
            head(out, 4, items.len() as u64);
            for item in items {
                write(out, item);
            }
        }
        Value::Map(map) => {
            head(out, 5, map.0.len() as u64);
            for (key, (_, value)) in &map.0 {
                out.extend_from_slice(key);
                write(out, value);
            }
        }
        Value::Bool(false) => out.push(0xf4),
        Value::Bool(true) => out.push(0xf5),
        Value::Null => out.push(0xf6),
    }
}

fn head(out: &mut Vec<u8>, major: u8, n: u64) {
    let major = major << 5;
    if n < 24 {
        out.push(major | n as u8);
    } else if let Ok(n) = u8::try_from(n) {
        out.extend_from_slice(&[major | 24, n]);
    } else if let Ok(n) = u16::try_from(n) {
        out.push(major | 25);
        out.extend_from_slice(&n.to_be_bytes());
    } else if let Ok(n) = u32::try_from(n) {
        out.push(major | 26);
        out.extend_from_slice(&n.to_be_bytes());
    } else {
        out.push(major | 27);
        out.extend_from_slice(&n.to_be_bytes());
    }
}

/// Decodes bytes that are exactly one value in its one valid encoding.
pub fn decode(bytes: &[u8]) -> Result<Value, Error> {
    let mut reader = Reader { rest: bytes };
    let value = reader.value(0)?;
    if reader.rest.is_empty() {
        Ok(value)
    } else {
        Err(Error::Trailing)
    }
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let (taken, rest) = self.rest.split_at_checked(n).ok_or(Error::Truncated)?;
        self.rest = rest;
        Ok(taken)
    }

    fn number(&mut self, n: usize) -> Result<u64, Error> {
        Ok(self
            .take(n)?
            .iter()
            .fold(0, |sum, byte| (sum << 8) | u64::from(*byte)))
    }

    /// The major type and the argument. For major 7 the argument is the raw code.
    fn head(&mut self) -> Result<(u8, u64), Error> {
        let first = self.number(1)? as u8;
        let (major, code) = (first >> 5, first & 31);
        if major == 7 {
            return Ok((major, u64::from(code)));
        }
        let (width, least) = match code {
            0..=23 => return Ok((major, u64::from(code))),
            24 => (1, 24),
            25 => (2, 1 << 8),
            26 => (4, 1 << 16),
            27 => (8, 1 << 32),
            _ => return Err(Error::BadLength),
        };
        let n = self.number(width)?;
        if n < least {
            return Err(Error::NotShortest);
        }
        Ok((major, n))
    }

    fn string(&mut self, n: u64) -> Result<&'a [u8], Error> {
        self.take(usize::try_from(n).map_err(|_| Error::Truncated)?)
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        let (major, n) = self.head()?;
        match major {
            0 => i64::try_from(n)
                .map(Value::Int)
                .map_err(|_| Error::IntRange),
            1 => i64::try_from(n)
                .map(|n| Value::Int(!n))
                .map_err(|_| Error::IntRange),
            2 => Ok(Value::Bytes(self.string(n)?.to_vec())),
            3 => std::str::from_utf8(self.string(n)?)
                .map(|t| Value::Text(t.to_owned()))
                .map_err(|_| Error::NotUtf8),
            4 => {
                let depth = deeper(depth)?;
                // Nothing is allocated for a claimed length. Each item takes at least one byte.
                let mut items = Vec::new();
                for _ in 0..n {
                    items.push(self.value(depth)?);
                }
                Ok(Value::Array(items))
            }
            5 => {
                let depth = deeper(depth)?;
                let mut map = BTreeMap::new();
                let mut last: Option<&[u8]> = None;
                for _ in 0..n {
                    let before = self.rest;
                    let key = self.value(depth)?;
                    let used = before.len().saturating_sub(self.rest.len());
                    let encoded = before.get(..used).ok_or(Error::Truncated)?;
                    if !is_key(&key) {
                        return Err(Error::KeyType);
                    }
                    if last.is_some_and(|last| last >= encoded) {
                        return Err(Error::KeyOrder);
                    }
                    last = Some(encoded);
                    let value = self.value(depth)?;
                    map.insert(encoded.to_vec(), (key, value));
                }
                Ok(Value::Map(Map(map)))
            }
            7 => match n {
                20 => Ok(Value::Bool(false)),
                21 => Ok(Value::Bool(true)),
                22 => Ok(Value::Null),
                _ => Err(Error::Forbidden),
            },
            _ => Err(Error::Forbidden),
        }
    }
}

fn deeper(depth: usize) -> Result<usize, Error> {
    if depth < MAX_DEPTH {
        Ok(depth.saturating_add(1))
    } else {
        Err(Error::TooDeep)
    }
}
