//! Template values: `{name}` in a role's branch pattern, prompt, settings and charter files and cleanup
//! commands is replaced by its value. Values come from the work item (`RATCHET_WORK_ITEM`, which
//! `ratchet work run` sets), from the session, and from `--set name=value`.
//!
//! | Value | Is |
//! | --- | --- |
//! | `item` | The item, as a word: its action and its issue or short target, as `implement-ENG-9` |
//! | `item_key`, `action`, `target`, `claim` | The work item's key, action, target and claim |
//! | `proposal`, `short`, `revision`, `size`, `since`, `share`, `pass`, `issue`, `respond`, `evidence` | The queue item's fields |
//! | `role`, `agent`, `session`, `machine`, `repo`, `run_dir` | The session's |
//! | `worktree`, `branch`, `base`, `remote`, `push_ref`, `push` | Its worktree; `push` is the command that pushes it |
//! | `prompt`, `settings`, `charter` | The rendered prompt's text, and the rendered files' paths |
//! | `answer`, `gate` | In the runner's prompts: the answer it got, the gate that opened |

use crate::s;
use serde_json::Value as Json;
use std::collections::BTreeMap;

/// Named values.
pub type Values = BTreeMap<String, String>;

/// `{name}` replaced by each value. A name with no value stays as written.
pub fn render(template: &str, values: &Values) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        let tail = after.get(1..).unwrap_or("");
        match tail.find('}') {
            Some(close) => {
                let name = tail.get(..close).unwrap_or("");
                let ok =
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                match values.get(name) {
                    Some(v) if ok => {
                        out.push_str(v);
                        rest = tail.get(close.saturating_add(1)..).unwrap_or("");
                    }
                    // Not a name: the brace is text (a JSON object's, say), and what follows is read on.
                    _ if !ok => {
                        out.push('{');
                        rest = tail;
                    }
                    _ => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                        rest = tail.get(close.saturating_add(1)..).unwrap_or("");
                    }
                }
            }
            None => {
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// A word made of letters, digits, `-`, `_` and `.`, at most `max` long: for labels and branch names.
pub fn word(text: &str, max: usize) -> String {
    let mut w: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .take(max)
        .collect();
    while w.ends_with(['-', '.']) {
        w.pop();
    }
    while w.starts_with(['-', '.']) {
        w.remove(0);
    }
    w
}

fn list(item: &Json, k: &str) -> String {
    crate::strs(item.get(k)).join(",")
}

/// The values a work item gives: `RATCHET_WORK_ITEM`'s `{ item, action, target, claim, detail }`.
pub fn of_item(work: &Json) -> Values {
    let d = work.get("detail").cloned().unwrap_or(Json::Null);
    let issue = {
        let own = s(&d, "/issue");
        if own.is_empty() {
            s(&d, "/issues/0").to_string()
        } else {
            own.to_string()
        }
    };
    let target = s(work, "/target").to_string();
    let short = {
        let own = s(&d, "/short");
        if own.is_empty() {
            target
                .chars()
                .filter(char::is_ascii_hexdigit)
                .take(10)
                .collect()
        } else {
            own.to_string()
        }
    };
    let action = s(work, "/action").to_string();
    let named = if issue.is_empty() { &short } else { &issue };
    let mut v = Values::new();
    v.insert("item".into(), word(&format!("{action}-{named}"), 60));
    v.insert("item_key".into(), s(work, "/item").to_string());
    v.insert("action".into(), action);
    v.insert("target".into(), target);
    v.insert("claim".into(), s(work, "/claim").to_string());
    for k in ["proposal", "revision", "size", "since", "share", "pass"] {
        v.insert(k.into(), s(&d, &format!("/{k}")).to_string());
    }
    v.insert("short".into(), short);
    v.insert("issue".into(), issue);
    v.insert("respond".into(), list(&d, "respond"));
    v.insert("evidence".into(), list(&d, "evidence"));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn templates_fill_what_they_know_and_leave_the_rest() {
        let mut v = Values::new();
        v.insert("machine".into(), "box".into());
        v.insert("item".into(), "implement-ENG-9".into());
        assert_eq!(
            render("ratchet/{machine}/{item}", &v),
            "ratchet/box/implement-ENG-9"
        );
        assert_eq!(render("{nope} {} {a b} {", &v), "{nope} {} {a b} {");
        assert_eq!(render("{ \"m\": \"{machine}\" }", &v), "{ \"m\": \"box\" }");
        assert_eq!(word("a b/c..", 10), "a-b-c");
    }

    #[test]
    fn a_work_item_names_itself_by_its_issue_or_its_short_target() {
        let v = of_item(
            &json!({ "item": "implement abc", "action": "implement", "target": "00ab12cd34ef56",
            "claim": "c1", "detail": { "issue": "ENG-9" } }),
        );
        assert_eq!(v.get("item").map(String::as_str), Some("implement-ENG-9"));
        let v = of_item(
            &json!({ "item": "review 1a2b", "action": "review", "target": "1a2b3c4d5e6f7a8b",
            "detail": { "short": "1a2b3c4d5e", "revision": "deadbeef" } }),
        );
        assert_eq!(v.get("item").map(String::as_str), Some("review-1a2b3c4d5e"));
        assert_eq!(v.get("revision").map(String::as_str), Some("deadbeef"));
    }
}
