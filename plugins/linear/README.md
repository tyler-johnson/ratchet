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
`Authorization` header: `issue`, `commentCreate`, `commentUpdate`, `issueUpdate` and `issueCreate`.
