//! Reading values into types. Anything unexpected is `None`, including keys nobody knows.

use crate::cbor::{Map, Value};
use crate::id::Digest;
use crate::key::PublicKey;
use crate::scope::{Cap, Range};

pub(crate) fn int(value: Value) -> Option<i64> {
    match value {
        Value::Int(n) => Some(n),
        _ => None,
    }
}

pub(crate) fn natural(value: Value) -> Option<u64> {
    u64::try_from(int(value)?).ok()
}

pub(crate) fn bytes(value: Value) -> Option<Vec<u8>> {
    match value {
        Value::Bytes(b) => Some(b),
        _ => None,
    }
}

pub(crate) fn text(value: Value) -> Option<String> {
    match value {
        Value::Text(t) => Some(t),
        _ => None,
    }
}

pub(crate) fn boolean(value: Value) -> Option<bool> {
    match value {
        Value::Bool(b) => Some(b),
        _ => None,
    }
}

pub(crate) fn map(value: Value) -> Option<Map> {
    match value {
        Value::Map(m) => Some(m),
        _ => None,
    }
}

pub(crate) fn array(value: Value) -> Option<Vec<Value>> {
    match value {
        Value::Array(items) => Some(items),
        _ => None,
    }
}

pub(crate) fn tuple<const N: usize>(value: Value) -> Option<[Value; N]> {
    array(value)?.try_into().ok()
}

pub(crate) fn list<T>(value: Value, read: impl Fn(Value) -> Option<T>) -> Option<Vec<T>> {
    array(value)?.into_iter().map(read).collect()
}

pub(crate) fn digest(value: Value) -> Option<Digest> {
    Digest::from_bytes(&bytes(value)?)
}

pub(crate) fn or_null<T>(value: Value, read: impl Fn(Value) -> Option<T>) -> Option<Option<T>> {
    match value {
        Value::Null => Some(None),
        other => read(other).map(Some),
    }
}

/// An optional key: absent is fine, present must read.
pub(crate) fn optional<T>(
    value: Option<Value>,
    read: impl Fn(Value) -> Option<T>,
) -> Option<Option<T>> {
    match value {
        None => Some(None),
        Some(value) => read(value).map(Some),
    }
}

pub(crate) fn key(value: Value) -> Option<PublicKey> {
    let [alg, public] = tuple(value)?;
    PublicKey::from_parts(int(alg)?, &bytes(public)?)
}

pub(crate) fn range(from: Value, to: Value) -> Option<Range> {
    Range::new(bytes(from)?, or_null(to, bytes)?)
}

pub(crate) fn cap(value: Value) -> Option<Cap> {
    let [action, action_to, commons, name, name_to] = tuple(value)?;
    Some(Cap {
        actions: range(action, action_to)?,
        commons: or_null(commons, bytes)?,
        names: range(name, name_to)?,
    })
}

pub(crate) fn caps(value: Value) -> Option<Vec<Cap>> {
    list(value, cap).filter(|caps| !caps.is_empty())
}

/// Whether a list is in strictly rising order, so it has no repeats and one spelling.
pub(crate) fn rising<T: Ord>(items: &[T]) -> bool {
    items.windows(2).all(|pair| match pair {
        [a, b] => a < b,
        _ => true,
    })
}
