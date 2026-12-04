//! The `draft` part (`docs/ready.md` §5): with `ratchet-review`'s `[review] ready = true`, a pull request
//! whose line has no ready for the proposal at its head is kept a draft, and once its person says ready
//! it is marked ready for review. A pull request a person marked ready by hand while the line still
//! waits is put back, with one marked reply per head saying why and what's open
//! (`[github.draft] reply = false` for none). Off, it touches nothing.
//!
//! The ledger decides; this only mirrors it. Nothing here signs anything.

use crate::brief::Record;
use crate::surface::{Marks, Pr, Writer, flag, pages, section};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};

const TO_DRAFT: &str = "mutation($id: ID!) { convertPullRequestToDraft(input: { pullRequestId: $id }) { pullRequest { isDraft } } }";
const TO_READY: &str = "mutation($id: ID!) { markPullRequestReadyForReview(input: { pullRequestId: $id }) { pullRequest { isDraft } } }";

/// One pull request's draft state, by its line's ready.
pub(crate) fn run(
    p: &mut Plugin,
    w: &mut Writer<'_>,
    pr: &Pr,
    rec: &Record,
    marks: &Marks,
) -> Result<Json> {
    let n = pr.number;
    if !rec.has_proposal() || !rec.ready_on() {
        return Ok(json!({ "did": "nothing", "why": "ready is off" }));
    }
    if pr.node_id.is_empty() {
        p.say(format!(
            "#{n}: GitHub gave no node id, so its draft state can't be changed"
        ))?;
        return Ok(json!({ "did": "nothing", "why": "no node id" }));
    }
    let ready = rec.is_ready();
    match (ready, pr.draft) {
        (true, true) => {
            w.mutate(
                p,
                TO_READY,
                json!({ "id": pr.node_id }),
                &format!("mark #{n} ready for review: its author said ready"),
            )?;
            Ok(json!({ "did": "ready" }))
        }
        (false, false) => {
            w.mutate(
                p,
                TO_DRAFT,
                json!({ "id": pr.node_id }),
                &format!("make #{n} a draft: it waits on its author's ready"),
            )?;
            let replied = if flag(section(p, "draft"), "reply", true) {
                reply(p, w, pr, rec, marks)?
            } else {
                false
            };
            Ok(json!({ "did": "draft", "replied": replied }))
        }
        _ => Ok(json!({ "did": "unchanged" })),
    }
}

/// The marked reply when a pull request is put back to draft: once per head, edited never.
fn reply(p: &mut Plugin, w: &mut Writer<'_>, pr: &Pr, rec: &Record, marks: &Marks) -> Result<bool> {
    let n = pr.number;
    let mark = marks.keyed("draft", crate::short(&pr.head));
    let posted = pages(w.gh, &format!("/issues/{n}/comments"))?
        .iter()
        .any(|c| {
            c.get("body")
                .and_then(Json::as_str)
                .is_some_and(|b| b.lines().next() == Some(mark.as_str()))
        });
    if posted {
        return Ok(false);
    }
    let open = rec.ready_open();
    let mut body = format!(
        "{mark}\nBack to draft: this change waits on its author saying it's ready (`ratchet ready`)."
    );
    if !open.is_empty() {
        body.push_str(&format!(
            " Still open first: {}.",
            open.iter()
                .map(|x| format!("`{x}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    w.rest(
        p,
        "POST",
        &format!("/issues/{n}/comments"),
        Some(json!({ "body": body })),
        &format!("say why #{n} went back to draft"),
    )?;
    Ok(true)
}
