# `ratchet-session`

Runs a claimed work item's agent unattended, from room on the machine to teardown
([plugins](../../docs/plugins.md) §12). Roles: `service`. Not normative. It knows no agent: every agent is a plugin
of the `agent` role ([plugins](../../docs/plugins.md) §8a), and a role names the agents that do it, or none.

It is the `[work.run]` command: `ratchet work run` claims an item and runs `ratchet session run`, which drives each
of the role's agents in turn and exits 0 (`done`), 76 (`held`, for a person) or 1 (`failed`).

| Command | Does |
| --- | --- |
| `session run [--role R] [--action A] [--item KEY] [name=value...]` | Drives the work item in `RATCHET_WORK_ITEM` (or the one given) through its role's agents |
| `session report started\|ready\|blocked\|answered\|deferred ... [--session ID]` | What a session tells its runner (below) |
| `session list [--json]` | Every session here: running, blocked, deferred, held (and why), orphaned |
| `session release <session> [--force]` | Lets a held session go: cleanup, worktree, and the item's claim given back |
| `session resume <session>` | Drives again a session whose runner went away, and ends its claim |
| `session doctor [--json]` | Each role's agents and whether each is ready, or that a person does it; the room in use |
| `holds [--json]`, `hold release <id> [--force]` | Every hold across work and sessions, and letting one go (below) |
| `session gate open\|close <name>`, `session gate list` | Local gates |
| `answer [<question> <text...>]` | The questions no person has answered; answers one |
| `answer --open <proposal> [--role R] [--wait]` | A session for the person a line waits on (below) |
| `answer --apply <proposal> [--sign] [--skip F1,F2]` | Shows the answers that session drafted; `--sign` signs them by your own key |

## Configuration

`[session]` in `ratchet.toml`, with a machine's own file merged over it, key by key: `RATCHET_SESSION_CONFIG`, else
`<git common dir>/ratchet/session.toml`, never committed. A team commits roles, prompts and gates; a machine says
which agents it runs and how much room it has.

```toml
[plugins]
work = ""
mux = ""
session = ""
agent-claude = ""            # any agent plugins this team uses; none is built in

[work.run]
implement = ["ratchet", "--push", "origin", "session", "run"]
review = ["ratchet", "--push", "origin", "session", "run"]
respond = ["ratchet", "--push", "origin", "session", "run"]

[session]
max_sessions = 2             # local sessions open at once on this machine
max_worktrees = 4            # worktrees, held ones included
max_hosted = 4               # hosted agents at work
grace = 120                  # seconds for `started` before the prompt is typed again
resend = 1                   # times it is typed again; then the session is stopped
max_restarts = 2             # starts with the agent's resume before the session is held
poll_ms = 1000               # how often the runner looks
status_poll = 15             # seconds between asking an agent's status
answer_poll = 30             # seconds between looking for an answer
gate_poll = 60               # seconds between looking at a gate
held_exit = 76               # the status for a hold; `[work] held_exit` must match (75 is waiting)
stop_wait = 30               # seconds a stopped session's `mux run` has to end; then its process group is killed
ask = "ledger"               # where questions go: "ledger", or a plugin answering ask.* ("linear")
cleanup = [["sh", "-c", "my-stack drop {session}"]]   # run in the worktree before it's removed
resources = ["agent"]        # ratchet-gate resources a session holds a slot of while it runs; a role's own replace these
# worktrees = "../wt"        # default <git common dir>/ratchet/session/worktrees
# backend = "tmux"           # passed to `mux run --backend`; unset, [mux]'s choice
# ratchet = ["ratchet"]      # how the runner calls ratchet for `mux run`, `send`, `show`, `close`

[session.stuck]              # no progress: the agent's status where it has one, else a still screen
after = 1800                 # seconds; 0 turns it off
nudges = 1                   # times the `nudge` prompt is typed
then = "hold"                # or "restart"

[session.self_check]         # the checks a delta touches, run before `ready` is taken
enabled = true
roles = ["author", "responder"]
max = 2                      # refusals before the session is held
timeout = 1800

[session.actions]            # work actions to roles; these are the defaults
implement = "author"
review = "reviewer"
respond = "responder"

[session.role.author]
agents = ["agent-claude"]    # in turn: a second is a second opinion; none, or no table: a person does it
worktree = "branch"          # "branch", "detached" or "none"; readers default to detached
branch = "ratchet/{machine}/{item}"
remote = "origin"
push_ref = "refs/heads/{branch}"
base = "{revision}"          # else the commons' branch on the remote, else HEAD
prompt_file = ".ratchet/prompts/author.md"   # or prompt = "...", else one that says how to report
settings = ".ratchet/agent-settings.json"    # rendered per session into its own directory, read-only
charter = ".ratchet/charter.md"              # likewise
env = { STACK_PREFIX = "agent" }
# memory = true              # the earlier rounds' file (responder: on)
# self_check = false         # this role's `ready` isn't checked
# result = "branch"          # a hosted agent's result: "branch", "text" or "none"
# ask = "linear"             # this role's questions go elsewhere

[session.role.reviewer]
agents = ["agent-claude", "another-agent"]

# Gates a deferred session waits on: `agent:<plugin>` (its limits), a ratchet-gate resource
# ([gate.<name>], `gate check`), or else one a person opens with `ratchet session gate open <name>`.

[session.prompts]            # what the runner types; each has a default
answer = "A person answered: {answer}"
gate = "The gate {gate} is open."
continue = "You were started again; carry on."
nudge = "Nothing has moved for a while."
self_check = "These fail at {head}: {failures}"
```

