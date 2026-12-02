//! Templates: `{name}` in a configured argv or environment value, replaced by a value the session (or
//! the task) has. An argv's element may be a list, a group kept only when every name in it has a value,
//! so a flag and its value come and go together: `["--settings", "{settings}"]`.

use serde_json::Value as Json;
use std::collections::BTreeMap;

/// Named values.
pub type Values = BTreeMap<String, String>;

/// `{name}` replaced by its value, and whether every name in it had one that isn't empty. A brace that
/// doesn't start a name (`{` in JSON, say) is text.
pub fn render(template: &str, values: &Values) -> (String, bool) {
    let mut out = String::with_capacity(template.len());
    let mut all = true;
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        let tail = after.get(1..).unwrap_or("");
        let close = tail.find('}');
        let name = close.and_then(|c| tail.get(..c)).unwrap_or("");
        let is_name =
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        match close {
            Some(c) if is_name => {
                match values.get(name).filter(|v| !v.is_empty()) {
                    Some(v) => out.push_str(v),
                    None => all = false,
                }
                rest = tail.get(c.saturating_add(1)..).unwrap_or("");
            }
            _ => {
                out.push('{');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    (out, all)
}

fn has_name(template: &str) -> bool {
    !render(template, &Values::new()).1
}

/// An argv from a configured list: strings rendered (one that names only values that are empty, and
/// renders to nothing, is left out), and groups kept whole or left out whole.
pub fn argv(list: &Json, values: &Values) -> Vec<String> {
    let mut out = Vec::new();
    for item in list.as_array().cloned().unwrap_or_default() {
        match item {
            Json::String(t) => {
                let (s, _) = render(&t, values);
                if s.is_empty() && has_name(&t) {
                    continue;
                }
                out.push(s);
            }
            Json::Array(group) => {
                let parts: Vec<(String, bool)> = group
                    .iter()
                    .filter_map(Json::as_str)
                    .map(|t| render(t, values))
                    .collect();
                if parts.iter().all(|(_, ok)| *ok) {
                    out.extend(parts.into_iter().map(|(s, _)| s));
                }
            }
            _ => {}
        }
    }
    out
}

/// An environment table's values rendered.
pub fn env(table: Option<&Json>, values: &Values) -> BTreeMap<String, String> {
    table
        .and_then(Json::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), render(v, values).0)))
                .collect()
        })
        .unwrap_or_default()
}

/// The values a session's parameters give: every template value the runner has (`values`), then the
/// session's own fields over them, then the handle as text.
pub fn of_params(params: &Json) -> Values {
    let mut v = Values::new();
    if let Some(o) = params.get("values").and_then(Json::as_object) {
        for (k, x) in o {
            if let Some(s) = x.as_str() {
                v.insert(k.clone(), s.to_string());
            }
        }
    }
    if let Some(o) = params.as_object() {
        for (k, x) in o {
            if let Some(s) = x.as_str() {
                v.insert(k.clone(), s.to_string());
            }
        }
    }
    if let Some(h) = params.get("handle").filter(|h| !h.is_null()) {
        v.insert("handle".into(), handle_text(h));
    }
    v
}

/// A handle as a template gets it: a string as it is, anything else as its JSON.
pub fn handle_text(h: &Json) -> String {
    h.as_str().map_or_else(|| h.to_string(), str::to_string)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;
    use serde_json::json;

    #[test]
    fn groups_come_and_go_whole_and_braces_that_arent_names_stay() {
        let mut v = Values::new();
        v.insert("prompt".into(), "do it".into());
        v.insert("settings".into(), "/run/s.json".into());
        v.insert("charter".into(), String::new());
        let list = json!([
            "agent",
            ["--settings", "{settings}"],
            ["--charter", "{charter}"],
            "{memory}",
            "-c",
            "{\"a\": 1}",
            "{prompt}"
        ]);
        assert_eq!(
            argv(&list, &v),
            [
                "agent",
                "--settings",
                "/run/s.json",
                "-c",
                "{\"a\": 1}",
                "do it"
            ]
        );
        assert_eq!(render("x={nope}", &v), ("x=".to_string(), false));
        let p = json!({ "values": { "item": "implement-ENG-9", "prompt": "old" }, "prompt": "new",
                        "handle": { "n": 3 } });
        let v = of_params(&p);
        assert_eq!(v["item"], "implement-ENG-9");
        assert_eq!(v["prompt"], "new");
        assert_eq!(v["handle"], "{\"n\":3}");
    }
}
