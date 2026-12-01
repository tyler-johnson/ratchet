//! Linear as an ask channel for unattended sessions (`ratchet-session`'s `ask = "linear"`): a blocked
//! session's question becomes a comment on its issue that mentions the issue's owner, the first reply in
//! that thread not by whoever posted the question is the answer, and the session's `answered` is a reply
//! in the same thread. Nothing of it is signed.
//!
//! ```toml
//! [linear.ask]
//! prefix = "**Question from an unattended session**"   # the comment's first line
//! mention = "{assignee_url}"     # who is mentioned: {assignee}, {assignee_url}, {creator}, {creator_url}, or text
//! answered = "**Taken**:"        # how the session's reply starts; replies starting so are never the answer
//! ```
//!
//! The owner is the issue's assignee, else its creator. Linear turns a profile's URL in a comment into a
//! mention; a team that mentions some other way sets `mention`.
//!
//! | Query | Given | Answers |
//! | --- | --- | --- |
//! | `ask.post` | `{ issue, question, session, item, role }` | `{ issue_id, comment_id, key }`, the handle |
//! | `ask.poll` | `{ handle }` | `{ answer }`: the first reply from anyone but the question's poster, or null |
//! | `ask.answered` | `{ handle, text }` | `{ posted: true }` |

use crate::linear;
use client::plugin::Plugin;
use client::{Error, Result};
use ratchet_http::Http;
use serde_json::{Value as Json, json};

const ASK_ISSUE: &str = "query AskIssue($id: String!) { issue(id: $id) { id identifier \
                         assignee { id name displayName url } creator { id name displayName url } } }";
const ASK_POST: &str = "mutation AskPost($input: CommentCreateInput!) { commentCreate(input: $input) { success comment { id } } }";
const ASK_COMMENT: &str = "query AskComment($id: String!) { comment(id: $id) { id user { id } \
                           children { nodes { id body createdAt user { id } } } } }";

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn setting(p: &Plugin, key: &str, default: &str) -> String {
    p.config()
        .pointer(&format!("/ask/{key}"))
        .and_then(Json::as_str)
        .unwrap_or(default)
        .to_string()
}

/// Who a question mentions, from `[linear.ask] mention` and the issue's people.
pub fn mention(template: &str, issue: &Json) -> String {
    let owner = if issue.get("assignee").is_some_and(|a| !a.is_null()) {
        "assignee"
    } else {
        "creator"
    };
    let mut out = template.to_string();
    for who in ["assignee", "creator"] {
        let person = if who == "assignee" { owner } else { "creator" };
        let name = {
            let d = s(issue, &format!("/{person}/displayName"));
            if d.is_empty() {
                s(issue, &format!("/{person}/name")).to_string()
            } else {
                d.to_string()
            }
        };
        out = out
            .replace(
                &format!("{{{who}_url}}"),
                s(issue, &format!("/{person}/url")),
            )
            .replace(&format!("{{{who}}}"), &name);
    }
    out.trim().to_string()
}

/// Answers one of the `ask.*` queries.
pub fn query(p: &mut Plugin, http: &dyn Http, method: &str, params: &Json) -> Result<Json> {
    let l = linear(p, http)?;
    match method {
        "ask.post" => {
            let key = s(params, "/issue");
            if key.is_empty() {
                return Err(Error::new(
                    "a question goes to Linear on its item's issue, and this item has none",
                ));
            }
            let data = l.call(ASK_ISSUE, json!({ "id": key }))?;
            let issue = data
                .get("issue")
                .filter(|i| !i.is_null())
                .ok_or_else(|| Error::new(format!("{key}: no such issue in Linear")))?;
            let who = mention(&setting(p, "mention", "{assignee_url}"), issue);
            let body = format!(
                "{} {who}\n\n{}\n\n_Session `{}`, the {} on {}. Reply in this thread; the first reply is \
                 its answer._",
                setting(p, "prefix", "**Question from an unattended session**"),
                s(params, "/question"),
                s(params, "/session"),
                s(params, "/role"),
                s(params, "/item")
            );
            let made = l.call(
                ASK_POST,
                json!({ "input": { "issueId": s(issue, "/id"), "body": body } }),
            )?;
            let comment = s(&made, "/commentCreate/comment/id");
            if comment.is_empty() {
                return Err(Error::new("Linear made no comment"));
            }
            Ok(json!({ "issue_id": s(issue, "/id"), "comment_id": comment, "key": key }))
        }
        "ask.poll" => {
            let id = s(params, "/handle/comment_id");
            let data = l.call(ASK_COMMENT, json!({ "id": id }))?;
            let c = data.get("comment").cloned().unwrap_or(Json::Null);
            let poster = s(&c, "/user/id").to_string();
            let taken = setting(p, "answered", "**Taken**:");
            let mut replies: Vec<Json> = c
                .pointer("/children/nodes")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default();
            replies.sort_by(|a, b| s(a, "/createdAt").cmp(s(b, "/createdAt")));
            let answer = replies
                .iter()
                .find(|r| s(r, "/user/id") != poster && !s(r, "/body").starts_with(&taken))
                .map(|r| s(r, "/body").to_string());
            Ok(json!({ "answer": answer }))
        }
        "ask.answered" => {
            let body = format!(
                "{} {}",
                setting(p, "answered", "**Taken**:"),
                s(params, "/text")
            );
            l.call(
                ASK_POST,
                json!({ "input": { "issueId": s(params, "/handle/issue_id"),
                                   "parentId": s(params, "/handle/comment_id"), "body": body.trim() } }),
            )?;
            Ok(json!({ "posted": true }))
        }
        other => Err(Error::new(format!("ratchet-linear has no query `{other}`"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owner_is_mentioned_as_configured() {
        let issue = json!({ "assignee": { "displayName": "dev", "url": "https://linear.app/o/profiles/dev" },
                            "creator": { "name": "lead", "url": "https://linear.app/o/profiles/lead" } });
        assert_eq!(
            mention("{assignee_url}", &issue),
            "https://linear.app/o/profiles/dev"
        );
        assert_eq!(mention("@{assignee} cc {creator}", &issue), "@dev cc lead");
        let unassigned = json!({ "assignee": null, "creator": { "name": "lead", "url": "u" } });
        assert_eq!(mention("{assignee_url}", &unassigned), "u");
    }
}
