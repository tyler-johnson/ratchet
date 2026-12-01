//! Panels: what a plugin's `ui` query answers, checked and cut down to what the board shows. A panel is
//! data and nothing else: no HTML, no script, no style. Every string is shown as text; every link is
//! `http` or `https`; every action names a Ratchet command and the shape of each of its arguments, and
//! the board runs only those, with values a row bound or a person typed that fit the shape.
//!
//! The schema is in `docs/plugins.md`, "Writing a board panel".

use client::{Error, Result};
use serde_json::{Map, Value as Json, json};

/// The kinds of panel.
pub const TYPES: &[&str] = &[
    "board", "table", "list", "details", "timeline", "links", "actions",
];
/// What a row's color says: waits on agents or CI (blue), on a person (amber), passed, failed, neither.
pub const TONES: &[&str] = &["agent", "person", "ok", "fail", "neutral"];
/// What a wait is on.
pub const WAITS: &[&str] = &["agents", "person"];
/// The kinds of action argument.
pub const SHAPES: &[&str] = &["id", "text", "enum", "integer"];

/// Core commands no action may name: keys, init, proposing, the daemon, the signer, intake, plugins,
/// proofs and the board itself are never run from a page. Every other first word is a core command that
/// rules on or records something (`approve`, `land`, `sync`, ...) or a plugin's command, which the core
/// finds or refuses as it does when typed.
pub const CORE_DENIED: &[&str] = &[
    "help",
    "key",
    "init",
    "propose",
    "log",
    "prove",
    "check-proof",
    "plugins",
    "intake",
    "serve",
    "signer",
    "board",
];
/// Options the core reads anywhere on a core command's line, which choose the key, the directory and
/// where to publish: never in an action, so a panel can't sign as someone else or elsewhere.
const GLOBAL: &[&str] = &["-C", "--key", "--key-env", "--signer", "--push"];

const MAX_ITEMS: usize = 200;
const MAX_COLUMNS: usize = 16;
const MAX_ACTIONS: usize = 16;
const MAX_FIELDS: usize = 24;
const MAX_LINKS: usize = 24;
const MAX_BADGES: usize = 8;
const MAX_PEOPLE: usize = 16;
const MAX_ARGV: usize = 16;

/// Text cut to `max` characters, with control characters dropped (a newline kept where `lines`).
pub fn text(v: Option<&Json>, max: usize) -> String {
    let raw = match v {
        Some(Json::String(s)) => s.clone(),
        Some(Json::Number(n)) => n.to_string(),
        Some(Json::Bool(b)) => b.to_string(),
        _ => String::new(),
    };
    let mut out: String = raw
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max)
        .collect();
    if raw.chars().count() > max {
        out.push('…');
    }
    out
}

/// An id: lowercase letters, digits, `_`, `-` and `.`, at most 40.
pub fn id_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'))
}

/// A link the board may show: `http://` or `https://`, with no space or control character, at most
/// 2,000 characters.
pub fn url_ok(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://"))
        && u.len() <= 2000
        && !u.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn tone(v: Option<&Json>) -> Option<Json> {
    v.and_then(Json::as_str)
        .filter(|t| TONES.contains(t))
        .map(|t| json!(t))
}

fn link(v: &Json) -> Option<Json> {
    let url = v.get("url").and_then(Json::as_str).filter(|u| url_ok(u))?;
    let label = text(v.get("label"), 80);
    Some(
        json!({ "label": if label.is_empty() { url.chars().take(80).collect() } else { label }, "url": url }),
    )
}

fn links(v: Option<&Json>) -> Vec<Json> {
    v.and_then(Json::as_array)
        .map(|a| a.iter().filter_map(link).take(MAX_LINKS).collect())
        .unwrap_or_default()
}

/// A cell or a field's value: text, or `{ text, url, tone }`.
fn cell(v: &Json) -> Json {
    match v {
        Json::Object(o) => {
            let mut out = Map::new();
            out.insert("text".into(), json!(text(o.get("text"), 300)));
            if let Some(u) = o.get("url").and_then(Json::as_str).filter(|u| url_ok(u)) {
                out.insert("url".into(), json!(u));
            }
            if let Some(t) = tone(o.get("tone")) {
                out.insert("tone".into(), t);
            }
            Json::Object(out)
        }
        other => json!({ "text": text(Some(other), 300) }),
    }
}

fn strings(v: Option<&Json>, max: usize, len: usize) -> Vec<Json> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .map(|x| text(Some(x), len))
                .filter(|s| !s.is_empty())
                .take(max)
                .map(Json::String)
                .collect()
        })
        .unwrap_or_default()
}

