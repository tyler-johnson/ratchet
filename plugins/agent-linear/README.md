# `ratchet-agent-linear`

An agent in a Linear workspace as an agent plugin ([plugins](../../docs/plugins.md) §8a), hosted: the work is
handed to the agent on the item's issue through Linear's API, and the runner polls what Linear says of the agent's
session. Roles: `agent`. Not normative. Which agent is the team's to configure; none is assumed or preferred.

It is its own plugin rather than a role of `ratchet-linear`, and reuses that plugin's client and key handling:

- **Its own table.** An agent's settings (which agent, how work is handed over) are the agent's, apart from how a
  team mirrors proposals to Linear, and a team can use one without the other.
- **One name per agent.** A role names agents by plugin name, so two Linear agents on one role (a second opinion)
  are two installs, `["ratchet-agent-linear", "--name", "<name>"]`, each reading its own table. `ratchet-linear`,
  with hooks and queries of its own, is installed once.
- **Nothing else changes.** `ratchet-linear` keeps its `service` role, so it isn't asked as an agent wherever
  it is installed.

```toml
[plugins]
agent-linear = ""

[session.role.author]
agents = ["agent-linear"]
result = "branch"                 # its result: the branch it pushed, fetched as the role's branch; or "text"

[agent-linear]
agent = "<the agent's user id>"   # or agent_name = "<its display name>"
how = "delegate"                  # "delegate" (the issue's delegate), "assign" (its assignee) or "mention"
comment = "{prompt}"              # the comment the work starts with; "" posts none (delegate and assign only)
mention = "{agent_url}"           # how "mention" names it: {agent_url}, {agent}, or text
branch = "issue"                  # with no pull request attached, the issue's own branch name; "attached" for none
remote = ""                       # where its branch is fetched from; unset, the role's remote
asks = true                       # it asks people in Linear itself; false: the runner carries its question
stop_comment = "Stopped: this work was called off."
# [agent-linear.graphql]          # replaces a document below, for a schema that moved
# sessions = "query AgentSessions($issue: String!) { ... }"
```

The key is `ratchet-linear`'s: `LINEAR_API_KEY`, else `key_command` or `keychain` in the member's local file or
this table, never the key itself. It must be able to read the agent's sessions on the issue.

| Method | Does |
| --- | --- |
| `describe` | `hosted`; `resume`, `status`, `prompt`, `stop`; `asks` as configured; no `usage` (Linear reports none) |
| `check` | A key, Linear answering it (`viewer`), and the configured agent a user of the workspace |
| `launch` | The prompt as a comment on the item's issue (`issue`), then the issue delegated or assigned to the agent, or the comment mentioning it. The handle: the issue, the agent, the comment and its time. The URL: the issue's |
| `status` | The newest session of that agent on that issue since the hand-over: `pending`, `active` are `running`; `awaitingInput` `waiting` with its last elicitation; `complete` `done`, with the branch of a pull request attached since (its `metadata.branch`), else the issue's `branchName`, and its last response as `text`; `error`, `stale` `failed`. None yet: `running` |
| `prompt`, `resume` | A reply in the session's thread (else under the hand-over's comment); a resume then waits for Linear to move the session past it |
| `stop` | The delegation or assignment taken back, and `stop_comment` as a reply |
| `ask` | A text role's task, handed over the same way with the document in the comment: `{ waiting }`, then the last response once the session completes |

**What is assumed of Linear's API**, read from its public GraphQL schema as known when this was written and tested
only against a fake: `Issue.delegate` set by `issueUpdate(input: { delegateId })`; `Query.agentSessions` with each
session's `status` (`pending`, `active`, `awaitingInput`, `complete`, `error`, `stale`), `appUser`, `issue`,
`comment` (its thread) and `activities`, whose `content` is a union of `AgentActivityElicitationContent`,
`AgentActivityResponseContent` and `AgentActivityErrorContent` with a `body`; `users(filter: { displayName: {
eqIgnoreCase } })`; `commentCreate` answering the comment's `createdAt`; an attachment's `metadata.branch` (or
`headBranch`) for a pull request. Each document is in `DOCS` (`src/lib.rs`) and can be replaced from the table.

Tests (`src/lib.rs`) run it in-process against `ratchet_http::Fake`; `tests/describe.rs` its handshake.
