# `ratchet-work`

Takes work from the queue, claims it on the ledger, and runs it ([plugins](../../docs/plugins.md) §12). Roles:
`service`. Not normative.

The queue comes from `ratchet-review` (`review queue`): what each open piece of work waits on. A machine takes the
items it is set up for and allowed to:

| Action | Taken by |
| --- | --- |
| `implement` | Only the agent whose key the intent granted |
| `review` | Anyone whose voice isn't the work's author's |
| `respond` | Only the author's voice: the agent working under its grant, or the member |
| `evidence` | Anyone; in practice CI |
| `intake` | Anyone: an issue the plugin `[work] intake_from` (`linear`) offers by its `intake` query, so two machines never start one issue ([ratchet-linear](../linear/README.md#intake-from-a-groomed-issue-to-a-draft-a-member-freezes)) |
| `recheck`, `reply`, `mechanical` | Only the author's voice, as `respond`: from outside signals ([`ratchet-review`](../review/README.md)) |

To take one it signs a `work.claim`, publishes it, and reads the claims back. Every machine reads the same claims and
picks the same holder: a claim that saw another live claim of the item defers to it, and of claims that didn't see
each other the lowest id holds. A claim lives until its own signer's `work.done` names it (`done`, `failed`,
`released`, `held`, `waiting`) or its lease runs out by its claimed time, so a machine that went away frees its work.
A run longer than half its lease claims the item again, with a claim that saw the last, so a long session keeps it.
A finished item isn't taken again, and one that failed `[work] max_failures` times (2) waits for a person.

Two outcomes are neither done nor failed, and count toward no limit:

| The command exits | The claim ends | Then |
| --- | --- | --- |
| `[work] waiting_exit` (75, `EX_TEMPFAIL`) | `waiting`: its agent answers later | No other machine takes the item; this one takes it again after `[work] wait_retry` seconds (300), with the last line the command printed on its standard output as `RATCHET_RESUME`, kept in the clone's own plugin state |
| `[work] held_exit` (76) | `held`: on this machine for a person | Nobody takes it until this machine gives it back (`work release`, or `ratchet session release`), when a later `released` replaces it |

Before claiming, a machine asks `[work] capacity` (the plugin `session` by default; `""` asks none) the query
`capacity` with the item: one that answers `{ "free": false, "why": ... }` has no room or no agent for it, and the
item is left for another machine or a person (`work next` says `waits: ...`).

It asks `[work] admit` (the plugin `ops` by default; `""` asks none) the query `admit` with the items it may take
([`ratchet-ops`](../ops/README.md)): a pause of this machine or the fleet takes nothing (`work: paused: ...`); an
item skipped, taken by hand, or an author's round on a review-only line isn't taken; and a person's `ratchet now`
of an item lets it past the `wait_retry` wait and forgets failures before it, so one that failed `max_failures`
times is tried again. The query `held` answers, by these rules, the claims held for a person and the items that
failed too often, for `ratchet holds`; `queued(p)` gives every queue item's key to a plugin that acts on items.

| Command | Does |
| --- | --- |
| `work next [--actions a,b] [--json]` | The next item this machine may take |
| `work claim [--actions a,b]` | Claims it, and says whether this machine holds it; gives it back if not |
| `work run [--actions a,b]` | Claims the next item and runs `[work.run] <action>` for it, saying every minute that it still runs, then records the outcome |
| `work list [--json]` | Every claim: holds, deferred, lapsed, done, failed, released |
| `work release <claim>` | Gives back a claim of one's own |

Run it with `--push <remote>`, so a claim is published, with compare-and-swap, before the work starts:

```
ratchet sync && ratchet --push origin work run --actions review,respond
```

`ratchet serve` runs it in slots (`[serve.work]`, in [the trial's README](../../crates/cli/README.md)); a loop of it
from launchd, cron or a terminal works too.

```toml
[plugins]
review = ""
work = ""

[work]
actions = ["review", "respond", "implement"]   # this machine's, in order; RATCHET_WORK_ACTIONS overrides
lease = 3600                                   # seconds a claim lives without a work.done
settle = 0                                     # seconds before a claim is read back; ratchet serve sets 3 with no git remote
max_failures = 2

[work.run]
review = ["my-session-runner", "review", "{proposal}", "--size", "{size}", "--since", "{since}"]
respond = ["my-session-runner", "respond", "{proposal}", "--items", "{respond}"]
implement = ["my-session-runner", "implement", "{issue}"]
```

Fields: `{action}`, `{item}`, `{target}`, `{proposal}`, `{short}`, `{revision}`, `{size}`, `{since}`, `{share}`,
`{issue}`, `{respond}`, `{evidence}`, `{signals}` (the outside items) and `{cause}` (why the round happens: `push` for
a review, else the signals' causes, for `review done --cause`). Each must be made of letters, digits and `-_.:/,`, or the item isn't run.
The whole item is in `RATCHET_WORK_ITEM` as JSON, and the claim's id in `RATCHET_WORK_CLAIM`. The command runs in
the repository's root with the plugin's environment, from which the core removes every key, and `[work] env` (a table
of variables), and nothing else: never the environment of whatever process the plugin runs in, a test runner's or a
multiplexer server's. What it prints is said, line by line. The machine's name is `RATCHET_MACHINE`, `[work] machine`
or the host's.

**Before an agent's run** that makes proposals (`implement`, `respond`, `recheck`, `mechanical`), it reads the core's
`ledger` answer: where the commons' rule lets a change land with nobody's ruling and at most one standing obligation
stands in for a person, it says so first, naming that obligation. It refuses nothing, since the charter decided the
rule. Another obligation that runs a lint rule or a check stops the warning ([building
on](../../docs/building-on.md), "Don't automate a loop you don't trust").

The usual command is `ratchet session run` ([`plugins/session`](../session/README.md)), which drives the role's
agents and exits 0, 76 (held) or 1.

A claim counts only from a signer that may take its item, by the same rules, so an author can't claim its own review
done; and one dated more than five minutes past the reader's clock doesn't count.

Leases use each claim's own claimed time, which the kernel never reads: they coordinate effort and decide nothing.

A plugin that takes work outside the queue claims it the same way through the library (`claim_item`, `standing`,
`unfinished`, `end_claim`), as `ratchet linear intake` claims an issue by the key `intake <ISSUE>`.