fn fields(v: Option<&Json>) -> Vec<Json> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|f| {
                    let label = text(f.get("label"), 60);
                    (!label.is_empty()).then(|| {
                        json!({ "label": label, "value": cell(f.get("value").unwrap_or(&Json::Null)) })
                    })
                })
                .take(MAX_FIELDS)
                .collect()
        })
        .unwrap_or_default()
}

/// An action's argument: its kind, whether a person types it, and its bounds.
#[derive(Clone, Debug)]
struct Shape {
    kind: String,
    input: bool,
    max: usize,
    values: Vec<String>,
    min: i64,
    maxi: i64,
}

impl Shape {
    fn read(v: &Json) -> std::result::Result<Shape, String> {
        let kind = v.get("type").and_then(Json::as_str).unwrap_or("");
        if !SHAPES.contains(&kind) {
            return Err(format!("an argument's type is one of {SHAPES:?}"));
        }
        let cap = if kind == "text" { 2000 } else { 200 };
        let max = v
            .get("maxLength")
            .and_then(Json::as_u64)
            .map_or(cap, |m| usize::try_from(m).unwrap_or(cap).min(cap));
        let values: Vec<String> = v
            .get("values")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if kind == "enum" && (values.is_empty() || !values.iter().all(|x| plain(x, 60))) {
            return Err("an enum argument lists plain values".into());
        }
        Ok(Shape {
            kind: kind.into(),
            input: v.get("input").and_then(Json::as_bool) == Some(true),
            max,
            values,
            min: v.get("minimum").and_then(Json::as_i64).unwrap_or(i64::MIN),
            maxi: v.get("maximum").and_then(Json::as_i64).unwrap_or(i64::MAX),
        })
    }

    /// The value as one argument, if it fits.
    fn check(&self, v: &Json) -> std::result::Result<String, String> {
        let s = match v {
            Json::String(s) => s.clone(),
            Json::Number(n) => n.to_string(),
            _ => return Err("a value is text or a number".into()),
        };
        if s.starts_with('-') {
            return Err("a value may not start with `-`, so it can't be read as an option".into());
        }
        match self.kind.as_str() {
            "id" if plain(&s, self.max) => Ok(s),
            "id" => Err(format!(
                "`{}` isn't a plain id: letters, digits and `_ . : / # @ + = -`, at most {}",
                s.chars().take(40).collect::<String>(),
                self.max
            )),
            "text" => {
                if s.trim().is_empty() {
                    Err("the text is empty".into())
                } else if s.chars().count() > self.max {
                    Err(format!("the text is longer than {}", self.max))
                } else if s.chars().any(|c| c.is_control() && c != '\n') {
                    Err("the text holds a control character".into())
                } else {
                    Ok(s)
                }
            }
            "enum" if self.values.contains(&s) => Ok(s),
            "enum" => Err(format!("one of {:?}", self.values)),
            "integer" => match s.parse::<i64>() {
                Ok(n) if n >= self.min && n <= self.maxi => Ok(n.to_string()),
                _ => Err(format!("a whole number from {} to {}", self.min, self.maxi)),
            },
            _ => Err("unknown argument type".into()),
        }
    }

    fn json(&self) -> Json {
        let mut o = json!({ "type": self.kind, "input": self.input, "maxLength": self.max });
        if let Some(m) = o.as_object_mut() {
            if !self.values.is_empty() {
                m.insert("values".into(), json!(self.values));
            }
            if self.kind == "integer" {
                m.insert("minimum".into(), json!(self.min));
                m.insert("maximum".into(), json!(self.maxi));
            }
        }
        o
    }
}

/// A plain id-like value: no option, no shell, no path out.
fn plain(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && !s.starts_with('-')
        && !s.contains("..")
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '.' | ':' | '/' | '#' | '@' | '+' | '=' | '-')
        })
}

