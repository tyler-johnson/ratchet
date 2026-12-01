//! `ratchet-agent-linear`: an agent in a Linear workspace as an agent plugin (`docs/plugins.md` §8a),
//! hosted: the work is handed to it on the item's issue through Linear's API, and the runner polls
//! what Linear says of the agent's session. Which agent is the team's to configure; none is assumed.
//!
//! - **`launch`**: the prompt as a comment on the issue, then the issue delegated (`how =
//!   "delegate"`, the default) or assigned (`"assign"`) to the agent's user, or the comment mentioning
//!   it (`"mention"`). The handle names the issue, the agent and the comment's time; the URL is the
//!   issue's.
//! - **`status`**: the newest agent session of that agent on that issue since the hand-over. `pending`
//!   and `active` are running; `awaitingInput` is waiting, with the agent's last elicitation as its
//!   question; `complete` is done, with the branch of a pull request attached to the issue since (or
//!   the issue's own branch name) and the agent's last response as text; `error` and `stale` failed.
//! - **`prompt`**: a reply in the session's thread. **`resume`**: the same, with the runner's prompt.
//! - **`stop`**: the delegation (or assignment) taken back, and a reply saying so.
//! - **`ask`**: for a role that answers with text, the same hand-over with the document in the
//!   comment, answered `{ waiting }` and then, once the session completes, its last response.
//!
//! Every GraphQL document it sends is in [`DOCS`], and `[<name>.graphql] <op>` replaces one, for a
//! schema that moved before this plugin did. The key is `ratchet-linear`'s: `LINEAR_API_KEY`, else
//! `key_command` or `keychain` in the member's local file or this plugin's section.

use client::plugin::{self, Io, Plugin};
use client::protocol::{Describe, VERSION};
use client::{Error, Result};
use ratchet_agent_command::template::{self, Values};
use ratchet_http::Http;
use ratchet_linear::Linear;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// The GraphQL documents it sends, by the name `[<name>.graphql]` replaces them with. Their shapes are
/// read from Linear's public schema as it was known when this was written: `delegate` on an issue,
/// `agentSessions` and their `activities`, are the parts most likely to move.
pub const DOCS: [(&str, &str); 7] = [
    (
        "issue",
        "query AgentIssue($id: String!) { issue(id: $id) { id identifier title url branchName } }",
    ),
    (
        "agent",
        "query AgentUser($id: String!) { user(id: $id) { id name displayName url } }",
    ),
    (
        "agent_by_name",
        "query AgentUsers($name: String!) { users(filter: { displayName: { eqIgnoreCase: $name } }) { nodes { id name displayName url } } }",
    ),
    ("viewer", "query AgentViewer { viewer { id } }"),
    (
        "comment",
        "mutation AgentComment($input: CommentCreateInput!) { commentCreate(input: $input) { success comment { id createdAt } } }",
    ),
    (
        "hand_over",
        "mutation AgentHandOver($id: String!, $input: IssueUpdateInput!) { issueUpdate(id: $id, input: $input) { success issue { id updatedAt } } }",
    ),
    (
        "sessions",
        "query AgentSessions($issue: String!) { issue(id: $issue) { id url branchName \
         attachments(first: 50) { nodes { url sourceType metadata createdAt } } } \
         agentSessions(first: 50) { nodes { id status createdAt updatedAt appUser { id } issue { id } comment { id } \
         activities(last: 20) { nodes { createdAt content { __typename \
         ... on AgentActivityElicitationContent { body } ... on AgentActivityResponseContent { body } \
         ... on AgentActivityErrorContent { body } } } } } } }",
    ),
];

/// Serves one request with the real client, as the plugin named `name`.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>, name: &str) {
    serve_with(io, env, &ratchet_http::Ureq::new(), name);
}

/// Serves one request with an HTTP client: tests pass a fake.
pub fn serve_with(io: &mut dyn Io, env: &BTreeMap<String, String>, http: &dyn Http, name: &str) {
    plugin::serve(io, env, |p| handle(p, http, name));
}

fn describe(name: &str) -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: name.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["agent".into()],
        commands: Vec::new(),
        hooks: Vec::new(),
        config: Some(name.into()),
        kinds: Vec::new(),
        emits: Vec::new(),
        queries: Vec::new(),
    })
}

