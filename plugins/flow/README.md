# `ratchet-flow`

The process layer of [building on](../../docs/building-on.md), kept small ([plugins](../../docs/plugins.md) §12).
Roles: `process`. Not normative.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `signal` | `source`, `external_id`, `digest`, a `summary` the source writes, optional `severity`, `tags`, `key`, and `observed`; `content` only if the source sets `store_content` | A seat whose `[source]` lists `signal` |
| `intent` | The issue, linked signals, a digest of the criteria, the agent's key, its names and events, and its share. Its signer must hold `refine` | Any member |
| `flow.link` | A signal and a target: an issue key or a proposal | Any member |

| Command | Does |
| --- | --- |
| `signal list [--all]` | Trusted signals and what they're linked to; `--all` shows the untrusted, marked |
| `signal show <id>`, `signal link <signal> <proposal or issue>` | One signal; a link |
| `intent ready <ISSUE> --agent <key> [--names P] [--events N] [--notes T]` | Signs a share for the agent's key with `propose` only on the names, ending after N events, and the intent naming it |
| `intent show <ISSUE>` | Its intents, and who refined them |
| Hook `after-land` | Asks the source of each signal linked to the landed proposal, or to its intent's issue, to report it addressed |

The share is what the kernel enforces: with no intent there is no grant, and the agent can't propose. That the
signer holds `refine`, and the schemas, are the client's checks.