A role's name may have dots, as `reviewer.code`: `[session.role."reviewer.code"]`, or the nested table TOML makes of
`[session.role.reviewer.code]`. Roles named `reviewer`, `plan-reviewer`, `verifier`, `reviewer.<any>` and
`verifier.<any>` read a detached checkout by default; any other says `worktree = "detached"` to.

**A pipeline's step** ([`ratchet-pipeline`](../pipeline/README.md)) runs `session run --role <role>` with the values
`task` (what it is asked, put after the role's prompt unless the prompt places `{task}` itself), `input` and
`output` (files, also `RATCHET_INPUT` and `RATCHET_OUTPUT` in the session's environment; a hosted agent's text
result is written to `output`), and `result_file`, where the runner writes the kept result, the head a `ready`
reported included. The query `capacity` takes a `role` as well as an `action`, so a pipeline asks for each role it
starts.

Template values (`{name}`) in branch patterns, prompts, settings and charter files and cleanup commands: `item` (a
word: `implement-ENG-9`), `item_key`, `action`, `target`, `claim`, the queue item's `proposal`, `short`,
`revision`, `size`, `since`, `share`, `pass`, `issue`, `respond`, `evidence`; the session's `role`, `agent`, `session`,
`machine`, `repo`, `run_dir`; its worktree's `worktree`, `branch`, `base`, `remote`, `push_ref`, `push` (the command
that pushes it); `prompt`, `settings`, `charter`, `memory`; and in the runner's prompts `answer`, `gate`,
`failures`, `head`.

## A pass

1. **Room.** Under a lock, the runner counts sessions, worktrees and hosted agents, and takes a place or waits for
   the next. `ratchet work` asks the query `capacity` first, so an item there is no room or no agent for isn't
   claimed: `work next` says `waits: 1 of 1 sessions open`, or `no agent does the reviewer role here: a person
   does it`.
2. **The agent's check.** Not ready (not installed, not logged in): held. Limits spent: the session waits on the
   gate `agent:<name>`, which opens when its check is ready again.
3. **Worktree.** Readers get a detached checkout of the revision; authors a private branch, configured to push
   to its own remote ref only, so nothing collides with a person's checkout.
4. **What the session can't edit.** The role's settings and charter files, rendered with the session's values
   into `<git common dir>/ratchet/session/<id>/`, outside the worktree, mode 0400; so is `prompt.txt`, and
   `memory.md` where the role has memory.
5. **Launch.** The agent's `launch`: a local agent's argv runs as `ratchet mux run --label <session> --cwd
   <worktree> -- <argv>`, with `RATCHET_SESSION`, `RATCHET_SESSION_DIR` and the role's `env`; a hosted agent is
   handed the work and gives a handle and a URL.
5a. **Resources.** A slot of each of the role's `resources`, `ratchet-gate`'s (`gate acquire --pid <runner>`),
   waited for like room, given to the agent as `RATCHET_GATE_<NAME>_VALUE`, and released when the pass ends. The
   runner's own caps stay its own: a held session keeps its worktree after its runner exits, which a slot freed
   with its process can't count.
