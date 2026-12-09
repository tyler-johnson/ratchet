# Plugins

Status: draft 1. Not normative. The kernel needs none of this, and others may build it differently
([building on](building-on.md)). This is the protocol the trial's `ratchet` command line speaks with the programs
that know about everything else: git, GitHub, Linear, a team's own systems.

## 1. What a plugin is

A plugin is an executable that speaks JSON, one message a line, over stdin and stdout. Its stderr is its own. The
core (`ratchet`) starts it for one request, and it ends when it has answered. It can be written in any language;
`plugins/sdk` has the framing for Python and TypeScript, and `client::plugin` for Rust.

A plugin has one or more **roles**:

| Role | Knows | Example |
| --- | --- | --- |
| `domain` | What a commons' versions are: a revision's manifest, and how a landing is applied | `ratchet-git` |
| `service` | An outside system it mirrors decisions to | `ratchet-github`, `ratchet-linear` |
| `source` | Outside data it brings in as signals | `examples/feedback-source` |
| `process` | Kinds of the process layer, as signals and intents | `ratchet-flow` |
| `agent` | How an agent does a role's work: run here in a session, or handed to one hosted elsewhere (section 8a) | `ratchet-agent-claude` |

The core knows keys, the constitution, the ledger's store and this protocol. It knows no outside system. The one
thing close to one is storage: the default store keeps events in a git repository's objects, as a shared folder
would, behind a trait.

## 2. The conversation

