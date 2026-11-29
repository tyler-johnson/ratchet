//! Bodies of plugin kinds, between JSON (what plugins speak) and CBOR (what events carry).
//!
//! An object is a map with text keys, a string is text, an integer an integer, and `true`, `false` and
//! `null` themselves. Floats are refused, as formats §1 refuses them. The kernel's map ordering makes
//! the encoding one, whatever order a plugin wrote its keys in.

use crate::{Error, Result, hex};
use kernel::cbor::{Map, Value};
use serde_json::Value as Json;

/// JSON to CBOR.
pub fn to_cbor(json: &Json) -> Result<Value> {
    Ok(match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => {
            Value::Int(n.as_i64().ok_or_else(|| {
                Error::new(format!("{n} isn't an integer: bodies hold no floats"))
            })?)
        }
        Json::String(s) => Value::Text(s.clone()),
        Json::Array(items) => Value::Array(items.iter().map(to_cbor).collect::<Result<_>>()?),
        Json::Object(fields) => {
            let mut map = Map::new();
            for (k, v) in fields {
                map.insert(Value::Text(k.clone()), to_cbor(v)?);
            }
            Value::Map(map)
        }
    })
}

/// CBOR to JSON, for showing and for plugins. Byte strings become hex, integer keys strings.
pub fn to_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::Text(s) => Json::String(s.clone()),
        Value::Bytes(b) => Json::String(hex::encode(b)),
        Value::Array(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Map(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map.clone().into_entries() {
                let key = match k {
                    Value::Text(s) => s,
                    Value::Int(i) => i.to_string(),
                    Value::Bytes(b) => hex::encode(&b),
                    _ => continue,
                };
                out.insert(key, to_json(&v));
            }
            Json::Object(out)
        }
    }
}
