//! The subset of JSON Schema that plugins declare their kinds with, and the core checks every draft
//! against before it signs: `type` (one or a list), `properties`, `required`, `additionalProperties`
//! (`false` only), `enum`, `minLength`, `maxLength`, `minimum`, `maximum`, `items`, `maxItems`, and one
//! keyword of ours, `x-ratchet-opt-in`, on a property: present only if the emitting source's settings set
//! that flag, as `store_content`. Anything else in a schema is refused, so a plugin can't believe a
//! check holds that this checker doesn't make.

use serde_json::Value as Json;

const KNOWN: &[&str] = &[
    "type",
    "properties",
    "required",
    "additionalProperties",
    "enum",
    "minLength",
    "maxLength",
    "minimum",
    "maximum",
    "items",
    "maxItems",
    "description",
    "x-ratchet-opt-in",
];

/// Whether a schema uses only what this checker checks. Returns what it doesn't.
pub fn unsupported(schema: &Json) -> Option<String> {
    let Json::Object(fields) = schema else {
        return Some("a schema is an object".into());
    };
    for (k, v) in fields {
        if !KNOWN.contains(&k.as_str()) {
            return Some(format!("`{k}` isn't checked here"));
        }
        if k == "properties"
            && let Json::Object(props) = v
        {
            for p in props.values() {
                if let Some(e) = unsupported(p) {
                    return Some(e);
                }
            }
        }
        if k == "items"
            && let Some(e) = unsupported(v)
        {
            return Some(e);
        }
        if k == "additionalProperties" && *v != Json::Bool(false) {
            return Some("`additionalProperties` may only be false".into());
        }
    }
    None
}

fn type_of(v: &Json) -> &'static str {
    match v {
        Json::Null => "null",
        Json::Bool(_) => "boolean",
        Json::Number(n) if n.is_i64() => "integer",
        Json::Number(_) => "number",
        Json::String(_) => "string",
        Json::Array(_) => "array",
        Json::Object(_) => "object",
    }
}

/// Checks a value against a schema. `opted`: the opt-in flags the emitter has set. Returns the first
/// problem, with where it is.
pub fn check(schema: &Json, value: &Json, opted: &dyn Fn(&str) -> bool) -> Result<(), String> {
    walk(schema, value, "body", opted)
}

fn walk(schema: &Json, value: &Json, at: &str, opted: &dyn Fn(&str) -> bool) -> Result<(), String> {
    let get = |k: &str| schema.get(k);
    if let Some(t) = get("type") {
        let types: Vec<&str> = match t {
            Json::String(s) => vec![s.as_str()],
            Json::Array(a) => a.iter().filter_map(Json::as_str).collect(),
            _ => Vec::new(),
        };
        let actual = type_of(value);
        if !types
            .iter()
            .any(|t| *t == actual || (*t == "number" && actual == "integer"))
        {
            return Err(format!("{at} is {actual}, not {}", types.join(" or ")));
        }
    }
    if let Some(Json::Array(allowed)) = get("enum")
        && !allowed.contains(value)
    {
        return Err(format!(
            "{at} is {value}, not one of {}",
            Json::Array(allowed.clone())
        ));
    }
    if let Json::String(s) = value {
        let n = s.chars().count() as u64;
        if let Some(max) = get("maxLength").and_then(Json::as_u64)
            && n > max
        {
            return Err(format!("{at} is {n} characters long; at most {max}"));
        }
        if let Some(min) = get("minLength").and_then(Json::as_u64)
            && n < min
        {
            return Err(format!("{at} is {n} characters long; at least {min}"));
        }
    }
    if let Some(i) = value.as_i64() {
        if let Some(min) = get("minimum").and_then(Json::as_i64)
            && i < min
        {
            return Err(format!("{at} is {i}; at least {min}"));
        }
        if let Some(max) = get("maximum").and_then(Json::as_i64)
            && i > max
        {
            return Err(format!("{at} is {i}; at most {max}"));
        }
    }
    if let Json::Array(items) = value {
        if let Some(max) = get("maxItems").and_then(Json::as_u64)
            && items.len() as u64 > max
        {
            return Err(format!("{at} has {} items; at most {max}", items.len()));
        }
        if let Some(item) = get("items") {
            for (i, v) in items.iter().enumerate() {
                walk(item, v, &format!("{at}[{i}]"), opted)?;
            }
        }
    }
    if let Json::Object(fields) = value {
        let props = get("properties").and_then(Json::as_object);
        if let Some(Json::Array(required)) = get("required") {
            for r in required.iter().filter_map(Json::as_str) {
                if !fields.contains_key(r) {
                    return Err(format!("{at}.{r} is required"));
                }
            }
        }
        for (k, v) in fields {
            match props.and_then(|p| p.get(k)) {
                Some(sub) => {
                    if let Some(flag) = sub.get("x-ratchet-opt-in").and_then(Json::as_str)
                        && !opted(flag)
                    {
                        return Err(format!(
                            "{at}.{k} stores more than the default allows: its source must set `{flag} = true`"
                        ));
                    }
                    walk(sub, v, &format!("{at}.{k}"), opted)?;
                }
                None if get("additionalProperties") == Some(&Json::Bool(false)) => {
                    return Err(format!("{at}.{k} isn't in the schema"));
                }
                None => {}
            }
        }
    }
    Ok(())
}