/// What it can do. `asks` (true by default): the agent asks people in Linear itself, so the runner
/// only says it waits; false has the runner carry the question and give the answer with `prompt`.
pub fn capabilities(cfg: &Json) -> Json {
    json!({ "kind": "hosted", "resume": true, "status": true, "usage": false, "prompt": true,
            "asks": cfg.get("asks").and_then(Json::as_bool).unwrap_or(true), "stop": true })
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn text<'a>(cfg: &'a Json, key: &str, default: &'a str) -> &'a str {
    cfg.get(key).and_then(Json::as_str).unwrap_or(default)
}

fn handle(p: &mut Plugin, http: &dyn Http, name: &str) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe(name)),
        "agent" => {
            let params = p.request.get("params").cloned().unwrap_or(Json::Null);
            let cfg = p.config().clone();
            let method = p.field("method").unwrap_or("").to_string();
            if method == "describe" {
                return Ok(capabilities(&cfg));
            }
            if method == "usage" {
                return Ok(Json::Null);
            }
            if method == "check" {
                return Ok(check(p, http, &cfg, name));
            }
            let l = ratchet_linear::linear(p, http)?;
            let a = Agent {
                l: &l,
                cfg: &cfg,
                name,
            };
            match method.as_str() {
                "launch" => a.launch(&params),
                "resume" => a.resume(&params),
                "status" => a.status(params.get("handle").unwrap_or(&Json::Null)),
                "prompt" => a.prompt(
                    params.get("handle").unwrap_or(&Json::Null),
                    s(&params, "/text"),
                ),
                "stop" => a.stop(params.get("handle").unwrap_or(&Json::Null)),
                "ask" => a.ask(&params),
                other => Err(Error::new(format!("{name} has no `{other}`"))),
            }
        }
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!("{name} doesn't answer `{other}`"))),
    }
}

/// A document, or the one `[<name>.graphql]` gives instead.
fn doc<'a>(cfg: &'a Json, op: &str) -> &'a str {
    if let Some(d) = cfg
        .pointer(&format!("/graphql/{op}"))
        .and_then(Json::as_str)
        .filter(|d| !d.is_empty())
    {
        return d;
    }
    DOCS.iter().find(|(n, _)| *n == op).map_or("", |(_, d)| *d)
}

/// Ready when a key is configured, Linear answers with it, and the configured agent is a user there.
fn check(p: &Plugin, http: &dyn Http, cfg: &Json, name: &str) -> Json {
    if !ratchet_linear::key::configured(p) {
        return json!({ "ok": false, "installed": true, "logged_in": false,
                       "why": "no Linear API key: set LINEAR_API_KEY, or key_command or keychain in your local file" });
    }
    let l = match ratchet_linear::linear(p, http) {
        Ok(l) => l,
        Err(e) => return json!({ "ok": false, "installed": true, "logged_in": false, "why": e.0 }),
    };
    if let Err(e) = l.call(doc(cfg, "viewer"), json!({})) {
        return json!({ "ok": false, "installed": true, "logged_in": null,
                       "why": format!("Linear didn't answer: {}", e.0) });
    }
    let a = Agent { l: &l, cfg, name };
    match a.agent() {
        Ok(_) => json!({ "ok": true, "installed": true, "logged_in": true, "limits": null }),
        Err(e) => json!({ "ok": false, "installed": true, "logged_in": true, "why": e.0 }),
    }
}

/// One configured agent, and the client.
struct Agent<'a> {
    l: &'a Linear<'a>,
    cfg: &'a Json,
    name: &'a str,
}