/// Whether an action's command is one the board may run: its first word an allowed core command or a
/// plugin's, each word a literal or exactly one `{arg}`, and no option that picks a key or a place.
fn command_ok(cmd: &[String], args: &Map<String, Json>) -> std::result::Result<(), String> {
    let first = cmd.first().ok_or("an action's command is empty")?;
    if cmd.len() > MAX_ARGV {
        return Err(format!("an action's command has at most {MAX_ARGV} words"));
    }
    if first.starts_with('{')
        || first.starts_with('-')
        || !first
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!("`{first}` isn't a command's name"));
    }
    if CORE_DENIED.contains(&first.as_str()) {
        return Err(format!("`ratchet {first}` is never run from the board"));
    }
    let mut used = Vec::new();
    for w in cmd {
        if let Some(name) = w.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
            if !args.contains_key(name) {
                return Err(format!("`{w}` names no argument"));
            }
            used.push(name.to_string());
            continue;
        }
        if w.contains('{') || w.contains('}') || w.len() > 100 || w.chars().any(char::is_control) {
            return Err(format!(
                "`{w}`: a word is a literal or exactly one `{{arg}}`"
            ));
        }
        if w == "--" {
            return Err("`--` hands a command line on; no action runs one".into());
        }
        if GLOBAL
            .iter()
            .any(|g| w == g || w.starts_with(&format!("{g}=")))
        {
            return Err(format!(
                "`{w}` picks a key or a place; the board gives those"
            ));
        }
    }
    for name in args.keys() {
        if !used.contains(name) {
            return Err(format!("argument `{name}` isn't in the command"));
        }
    }
    Ok(())
}

/// An action as declared: checked, or why not.
fn action_def(v: &Json) -> std::result::Result<(String, Json), String> {
    let id = v.get("id").and_then(Json::as_str).unwrap_or("");
    if !id_ok(id) {
        return Err(format!("action id `{id}` isn't an id"));
    }
    let cmd: Vec<String> = v
        .get("command")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .map(|w| w.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
        })
        .unwrap_or_default()
        .ok_or_else(|| format!("action `{id}`: its command is a list of strings"))?;
    let raw_args = v
        .get("args")
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();
    let mut args = Map::new();
    for (name, shape) in &raw_args {
        if !id_ok(name) {
            return Err(format!("action `{id}`: `{name}` isn't an argument's name"));
        }
        let s = Shape::read(shape).map_err(|e| format!("action `{id}`, `{name}`: {e}"))?;
        let mut j = s.json();
        if let Some(o) = j.as_object_mut() {
            o.insert("label".into(), json!(text(shape.get("label"), 60)));
        }
        args.insert(name.clone(), j);
    }
    command_ok(&cmd, &args).map_err(|e| format!("action `{id}`: {e}"))?;
    let label = text(v.get("label"), 40);
    let mut out = json!({
        "id": id, "label": if label.is_empty() { id.to_string() } else { label },
        "command": cmd, "args": args,
    });
    if let Some(o) = out.as_object_mut() {
        let confirm = text(v.get("confirm"), 200);
        if !confirm.is_empty() {
            o.insert("confirm".into(), json!(confirm));
        }
        if let Some(t) = tone(v.get("tone")) {
            o.insert("tone".into(), t);
        }
    }
    Ok((id.to_string(), out))
}

/// A row's reference to one of its panel's actions, with the values it binds; dropped when it names no
/// action, misses a value the action binds, or binds one that doesn't fit.
fn action_ref(v: &Json, defs: &Map<String, Json>) -> Option<Json> {
    let id = v.get("action").and_then(Json::as_str)?;
    let def = defs.get(id)?;
    let given = v
        .get("values")
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();
    let mut values = Map::new();
    for (name, shape) in def.get("args").and_then(Json::as_object)? {
        let s = Shape::read(shape).ok()?;
        if s.input {
            continue;
        }
        let checked = s.check(given.get(name)?).ok()?;
        values.insert(name.clone(), json!(checked));
    }
    let label = text(v.get("label"), 40);
    Some(
        json!({ "action": id, "values": values, "label": if label.is_empty() { text(def.get("label"), 40) } else { label } }),
    )
}

fn refs(v: Option<&Json>, defs: &Map<String, Json>) -> Vec<Json> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|r| action_ref(r, defs))
                .take(MAX_ACTIONS)
                .collect()
        })
        .unwrap_or_default()
}