6. **Watch** (below), and **teardown**: the session closed; if the worktree has changes, or its branch commits the
   remote ref doesn't hold, the pass is held; else the cleanup commands run, the worktree and the pushed private
   branch go, and the session's directory too. What it did is kept in `results/<id>.json`.

## Reports

| `ratchet session report` | Carries | The runner |
| --- | --- | --- |
| `started` | | stops re-sending the prompt |
| `ready [summary]` | a line; refused unless HEAD is what the push ref holds, for a role that pushes | runs the self-check, then closes the session and tears it down |
| `blocked <question>` | at most 2,000 characters | posts it through the ask channel and waits; types the answer in, or starts the agent again with it |
| `answered [note]` | what it took from the answer | records it where the channel keeps such things |
| `deferred <gate> [why]` | a gate's name | stops the session; starts it again when the gate opens |

**Reports are local outcomes, not ledger events.** The ones who need a report are this machine's runner and the
person attached to the session. Every other machine already learns what matters elsewhere: who holds the item
from its `work.claim`, how it ended from `work.done` (`done`, `failed`, `held`), the work itself from the proposal
or review the session made, and a question, which a person anywhere must see, from the ask channel. Signing each
`started` and `ready` would put events on the ledger for good, contending on the agent's chain, that no other
machine reads. The one report that crosses machines is a question, and on the default channel it is a ledger
event, `session.question`, signed by the runner's key (on an agent's machine, the agent's share), answered by a
person's `session.answer`.

## Liveness

- **No `started`** within `grace`: the prompt is typed again (`mux send`), `resend` times; then the session is
  stopped, which counts as stopping.
- **Stopped without `ready`:** started again with the agent's `resume` and the `continue` prompt, up to
  `max_restarts`; then held. An agent without `resume` is launched again with the prompt and the `continue` text.
- **No progress** for `[session.stuck] after` seconds: by the agent's `status` (`waiting` or `idle`) where it has
  one, else by how long the screen has stayed the same (`mux show`). The `nudge` prompt `nudges` times, then
  `then`. Off with `after = 0`.

## Holds

A held session is recorded (`session list` says why), keeps its worktree and branch, and closes its item to every
machine: `ratchet work run` records `held`, which `work` treats as taken and never as a failure. A session is held
when its agent isn't ready, it stopped too often, it made no progress, its self-check failed too often, teardown
would lose work, a cleanup command failed, the runner couldn't make its worktree or files, or its role has no agent.
`session release` lets it go: it refuses while work would be lost unless `--force`, runs the cleanup commands,
removes the worktree, and gives the claim back (`work.done released`), so the item can be taken again.

**Every hold in one place.** `ratchet holds` lists what holds work for a person, from this machine's sessions and
from every machine's claims on the ledger (by `ratchet-work`'s own rules, its query `held`), each with its cause,
item, machine, since when, and what releases it; the query `holds` gives the same to `ratchet-ops`'s notifications
and to `status --machine`.

| Cause | Id | Released by |
| --- | --- | --- |
| `held` | the session's | `hold release <session> [--force]`, which is `session release` |
| `claim` | `claim:<id>` | `hold release` on the claim's own machine: a held claim with no session here, or another machine's |
| `failed` | `failed:<digest>` | `hold release`, which is a person's `ratchet now` ([`ratchet-ops`](../ops/README.md)) |
| `question` | `question:<id>` | `ratchet answer` |
| `gate` | the session's | `hold release`, which opens the gate |
| `budget` | the session's | its agent's limits resetting |
| `taken`, `pause` | `take:<id>`, `pause` | `ratchet give-back`, `ratchet resume` |

Releasing is retry-safe: a session's release records what it releases before it tears down, so one cut short
gives the claim back on the next try, and a hold already let go is said to be so, with nothing signed twice.

**A pause that stops.** Every `[session] pause_poll` seconds (30) the runner asks `ratchet-ops`'s query `paused`:
when a pause of this machine or the fleet says `stop`, the running session is stopped and waits on the gate
`ops:pause`, which opens once none does, and starts again with its agent's resume.

## Rounds