impl Agent<'_> {
    fn call(&self, op: &str, vars: Json) -> Result<Json> {
        self.l.call(doc(self.cfg, op), vars)
    }

    /// How the work is handed over: `delegate`, `assign` or `mention`.
    fn how(&self) -> Result<&str> {
        match text(self.cfg, "how", "delegate") {
            h @ ("delegate" | "assign" | "mention") => Ok(h),
            other => Err(Error::new(format!(
                "[{}] how `{other}`: delegate, assign or mention",
                self.name
            ))),
        }
    }

    /// The agent's user: `agent` (its id), else `agent_name` (its display name).
    fn agent(&self) -> Result<Json> {
        let id = text(self.cfg, "agent", "");
        if !id.is_empty() {
            let d = self.call("agent", json!({ "id": id }))?;
            return d
                .get("user")
                .filter(|u| !u.is_null())
                .cloned()
                .ok_or_else(|| {
                    Error::new(format!(
                        "[{}] agent `{id}` is no user in this Linear workspace",
                        self.name
                    ))
                });
        }
        let by = text(self.cfg, "agent_name", "");
        if by.is_empty() {
            return Err(Error::new(format!(
                "[{}] names no agent: set agent (its user's id) or agent_name",
                self.name
            )));
        }
        let d = self.call("agent_by_name", json!({ "name": by }))?;
        let nodes = d
            .pointer("/users/nodes")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default();
        match nodes.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(Error::new(format!(
                "[{}] no user named `{by}` in this Linear workspace",
                self.name
            ))),
            _ => Err(Error::new(format!(
                "[{}] more than one user is named `{by}`: set agent to its id",
                self.name
            ))),
        }
    }

    fn issue(&self, key: &str) -> Result<Json> {
        if key.is_empty() {
            return Err(Error::new(format!(
                "{} works on an item's issue in Linear, and this item has none",
                self.name
            )));
        }
        let d = self.call("issue", json!({ "id": key }))?;
        d.get("issue")
            .filter(|i| !i.is_null())
            .cloned()
            .ok_or_else(|| Error::new(format!("{key}: no such issue in Linear")))
    }

    /// Posts a comment on an issue, a reply when `parent` is given: its id and time.
    fn comment(&self, issue_id: &str, parent: &str, body: &str) -> Result<(String, String)> {
        let mut input = json!({ "issueId": issue_id, "body": body });
        if !parent.is_empty()
            && let Some(o) = input.as_object_mut()
        {
            o.insert("parentId".into(), json!(parent));
        }
        let d = self.call("comment", json!({ "input": input }))?;
        let id = s(&d, "/commentCreate/comment/id").to_string();
        if id.is_empty() {
            return Err(Error::new("Linear made no comment"));
        }
        Ok((id, s(&d, "/commentCreate/comment/createdAt").to_string()))
    }

    /// Delegates or assigns the issue to `to` (or takes it back, with null); the issue's time after.
    fn hand_over(&self, issue_id: &str, to: Json) -> Result<String> {
        let field = match self.how()? {
            "assign" => "assigneeId",
            "delegate" => "delegateId",
            _ => return Ok(String::new()),
        };
        let d = self.call(
            "hand_over",
            json!({ "id": issue_id, "input": { field: to } }),
        )?;
        Ok(s(&d, "/issueUpdate/issue/updatedAt").to_string())
    }

    /// The issue's key a session works on: its `issue` value, the work item's, or the task's.
    fn issue_key(params: &Json) -> String {
        for path in ["/values/issue", "/work/issue", "/issue"] {
            let k = s(params, path);
            if !k.is_empty() {
                return k.to_string();
            }
        }
        String::new()
    }

    fn launch(&self, params: &Json) -> Result<Json> {
        let issue = self.issue(&Self::issue_key(params))?;
        let agent = self.agent()?;
        let mut values: Values = template::of_params(params);
        values.insert("agent_url".into(), s(&agent, "/url").to_string());
        values.insert("agent".into(), s(&agent, "/displayName").to_string());
        values.insert("issue".into(), s(&issue, "/identifier").to_string());
        let how = self.how()?;
        let mut body = template::render(text(self.cfg, "comment", "{prompt}"), &values).0;
        if how == "mention" {
            let who = template::render(text(self.cfg, "mention", "{agent_url}"), &values).0;
            body = format!("{who} {body}").trim().to_string();
        }
        let issue_id = s(&issue, "/id").to_string();
        let (mut comment_id, mut since) = (String::new(), String::new());
        if !body.is_empty() {
            (comment_id, since) = self.comment(&issue_id, "", &body)?;
        } else if how == "mention" {
            return Err(Error::new(format!(
                "[{}] how = \"mention\" needs a comment to mention it in",
                self.name
            )));
        }
        let updated = self.hand_over(&issue_id, json!(s(&agent, "/id")))?;
        if since.is_empty() {
            since = updated;
        }
        let url = s(&issue, "/url").to_string();
        Ok(json!({
            "handle": { "issue_id": issue_id, "issue": s(&issue, "/identifier"),
                        "agent_id": s(&agent, "/id"), "comment_id": comment_id, "since": since,
                        "after": "", "url": url },
            "url": url,
        }))
    }

    /// The newest session of the handle's agent on its issue since it was handed over, and the issue.
    fn session(&self, h: &Json) -> Result<(Option<Json>, Json)> {
        let d = self.call("sessions", json!({ "issue": s(h, "/issue_id") }))?;
        let since = s(h, "/since");
        let mut best: Option<Json> = None;
        for n in d
            .pointer("/agentSessions/nodes")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            if s(&n, "/issue/id") != s(h, "/issue_id")
                || s(&n, "/appUser/id") != s(h, "/agent_id")
                || s(&n, "/createdAt") < since
            {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|b| s(&n, "/createdAt") > s(b, "/createdAt"))
            {
                best = Some(n);
            }
        }
        Ok((best, d.get("issue").cloned().unwrap_or(Json::Null)))
    }

    fn status(&self, h: &Json) -> Result<Json> {
        let (session, issue) = self.session(h)?;
        let Some(sess) = session else {
            return Ok(
                json!({ "state": "running", "note": "Linear has no session of the agent's yet" }),
            );
        };
        let state = s(&sess, "/status");
        let after = s(h, "/after");
        let terminal = matches!(state, "complete" | "error" | "stale");
        // A session the runner prompted again that Linear hasn't moved since: not taken up yet.
        if terminal && !after.is_empty() && s(&sess, "/updatedAt") < after {
            return Ok(json!({ "state": "running" }));
        }
        let mut acts: Vec<Json> = sess
            .pointer("/activities/nodes")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default();
        acts.sort_by(|a, b| s(a, "/createdAt").cmp(s(b, "/createdAt")));
        let last = |kind: &str| {
            acts.iter()
                .rev()
                .find(|a| s(a, "/content/__typename") == kind)
                .map(|a| s(a, "/content/body").to_string())
        };
        Ok(match state {
            "pending" | "active" => json!({ "state": "running" }),
            "awaitingInput" => {
                json!({ "state": "waiting", "question": last("AgentActivityElicitationContent") })
            }
            "complete" => {
                json!({ "state": "done", "result": self.result(h, &issue, last("AgentActivityResponseContent")) })
            }
            "error" => json!({ "state": "failed",
                               "why": last("AgentActivityErrorContent").unwrap_or_else(|| "the agent's session ended in an error".into()) }),
            "stale" => {
                json!({ "state": "failed", "why": "Linear marked the agent's session stale" })
            }
            _ => json!({ "state": "unknown" }),
        })
    }

    /// What a finished session produced: the branch of a pull request attached to the issue since the
    /// hand-over (its `metadata.branch`), else the issue's own branch name unless `branch = "attached"`,
    /// and the agent's last response as text.
    fn result(&self, h: &Json, issue: &Json, response: Option<String>) -> Json {
        let since = s(h, "/since");
        let mut attached: Vec<Json> = issue
            .pointer("/attachments/nodes")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| s(a, "/createdAt") >= since)
            .filter(|a| {
                ["/metadata/branch", "/metadata/headBranch"]
                    .iter()
                    .any(|k| !s(a, k).is_empty())
            })
            .collect();
        attached.sort_by(|a, b| s(a, "/createdAt").cmp(s(b, "/createdAt")));
        let mut r = json!({ "text": response.unwrap_or_default() });
        let put = |r: &mut Json, k: &str, v: &str| {
            if let Some(o) = r.as_object_mut() {
                o.insert(k.into(), json!(v));
            }
        };
        if let Some(a) = attached.last() {
            let b = match s(a, "/metadata/branch") {
                "" => s(a, "/metadata/headBranch"),
                b => b,
            };
            put(&mut r, "branch", b);
            put(&mut r, "url", s(a, "/url"));
        } else if text(self.cfg, "branch", "issue") == "issue"
            && !s(issue, "/branchName").is_empty()
        {
            put(&mut r, "branch", s(issue, "/branchName"));
        }
        let remote = text(self.cfg, "remote", "");
        if !remote.is_empty() && r.get("branch").is_some() {
            put(&mut r, "remote", remote);
        }
        r
    }

    /// A reply in the session's thread (or under the hand-over's comment); a mention when there is
    /// neither and the agent is mentioned to work. Its time.
    fn reply(&self, h: &Json, body: &str) -> Result<String> {
        let (session, _) = self.session(h)?;
        let parent = session
            .as_ref()
            .map(|x| s(x, "/comment/id").to_string())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| s(h, "/comment_id").to_string());
        let (_, at) = self.comment(s(h, "/issue_id"), &parent, body)?;
        Ok(at)
    }

    fn prompt(&self, h: &Json, body: &str) -> Result<Json> {
        if body.trim().is_empty() {
            return Err(Error::new("nothing to say to the agent"));
        }
        self.reply(h, body)?;
        Ok(json!({ "prompted": true }))
    }

    /// Carries on: the runner's prompt as a reply, and the same handle, which now waits for Linear to
    /// move the session past the reply. With no handle, a fresh launch.
    fn resume(&self, params: &Json) -> Result<Json> {
        let h = params.get("handle").cloned().unwrap_or(Json::Null);
        if s(&h, "/issue_id").is_empty() {
            return self.launch(params);
        }
        let at = self.reply(&h, s(params, "/prompt"))?;
        let mut h = h;
        if let Some(o) = h.as_object_mut() {
            o.insert("after".into(), json!(at));
        }
        let url = s(&h, "/url").to_string();
        Ok(json!({ "handle": h, "url": url }))
    }

    /// Calls the work off: the delegation or assignment taken back, and `stop_comment` as a reply.
    fn stop(&self, h: &Json) -> Result<Json> {
        if s(h, "/issue_id").is_empty() {
            return Ok(json!({ "stopped": false }));
        }
        self.hand_over(s(h, "/issue_id"), Json::Null)?;
        let note = text(
            self.cfg,
            "stop_comment",
            "Stopped: this work was called off.",
        );
        if !note.is_empty() {
            self.reply(h, note)?;
        }
        Ok(json!({ "stopped": true }))
    }

    /// A document task: handed over with the prompt and the document as the comment, answered later.
    fn ask(&self, params: &Json) -> Result<Json> {
        if let Some(r) = params.get("resume").and_then(Json::as_str) {
            let h: Json = serde_json::from_str(r)
                .map_err(|e| Error::new(format!("{}: a handle that isn't one: {e}", self.name)))?;
            let st = self.status(&h)?;
            return match s(&st, "/state") {
                "done" => Ok(json!({ "text": s(&st, "/result/text") })),
                "failed" => Err(Error::new(format!(
                    "{} failed: {}",
                    self.name,
                    s(&st, "/why")
                ))),
                _ => Ok(json!({ "waiting": r })),
            };
        }
        let task = json!({
            "values": { "issue": s(params, "/issue"), "role": s(params, "/role") },
            "prompt": format!("{}\n\n{}", s(params, "/prompt"), s(params, "/input")).trim(),
        });
        let launched = self.launch(&task)?;
        Ok(json!({ "waiting": launched.get("handle").cloned().unwrap_or(Json::Null).to_string() }))
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::arithmetic_side_effects,
        reason = "tests"
    )]
    use super::*;
    use ratchet_http::{Fake, Request, Response};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// The core's end: the request, then nothing more; what the plugin wrote.
    struct Core {
        incoming: VecDeque<Json>,
        out: Vec<Json>,
    }

    impl Io for Core {
        fn send(&mut self, msg: &Json) -> Result<()> {
            self.out.push(msg.clone());
            Ok(())
        }
        fn recv(&mut self) -> Result<Option<Json>> {
            Ok(self.incoming.pop_front())
        }
    }

    /// Linear as the fake keeps it: the agent's sessions, the comments and the issue's delegate.
    #[derive(Default)]
    struct World {
        sessions: Vec<Json>,
        attachments: Vec<Json>,
        comments: Vec<Json>,
        delegate: Json,
        next: u64,
    }

    fn op_name(r: &Request) -> String {
        let q = r.json().unwrap();
        q["query"]
            .as_str()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .split('(')
            .next()
            .unwrap()
            .to_string()
    }

    fn fake(w: Arc<Mutex<World>>) -> (Fake, ratchet_http::Log) {
        Fake::new(Box::new(move |r: &Request| {
            let q = r.json().unwrap();
            let v = &q["variables"];
            let mut w = w.lock().unwrap();
            let data = match op_name(r).as_str() {
                "AgentViewer" => json!({ "viewer": { "id": "u-me" } }),
                "AgentUser" => {
                    if v["id"] == "app-1" {
                        json!({ "user": { "id": "app-1", "name": "helper", "displayName": "Helper",
                                          "url": "https://linear.example/profiles/helper" } })
                    } else {
                        json!({ "user": null })
                    }
                }
                "AgentIssue" => json!({ "issue": { "id": "uuid-ENG-9", "identifier": "ENG-9",
                                         "title": "Login crash", "url": "https://linear.example/ENG-9",
                                         "branchName": "eng-9-login-crash" } }),
                "AgentComment" => {
                    w.next += 1;
                    let c = json!({ "id": format!("c-{}", w.next),
                                    "createdAt": format!("2026-12-01T10:00:{:02}Z", w.next),
                                    "input": v["input"] });
                    w.comments.push(c.clone());
                    json!({ "commentCreate": { "success": true, "comment": c } })
                }
                "AgentHandOver" => {
                    w.delegate = v["input"].clone();
                    json!({ "issueUpdate": { "success": true,
                            "issue": { "id": "uuid-ENG-9", "updatedAt": "2026-12-01T10:00:00Z" } } })
                }
                "AgentSessions" => json!({
                    "issue": { "id": "uuid-ENG-9", "url": "https://linear.example/ENG-9",
                               "branchName": "eng-9-login-crash",
                               "attachments": { "nodes": w.attachments } },
                    "agentSessions": { "nodes": w.sessions } }),
                other => panic!("the fake Linear doesn't know {other}"),
            };
            Response {
                status: 200,
                body: json!({ "data": data }).to_string(),
            }
        }))
    }

    fn call(http: &Fake, cfg: &Json, method: &str, params: Json) -> Json {
        let mut io = Core {
            incoming: VecDeque::from([json!({
                "protocol": 1, "op": "agent", "method": method, "params": params, "config": cfg,
                "repo": "/repo",
            })]),
            out: Vec::new(),
        };
        let env: BTreeMap<String, String> = [(
            "LINEAR_API_KEY".to_string(),
            "placeholder-not-a-key".to_string(),
        )]
        .into();
        serve_with(&mut io, &env, http, "agent-linear");
        let last = io.out.pop().unwrap();
        if let Some(e) = last.get("error") {
            panic!("{method}: {e}");
        }
        last["done"].clone()
    }

    fn session(status: &str, created: &str, acts: Json) -> Json {
        json!({ "id": "s-1", "status": status, "createdAt": created, "updatedAt": "2026-12-01T10:05:00Z",
                "appUser": { "id": "app-1" }, "issue": { "id": "uuid-ENG-9" }, "comment": { "id": "c-thread" },
                "activities": { "nodes": acts } })
    }

    #[test]
    fn work_is_delegated_polled_prompted_and_stopped() {
        let w = Arc::new(Mutex::new(World::default()));
        let (http, log) = fake(w.clone());
        let cfg = json!({ "agent": "app-1" });
        assert_eq!(call(&http, &cfg, "check", json!({}))["ok"], true);
        assert_eq!(
            call(&http, &json!({ "agent": "nobody" }), "check", json!({}))["ok"],
            false
        );

        let launched = call(
            &http,
            &cfg,
            "launch",
            json!({ "values": { "issue": "ENG-9" }, "prompt": "Fix the login crash." }),
        );
        assert_eq!(launched["url"], "https://linear.example/ENG-9");
        let h = launched["handle"].clone();
        assert_eq!(h["agent_id"], "app-1");
        {
            let w = w.lock().unwrap();
            assert_eq!(w.comments[0]["input"]["body"], "Fix the login crash.");
            assert_eq!(w.delegate, json!({ "delegateId": "app-1" }));
        }
        let st = |w: &Arc<Mutex<World>>, sessions: Vec<Json>| {
            w.lock().unwrap().sessions = sessions;
            call(&http, &cfg, "status", json!({ "handle": h }))
        };
        // No session yet, then an older one of another hand-over: still running.
        assert_eq!(st(&w, vec![])["state"], "running");
        let old = session("complete", "2026-11-01T00:00:00Z", json!([]));
        assert_eq!(st(&w, vec![old.clone()])["state"], "running");
        let asked = session(
            "awaitingInput",
            "2026-12-01T10:01:00Z",
            json!([{ "createdAt": "2026-12-01T10:02:00Z",
                     "content": { "__typename": "AgentActivityElicitationContent", "body": "Which port?" } }]),
        );
        let s2 = st(&w, vec![old.clone(), asked]);
        assert_eq!(s2["state"], "waiting");
        assert_eq!(s2["question"], "Which port?");

        // The answer goes into the session's thread.
        call(
            &http,
            &cfg,
            "prompt",
            json!({ "handle": h, "text": "8080" }),
        );
        assert_eq!(
            w.lock().unwrap().comments.last().unwrap()["input"],
            json!({ "issueId": "uuid-ENG-9", "parentId": "c-thread", "body": "8080" })
        );

        // Done: a pull request attached since, and the last response.
        w.lock().unwrap().attachments = vec![json!({ "url": "https://forge.example/pr/7",
            "sourceType": "github", "createdAt": "2026-12-01T10:06:00Z",
            "metadata": { "branch": "helper/eng-9" } })];
        let done = session(
            "complete",
            "2026-12-01T10:01:00Z",
            json!([{ "createdAt": "2026-12-01T10:07:00Z",
                     "content": { "__typename": "AgentActivityResponseContent", "body": "Opened a PR." } }]),
        );
        let s3 = st(&w, vec![done]);
        assert_eq!(s3["state"], "done");
        assert_eq!(s3["result"]["branch"], "helper/eng-9");
        assert_eq!(s3["result"]["text"], "Opened a PR.");

        // Stopped: the delegation taken back, and a reply saying so.
        call(&http, &cfg, "stop", json!({ "handle": h }));
        assert_eq!(w.lock().unwrap().delegate, json!({ "delegateId": null }));
        assert!(
            ratchet_http::sent(&log)
                .iter()
                .all(|r| r.header("Authorization") == Some("placeholder-not-a-key"))
        );
    }

    #[test]
    fn a_text_role_is_answered_later_and_a_schema_that_moved_is_configured() {
        let w = Arc::new(Mutex::new(World::default()));
        let (http, _) = fake(w.clone());
        let cfg = json!({ "agent": "app-1", "how": "mention",
                          "graphql": { "issue": "query AgentIssue($id: String!) { issue(id: $id) { id identifier url branchName } }" } });
        let first = call(
            &http,
            &cfg,
            "ask",
            json!({ "role": "plan-reviewer", "issue": "ENG-9", "prompt": "Review this plan.",
                    "input": "# Plan\n\n1. Fix it.", "resume": null }),
        );
        let handle = first["waiting"].as_str().unwrap().to_string();
        {
            let w = w.lock().unwrap();
            let body = w.comments[0]["input"]["body"].as_str().unwrap();
            assert!(
                body.starts_with("https://linear.example/profiles/helper Review this plan."),
                "{body}"
            );
            assert!(body.contains("1. Fix it."));
            assert!(w.delegate.is_null(), "a mention hands nothing over");
        }
        let again = call(
            &http,
            &cfg,
            "ask",
            json!({ "role": "plan-reviewer", "issue": "ENG-9", "resume": handle }),
        );
        assert_eq!(again["waiting"], handle.as_str());
        w.lock().unwrap().sessions = vec![session(
            "complete",
            "2026-12-01T10:01:30Z",
            json!([{ "createdAt": "2026-12-01T10:03:00Z",
                     "content": { "__typename": "AgentActivityResponseContent", "body": "APPROVED" } }]),
        )];
        let answered = call(
            &http,
            &cfg,
            "ask",
            json!({ "role": "plan-reviewer", "issue": "ENG-9", "resume": handle }),
        );
        assert_eq!(answered["text"], "APPROVED");
        assert_eq!(capabilities(&json!({}))["kind"], "hosted");
    }
}