fn waits(v: Option<&Json>) -> Vec<Json> {
    v.and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|w| {
                    let on = w
                        .get("on")
                        .and_then(Json::as_str)
                        .filter(|o| WAITS.contains(o))?;
                    Some(json!({
                        "on": on, "who": strings(w.get("who"), MAX_PEOPLE, 64),
                        "text": text(w.get("text"), 140),
                    }))
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}

fn item(v: &Json, kind: &str, columns: &[String], defs: &Map<String, Json>) -> Option<Json> {
    let title = text(v.get("title"), 140);
    let mut o = Map::new();
    match kind {
        "board" => {
            let col = v.get("column").and_then(Json::as_str)?;
            if !columns.iter().any(|c| c == col) || title.is_empty() {
                return None;
            }
            o.insert("column".into(), json!(col));
        }
        "table" => {
            let given = v.get("cells").and_then(Json::as_object)?;
            let mut cells = Map::new();
            for c in columns {
                cells.insert(c.clone(), cell(given.get(c).unwrap_or(&Json::Null)));
            }
            o.insert("cells".into(), Json::Object(cells));
        }
        "timeline" => {
            let t = v.get("time").and_then(Json::as_i64)?;
            if title.is_empty() {
                return None;
            }
            o.insert("time".into(), json!(t));
        }
        _ if title.is_empty() => return None,
        _ => {}
    }
    o.insert("title".into(), json!(title));
    let id = text(v.get("id"), 80);
    if !id.is_empty() {
        o.insert("id".into(), json!(id));
    }
    let detail = text(v.get("detail"), 600);
    if !detail.is_empty() {
        o.insert("detail".into(), json!(detail));
    }
    if let Some(t) = tone(v.get("tone")) {
        o.insert("tone".into(), t);
    }
    let badges: Vec<Json> = v
        .get("badges")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|b| {
                    let t = text(b.get("text").or(Some(b)), 40);
                    (!t.is_empty())
                        .then(|| json!({ "text": t, "tone": tone(b.get("tone")).unwrap_or(json!("neutral")) }))
                })
                .take(MAX_BADGES)
                .collect()
        })
        .unwrap_or_default();
    o.insert("badges".into(), json!(badges));
    o.insert("fields".into(), json!(fields(v.get("fields"))));
    o.insert("links".into(), json!(links(v.get("links"))));
    o.insert(
        "people".into(),
        json!(strings(v.get("people"), MAX_PEOPLE, 64)),
    );
    o.insert("waits".into(), json!(waits(v.get("waits"))));
    o.insert("actions".into(), json!(refs(v.get("actions"), defs)));
    Some(Json::Object(o))
}