The core writes one request line. Every request has `protocol` (1), `op`, `config` (the plugin's section of
`ratchet.toml`, as JSON), `repo` (the repository's root) and `commons`.

| `op` | Asks for | Other fields |
| --- | --- | --- |
| `describe` | What the plugin is (section 3). First in every run that uses a plugin | |
| `command` | `ratchet <plugin> <command> ...`, or a command the plugin declared | `command`, `args` |
| `hook` | A hook (section 7) | `hook`, `data` |
| `domain` | A domain method (section 8) | `method`, `params`, `settings` (the commons' table), `remote` |
| `agent` | An agent method (section 8a), for the plugin that asked the core's `agent` | `method`, `params` |
| `query` | An answer for another plugin, through the core | `method`, `params` |
| `intake` | A pushed payload, for a source | `payload` |
| `signal-resolved` | That a signal's proposal landed, for its source | `signal`, `proposal` |

The plugin may then write any number of these, and must end with `done` or `error`:

| Line | Means |
| --- | --- |
| `{"say": text}` | A line for the user |
| `{"ask": method, "id": n, "params": {...}}` | A call into the core (section 6). The core answers on stdin with `{"id": n, "result": ...}` or `{"id": n, "error": text}` |
| `{"done": result}` | The answer. A result may hold `"drafts": [...]`, which the core checks and signs (section 5), and a command's `"exit_status": n` (0 to 255), which `ratchet` exits with once hooks have run, as `ratchet mux run` passes on its command's |
| `{"error": text}` | A failure, shown to the user |

- **Versions.** A plugin whose `describe` names another protocol version is refused with both versions named. A
  plugin that gets a request of a version it doesn't speak answers `error`.
- **Time.** A plugin that says nothing for `RATCHET_PLUGIN_TIMEOUT` seconds (300 by default) is stopped, and the
  command fails, naming it.
- **Missing plugins.** A command that needs a plugin the core can't find fails, saying how to install it. A hook
  plugin that is missing or fails is reported and passed over: it never blocks a core command.

## 3. `describe`

```json
{ "protocol": 1, "name": "linear", "version": "0.1.0", "roles": ["service"],
  "commands": [{ "name": "sync", "about": "..." }],
  "hooks": ["after-land", "status-changed", "signal-added"],
  "config": "linear",
  "kinds": [{ "name": "linear.link", "schema": { ... }, "trust": "member", "requires": null, "about": "..." }],
  "emits": ["linear.link", "flow.link"],
  "queries": ["issue"] }
```

`name` must be the name the plugin is installed under. `commands` become `ratchet <name>`, and a plugin may declare
commands that aren't its own name: `ratchet-flow` declares `signal` and `intent`. `config` names the section of
`ratchet.toml` it is given. `kinds` are the event kinds it **defines**, each with a JSON schema; `emits` the kinds it
**drafts**, its own or others'. `queries` are what it answers for other plugins; `ui` is the board's (section 13a).

**Schemas** use a small subset of JSON Schema, which the core checks: `type`, `properties`, `required`,
`additionalProperties` (false only), `enum`, `minLength`, `maxLength`, `minimum`, `maximum`, `items`, `maxItems`,
`description`, and `x-ratchet-opt-in` (section 10). A schema using anything else is refused at `describe`, so a
plugin can't believe a check holds that the core doesn't make.

## 4. Kinds and their names

The kernel admits events of any kind it doesn't know, keeps them, orders them, and gives them no effect
([formats](formats.md) §3). That is how everything is built on it. Two plugins that meant different things by one
kind name would corrupt each other's readers, so names have owners:

| A kind named | May be defined by |
| --- | --- |
| `<plugin>` or `<plugin>.<name>` | The plugin of that name: `linear.link` by `ratchet-linear` |
| `signal`, `problem`, `intent`, `criterion`, `target`, `finding`, `round` | A plugin with the `process` role: the process layer of [building on](building-on.md) |
| `x-<org>.<name>` | A team's own plugin, for private kinds: `x-acme.feedback` |
| `ratchet.<name>` | The core only: `ratchet.revision` records a proposal's revision in its domain, `ratchet.name` names an obligation an event added |
| A kernel kind (`proposal`, `evidence`, `share`, ...) | Nobody |

The core refuses a plugin that defines a kind outside these, and a draft of a kind two installed plugins define.
Plugin names are unique on a `PATH` and in `[plugins]`, so namespaces don't collide; an organization prefix keeps
private kinds apart from every published plugin's.

## 5. Drafts: plugins never hold member keys

A plugin never signs. To make an event it returns a draft, in `done` or by the `sign` ask:

```json
{ "kind": "signal", "body": { ... }, "refs": ["<event id>"], "dedupe": ["source", "external_id"] }
```

`refs` are events the new one must reach; the core puts them in its `seen`. `dedupe` names body fields: if the signer
already made an event of that kind with the same values, the draft is skipped, and the answer says so. A body may name
an earlier draft of the same call as `"$draft:N"`, which the core replaces with its id once signed. Three drafts name
kinds the kernel knows, and the core builds their bodies: `evidence` (`obligation`, `result`, `proposal`, `note`,
`reason`, `reads` for a signer holding `narrow/<kind>`, and `extra`, an object of at most 8 KiB kept in the detail, as
a live check's attempts and artifact links), `share` (`key`, `caps`, `max_events`, and `obligations`, each with an
`obligation`, a `name` and an `about`, which every proposal made under the share carries from admission, kernel
version 3, each defined on the one commons the share's `caps` name, P356) and `obligation` (`proposal`, `name`, `about`, and `obligation`: `names`, `kinds`, `by`, `apart`,
`at_least`, `question`, `keep_question`, as an `[obligation.*]` table has them). An `obligation` draft needs `oblige`
over its whole region; the core skips one whose definition an `obligation` event still binding the proposal already
added (closing or full, as the kernel reads it: one a revocation dropped binds nothing, so a new one signs, P366), and
signs a `ratchet.name` event beside it so `status` and `evidence --obligation <name>` can call it by its name, as it
does beside a share for each obligation it names. A `ratchet.name` body is `obligation`, `name`, `about` and `for`, the
share or `obligation` event it names the definition for. A name counts only for that event, from its signer, and of
one event's names the first (P364). The events, in order: each share on the proposal's grant path whose list holds
the definition, nearest the seat first, where that list binds (under version 3 or later where the states shown were
made, at its landing for one carried out, else at the head, and touching the proposal's change: P359, P365); then
every `obligation` event that added it and still binds, in admission order (P366). The first with a name gives it. A
fourth, `ruling` (`action`, `proposal`, `reason`), is only `approve` or `veto`, only from a plugin that declares
`ruling/approve` or `ruling/veto` in `emits`, never with a source's key, and only where the signer holds
`rule/<action>`: `ratchet-github` mirrors a member's own GitHub approval with it, and a signer that confirms rulings
asks the person first.

Before it signs, the core checks, in order, and refuses at the first that fails, signing nothing of the call. It
checks a share at plan time and again at signing, in the same order (P368):

1. The plugin declares that it emits the kind, and some installed plugin defines it.
2. The body meets the kind's schema, opt-in fields included (section 10).
3. The signer holds the capability action the kind `requires`, as `refine` for an intent.
4. A source signs only the kinds its `[source]` table lists, and nothing the kernel knows.
5. For a share, the signer's grant may share, as the kernel reads it: its may-share flag is set, it has no
   `max-events` ending, and it is fewer than 16 shares from its seat, or a share it made would cover nothing (formats
   §4, P415); then, for one listing obligations, kernel version 3 or more is in force,
   under which they bind, that version is one this build implements (P360), and its `caps` name one commons, on which
   its obligations are defined, never several or every one (P356): a capability with no commons names every one, beside
   others too (formats §4, P368), and one with no `caps` at all names no commons and is refused for that, here, before
   the next check could refuse it for naming no capability (P407); and each obligation it lists reads as formats §8's,
   which no draft field can make standing (P402); then it names some capability; then, where its key holds another live
   share with events left under the signer's seat (P411, P439), that share carries no check this one wouldn't; another
   seat's such shares are noted, as this share supersedes none of them (P453). What a share carries is every list on
   its grant's path, from the seat down, as the kernel reads it, so this one would carry its signer's path's checks and
   its own list (P409). One key may hold several shares, and a proposal carries the checks on its own share's path and
   no other share's; this one names every live share of the key under its signer's seat, and the newest it held that
   were cut (P419, P426, P439), so it is after each one its signer holds, and the key's newest live share under that
   seat unless another is made beside it, by a signer holding neither (P418); a share under another seat supersedes
   none of it by naming it (P439), so a second share for an
   agent's key that dropped the first's checks would let the agent's work shed them. The refusal says what works:
   a key of its own for this work; letting that share run out first, or revoking it with `ratchet unshare` (P420); or
   carrying its checks too, listing the same definitions, as making its intent ready again does. One that carries every check the older shares
   do is signed, and the core says which stay live beside it, and, for each of the key's newest shares, live or not, that has run
   out or was cut carrying checks this one won't, that the key's work goes under this one from now on and carries none of them (P413,
   P421). Last, when the share is signed, after the plan shows each draft, it is refused where the key's newest live shares
   are alone more than the 64 events an event may name, as it would be beside some of them, and the refusal names what
   a member revokes first, a plan whose revoking frees the key, a newest share with the older ones only it names
   (P442); cut ones never count, and are named only as room allows (P419, P428, P429). Past 64, the share names the
   key's newest, then its newest cut ones under the signer's seat, then other seats' newest cut ones, a seat at a
   time, round robin, while fewer than 32 entries are kept, then the frontier, then the rest of other seats' newest
   cut ones, and its older shares only in the room left (P443, P452, P455, P458).
   Nothing of the call is written.

Then it shows each draft (`signing <kind> for <plugin> as <seat>: <body>`) and signs it with the user's key, or a
source's own (section 9), and publishes it like any other event. **CI passes its key to the core (`--key-env`), never
to a plugin**: the core removes that variable, `RATCHET_KEY` and every source's key variable from a plugin's
environment.

A plugin runs as the user. It could read a key file the user can read; the protocol keeps keys out of its way, but
it is no sandbox. Install plugins you would run yourself.

## 6. What a plugin may ask

| Ask | Answers |
| --- | --- |
| `ledger` | The ledger's id, commons and their settings, seats, sources, obligations and their commands, the remote, `kernel`, the version in force at the head, and `shares_bind`, whether a share's list binds there (P367) |
| `status` | A proposal's summary, by `proposal` (id) or `revision` (the domain finds it): the kernel's decision, obligations, rulings, the share it works under and `shares_bind`, whether that share's list binds it where its states were made (P365, P367), what is missing |
| `proposals` | Every proposal's summary on a commons; `all` includes landed ones |
| `events` | Events of a `kind`, with bodies as JSON, each marked `trusted` (section 9) and with its signer's `seat`, `grant`, and whether that grant is a `share`; `trusted: true` returns only those |
| `domain` | A method of the commons' domain plugin, forwarded |
| `query` | Another plugin's `query`, forwarded; null if it isn't installed |
| `sign` | Section 5, now: one result per draft, `{ id, skipped }` |
| `kv-get`, `kv-set` | A plugin's own small state in this clone, never synced: a source's cursor |
| `resolve-signal` | Asks a signal's source to report it addressed (section 9) |
| `may` | Whether the signer holds `action` on `commons` over every name, or over the `names` given: so a hook drafts only what its signer can sign |
| `agent` | An agent plugin's method (section 8a), forwarded to the `plugin` named if it declares the `agent` role |

Plugins read state only this way, or by `ratchet status --json`; never by reading the store.

## 7. Hooks

| Hook | When | `data` |
| --- | --- | --- |
| `before-propose` | Only to a commons' domain, as a domain method | `revision`, `head`, `title` |
| `after-land` | After `land` | `commons`, `proposal` (summary), `block`, `revision` (the landed one), `proposed` (the proposal's), `onto` (whether onto a moved head) |
| `status-changed` | A proposal's state moved: new, closed, open, landed | `proposal`, `from`, `to` |
| `signal-added` | A new trusted signal | `event` |
| `after-sync` | After `sync` | `remote`, `before`, `after`, `pushed`, `sent`, `received` |

After every command that changed the store, the core fires them in that order: `after-land`, then `status-changed`
for each proposal that moved, then `signal-added` for each new trusted signal, then `after-sync`. Each goes to the
plugins in `[plugins]` that declared it, in name order. Drafts a hook returns are signed with the user's key; they
fire no hooks of their own, so hooks can't loop.

## 8. Domains

A commons names its domain: `[commons.main] domain = "git"`. The core asks it:

| Method | Answers |
| --- | --- |
| `head` | The commons' current revision |
| `manifest` | A revision's canonical name and its manifest: `[[name in hex, digest in hex], ...]` |
| `before-propose` | The revision to propose, what it found around it (`context`, `issues`), or a refusal, as "rebase first" |
| `checkout`, `release` | A directory holding a revision, for `evidence run`, and its removal |
| `prepare-landing` | What the store must move with the landing's block, atomically: for git, the branch. Given `onto` and `names`, for a head that moved since the proposal's base, it first makes the landed revision, the head with exactly the change, which the core checks by root |
| `apply-landing` | The landing's local effect: for git, the fast-forward |
| `blob`, `file` | A file's id or text at a revision, for guards such as `ratchet-github`'s |

The core keeps a proposal's revision in a `ratchet.revision` event and believes it only when the domain gives that
revision the proposed manifest's root.

## 8a. Agents

An agent is something that does a role's work: a coding agent run in a session on this machine, or one hosted
elsewhere (a tracker's or a workspace's own agents). Every agent is a plugin with the `agent` role, and none is
built in or preferred: the core and the session runner (`ratchet-session`) know no agent by name. A team names
which agents do which roles (`[session.role.<role>] agents`), one, several (each in turn, a second opinion), or
none, and then a person does it. Roles include `author`, `reviewer`, `responder`, `drafter` and `plan-reviewer`.

The runner asks an agent through the core: `{"ask": "agent", "params": {"plugin": <name>, "method": <m>, "params":
{...}}}`, which the core sends to that plugin, if it declares the role, as `{"op": "agent", "method": <m>,
"params": {...}}`. The plugin gets its own section of `ratchet.toml` as `config`, as for any request.

| Method | Given | Answers |
| --- | --- | --- |
| `describe` | | `kind` (`local` or `hosted`), and each of `resume`, `status`, `usage`, `prompt`, `asks`, `stop` true when it does that |
| `check` | | `ok`, `installed`, `logged_in` (true, false or null), `why`, and `limits` it can report: `{ "exhausted": bool, "resets": text, ... }`. A spent limit defers work on the gate `agent:<name>` rather than failing it |
| `launch` | the session (below) | local: `{ "argv": [...], "env": {...} }`, run inside a `ratchet mux` session in the worktree; hosted: `{ "handle": any, "url": text }` |
| `resume` | the session, its `handle`, and `prompt`: what to carry on with | as `launch`: the agent's continue command, or a hosted agent's new handle |
| `status` | the session and its `handle` | `state`: `running`, `waiting` (on a person, with `question` if it has one), `idle`, `done` (with `result`: `{ "branch", "remote", "ref" }` or `{ "text" }`), `failed` (with `why`), or `unknown` |
| `usage` | the session and its `handle` | `input_tokens`, `output_tokens`, `cost` (text), as far as it records them |
| `prompt` | the `handle` and `text` | hosted only: gives a running agent a line, as an answer |
| `stop` | the `handle` | hosted only: calls the work off |
| `ask` | `role`, `issue`, `prompt`, `input`, and `resume` (a handle, or null) | a document task, for roles that answer with text (a drafter's checks, a plan review): `{ "text" }`, or `{ "waiting": handle }` to be asked again with it |

A session's parameters: `session` (its id), `role`, `item`, `work` (the work item), `values` (every template value),
`worktree` and `cwd`, `branch`, `prompt` and `prompt_file`, `settings` and `charter` (files the runner rendered for
this session, read-only, outside the worktree; null when the role names none), `memory` (the earlier rounds' file,
or null), `env` (what the session's environment adds: `RATCHET_SESSION`, `RATCHET_SESSION_DIR`, the role's `env`),
`run_dir`, and `handle`.

**Local and hosted.** A local agent's session is a multiplexer session with a worktree: the runner types prompts
into it, reads its screen for idle time, and tears both down. A hosted agent's is a handle: the runner polls its
`status` and `usage`, says its URL where a local one says how to attach, and has no worktree or session to tear
down; its liveness is its own report, and its result is a branch the runner fetches, or text. Holds, the caps on
room, `ratchet session report` (with `--session`, from a relay or a person) and release are the same for both.

**Writing an agent plugin.** Start from `ratchet plugins new <name> --lang python|typescript|rust` and:

1. Describe it with roles `["agent"]` and a `config` section; it defines and emits no kinds.
2. Answer `op == "agent"`: `describe` with your kind and what you do, `check` honestly (a `false` keeps work off a
   machine where you can't run; `null` is unknown), `launch` and, if you can, `resume`.
3. Local: give an argv, never a shell line, that runs your agent interactively in the session's `cwd`, with the
   `settings` and `charter` files and the `prompt` as your agent takes them; read nothing else of the runner's.
   The session tells the runner how it goes with `ratchet session report` (the prompt and charter say how).
4. Hosted: hand the work over and give a handle the runner keeps; answer `status` from your system, and `prompt`
   and `stop` if it has them; give the result as a branch you pushed, or text.
5. Report `usage` if your agent records it. Leave out what you can't do and say so in `describe`: the runner falls
   back (the screen's idle time for `status`, a fresh `launch` for `resume`).

`plugins/agent-claude` is one implementation, `crates/cli/tests/fake_agent.py` (local or hosted) another, for tests.
Others: `plugins/agent-codex` (local, with its rate limits and a team's budget under them), `plugins/agent-command`
(any command-line agent, local or hosted, configured by templates: how a team runs an agent nobody wrote a plugin
for) and `plugins/agent-linear` (hosted: an agent in a Linear workspace, handed the issue). None is a default.

**Two agents on one role.** A role's `agents` run in turn, each a pass of its own with its own worktree, and each
pass's answer is kept (`results/<id>.json`, or for a text role its own `flow.review`), so a second opinion is one
more name: `agents = ["agent-codex", "second-opinion"]`. Each name is a plugin, and the same plugin may be installed
under several names, each reading its own section: `second-opinion = ["ratchet-agent-command", "--name",
"second-opinion"]`. The agent plugins here all take `--name`.

**An agent with no plugin yet**, such as a workspace tool's own agent (a Notion agent, say, for a team with no Notion
plugin), plugs in either as a hosted `agent-command` whose commands call that tool's API (`launch` prints a handle,
`status` its state), or as a plugin of its own modeled on `agent-linear`: hand over, poll, prompt, stop.

## 9. Sources

A source brings outside data in as signals, and signs with its own narrow key, never a member's.

```toml
[[seat]]
name = "src/feedback"
key = "ed25519:..."
root = false                 # no voice in any count
caps = ["emit/signal *"]

[source.feedback]
seat = "src/feedback"
key_env = "RATCHET_SOURCE_FEEDBACK_KEY"   # or key_file, outside the repository
kinds = ["signal"]
```

| | Enforced by |
| --- | --- |
| A signal was signed by the source seat's key | The kernel: its signature and chain |
| The source may emit only the kinds it lists | The client. The kernel admits unknown kinds from any key, at no level |
| A reader trusts a `source` kind only from a seat whose `[source]` lists it | The client: each `events` answer marks `trusted`. `signal list` and `ratchet-linear` read only trusted signals |
| A signal's body meets the schema | The client, before signing |

**Pull.** `ratchet <source> pull` asks the system for what's new since a cursor (`kv-get`, `kv-set`) and drafts one
signal per item, deduped by `source` and `external_id`, so pulling twice makes no duplicates even where a scheduled job
starts with no cursor. Run it from a scheduled workflow with the source's key in an environment limited to the default
branch.

**Push.** `ratchet intake serve --source <name> --listen <addr> --secret-env <VAR>` is a tiny HTTP receiver. It
accepts `POST /intake` (or `/intake/<name>`) whose `X-Ratchet-Signature: sha256=<hex>` header is the HMAC-SHA256 of the
body under the shared secret, hands the payload to the source plugin as `intake`, and signs its drafts with the
source's key. It answers 202, or 401 for a bad signature. It is optional, speaks plain HTTP, and is meant to run in the
team's own infrastructure, behind its TLS.

**Closing the loop.** When a proposal lands, `ratchet-flow` asks the core to `resolve-signal` each signal linked to
it or to its intent's issue; the core sends `signal-resolved` to the plugin of the source whose seat signed it.

## 10. Privacy

The ledger is git, synced to every clone, and effectively permanent. [Building on](building-on.md): "Keep names and
conversation out of the ledger." So by default a signal holds:

| Field | Is |
| --- | --- |
| `source`, `external_id` | Where it came from, and the source's opaque id for it |
| `digest` | `sha256:<hex>` of the content, which stays in the source system |
| `summary` | At most 140 characters the plugin writes: "crash feedback, app 2.3", never a customer's words |
| `severity`, `tags`, `key` | Optional: how bad, what about, and a key repeated signals share |
| `observed` | When the source saw it |
| `about`, `replay`, `sensitivity` | Optional: what it is about, whether the scenario can be replayed (`exact` can become a check, `none` only informs), and how sensitive the content it digests is |

Customer text and anything that identifies a person stay in the source system. Where a report can't be read
without that content, a feedback bundle or a recording, it is diagnosed where it is kept, and only typed fields cross:
`examples/triage-source` runs the team's own triage command there and builds each signal from values on closed
lists, writing the summary itself. A member then frames signals as a `problem` (`ratchet problem open`): a verdict,
where it lies, how it replays, and a reference to a minimized reproduction, never the original. A field marked
`"x-ratchet-opt-in": "store_content"` in the schema (the signal's `content`) is refused unless the source's table sets
`store_content = true`: a plugin can store more only when the team opts in, in its constitution file, where review sees
it.

## 11. Running plugins

- `[plugins]` in `ratchet.toml` names the plugins a repository uses: `git = ""` finds `ratchet-git` on the `PATH`, a
  string is a path, a list a command (`feedback = ["python", "plugins/ratchet_feedback.py"]`). Hooks go to these.
- `ratchet <name> ...` runs a plugin even when it isn't listed, if `ratchet-<name>` is on the `PATH`.
- `ratchet plugins` lists what this repository can run, each with its protocol version, roles, commands and hooks, or
  why it can't be used.
- `ratchet plugins new <name> --lang python|typescript|rust [--role source]` writes a working plugin to start from.
- `ratchet mux run --label <label> -- <command...>` (`ratchet-mux`) runs a command in a tmux session, a Rex session
  or a Herdr workspace and exits with its status, so a `[work.run]` command can be an agent's session a person
  watches and types into ([its README](../plugins/mux/README.md)).
- `ratchet session run` (`ratchet-session`) is the `[work.run]` command that drives a role's agents unattended:
  room on the machine, worktrees per role, settings the session can't edit, re-prompts and restarts, questions
  to a person and back, gates, holds and teardown ([its README](../plugins/session/README.md)). Agents are
  plugins (section 8a).
- `ratchet gate run <names> -- <command...>` (`ratchet-gate`) takes a slot of per-machine resources before a
  command runs, and `ratchet lease up <name>` brings a heavier one up once and shares it; both exit 75 when a
  resource won't open in time, which a runner reads as deferral. `ratchet live check` (`ratchet-live`) runs the
  frozen criteria marked `live:<tool>` under them and signs each one's evidence ([its README](../plugins/live/README.md)).
- `ratchet pause`, `holds`, `notify`, `take`, `give-back`, `skip`, `now`, `recheck` and `review-only`
  (`ratchet-ops`, with `holds` from `ratchet-session` and `adopt` from `ratchet-flow`) are a person's controls:
  a machine's or the fleet's pause, every hold in one place, notifications, and operations on a line of work. A
  plugin that claims work asks `ratchet-ops`'s query `admit` first ([its README](../plugins/ops/README.md)).
- `ratchet board` opens the board `ratchet serve` serves with `[serve.board]`, assembled from the core's panels and
  every plugin's that answers `ui` (section 13a); `ratchet board data` prints what it shows.
- `ratchet serve` fires hooks on events that arrive from other machines as `sync` does on what it fetches, so a
  plugin's hook runs within moments of a teammate's event, not at the next sync. A hook can't tell which carried it,
  nor over which transport: TCP (on a tailnet or a VPN) or iroh (QUIC dialed by node id, with tickets passed by
  hand and no relay or discovery unless configured), both under the same encrypted channel and membership check
  ([the daemon](../crates/cli/README.md#the-daemon-ratchet-serve)).

## 12. The team's flow, as a worked example

Signal, then a Linear issue, then a person's refinement of value and taste, then an agent's work, then review, then a
landing. Each step names who signs.

1. **A signal comes in.** A scheduled job runs `ratchet --key-env RATCHET_CI_KEY --push origin feedback pull`. The
   feedback plugin drafts signals; the core signs them with the source's key. For each new trusted signal,
   `signal-added` reaches `ratchet-linear`, which, with `[linear] signals = { open = true, team_id = "..." }`, finds the
   issue earlier signals with the same `key` went to, or opens one, and drafts a `flow.link`, signed with the CI key.
   Repeated feedback gathers on one issue. Off by default.
   Reports that carry personal data come in through a triage source instead, and a member frames the signals as one
   problem linked to the issue: `ratchet problem open <key> --signals a,b --verdict confirmed --issue ENG-9`.
2. **A person refines it.** In Linear: the description, the acceptance criteria, the priority: value and taste. Linear
   is context; nothing there is signed.
3. **The intent is marked ready, its checks frozen, and the agent granted the work.** A member whose seat holds
   `refine main` runs `ratchet intent ready ENG-9 --agent <agent's public key> --names "src/*" --events 20
   --checks checks.md`. `ratchet-flow` asks Linear,
   through the core, for the issue, and drafts two events: a **share** for the agent's key holding only
   `propose main src/*` and ending after 20 events, and an **intent** naming the issue, the linked signals, a digest of
   the criteria and the share. The member's key signs both. The kernel enforces the gate: with no refined intent there
   is no share, and an agent's key that holds no grant can't propose anything. Endings by attested time wait for O11;
   until then a grant ends after its events.

   With `--checks`, each check in the file (a Markdown list item that starts with its id, as
   `- **C1** (unit test) ...`, optionally ending `` run: `<command>` ``) becomes a **criterion**, signed by the same
   member and named in the intent: its method (test, analysis, inspection or demonstration, from the tag), a digest of
   its text and its first 140 characters, the command if it names one, and the obligation it becomes, read once from
   `[flow.methods]`. The agent can add nothing to them and drop nothing: the examinee doesn't write the exam.

   Or an agent drafts them and a member freezes them. `ratchet linear intake` finds groomed issues by a configured
   query, claims one (`work.claim`), starts it in Linear, and has the `drafter` role draft its checks and plan and
   the `plan-reviewer` role review them, which may add and tighten checks but never drop or edit one. Each version is
   a `flow.draft` and each answer a `flow.review`, signed by the member's machine and binding nothing. `ratchet
   intent accept <draft>` is the freeze above, by a member holding `refine`, with any check they drop named in the
   intent ([ratchet-flow](../plugins/flow/README.md#drafts-checks-an-agent-wrote-frozen-by-a-member)).
4. **The agent works.** It runs `ratchet propose` with its own key. The core finds the share: the key's newest live
   share, the one no other live share of the key under the same seat names, never by the time a share claims, and never
   an older one (P410, P411, P439). Where the agent's machine names the seat its key speaks for (`ratchet key seat
   <seat>`, or `RATCHET_SEAT`; readying a share for a key held in the member's config sets it to the member's seat, and
   `ratchet key new --seat` sets it for a new key, each on the ledger the command runs in, P446), only that seat's
   shares are read, another seat's is never signed under, and where the machine names the key's seat, the first command
   in a clone that sees such a share notes it once (P449). Of several newest, made beside one another, it refuses, in
   P425's order: where every one has run out; where one that has run out carries a check
   none with events left does; where none with events left carries every check the others with events left carry;
   where those with events left are under several seats, whatever they carry and whichever names which, so no share
   takes a key from the seat that made another, its refusal naming the seat setting first (P437, P439); and where
   several carry the same checks and differ in their capabilities, as a set, their `max-events` or block endings,
   whether they may share, the seat whose voice they are, or the intent their makers recorded for them, a closed
   list. Otherwise it takes the one with events left carrying every check the others carry, the lowest id only among
   shares the same in every respect (P418, P425, P444). Where that share has run out, or another live share of the key
   with events left carries a check it doesn't, it refuses to sign, since a proposal carries the checks on its own
   share's path and no other share's (P409); the refusal names the share in the way and what a member can do, first
   revoking it with `ratchet unshare`, which always frees the key, and a member's sync says the key is stuck until one
   does (P412, P414, P420, P444). Where the newest has run out and the key's newest shares are under several seats,
   the refusal names the seat setting first, and a new share only once it is set, as only then does one free the
   key; keeping a tip names the share the client then signs under, and a plan past 16 ids names every one (P451).
   It refuses a change outside its names before signing, and links the proposal to its revision. The share lists each
   criterion's obligation (kernel version 3 or later), so the proposal, and every revision the agent proposes, carries
   them from admission, with nobody signing anything after it exists.
   An intent made ready before checks went into shares has a share listing none: `ratchet intent show` lists its
   checks marked not on the share and says why, a member's sync says when an agent's proposal is bound to none of them,
   and CI runs each an `obligation` event put on the proposal (P357).
   Making it ready again leaves the old share live: the client signs only under the newest, and a member's sync says
   when a proposal is bound to none of the checks of another share of its key that it might have been meant for: a
   live one newer than its own, beside it or with events left, or each newest before its own, run out or cut, whose
   intent's work now goes under it, naming only those nothing bound, as an `obligation` event may (P399, P414, P421,
   P434), each under its own share's seat; another seat's share with events left is said as another seat's where
   the key is split by seat, and only where its path carries a check the proposal's share's lacks, or its intent
   one its share doesn't list, that nothing bound (`key_unbound`; P452, P464), and each seat's newest before its
   own, run out or cut, read per seat, is said as its own seat's is (P455, P462). A share for another intent of the
   key is refused while a live
   share of the key with events left carries a check the new one wouldn't: one key works one intent at a time, and
   where two members made it ready for two at once, before either synced, a member revokes one with `ratchet
   unshare`, which frees it (P420), and where more did, all but one, as the refusal names the ones to keep (P435); one
   after the key's newest share has run out or was cut is signed, saying what the
   key's work no longer carries (P413, P421). CI
   and `intent check` run only the checks among the proposal's judged obligations, those that bind it: a listed check
   binds nothing where the version isn't 3 or later where it was judged (as after a charter block moved it down), or
   where the change touches none of its names, and `intent show` and a member's sync say which and why (P367). By
   default a test is CI's `ci` evidence and an inspection a member's
   `inspection` evidence apart from the author: `ratchet intent check` (CI) runs each check that names its command in
   a checkout and signs the result (on GitHub, each is a job of the unprivileged workflow, and the guarded one signs
   its conclusion: section 14), and a member records what they saw with `ratchet evidence record --obligation C2
   --result pass`. Its summary names the share and the member whose voice it is, and the GitHub and Linear comments
   say "intent ENG-9, refined by dev/a".
5. **Review.** A reviewer, a member or an agent under a member's `review grant` holding only `oblige`, records what
   it found with `ratchet finding add`: a confirmed high or critical finding, or one marked blocking, adds an
   obligation that only a member other than the author (`answer` evidence), CI running its reproduction (`repro`
   evidence) or a marked waiver gets past. `ratchet review done` records the round. When the agent revises, the new
   proposal is bound again to each blocking finding still open, and `ratchet review queue` sizes the next round by
   the delta since the last one. On GitHub, `ratchet github surface` renders it for the human reviewers, from
   `ratchet-review`'s `findings` query: a brief, inline comments on blocking findings, threads resolved as findings
   are met, labels and reviewer requests ([its README](../plugins/github/README.md#the-review-surface)); none of it
   clears anything. Members approve with their own keys. The kernel counts a share as the voice of the seat that made it
   ([counting](counting.md), [foundations](foundations.md) §3: "A seat is one voice, however many keys share it"), so
   the agent's proposal is the granting member's voice, and `count(approve, dev/*, 1, author)` sets that member apart:
   their approval doesn't count, another member's does. This is the kernel's rule, not a client check: the trial's
   end-to-end test shows the kernel keeping the decision closed on the grantor's approval alone. What the kernel can't
   see is a person behind the work who isn't the grantor, as a member who asked for the change while another member
   granted the agent: their approval counts. "On behalf of" in that sense is still missing.
6. **Land, and close the loop.** `ratchet land` reports the block and fast-forwards the branch. `after-land` reaches
   `ratchet-linear`, which comments and moves the issue to `landed_state`, and `ratchet-flow`, which asks each linked
   signal's source to report it addressed (`signal-resolved`).

**Running it.** `ratchet review queue` reads the record and says what each open piece of work waits on: an agent to
implement an intent, a review (sized by the delta since the last round), the author to respond, CI's evidence, a
person to decide, a landing. `ratchet-work` turns that into a daemon: a machine claims an item on the ledger
(`work.claim`), runs the team's command for it, and records the outcome (`work.done`). Claims are events like any
other, so every machine agrees who holds what with no server: a claim that saw another defers to it, and of claims
that didn't see each other the lowest id holds. An agent implements only the intent that granted its key, nobody
reviews their own voice's work, and only the author's voice responds. With `ratchet mux run` as the command, each
run is a session in the multiplexer the machine's person uses, which they can attach to and type into, and its
outcome is still the command's exit status; a person closing the session is a failure that says so.

## 13. Write a source plugin

The example in `examples/feedback-source/ratchet_feedback.py` is about 100 lines. Start from `ratchet plugins new
feedback --lang python --role source`, then:

1. **Describe it.** Roles `source`, a command `pull`, the config section it reads, and `emits: ["signal"]`. It defines
   no kind of its own: `signal` is `ratchet-flow`'s.
2. **Pull.** Read the cursor (`p.ask("kv-get", {"key": "cursor"})`), fetch what's new from your system, and map each
   item to a draft: `draft("signal", {...}, dedupe=["source", "external_id"])`. Write the summary yourself, from
   fields you know aren't personal. Digest the content; don't carry it.
3. **Sign.** `p.sign(drafts)`. The core checks each against `signal`'s schema and your source's `kinds`, signs with your
   source's key, and answers which were new. Save the cursor.
4. **Push, if your system pushes.** Answer `op == "intake"` with `{"drafts": [...]}` for the payload.
5. **Close the loop.** Answer `op == "signal-resolved"` by telling your system, with the signal's `external_id`.
6. **Configure it.** A seat for the source in the constitution, `[source.<name>]` with its key's variable and kinds,
   `[plugins] <name> = ["python", "<path>"]`, and your section, as `[feedback] api = "..."`.

## 13a. Writing a board panel

`ratchet serve` with `[serve.board]` serves a board on `127.0.0.1` ([the daemon](../crates/cli/README.md#the-board)),
and every process of the team lives in some plugin, so the board is assembled from them. A plugin adds to it by
declaring the query `ui` in `describe` and answering it with **panels**: data, never markup or script. The core
asks every plugin in `[plugins]` that declares it, adds its own panels (lines of work, machines and peers, recent
history, usage), checks each against the schema below, and orders and hides them as `[serve.board]` says. The page
renders what it is given, as text; a plugin can't put anything on it that runs.

The request is `{"op": "query", "method": "ui", "params": {"viewer": <seat or null>, "people": [<seat>...]}}`:
whose board it is, and the seats that are people (`[serve.board] people`, by default every seat that may approve and
isn't a source's). The answer is `{"panels": [...]}`.

**The core is read-only while it composes.** A plugin answering `ui`, and anything it asks in turn, can't have
anything signed (a `sign` ask or drafts in its answer are refused), can't start an agent or resolve a signal, and
can ask the domain only `head`, `manifest`, `blob` and `file`. Reading the board, which needs no token, changes
nothing on the ledger. A plugin should read only, and keep what it asks outside systems for cheap: the board is
composed at most every `refresh` seconds, and on the daemon's board a plugin that says nothing for `[serve.board]
timeout` seconds (20) is passed over, with a note.

### A panel

| Field | Is |
| --- | --- |
| `id` | Lowercase letters, digits, `_ - .`, at most 40; the board calls it `<plugin>.<id>` (the core's are `ratchet.<id>`) |
| `type` | `board` (cards in columns), `table`, `list`, `details`, `timeline`, `links` or `actions` |
| `title`, `about` | A name (80 characters) and a line about it (300) |
| `order` | Where it goes, 0 to 1000 (50): the core's lines of work are 10, history 40 |
| `columns` | `board` and `table`: `[{ "id", "title" }]`, at most 16 |
| `items` | `board`, `table`, `list`, `timeline`: rows, below; at most 200 |
| `fields` | Key-value details, `[{ "label", "value" }]`, for any type (a `details` panel is only these) |
| `links` | `[{ "label", "url" }]` |
| `actions` | The actions its rows may offer, declared once (below), at most 16 |
| `buttons` | References to its actions not on any row: an `actions` panel is these |
| `empty` | What to say when it has no rows |

**An item** has a `title` (140 characters; required, but for a table's rows), and any of:

| Field | Is |
| --- | --- |
| `column` | `board`: the column's `id` it is in |
| `cells` | `table`: a value for each column's `id` |
| `time` | `timeline`: milliseconds since the epoch |
| `detail` | A paragraph, 600 characters |
| `tone` | `agent` (blue: waits on agents or CI), `person` (amber: waits on a person), `ok`, `fail`, `neutral` |
| `waits` | `[{ "on": "agents" or "person", "who": [<seat>...], "text" }]`: each thing it waits on, and on whom |
| `badges` | `[{ "text", "tone" }]`, at most 8 |
| `fields`, `links` | As a panel's |
| `people` | The seats it concerns. The board's filter (everyone, mine, one person) keeps a row that names the person, or names nobody |
| `actions` | `[{ "action": <id>, "values": {...}, "label" }]`: which of the panel's actions this row offers, with the values it binds |

A value (a cell, a field's) is text or a number, or `{ "text", "url", "tone" }`. A `url` is `http://` or `https://`
with no space; anything else is dropped. Text is cut to its length and loses control characters. A row that doesn't
fit (a card in no column, a timeline entry with no time) is left out and counted in the board's notes; a panel that
doesn't fit (an unknown type, a bad id, an action that breaks a rule below) is refused whole, and the notes say why.

### Actions

An action names a Ratchet command, typed as the person would type it:

```json
{ "id": "release", "label": "Give back", "command": ["work", "release", "{claim}"],
  "args": { "claim": { "type": "id", "maxLength": 66 } },
  "confirm": "Give this claim back?", "tone": "person" }
```

- **The command** is a list of words: each a literal, or exactly one `{arg}` that the argument fills as one word, so
  no value can become two words or join a literal. Its first word is a plugin's command or a core command that rules
  or records (`approve`, `veto`, `waive`, `set-aside`, `evidence`, `status`, `land`, `check-landed`, `observe`,
  `checkpoint`, `sync`); never `key`, `init`, `propose`, `log`, `prove`, `check-proof`, `plugins`, `intake`,
  `serve`, `signer`, `board` or `help`. No word is `--`, which would hand a command line on, or an option that picks
  a key or a place (`-C`, `--key`, `--key-env`, `--signer`, `--push`): the board gives those, as the daemon's own.
- **Arguments**, each used in the command: `type` is `id` (letters, digits and `_ . : / # @ + = -`, no `..`, at most
  `maxLength`, 200 at most), `text` (at most `maxLength`, 2,000 at most, no control character but a newline),
  `enum` (one of `values`) or `integer` (from `minimum` to `maximum`). No value may start with `-`, so none is read
  as an option. `"input": true` makes it one a person types when they run the action; the others a row binds.
- **A row offers it** with `{"action": "release", "values": {"claim": "<id>"}}`, binding every argument that isn't
  an input. The board runs an action only as some row (or button) of the panel, as composed now, offers it: the
  bound values exactly that row's, the typed ones fitting their shapes. Then the core runs `ratchet <command>` with
  the board's person's identity, the daemon's, and every rule and refusal of the core holds, as if typed: an
  approval by the author doesn't count, a release by anyone but the claim's signer is refused. Each run is logged
  in `<git dir>/ratchet/serve/board.log`.
- `confirm` is asked before it runs; `tone` colors its button.

### Writing one

Start from `ratchet plugins new <name> --lang ...`, then:

1. Add `"ui"` to `queries` in `describe`.
2. Answer `op == "query"` with `method == "ui"`: read what you know (`p.ask("events", ...)`, `proposals`, your
   system), and return `{"panels": [...]}`. Name the people each row concerns, and say what a row waits on and
   whom, with `waits` and `tone`, so the board colors it as it does the core's.
3. Offer only commands you have, or the core's, each with the narrowest shapes that fit.
4. See it with `ratchet board data` (or `--json`, `--who <seat>`): every panel, and a note for each one refused.

```json
{ "panels": [{
  "id": "deploys", "type": "table", "title": "Deploys", "order": 50,
  "columns": [{ "id": "env", "title": "Environment" }, { "id": "state", "title": "State" }],
  "actions": [{ "id": "promote", "label": "Promote", "command": ["deploy", "promote", "{env}"],
                "args": { "env": { "type": "enum", "values": ["staging", "production"] } },
                "confirm": "Promote this build?" }],
  "items": [{ "title": "staging", "tone": "person", "people": ["dev/a"],
              "waits": [{ "on": "person", "who": ["dev/a"], "text": "a promotion" }],
              "cells": { "env": "staging", "state": { "text": "healthy", "tone": "ok" } },
              "actions": [{ "action": "promote", "values": { "env": "staging" } }] }]
}] }
```

The shipped plugins are examples: `ratchet-review` (findings and the queue), `ratchet-work` (claims, with a release),
`ratchet-github` (pull requests and their statuses), `ratchet-linear` (linked issues and intake) and
`ratchet-session` (sessions, holds, questions with an answer, usage).

## 14. Open questions

- **Readers check who signed, not only that someone did.** The kernel admits a kind it doesn't know from any key, so
  every reader of the process layer asks who signed: an intent counts only from the grant that made its share, holding
  `refine`; a round or a claim not from the work's own author for a review, and only from the author for a response;
  an obligation's name only from a grant that wrote it into what binds the proposal, a share's maker first. A
  capability for unknown kinds checked by the kernel (gap 15) would let the constitution say this.
- **Who runs a check's command.** `intent check` runs commands a refining member wrote, and `finding repro` a
  reviewer's reproduction, on the proposal's code, so both refuse with the signing key in the environment. On GitHub
  neither runs beside the key: `ratchet-github` runs each as a job of the unprivileged test workflow, listed by a
  `plan` job that checks out the default branch and reads the ledger with its ratchet, never the pull request's code,
  and the guarded workflow lists the checks again, computes each job's name from what it must run, and signs one
  evidence event per check from the conclusion of the job of exactly that name, or `unable` with why. Nothing a job
  prints or names chooses the obligation it counts toward. Open: a check still runs the pull request's code, which
  can make its own check pass; only the key's exposure is solved. Off GitHub, a key file the user's processes can
  read is still beside the code a member's machine runs.

- **Where signals live.** Signals belong to no commons here: they are events the kernel keeps and judges nothing by. A
  `signals` commons, or a charter entry for each source, would let the constitution itself say who may emit them,
  rather than `ratchet.toml`'s client-side allowlist.
- **Who may emit signals.** A source seat with `emit/signal *` is a convention the kernel doesn't read. A capability
  action for unknown kinds, checked by the kernel, would make the allowlist kernel-enforced.
- **"On behalf of."** Shares give agents a voice that is their grantor's, which is enough for review. A human author
  whose code an agent of another member proposes is still invisible to the kernel (gap 10 in
  [the trial's README](../crates/cli/README.md)).
- **Plugins run as the user.** Keys stay out of a plugin's environment and messages, but a plugin could read a key
  file. The signer (`ratchet signer`, in [the trial's README](../crates/cli/README.md)) holds keys in a process of
  their own and signs with each only what its policy allows: some kinds and actions, on some ledgers, with rulings
  and charter changes waiting on a person's yes. A key it reads from its standard input is in no file a plugin can
  read. What stays open: a plugin reaches the signer's socket as any process of the user does, so it can ask for
  whatever the policy allows, and a key the signer reads from a file is as readable as before. Keys in hardware, or
  in an agent of the OS that asks the person, behind the same policy, would close the rest; none is built.
- **A board shows what plugins say.** The core checks a panel's shape, never its truth: a row saying a claim holds,
  or that a pull request's checks pass, is the plugin's word. Actions still go through the core, so nothing a
  panel claims is signed on its say-so, but a misleading panel can lead a person to approve. Panels built only from
  the core's own answers (`status`, `events`) are as true as those (gap 46 in [the trial's README](../crates/cli/README.md)).
- **Atomic landings.** A domain names refs the store moves with the block (`prepare-landing`); that works because the
  default store is git. Another store would need its own way, or landings would lose atomicity.
