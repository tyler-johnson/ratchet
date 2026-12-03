# `ratchet-ops`

A person's controls over this machine and the fleet, and the operations a person runs on a line of work
([plugins](../../docs/plugins.md) §11). Roles: `service`. Not normative.

| Command | Does |
| --- | --- |
| `pause [reason] [--stop]`, `resume` | This machine: its daemon starts no work run and `ratchet work` claims nothing; running sessions go on, or with `--stop` stop until resumed |
| `pause --fleet [reason] [--stop]`, `resume --fleet [<pause>]` | Every machine, by a signed `ops.pause`, from a seat allowed to |
| `take <item\|proposal> [--lease DUR] [--actions a,b]` | A person does a line's work by hand: no machine takes those actions on it until the lease ends (4h; `90m`, `2d`) or it is given back. Each push renews it |
| `give-back <item\|proposal>` | Ends the take, with a watermark for each source that signaled the line, so signals before it don't count again |
| `review-only <proposal> [--off]` | By the line's author: reviewers take it, and no agent round runs for the author |
| `skip <item\|proposal> [--undo]` | Nobody takes the item (a proposal: each of its line's items in the queue); a new item is new work |
| `now <item\|proposal>` | Past its waits now: the quiet window before a round (`ratchet-github`), the wait to ask a waiting agent again, and failures counted before it, so an item that failed too often is tried again |
| `recheck <proposal>` | A `recheck` round for the author's voice: a sweep of every open item, not just the delta |
| `notify [--once] [--dry-run] [--json]`, `notify test` | One pass of notifications; a test notification |
| `ops status [--json]` | The pause, what is taken by hand, review-only lines, skipped items |

Every command is idempotent: run again, it signs nothing new, or nothing that changes what machines do. Each
event counts only from a seat's own grant: a share, as an agent's, can't pause the fleet, take work, or skip
it. An item is named by its key, as `ratchet work next --json` and `ratchet holds` show it (`review <p>
<digest>`, or `review:<p>:<digest>`), a proposal by its id or a prefix of one. A board calls the same
commands through the core.

| Query | Answers |
| --- | --- |
| `paused` | `{ paused, stop, why, local, fleet }`: for the daemon, `ratchet-session` and `status` |
| `admit` | For `{ items: [{ key, action, target }] }`: whether each may be taken now, why not, and when a person last said `now` of it; what `ratchet-work` asks before it claims (`[work] admit`) |
| `ops` | Everything above, for a board |
| `now` | `{ item }`: signs a `now`, for `ratchet hold release` of an item that failed too often |
| `notices` | What waits on a person now |

## The fleet's pause: a signed event, not a file on the default branch

A fleet-wide kill switch could be a file committed to the default branch: reviewed like code, visible in the
tree. But it would land through the process it stops, waiting on an approval or on someone able to push past
it; every machine would have to fetch that branch to see it, which peers syncing over their daemons with no
git remote never do; and it would say only that someone could push, not who decided. An `ops.pause` reaches
every peer within moments with nothing to land, names the seat that decided, is checked against that seat's
capability by every reader, and stays on the record. Its cost: the kernel admits any key's unknown kinds, so
who may pause is each reader's check against its own `ratchet.toml` (gaps 38 and 39 of the trial's README).

```toml
[ops]
pause_by = "refine"       # the capability a seat holds to pause or resume the fleet (not CI's); "" for pause_seats alone
pause_seats = []          # seats that may, beside those
take_lease = "4h"         # a take's lease when --lease isn't given
person_lines = "all"      # a member's own line, not adopted: "all" (agents do every round), "review", or "none"
# machine = "build-box"   # this machine's name, else RATCHET_MACHINE, else the host's

[ops.notify]
backend = "none"          # "mux", "command" or "none"
# command = ["notify-send", "{title}", "{text}"]   # {title}, {text}, {event}, {key}
# mux = "tmux"            # else the one ratchet runs inside: HERDR_ENV, REX_*, TMUX
# tty = "/dev/tty"        # Rex: where its OSC 777 is written (RATCHET_NOTIFY_TTY wins)
# tmux_socket = "name"    # tmux -L
events = ["hold", "question", "round", "approve", "no-reviewer", "pause", "budget", "blocked", "answer", "ready"]
# open = ["answer", "ready"]   # also open `ratchet answer --open <proposal>` when one is first sent; or "round"
# ratchet = ["ratchet"]        # how it runs that
questions = "mine"        # a question this seat's agents asked; "all" for every one
no_reviewer_after = 30    # minutes
every = 60                # seconds between passes in `ratchet serve`
```

A machine's own pause is `<git common dir>/ratchet/pause.json`, never synced.

## Running sessions

A pause goes on past what is running: a session, once claimed, keeps its claim and its agent. With `--stop`,
`ratchet-session` stops each running session at its next look (`[session] pause_poll`, 30 seconds) and waits on
the gate `ops:pause`, which opens once no pause says stop; then it starts the session again with its agent's
resume, as after any deferral.

## Notifications

A pass gathers what waits on a person now, each notice keyed by its cause, sends the ones not sent yet, and
forgets the keys whose cause cleared, so a cause that comes back is sent again. What was sent is this clone's
plugin state.

| Event | When |
| --- | --- |
| `hold` | A session or a claim is held for a person (`ratchet holds`) |
| `question` | A session's question waits: one this seat's agents asked, or any with `questions = "all"` |
| `round` | Someone else's line waits on a person: an answer to a finding, an inspection |
| `approve` | Someone else's line is reviewed, its evidence in, and only an approval is missing |
| `no-reviewer` | This seat's proposal waited `no_reviewer_after` minutes for a review nobody took |
| `pause` | This machine or the fleet is paused |
| `budget` | An agent's limits are spent, and its sessions wait |
| `blocked` | An item failed too often, and no machine takes it until `ratchet now` |
| `answer` | This seat's line waits on it to answer a question only it may (`ratchet-review`'s `person_answers`) |
| `ready` | This seat's line waits on its ready (`ratchet-review`'s `[review] ready`) |

| Backend | Sends |
| --- | --- |
| `mux`, Herdr | `herdr notification show <title> --body <text>` |
| `mux`, Rex | OSC 777 (`ESC ] 777 ; notify ; <title> ; <text> BEL`) written to `tty` |
| `mux`, tmux | `tmux [-L <socket>] display-message "<title>: <text>"` |
| `command` | The argv, filled in; it can wrap the OS's own notifier |
| `none` | Nothing |

Binaries are `RATCHET_MUX_TMUX`, `RATCHET_MUX_HERDR` and `RATCHET_MUX_REX`, as for `ratchet mux`, else
`[ops.notify] tmux|herdr|rex`, else on the `PATH`. Text is one line, without control characters, at most 300
characters.

## On the board

Its query `ui` answers one panel, `ops.controls`: whether this machine or the fleet is paused, with a button to
pause or resume this machine, and each line taken by hand, with `Give back`. Where this plugin is installed the
core's lines of work offer `Recheck`, `Take`, `Skip` and `Now` on each card, and `ratchet-session`'s holds offer
`Release` (`ratchet hold release`) on held claims, failed items and gates.

## Tests

`crates/cli/tests/ops.rs`, with stand-ins for the notifier, tmux, Herdr and Rex's terminal; `tests/describe.rs`
covers the handshake.