/// One panel a plugin answered, checked and cut down, as the board shows it, with its id made
/// `<plugin>.<id>`; or why it was refused. Items that don't fit are dropped, and counted in `dropped`.
pub fn panel(plugin: &str, v: &Json) -> std::result::Result<Json, String> {
    let id = v.get("id").and_then(Json::as_str).unwrap_or("");
    if !id_ok(id) {
        return Err(format!("panel id `{id}` isn't an id (a-z, 0-9, `_ - .`)"));
    }
    let kind = v.get("type").and_then(Json::as_str).unwrap_or("");
    if !TYPES.contains(&kind) {
        return Err(format!("panel `{id}`: its type is one of {TYPES:?}"));
    }
    let title = text(v.get("title"), 80);
    let mut defs = Map::new();
    for a in v
        .get("actions")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .take(MAX_ACTIONS)
    {
        let (aid, def) = action_def(a).map_err(|e| format!("panel `{id}`: {e}"))?;
        defs.insert(aid, def);
    }
    let mut out = Map::new();
    out.insert("id".into(), json!(format!("{plugin}.{id}")));
    out.insert("plugin".into(), json!(plugin));
    out.insert("type".into(), json!(kind));
    out.insert(
        "title".into(),
        json!(if title.is_empty() {
            id.to_string()
        } else {
            title
        }),
    );
    out.insert("about".into(), json!(text(v.get("about"), 300)));
    out.insert(
        "order".into(),
        json!(
            v.get("order")
                .and_then(Json::as_i64)
                .unwrap_or(50)
                .clamp(0, 1000)
        ),
    );
    let columns: Vec<(String, String)> = v
        .get("columns")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    let cid = c.get("id").and_then(Json::as_str).filter(|x| id_ok(x))?;
                    let t = text(c.get("title"), 60);
                    Some((
                        cid.to_string(),
                        if t.is_empty() { cid.to_string() } else { t },
                    ))
                })
                .take(MAX_COLUMNS)
                .collect()
        })
        .unwrap_or_default();
    if matches!(kind, "board" | "table") && columns.is_empty() {
        return Err(format!("panel `{id}`: a {kind} has columns"));
    }
    out.insert(
        "columns".into(),
        json!(
            columns
                .iter()
                .map(|(c, t)| json!({ "id": c, "title": t }))
                .collect::<Vec<_>>()
        ),
    );
    let names: Vec<String> = columns.into_iter().map(|(c, _)| c).collect();
    let given = v
        .get("items")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let items: Vec<Json> = given
        .iter()
        .take(MAX_ITEMS)
        .filter_map(|i| item(i, kind, &names, &defs))
        .collect();
    out.insert(
        "dropped".into(),
        json!(given.len().min(MAX_ITEMS) - items.len() + given.len().saturating_sub(MAX_ITEMS)),
    );
    out.insert("items".into(), json!(items));
    out.insert("fields".into(), json!(fields(v.get("fields"))));
    out.insert("links".into(), json!(links(v.get("links"))));
    out.insert("buttons".into(), json!(refs(v.get("buttons"), &defs)));
    out.insert("empty".into(), json!(text(v.get("empty"), 140)));
    out.insert("actions".into(), Json::Object(defs));
    Ok(Json::Object(out))
}

/// The command line an action of a panel runs: the action as the panel declared it, its bound values
/// exactly those one of the panel's rows (or buttons) offers, and each typed value fitting its shape.
pub fn resolve(panel: &Json, action: &str, values: &Map<String, Json>) -> Result<Vec<String>> {
    let def = panel
        .pointer("/actions")
        .and_then(Json::as_object)
        .and_then(|a| a.get(action))
        .ok_or_else(|| Error::new(format!("the panel declares no action `{action}`")))?;
    let args = def
        .get("args")
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();
    for k in values.keys() {
        if !args.contains_key(k) {
            return Err(Error::new(format!("`{action}` takes no argument `{k}`")));
        }
    }
    let mut bound = Map::new();
    let mut filled: Map<String, Json> = Map::new();
    for (name, shape) in &args {
        let s = Shape::read(shape).map_err(Error::new)?;
        let v = values
            .get(name)
            .ok_or_else(|| Error::new(format!("`{action}` needs `{name}`")))?;
        let checked = s
            .check(v)
            .map_err(|e| Error::new(format!("`{name}`: {e}")))?;
        if !s.input {
            bound.insert(name.clone(), json!(checked));
        }
        filled.insert(name.clone(), json!(checked));
    }
    let offered = |r: &Json| {
        r.get("action").and_then(Json::as_str) == Some(action)
            && r.get("values").and_then(Json::as_object) == Some(&bound)
    };
    let in_items = panel
        .get("items")
        .and_then(Json::as_array)
        .is_some_and(|items| {
            items.iter().any(|i| {
                i.get("actions")
                    .and_then(Json::as_array)
                    .is_some_and(|a| a.iter().any(offered))
            })
        });
    let in_buttons = panel
        .get("buttons")
        .and_then(Json::as_array)
        .is_some_and(|a| a.iter().any(offered));
    if !in_items && !in_buttons {
        return Err(Error::new(format!(
            "no row of the panel offers `{action}` with those values"
        )));
    }
    let cmd = def
        .get("command")
        .and_then(Json::as_array)
        .ok_or_else(|| Error::new("an action without a command"))?;
    let mut argv = Vec::new();
    for w in cmd {
        let w = w.as_str().unwrap_or("");
        match w.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
            Some(name) => argv.push(
                filled
                    .get(name)
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
            None => argv.push(w.to_string()),
        }
    }
    Ok(argv)
}

