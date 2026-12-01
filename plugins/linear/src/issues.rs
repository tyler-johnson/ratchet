//! Linear's issues, as intake and anything else that works an issue needs them: an issue in full (its
//! team's states, its people, its comments with their reactions, what blocks it), a search by filter,
//! who the key belongs to, moving an issue to a state, assigning it, and keeping one comment of ours
//! found again by a marker. Each is one GraphQL request through [`Linear`].

use crate::Linear;
use client::Result;
use serde_json::{Value as Json, json};

const FULL: &str = "query IntakeIssue($id: String!) { issue(id: $id) { id identifier title description priority \
    url createdAt state { id name type } team { id key states { nodes { id name type position } } } \
    assignee { id name displayName email } creator { id name displayName email } labels { nodes { name } } \
    comments(first: 100) { nodes { id body createdAt user { id name displayName email } \
    reactions { emoji user { id } } } } \
    inverseRelations(first: 50) { nodes { type issue { identifier state { type } } } } } }";

const SEARCH: &str = "query IntakeCandidates($filter: IssueFilter!, $first: Int!) { issues(filter: $filter, \
    first: $first) { nodes { id identifier title priority createdAt state { name type } assignee { id } \
    inverseRelations(first: 50) { nodes { type issue { identifier state { type } } } } } } }";

const VIEWER: &str = "query Viewer { viewer { id name } }";

const UPDATE: &str = "mutation IssueUpdate($id: String!, $input: IssueUpdateInput!) { issueUpdate(id: $id, input: $input) { success } }";
const COMMENT: &str = "mutation CommentCreate($input: CommentCreateInput!) { commentCreate(input: $input) { success } }";
const EDIT: &str = "mutation CommentUpdate($id: String!, $input: CommentUpdateInput!) { commentUpdate(id: $id, input: $input) { success } }";

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

/// State types Linear counts as finished.
pub const FINISHED: [&str; 2] = ["completed", "canceled"];

/// An issue in full, by key or id.
pub fn full(l: &Linear, key: &str) -> Result<Option<Json>> {
    let data = l.call(FULL, json!({ "id": key }))?;
    Ok(data.get("issue").filter(|v| !v.is_null()).cloned())
}

/// Issues matching a filter.
pub fn search(l: &Linear, filter: &Json, first: i64) -> Result<Vec<Json>> {
    let data = l.call(SEARCH, json!({ "filter": filter, "first": first }))?;
    Ok(data
        .pointer("/issues/nodes")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default())
}

/// The id of the user the key belongs to.
pub fn viewer(l: &Linear) -> Result<String> {
    let data = l.call(VIEWER, json!({}))?;
    Ok(s(&data, "/viewer/id").to_string())
}

/// The open issues that block this one, by Linear's relations: each relation of type `blocks` whose
/// issue isn't finished.
pub fn blockers(issue: &Json) -> Vec<String> {
    issue
        .pointer("/inverseRelations/nodes")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter(|r| s(r, "/type") == "blocks")
                .filter(|r| !FINISHED.contains(&s(r, "/issue/state/type")))
                .map(|r| s(r, "/issue/identifier").to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The state an issue starts in: the one named, else its team's first of type `started`.
pub fn started_state(issue: &Json, name: Option<&str>) -> Option<(String, String)> {
    let mut states: Vec<&Json> = issue
        .pointer("/team/states/nodes")
        .and_then(Json::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    states.sort_by(|a, b| {
        let pos = |x: &Json| x.get("position").and_then(Json::as_f64).unwrap_or(0.0);
        pos(a).total_cmp(&pos(b))
    });
    states
        .into_iter()
        .find(|st| match name {
            Some(n) => s(st, "/name") == n,
            None => s(st, "/type") == "started",
        })
        .map(|st| (s(st, "/id").to_string(), s(st, "/name").to_string()))
}

/// Moves an issue to a state, by the state's id.
pub fn move_to(l: &Linear, issue: &Json, state: &str) -> Result<()> {
    l.call(
        UPDATE,
        json!({ "id": s(issue, "/id"), "input": { "stateId": state } }),
    )?;
    Ok(())
}

/// Assigns an issue to a user.
pub fn assign(l: &Linear, issue: &Json, user: &str) -> Result<()> {
    l.call(
        UPDATE,
        json!({ "id": s(issue, "/id"), "input": { "assigneeId": user } }),
    )?;
    Ok(())
}

/// Our comment on an issue, found by its marker.
pub fn marked<'a>(issue: &'a Json, marker: &str) -> Option<&'a Json> {
    issue
        .pointer("/comments/nodes")
        .and_then(Json::as_array)
        .and_then(|n| n.iter().find(|c| s(c, "/body").contains(marker)))
}

/// Keeps one comment of ours, found by its marker, saying `body`: posted, updated or unchanged. The
/// marker is the comment's last line.
pub fn ensure_comment(l: &Linear, issue: &Json, marker: &str, body: &str) -> Result<&'static str> {
    let text = format!("{}\n\n{marker}", body.trim_end());
    match marked(issue, marker) {
        Some(c) if s(c, "/body") == text => Ok("unchanged"),
        Some(c) => {
            l.call(
                EDIT,
                json!({ "id": s(c, "/id"), "input": { "body": text } }),
            )?;
            Ok("updated")
        }
        None => {
            l.call(
                COMMENT,
                json!({ "input": { "issueId": s(issue, "/id"), "body": text } }),
            )?;
            Ok("posted")
        }
    }
}
