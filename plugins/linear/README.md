# `ratchet-linear`

Linear as context ([plugins](../../docs/plugins.md)). Roles: `service`. Not normative. Nothing read from Linear is
signed, and nothing in Linear changes a ruling.

```toml
[plugins]
linear = ""

[linear]
teams = ["ENG"]                 # keys to find in --from-text
landed_state = "Done"           # move a linked issue here when its proposal lands
signals = { open = true, team_id = "<team id>", tags = ["bug"], min_severity = "medium" }   # off by default
```

| | Does |
| --- | --- |
| `linear link <proposal> KEY...` or `--from-text T` | Drafts a `linear.link` event for each new key |
| `linear sync [--dry-run] [--no-move]` | One comment per issue and proposal, found again by `ratchet-proposal:<id>`; moves landed ones |
| Hooks `after-land`, `status-changed` | The same, for the one proposal |
| Hook `signal-added` | With `signals.open`, a matching signal gathers on the issue an earlier signal with its `key` went to, or opens one; either way a `flow.link` |
| Query `issue` | An issue's title, description and priority, for `ratchet intent ready` |
| Queries `ask.post`, `ask.poll`, `ask.answered` | An ask channel for unattended sessions (`[session] ask = "linear"`): a question is a comment on the item's issue mentioning its owner (the assignee, else the creator), the first reply in its thread from anyone but its poster is the answer, and the session's `answered` is a reply in that thread |

```toml
[linear.ask]
prefix = "**Question from an unattended session**"   # the question's first line
mention = "{assignee_url}"   # {assignee}, {assignee_url}, {creator}, {creator_url}, or any text
answered = "**Taken**:"      # how the session's reply starts; replies starting so are never the answer
```

It speaks GraphQL to `https://api.linear.app/graphql` (or `LINEAR_API_URL`) with `LINEAR_API_KEY` as the
`Authorization` header: `issue`, `commentCreate`, `commentUpdate`, `issueUpdate` and `issueCreate`. Its client and key
handling are also `ratchet-agent-linear`'s, which hands an issue to an agent in the workspace
([agent-linear](../agent-linear/README.md)).

## Intake: from a groomed issue to a draft a member freezes

`ratchet linear intake --once` makes one pass; without `--once` it passes every `interval` seconds, and `ratchet
serve` runs it as the work action `intake`. A pass finds candidates by the configured query, skips each issue an open
issue blocks (Linear's `blocks` relations), claims one on the ledger with `ratchet-work`'s `work.claim` (so two
machines never start one issue), starts it, renders it for the `drafter` role, and has `ratchet-flow` draft its
acceptance checks and plan and review the plan. Nothing is frozen: a member holding `refine` freezes a draft with
`ratchet intent accept <draft>` ([ratchet-flow](../flow/README.md#drafts-checks-an-agent-wrote-frozen-by-a-member)).

```toml
[plugins]
linear = ""
flow = ""
work = ""
review = ""                     # ratchet-work reads its queue

[linear.intake]
labels = ["agent-ready"]        # every one required; an example name, not a built-in
assignee = "me"                 # "me" (the key's user, the default), "unassigned", or "any" (needs labels, a team or a project)
state_types = ["unstarted"]     # Linear's state types to take from
team = "ENG"                    # a team key; optional
project = "Checkout"            # a project name; optional
limit = 50                      # candidates a pass reads
per_pass = 1                    # issues a pass starts
interval = 300                  # seconds between passes without --once
started_state = "In Progress"   # by default the team's first state of type started
assign = false                  # assign an unassigned issue to this member as it starts
picked_up = "Picked up by Ratchet for `{seat}` on {machine}."   # {issue}, {seat}, {machine}
post_draft = true               # post each draft as a comment, with draft_comment as its head ({issue}, {draft}, {approve})

[linear.intake.approve]         # optional: the owner approves a draft from Linear
comment = "/ratchet accept"     # their comment of exactly this and the draft's id, as "/ratchet accept 1a2b3c4d5e"
# reaction = "white_check_mark" # or this reaction of theirs on the draft's comment
names = "src/*"                 # what the agent's grant may change, as intent accept --names
events = 20

# For the daemon: one slot, and the command the slot runs for an issue it claimed.
[serve.work]
intake = 1
[work.run]
intake = ["ratchet", "linear", "intake", "--issue", "{issue}"]
```

| | Does |
| --- | --- |
| `linear intake --dry-run` | Lists the candidates, each blocked one with what blocks it |
| `linear intake --once` | One pass: mirrors approvals, then starts at most `per_pass` issues |
| `linear intake --issue KEY` | Starts that issue; under `ratchet work run` (`RATCHET_WORK_CLAIM` set) it uses that claim |
| Query `intake` | The issues a pass would offer, for `ratchet-work`'s `intake` action |
| Query `issue-text` | An issue rendered for an agent, and its description, for `ratchet intent draft` |

**Starting is idempotent.** Each step looks before it acts: an issue already of type `started` isn't moved, an issue
that has the "picked up" comment (found by its `ratchet-intake:<KEY>` marker) gets no second one, and a draft already
on the ledger is kept, its plan review going on from the last round recorded. A start that failed part way leaves
its claim `failed`, and its signer's next pass takes that issue first and finishes it, until `[work] max_failures`.

**Rendering.** The agent reads the title, the owner (the assignee, else the creator) with their forge login, state,
priority, labels, link, description, and every comment oldest first, without Ratchet's own. Only a digest of what it
read goes on the ledger.

**This member's local file**, `[linear] local_file` or `<config dir>/linear.toml`, is never committed:

```toml
key_command = ["my-secret-tool", "get", "linear"]   # a command that prints the API key; or
# keychain = { service = "linear-api", account = "me" }          # the macOS keychain (security find-generic-password)
agent = "ed25519:..."           # the agent key an approval from Linear grants
[users]                         # Linear user id or email -> forge login
"<linear user id>" = "forge-login"
```

The key comes from `LINEAR_API_KEY`, else `key_command`, else `keychain`, each looked for in the local file, then in
`[linear]` (a command or a keychain entry, never the key). `[linear]` with `api_key`, `key`, `token` or `secret` is
refused.

**Approving from Linear, and why it can be trusted.** A Linear comment isn't signed: anyone who can post as the owner
(the owner, a workspace admin, an integration holding their token) can write one. So a comment only ever *asks*; the
signature is the owner's own key on the owner's own machine, as `intent accept` would make it. A pass mirrors an
approval only when all of these hold: the issue is assigned to the user the machine's API key belongs to; the comment
(or reaction) is by that same user; it names the latest draft by its id, so an approval of an earlier version
freezes nothing; the draft is one this member's seat signed; and no intent for the issue exists yet. What it freezes
is that draft's checks exactly, by their digests, with the agent key from the member's local file; it can't edit a
check, and a seat without `refine` still can't freeze. The trust is what the member already gives their Linear
account: turning `approve` on says "my Linear user may ask my machine to sign this one thing". Off by default; the
explicit `intent accept` is the default.