/// The board as one person sees it: in every panel with rows, the rows that name nobody or name them.
/// `None` is everyone.
pub fn filter(board: &Json, who: Option<&str>) -> Json {
    let Some(who) = who.filter(|w| !w.is_empty()) else {
        return board.clone();
    };
    let mut out = board.clone();
    if let Some(panels) = out.get_mut("panels").and_then(Json::as_array_mut) {
        for p in panels {
            if let Some(items) = p.get_mut("items").and_then(Json::as_array_mut) {
                items.retain(|i| {
                    i.get("people")
                        .and_then(Json::as_array)
                        .is_none_or(|ppl| ppl.is_empty() || ppl.iter().any(|x| x == who))
                });
            }
        }
    }
    if let Some(o) = out.as_object_mut() {
        o.insert("who".into(), json!(who));
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
mod tests {
    use super::*;

    fn release() -> Json {
        json!({
            "id": "claims", "type": "table", "title": "Claims",
            "columns": [{ "id": "item", "title": "Item" }],
            "actions": [{ "id": "release", "label": "Give back", "command": ["work", "release", "{claim}"],
                          "args": { "claim": { "type": "id", "maxLength": 66 } } },
                        { "id": "answer", "command": ["answer", "{q}", "{text}"],
                          "args": { "q": { "type": "id" }, "text": { "type": "text", "input": true } } }],
            "items": [{ "cells": { "item": "intent:X-1" }, "actions": [
                { "action": "release", "values": { "claim": "ab12" } },
                { "action": "answer", "values": { "q": "q1" } },
                { "action": "release", "values": { "claim": "--force" } },
                { "action": "nothing" } ] }]
        })
    }

    #[test]
    fn a_panel_keeps_only_what_fits() {
        let p = panel("work", &release()).unwrap();
        assert_eq!(p["id"], "work.claims");
        let acts = p["items"][0]["actions"].as_array().unwrap();
        assert_eq!(
            acts.len(),
            2,
            "a value that is an option and an unknown action are dropped"
        );
        assert!(panel("work", &json!({ "id": "Bad Id", "type": "list" })).is_err());
        assert!(panel("work", &json!({ "id": "x", "type": "html" })).is_err());
        let bad = |cmd: Json| {
            panel(
                "x",
                &json!({ "id": "x", "type": "list", "actions": [{ "id": "a", "command": cmd, "args": { "v": { "type": "id" } } }] }),
            )
        };
        assert!(bad(json!(["serve", "{v}"])).is_err(), "never the daemon");
        assert!(
            bad(json!(["approve", "--key", "{v}"])).is_err(),
            "never a key"
        );
        assert!(
            bad(json!(["approve", "x{v}"])).is_err(),
            "a word is a literal or one argument"
        );
        assert!(bad(json!(["{v}"])).is_err(), "the command is a literal");
        assert!(
            bad(json!(["mux", "run", "--", "{v}"])).is_err(),
            "no command line handed on"
        );
        assert!(bad(json!(["approve", "{v}"])).is_ok());
        let link = panel(
            "x",
            &json!({ "id": "l", "type": "links", "links": [{ "label": "a", "url": "javascript:alert(1)" }, { "url": "https://example.org/a" }] }),
        )
        .unwrap();
        assert_eq!(link["links"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn only_what_a_row_offers_runs() {
        let p = panel("work", &release()).unwrap();
        let ok = resolve(
            &p,
            "release",
            json!({ "claim": "ab12" }).as_object().unwrap(),
        )
        .unwrap();
        assert_eq!(ok, vec!["work", "release", "ab12"]);
        assert!(
            resolve(
                &p,
                "release",
                json!({ "claim": "cd34" }).as_object().unwrap()
            )
            .is_err()
        );
        assert!(resolve(&p, "drop", json!({}).as_object().unwrap()).is_err());
        let typed = resolve(
            &p,
            "answer",
            json!({ "q": "q1", "text": "yes, go on" })
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(typed, vec!["answer", "q1", "yes, go on"]);
        assert!(
            resolve(
                &p,
                "answer",
                json!({ "q": "q1", "text": "--key x" }).as_object().unwrap()
            )
            .is_err()
        );
        assert!(
            resolve(
                &p,
                "answer",
                json!({ "q": "q1", "text": "a", "more": "b" })
                    .as_object()
                    .unwrap()
            )
            .is_err()
        );
    }
}