- **Memory.** A responder's session (or any role with `memory = true`) gets `memory.md`: the latest proposal of the line,
  every finding with its severity, whether it blocks and its obligation's state, the review rounds, the
  obligations and what is missing (`ratchet-review`'s query `findings` and the proposal's status), and what earlier sessions on the same work
  did on this machine: how each ended and why, what they asked and were told, which self-checks failed.
- **Self-check.** Before an author's or responder's `ready` is taken, the runner runs the frozen checks of the
  intent the proposal works under (`ratchet-flow`'s `checks`, what `intent check` runs) and each open blocking
  finding's reproduction (`ratchet-review`'s `repros`, what `finding repro` runs) in the worktree at the pushed
  HEAD. It signs nothing: CI's evidence is what counts. It refuses to run with the signing key in the
  environment, as those commands do. A failure refuses `ready`, and the session is told what failed, up to `max`
  times, then held.

## Hosted agents

Behind the same roles and config. `launch` hands the work over and gives a handle; the runner polls `status`
(`running`, `waiting`, `done` with a result, `failed`) and `usage`, and says the URL instead of an attach command.
A `waiting` agent that doesn't ask people itself (`asks: false`) has its question carried by the runner's channel,
and the answer given with its `prompt`. A `done` result is a branch the runner fetches as the role's branch, or
text it keeps, as the role's `result` says. Holds, the cap (`max_hosted`), release and `session report --session`
work the same. What doesn't apply: worktrees and their teardown, cleanup's worktree, typed prompts and the grace
for `started`, screen idle time and `[session.stuck]`, the self-check (no local worktree to run it in), and
`resume` after a runner went away unless the agent's status still answers.

## State

`<git common dir>/ratchet/session/`, the clone's own: `<id>/` per session (`record.json`, `reports.jsonl`, the
rendered files, `session.log`, `run.lock` while driven), `results/<id>.json`, `gates/`, `capacity.lock`,
`cleanup.log`, and `worktrees/`.

## Tests

`crates/cli/tests/session.rs` runs it as `[work.run]` does, through the binary, against `fake_agent.py` (an agent
plugin, local or hosted, whose sessions play a scenario) and `fake_mux.py`; no coding agent, multiplexer or API is
reached. The Linear channel runs in-process against `ratchet_http::Fake`.

## A session for the person

A role with `attended = true` is one a person works in: launched as any other, in a detached worktree by default,
with none of the runner's liveness (no prompt typed again, no nudges, no restarts, no stuck check), and done when
the person closes it. Its default prompt says so.

`ratchet answer --open <proposal>` opens one for the person a line waits on ([design](../../docs/ready.md) §6): the
role `[session.person] role` names (`person` by default), at the line's latest proposal. First it writes, read-only,
into `<git common dir>/ratchet/session/answers/<short>/`:

- `context.json`: the asks still open, each with its sites and a few numbered lines of code at each; the open
  blocking findings, likewise; the decisions and rules so far; the line's checks; what its ready still waits on;
  the outside signals since its last round; and what the queue says it waits on;
- `context.md`, the same for a person or a prompt to read.

The session's values add `context`, `context_md` and `output` (`answers.json` there, also `RATCHET_OUTPUT`), and its
item is `answer-<short>`. A second `--open` brings the open session forward. Without `--wait` the runner runs apart,
its output in `runner.log` there; the board's Answer button and `[ops.notify] open` use that.

```toml
[session.person]
role = "person"

[session.role.person]
attended = true
agents = ["agent-claude"]
# prompt_file = ".ratchet/prompts/person.md"
```

The session's agent holds no key. It writes what it settles with its person to `{output}`:

```json
{ "decisions": [{ "finding": "F3a9c", "decision": "wontfix", "reason": "...", "rule": "...", "applies_to": ["src/*"] }],
  "ready": { "note": "..." } }
```

`ratchet answer --apply <proposal>` shows each as the command it would run. With `--sign` it runs them, by the
person's own key: `ratchet finding decide ...` for each (so every refusal of `finding decide` holds, and
`person_answers` too), then `ratchet ready` when every answer was signed. Where the signer's `confirm` lists
`review.decision` or `review.ready`, each asks the person first. A file with a refused answer is kept to fix and apply
again; one fully applied is kept as `answers.applied-<ms>.json`.
