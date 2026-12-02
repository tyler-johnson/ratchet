//! An issue rendered for an agent: its title, its owner with their forge login, its state, priority and
//! labels, its description and its comments, oldest first, without Ratchet's own. Owners are mapped to
//! forge logins by the member's local file (`[users]`, by Linear user id or email), never by
//! `ratchet.toml`.

use serde_json::Value as Json;

/// Markers that end Ratchet's own comments, left out of what an agent reads.
pub const MARKERS: [&str; 4] = [
    "ratchet-intake:",
    "ratchet-draft:",
    "ratchet-proposal:",
    "ratchet-signal:",
];

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn name(user: &Json) -> String {
    for k in ["/displayName", "/name", "/email"] {
        let n = s(user, k);
        if !n.is_empty() {
            return n.to_string();
        }
    }
    "someone".into()
}

/// A Linear user's forge login, from the local map.
pub fn login<'a>(user: &Json, users: &'a Json) -> Option<&'a str> {
    [s(user, "/id"), s(user, "/email")]
        .into_iter()
        .filter(|k| !k.is_empty())
        .find_map(|k| users.get(k).and_then(Json::as_str))
}

fn who(user: &Json, users: &Json) -> String {
    match login(user, users) {
        Some(l) => format!("{} (forge login `{l}`)", name(user)),
        None => name(user),
    }
}

/// The issue's owner: its assignee, else its creator.
pub fn owner(issue: &Json) -> Option<&Json> {
    ["assignee", "creator"]
        .into_iter()
        .filter_map(|k| issue.get(k))
        .find(|u| u.is_object())
}

/// The issue as an agent reads it.
pub fn issue_text(issue: &Json, users: &Json) -> String {
    let mut out = vec![format!(
        "# {}: {}",
        s(issue, "/identifier"),
        s(issue, "/title")
    )];
    out.push(String::new());
    out.push(format!(
        "- Owner: {}",
        owner(issue).map_or_else(|| "nobody".to_string(), |u| who(u, users))
    ));
    out.push(format!("- State: {}", s(issue, "/state/name")));
    if let Some(pr) = issue.get("priority").filter(|v| !v.is_null()) {
        out.push(format!("- Priority: {pr}"));
    }
    let labels: Vec<&str> = issue
        .pointer("/labels/nodes")
        .and_then(Json::as_array)
        .map(|a| a.iter().map(|l| s(l, "/name")).collect())
        .unwrap_or_default();
    if !labels.is_empty() {
        out.push(format!("- Labels: {}", labels.join(", ")));
    }
    if !s(issue, "/url").is_empty() {
        out.push(format!("- Link: {}", s(issue, "/url")));
    }
    out.push(String::new());
    out.push("## Description".into());
    out.push(String::new());
    let d = s(issue, "/description").trim();
    out.push(if d.is_empty() {
        "(none)".into()
    } else {
        d.to_string()
    });
    let comments: Vec<&Json> = issue
        .pointer("/comments/nodes")
        .and_then(Json::as_array)
        .map(|a| {
            let mut v: Vec<&Json> = a
                .iter()
                .filter(|c| !MARKERS.iter().any(|m| s(c, "/body").contains(m)))
                .collect();
            v.sort_by(|a, b| s(a, "/createdAt").cmp(s(b, "/createdAt")));
            v
        })
        .unwrap_or_default();
    if !comments.is_empty() {
        out.push(String::new());
        out.push("## Comments".into());
        for c in comments {
            out.push(String::new());
            let user = c.get("user").cloned().unwrap_or(Json::Null);
            out.push(format!(
                "### {}{}",
                who(&user, users),
                if s(c, "/createdAt").is_empty() {
                    String::new()
                } else {
                    format!(", {}", s(c, "/createdAt"))
                }
            ));
            out.push(String::new());
            out.push(s(c, "/body").trim().to_string());
        }
    }
    out.push(String::new());
    out.join("\n")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;
    use serde_json::json;

    #[test]
    fn an_issue_reads_with_its_owner_login_and_without_our_comments() {
        let issue = json!({
            "identifier": "ENG-9", "title": "Login crash", "description": "It crashes.",
            "priority": 2, "state": { "name": "Todo" }, "labels": { "nodes": [{ "name": "bug" }] },
            "assignee": { "id": "u1", "displayName": "Sam" },
            "comments": { "nodes": [
                { "body": "second", "createdAt": "2026-11-02", "user": { "id": "u2", "name": "Kim" } },
                { "body": "first", "createdAt": "2026-11-01", "user": { "id": "u1", "displayName": "Sam" } },
                { "body": "picked up\n\nratchet-intake:ENG-9", "createdAt": "2026-11-03", "user": { "id": "u1" } }
            ] }
        });
        let text = issue_text(&issue, &json!({ "u1": "sam-forge" }));
        assert!(text.starts_with("# ENG-9: Login crash"), "{text}");
        assert!(
            text.contains("- Owner: Sam (forge login `sam-forge`)"),
            "{text}"
        );
        assert!(text.contains("- Labels: bug"));
        assert!(text.find("first").unwrap() < text.find("second").unwrap());
        assert!(!text.contains("ratchet-intake"));
        assert!(text.contains("### Kim, 2026-11-02"));
    }
}
