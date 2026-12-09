# `ratchet`: the first trial of the software domain

Status: a trial. Not normative. Nothing here changes the kernel or what the documents in `docs/` say; it is one way
to build on the kernel's public API ([building on](../../docs/building-on.md)), made so a small engineering team can
try Ratchet on a real repository, and find out what a domain needs that the kernel or the text doesn't give. Those
findings are the last section but one.

## Layout

The core knows keys, the constitution, the ledger's store and the plugin protocol ([plugins](../../docs/plugins.md)).
Everything that knows an outside system is a plugin, an executable that speaks JSON over stdin and stdout, the way
git, cargo and gh extensions work.

| Crate | Is |
| --- | --- |
| `crates/kernel` | The reference kernel |
| `crates/client` | The library every tool shares: keys and signing, `ratchet.toml` to genesis, the store behind a trait (its default keeps events in a git repository's objects), state, summaries, proofs, and the protocol: its types, the host that runs plugins, and the plugin's end in Rust |
| `crates/cli` | The `ratchet` binary: the core commands, `ratchet <name> ...` for every other, the daemon and the board it serves, assembled from plugins' panels |
| `plugins/git` | `ratchet-git`, the software domain: a commit's tree as a manifest, proposing commits, landings as fast-forwards or onto a moved head, issue keys, a pre-push hook |
| `plugins/github` | `ratchet-github`: the `ratchet` commit status, one summary comment, the two-file workflow with a job per frozen check, CI's guarded signing, and a dispatch after each sync |
| `plugins/linear` | `ratchet-linear`: links to issues, one comment per issue, Done on a landing, and issues for signals |
| `plugins/flow` | `ratchet-flow`, the process layer: `signal`, `intent`, `criterion` and `flow.link`, `ratchet signal ...` and `ratchet intent ...` |
| `plugins/review` | `ratchet-review`: findings that only escalate, review rounds, re-binding across revisions, and the work queue |
| `plugins/work` | `ratchet-work`: takes items from the queue, claims them on the ledger, and runs the team's command for each |
| `plugins/mux` | `ratchet-mux`: runs a command in a tmux, Rex or Herdr session a person can watch and type into, optionally in a worktree of a revision, and exits with its status, for `[work.run]` |
| `plugins/session` | `ratchet-session`: runs a claimed item's agents unattended, from room on the machine and a worktree per role to holds and teardown; agents are plugins of the `agent` role |
| `plugins/agent-claude` | `ratchet-agent-claude`: one agent plugin, Claude Code, through the same interface as any other |
| `plugins/agent-codex` | `ratchet-agent-codex`: the Codex CLI as an agent, with its rate limits and a team's budget under them |
| `plugins/agent-command` | `ratchet-agent-command`: any command-line agent, local or hosted, configured by templates |
| `plugins/agent-linear` | `ratchet-agent-linear`: an agent in a Linear workspace, hosted, handed the item's issue |
| `plugins/pipeline` | `ratchet-pipeline`: the brief, respond and implement pipelines, each step a session-runner role, signed through the existing commands |
| `plugins/gate` | `ratchet-gate`: per-machine resources a process takes a slot of (gates), and heavier ones brought up, shared and brought down when idle (leases), with a library a runner calls |
| `plugins/live` | `ratchet-live`: runs the frozen criteria marked `live:<tool>` under their gates and leases, signs one evidence event per criterion, and keeps their artifacts in a store |
| `plugins/ops` | `ratchet-ops`: a person's controls (this machine's pause and the fleet's, notifications) and the operations a person runs on a line of work: take and give back, review-only, skip, now, recheck |
| `plugins/http` | The small HTTP client the service plugins share, and the fake tests use |
| `plugins/sdk` | The protocol's framing for Python and TypeScript |
| `examples/feedback-source` | A source plugin in about 100 lines of Python |
| `examples/triage-source` | A source for reports with personal data: runs the team's triage command and lets only typed fields cross |

## Install

```
cargo install --path crates/cli          # ratchet
cargo install --path plugins/git         # ratchet-git: needed for any git commons
cargo install --path plugins/github      # optional
cargo install --path plugins/linear      # optional
cargo install --path plugins/flow        # optional: signals, intents and frozen checks
cargo install --path plugins/review      # optional: findings, rounds and the work queue
cargo install --path plugins/work        # optional: a machine that takes work from the queue
cargo install --path plugins/mux         # optional: that work in a tmux, Rex or Herdr session a person can watch
cargo install --path plugins/session     # optional: a role's agents run unattended, held and torn down
cargo install --path plugins/agent-claude   # optional: one agent plugin among any; none is built in
cargo install --path plugins/agent-codex    # likewise; and agent-command, agent-linear
cargo install --path plugins/pipeline    # optional: the brief, respond and implement pipelines over session roles
cargo install --path plugins/gate        # optional: per-machine resource gates and leases
cargo install --path plugins/live        # optional: live checks of frozen criteria, and their artifacts
cargo install --path plugins/ops         # optional: pause, notifications, and a person's operations on work
ratchet plugins                          # what this repository can run, with each protocol version
```

`ratchet-<name>` on the `PATH` is found by name; `[plugins]` in `ratchet.toml` can name a path or a command instead,
as `feedback = ["python", "plugins/ratchet_feedback.py"]`, and every plugin named there gets the hooks it asks for.
`ratchet-git` shells out to the `git` binary. It's tested on macOS and Linux; Windows isn't supported yet.

## Quick start for a team

### 1. Keys

```
ratchet key new                 # writes <config>/ratchet/keys/default.key and prints the public key
ratchet key new --name ci       # CI's, made by whoever sets up CI
ratchet key seat dev/a          # in a ledger's repository: the seat this machine's key speaks for there (P439, P446)
```

The config directory is `RATCHET_CONFIG_DIR`, else `%APPDATA%\ratchet` on Windows, else `$XDG_CONFIG_HOME/ratchet` or
`~/.config/ratchet`. A key is never written inside a repository. Pick a key with `--key <name|path>`, `RATCHET_KEY`,
or `--key-env <VAR>` for one held in a variable, as CI's. Use each key from one clone: a grant has one chain.

A key that holds shares from several seats speaks for the one its machine names, on each ledger, since a seat's name
belongs to its ledger. `ratchet key seat <seat>`, run in the ledger's repository, writes it to `<config>/seats.toml`,
under the ledger's genesis id; `ratchet key seat` there shows it and the file it is set in, `--unset` takes it out,
and `--name N` or `--public P` names another key than the command's:

```toml
[ledger.01ab...]                     # the ledger's genesis id, in full hex
"ed25519:..." = "dev/a"              # the key's public half, and the seat it speaks for there
```

`RATCHET_SEAT=<seat>` names it for the key a command signs with, on whichever ledger the command runs in, over the
file, even one that can't be read, and a sync reads it as signing does. Outside a ledger, `key seat` and `key new
--seat` refuse. Readying a share for a key held in your config sets it to your seat before the share is published, and
where publishing fails takes it back only if nothing has written the line or relied on it since; otherwise it says the
seat stays set, naming `ratchet key seat --unset`. The file is written under a lock, `seats.toml.lock`, tried for up
to 30 s, to a file renamed into place, each name TOML-escaped so a line written by hand reads back the same; on
Windows a program holding the file open makes `key seat` fail until it closes it, while reads go on. One that can't be
read, as UTF-16 or a directory in its place, is an error naming it, never read as naming no seat, though
`RATCHET_SEAT` still names its key's seat, and a key named twice on a ledger signs nothing until `key seat` rewrites
its lines (decisions P439, P446 to P448, P457, P459, P463).

A key file is readable by every process of its user. To keep the key out of everything but one process, hand it to
the signer (`ratchet signer serve`, [below](#the-signer-ratchet-signer)) and set `RATCHET_SIGNER=default` (or
`--signer <socket>`, or a key file that names the signer): the core then asks the signer for each signature, and the
signer signs only what that key's policy allows. Nothing changes for anyone who doesn't set it.

### 2. `ratchet.toml`

```
ratchet init --template         # the default, with your key in the first seat and a fresh nonce
```

Put each member's and CI's public key in it and commit it. The default for a code repository:

- seats `dev/a` and `dev/b` that may propose, approve, veto, waive, set aside, order `main`, `refine` intents, add
  obligations (`oblige`), record `inspection` evidence, share with agents (`may_share = true`), and act on the charter;
  and `ci`, which gives `ci` evidence, adds obligations and reports blocks;
- `[commons.main] domain = "git"`, `branch = "main"`, rule
  `all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]`: every obligation met, an approval from a member
  other than the author, no member's veto;
- `[obligation.tests]`: evidence of kind `ci` from the seat `ci`, and the `command` CI runs;
- `[plugins] git = ""`, and commented lines for `github`, `linear`, `flow` and a feedback source.

Capabilities are `"action commons [names]"`; rules are the kernel's rule language in text (formats §8, judging §6),
which the core checks the kernel reads. After `init`, editing the constitution's sections changes nothing; every
plugin's section is read on every run.

### 3. Init, and the day-to-day loop

```
ratchet init && ratchet sync    # genesis, and the branch as it stands imported as an uncertified block
ratchet git install-hooks       # optional: every push proposes the branch and syncs; it never blocks a push

git switch -c fix-login && ...commit... && git push -u origin fix-login
ratchet propose                 # the commit at HEAD, through ratchet-git; idempotent
ratchet sync
ratchet status                  # every open proposal, and what each is missing
ratchet approve 1a2b3c4d5e -m "reviewed"           # someone other than the author
ratchet evidence run --obligation tests -- cargo test   # if your seat may give that evidence
ratchet land fix-login --checkpoint                # the block, then the fast-forward, pushed together
ratchet prove fix-login && ratchet check-proof ratchet-1a2b3c4d5e.proof
```

### 4. GitHub

```
ratchet github init-workflow    # .github/workflows/ratchet-test.yml and ratchet.yml
```

`on: pull_request` runs a workflow as the pull request has it, so the work is split. `ratchet-test.yml` runs the pull
request's code with no secrets and a read-only token, and reports only its conclusion. `ratchet.yml` runs on
`workflow_run` of it, always as the default branch defines it, never checks out the pull request's code, and runs
`ratchet --key-env RATCHET_CI_KEY github sign`: it signs nothing for a run of another workflow path or another head,
and signs `unable`, with the reason, when the pull request changes the test workflow or `ratchet.toml`. Then:

- **An environment `ratchet-ci`** (or `[github] environment`) with deployment branches **"Selected branches: main"**,
  holding the secrets `RATCHET_CI_KEY` and `LINEAR_API_KEY`. Never repository secrets: those reach every pull request's
  workflows, one a member adds included.
- **Variables `RATCHET_GIT` and `RATCHET_REV`**: where the workflow installs `ratchet` and its plugins from.
- **Branch protection on `main`**: require the status check **`ratchet`**, from GitHub Actions.

**A job per check.** With `ratchet-flow` or `ratchet-review` installed (or `init-workflow --checks`), the test workflow
also runs each frozen acceptance check that names a command, and each open blocking finding's reproduction (with
`[review] repro = true`), as a job of its own. A `plan` job, which checks out the default branch and runs none of the
pull request's code, lists them with `ratchet github checks`, from the ledger as the default branch's ratchet reads it;
a `check` matrix runs each with no secrets. In `ratchet.yml`, `ratchet github sign --checks --run-id ...` lists them
again itself, computes each job's name (a digest of the proposal, the obligation, the revision and the command), reads
that run's jobs through the API and signs one `ci` (or `repro`) evidence event per check by the job of exactly that
name, or `unable` with why: missing, named twice, another run's, cancelled, or the pull request changed the test
workflow or `ratchet.toml`. So `intent check` and `finding repro` never run beside the CI key. The
[plugin's README](../../plugins/github/README.md) gives the whole argument.

`ratchet github status|comment --pr N` set the status and the one summary comment from the core's summary, and
`github refresh` does both for every open pull request. With `GITHUB_TOKEN` set, every `ratchet sync` that sends the
remote something new starts the `ratchet` workflow (`workflow_dispatch`), so approvals synced from a laptop show on
the pull request right away, not at the next 15-minute run. A GitHub review is not a signature: approvals are
`ratchet approve` events.

**What a human reviewer works from.** `ratchet github surface --pr N` renders the ledger for people: a brief comment
edited in place (blocking findings, questions, what to look hard at above the fold; intent and checks, a risk map,
the other findings and cost per round collapsed), a short update note after each meaningful edit with earlier notes
minimized, one `COMMENT` review with an inline comment per blocking finding on the diff (never `APPROVE` or
`REQUEST_CHANGES`, and never on a head that moved), threads resolved once their finding is met, labels by state,
human reviewers requested by code area, and more status contexts than `ratchet`. Sections, markers, labels,
contexts, areas and people all come from `[github.*]` and a reviewers file; every write is keyed by a hidden marker,
so a rerun edits and never duplicates, and `--dry-run` says each write and makes none. The
[plugin's README](../../plugins/github/README.md#the-review-surface) has the commands and the configuration.

**Signals, approvals and landing.** `ratchet github signals --once` turns what happened on a pull request since its
last round (failed checks, a conflict after the base moved, people's reviews and comments, unanswered blocking
threads, a label asking for a sweep) into `review.signals` events, which `review queue` makes `respond`, `recheck`,
`reply` or `mechanical` work for the author; each records its watermark and why the round happens, and none
changes a ruling. A failed check that fails on the base's current head too is pre-existing: said, shown in the
brief, and no round (`[github.signals.ci] base`). `[github.approvals] mode` is `off` by default; with `mirror`, `ratchet github approvals --once` on
each member's own machine signs that member's own GitHub approval of the exact head with their own key, the GitHub
login set in a file of their own, never in `ratchet.toml`; with `reflect`, ledger approvals show on GitHub as a status
or a COMMENT review. `[github] land` is `ratchet` (the default: `ratchet land` pushes the branch and GitHub marks the
pull request merged) or `github` (people merge there, and CI's `observe` records the landing where the kernel matches
it, onto a moved head too). Both polls run after each sync with `on_sync = true`, so `ratchet serve` runs them. The
[plugin's README](../../plugins/github/README.md) has the settings and the trust argument.

**Pipelines.** [`ratchet-pipeline`](../../plugins/pipeline/README.md) is the `[work.run]` command that produces
these events: for a review, the configured reviewer roles run at once, their findings are merged, placed on the
diff, deduplicated against the line's and stripped of nits, an independent verifier role checks each (with a
reproduction where a test shows it), and they are signed with `finding add` and the round with `review done`; a
later round stays on the delta, and a finding on code unchanged since the first round is counted as a first-round
miss and reaches the author only at or above a configured severity. A second opinion is a later pass on the same
proposal, verified by another role, and the queue holds the author's work until every pass due has answered. For a
response, the responder role takes the items in a configured order, its replies go through `github reply` and its
decisions on the brief's asks through `finding decide`, once each; a round that shrinks neither the open findings
nor the delta is held for a person. For an intent, a planner role plans and the author role implements, self-checks
and proposes.

### 5. Linear

`[git] issue_prefixes = ["ENG"]` finds keys in branch names and commit messages; `ratchet linear link <p> ENG-123`
links one by hand. With `LINEAR_API_KEY`, `ratchet linear sync` keeps one comment per issue and proposal and moves an
issue to `[linear] landed_state` once its proposal lands; its hooks do the same as states change. With
`[linear] signals = { open = true, team_id = "..." }`, each new signal opens an issue, or gathers on the issue an
earlier signal with the same `key` went to. Linear is context: nothing in it changes a ruling.

**Intake.** With `[linear.intake]` (labels, an assignee rule, state types, a team or a project), `ratchet linear
intake --once` finds groomed issues no open issue blocks, claims one on the ledger (`work.claim`), moves it to its
started state with a "picked up" comment, and has the configured `drafter` agent draft its acceptance checks and plan
and the `plan-reviewer` agents review the plan, which may add and tighten checks but never drop or edit one. The
draft is a `flow.draft`, frozen only when a member holding `refine` runs `ratchet intent accept <draft>`, or, if the
team turns it on, by the owner's own comment in Linear, mirrored by their own machine with their own key. `ratchet
serve` runs it as the work action `intake`. The API key comes from `LINEAR_API_KEY`, a `key_command` or the macOS
keychain, never `ratchet.toml` ([ratchet-linear](../../plugins/linear/README.md#intake-from-a-groomed-issue-to-a-draft-a-member-freezes),
[ratchet-flow](../../plugins/flow/README.md#drafts-checks-an-agent-wrote-frozen-by-a-member)).

### 6. Signals, intents and agents

A source brings outside data in as signals and signs with its own seat's key ([plugins](../../docs/plugins.md) §9):

```
ratchet --key-env RATCHET_CI_KEY feedback pull          # from a scheduled job; pulling again makes no duplicates
ratchet signal list                                     # only signals from a configured source's seat
ratchet intent ready ENG-9 --agent <agent key> --names "src/*" --events 20
```

`intent ready`, by a member holding `refine`, signs an intent and a share for the agent's key holding only `propose`
on those names, ending after that many events. With `--checks checks.md` it also freezes the acceptance checks: one
`criterion` per list item, each becoming an obligation the share itself lists, so every proposal the agent makes under
it carries them from admission (kernel version 3 or later in force, gap 17). `ratchet intent check` runs the checks
that name a command and signs CI's result; a member other than the author records an inspection with `ratchet evidence
record --obligation C2 --result pass`. The agent then runs `ratchet propose` with its own key: with no intent there is
no grant, and a change outside its names is refused. Its proposals are the granting member's voice, so that member's
approval doesn't count and another's does. On a landing, the issue moves to Done and the signal's source hears it was
addressed. [Plugins](../../docs/plugins.md) §12 walks the whole flow.

## Core commands

| Command | Does |
| --- | --- |
| `key new`, `key show` | Makes an Ed25519 key file in the config directory, prints the public key; `--seat <seat>`, in a ledger's repository, names the seat the new key speaks for there, and outside one is refused, making no key (P446) |
| `key seat [<seat> \| --unset] [--name N \| --public P]` | Shows, sets or unsets the seat a key speaks for on the ledger the command runs in, on this machine, in `<config>/seats.toml` by the ledger's genesis id and the key's public half; refused outside a ledger (`RATCHET_SEAT` names it over the file for the key a command signs with, wherever its setting is read): the client then signs only under that seat's shares there, and the first command in a clone that sees another seat's share for it notes it once (P439, P446 to P449) |
| `init --template`, `init [--new-nonce]` | Writes the default `ratchet.toml`; makes genesis and imports each commons through its domain |
| `propose [<rev>] [--title T] [--if-missing]` | Proposes a revision against the commons' head, through its domain |
| `approve`, `veto <p> [-m R]`, `waive <p> --obligation O`, `set-aside <event>` | Signs a ruling |
| `evidence run --obligation O [--reads P] -- <cmd...>` | Runs a command in a checkout the domain makes, signs pass or fail; `--reads` narrows it to what it read |
| `evidence record --obligation O --result R [--reason T] [--reads P]` | Signs a result found elsewhere; `unable` may give why. `O` is a charter obligation's name or one an event added to that proposal, as `C1` |
| `status [<p>] [--json] [--all]` | The kernel's decision and states, rulings, evidence, the grant, what is missing |
| `status --machine [--json]` (or `serve status --machine`) | This machine: the daemon, a pause and why, gates and leases, sessions and holds, the queue, recent outcomes, the daemon log's tail ([below](#operator-controls)) |
| `land <p> [--checkpoint] [--local] [--ff-only] [--no-check]` | The block when open, with what the domain moves, pushed atomically; then the domain applies it. Onto a head that moved since the proposal, when no name it changes moved (below) |
| `check-landed [<block>] [-- <cmd...>]` | Runs the commons' `check_after_land` on a landed tree, the head's by default, and records the outcome; fails when the check does |
| `observe [<rev>]`, `checkpoint`, `log [--all]` | A block for where the commons is; a pin; the chain |
| `prove <p>`, `check-proof <file>` | A proof `kernel::proof::Checker` accepts; checking one |
| `sync [<remote>] [--pull-only]` | Fetches, joins and pushes the events |
| `unshare <share> [--honor all\|own\|none]` | Revokes a share from now on, signed by a grant above it, the seat that made it or a share between: of the user's key's live grants above it, the one nearest the seat, whatever grant the key signs other work under (decisions P427); refused where the kernel would end nothing. By default it honors the last event of each chain under it and below it, so what was signed stands (decisions P420); where that body would be past the 64 KiB the kernel reads, it is refused, naming `--honor own`, which honors the share's own chain alone and drops what was signed under the shares below it, as for a misused key, and `--honor none`, which honors nothing (P423) |
| `plugins [list]`, `plugins new <name> --lang python\|typescript\|rust [--role R]` | The plugins here; a working one to start from |
| `intake serve --source S --listen ADDR --secret-env VAR` | Receives pushes for a source, each checked by its HMAC |
| `serve [--listen ADDR\|tailscale] [--peer ADDR\|TICKET]... [--transport tcp,iroh] [--iroh-bind ADDR] [--remote R] [--work review=2,...] [--for SECS]` | The daemon: carries events between member machines, over TCP, iroh or both, syncs the remote, fires hooks on what arrives, runs work slots |
| `serve status [--json]`, `serve stop` | What the daemon is doing, from its status file, each peer's transport and node id included; asks it to stop |
| `serve ticket [--json]` | This machine's iroh ticket (node id, direct addresses, relay if any), as the running daemon has it, to paste where the team will see it |
| `serve peers`, `serve peers add <ticket\|host:port>...`, `serve peers remove <ticket\|node id\|host:port>...` | This clone's own peers file, which nothing commits; a running daemon reads it again when it changes |
| `board`, `board url`, `board data [--json] [--who me\|<seat>]` | Opens the board the daemon serves with `[serve.board]`; prints its address; composes it once and prints its panels |
| `signer serve [--config F] [--socket P]`, `signer status [--json]`, `signer stop` | The signer: holds keys in a process of their own, each signing only what its policy allows; what it holds and has signed and refused; asks it to stop |
| `<plugin> ...`, or a command a plugin declares | Runs the plugin: `github status`, `linear sync`, `signal list`, `intent ready` |

Options before a plugin's name, anywhere for a core command: `-C <dir>`, `--key`, `--key-env`, `--signer`,
`--push <remote>`, `--commons`.

## Storage and sync

- **The store** is behind a trait. Its default keeps a commit under `refs/ratchet/events` whose tree holds `genesis`,
  every event's wire bytes at `events/<id>`, and the content behind digests at `details/<digest>`. Paths are names of
  content, so two stores join by the union of their trees, in any order, to the same tree.
- **State is loaded once per process.** A run admits every stored event into `kernel::Ledger` once, the first time
  it needs the state, and keeps it while the store's version stays. When something moves the store, as its own
  publish, a hook's or a peer's events, the state is advanced: when the new version only adds paths, only those are
  read and admitted, and the events are put in the order a load gives them; anything changed or dropped loads it in
  full. Every load and advance is the state `State::load` gives for that version, which the tests check on every
  advance they make (`RATCHET_CHECK_STATE`). A run's first load reads the store's content through a cache in
  `<git dir>/ratchet/cache/blobs`, each entry checked against its git id, so it reads one file rather than asking
  git for every object. It also gives the kernel a record of each signature check an earlier run made, kept in
  `<git dir>/ratchet/cache/checks/`, a file for each user, under a secret in the user's config directory
  (`checks.secret`), and keeps a record of each event whose signature the kernel checked: one that had none, or
  whose record didn't stand (formats §3, Kept checks). A record the kernel finds isn't of the bytes and their
  grant's key under that secret is passed over and the signature checked, so whoever writes the cache can't admit
  anything; whoever reads the secret can. Nor can they cost a run more than checking every signature: a load
  opens the cache's directories for each read or write, each through no link, and reaches every file through the
  one opened, so a directory swapped for a link meanwhile takes nothing elsewhere (on Windows each is held open so
  none can be moved, on Linux each is reached by its handle; elsewhere a file is rewritten only in place, the
  records whatever they start with and the content cache only where it is one, decisions P340, P382 and O120). It refuses a local, cache or checks directory that is a link,
  writes the records only anew, by a file renamed into place, so no other name for them is written through, and
  says so where a rename is refused (P343). All the locks a load waits for, on the records and the content cache,
  share one second (P342); it reads at most four records for each event, at least 65,536, or the bound the file's
  header carries, which only the secret can sign, for this ledger and this file, so a small version's load keeps a
  large ledger's records (P344, P381); a load raises the bound only by its own ledger's events, and past it drops
  records of events it doesn't hold, by id (P380); it reads only the records the header's count names, under a seal
  the secret makes, so junk is never taken for a record, bytes after the records are never read, and records changed
  without the secret are passed over once and said (P397); something at the file's name that no write replaces, a
  directory, is said with "remove it" (P398); and it makes a secret that doesn't read anew. Each such case is said on standard error (decisions
  P329). The content cache follows no link and waits within the same second; on Windows a hard link for it is
  appended through, only where it starts as a content cache does (O121). `RATCHET_CHECK_ALL` checks every signature.
- **`sync`** fetches the remote's ref, joins it, and pushes; a refused push means the remote moved, so it joins again.
  No server beyond the git remote.
- **Two copies at one path.** An event's path is the digest of its signed body, so two copies can differ only in
  the signature. Where two stores differ at a path, the join keeps the copy that proves itself: an event whose
  signature its grant's key makes (a seat's, from genesis; a share's, from the share event), a detail whose digest
  is its path's; only where both or neither do, the lower content id, so the result never depends on order. A
  later version is taken as it is only when it changes and drops nothing its ancestor held; one that does, as a
  member who can push could make it, is joined like any other, so a forged copy pushed over an honest one, or
  events dropped from the remote, are put right by the next clone that syncs, and pushed back. A daemon treats a
  path whose copy the kernel didn't admit as missing, so a peer's honest copy replaces it. What a member who can
  push can still do through the remote is stop it working, by pushing another ledger or deleting the ref: syncs
  then fail, and peers carry on.
- **Publishing with compare-and-swap.** With `--push`, and always for `land`, an event is signed on top of what the
  remote holds and pushed atomically with whatever the domain moves with it. A refused push drops the unseen event
  and signs it again on the union, so parallel CI runs never branch a chain. A push that lost the remote's ref lock
  to one made at the same moment is refused the same way.
- **The core's kind** `ratchet.revision` records the revision a proposal was made from, in its domain. Anyone may
  write one, so it counts only once the domain gives that revision the proposed manifest's root.

## Landing onto a moved head

When something else lands first, an open proposal can still land, without being proposed and approved again:

```toml
[commons.main]
domain = "git"
branch = "main"
# fast_forward_only = true      # land only onto the block a proposal was based on; `land --ff-only` for one landing
# check_after_land = "tests"    # an obligation whose command runs on the tree such a landing makes, or a command list
```

- **What the kernel allows.** A block lands a proposal on a later head when it makes exactly the proposal's change
  (blocks §5). A change names each file's digest before and after, so it applies to the head only where no name it
  changes moved since its base: a file both changed, even identically, is an overlap, and `land` refuses, naming the
  files; the author rebases and proposes again. The block is `matched` when the decision is open judged on the landed
  tree, the head with the change (judging §7). Approvals and vetoes are on the proposal and carry. Evidence counts
  where it was made or where it carries: a pass that names the whole tree it ran on counts only on that tree, so on a
  moved head the decision is closed and `land` refuses, saying which obligations aren't met there. Narrowed evidence
  (`narrow/ci` and `reads`, above) carries wherever what it read is unchanged, so a team whose checks say what they
  read lands onto a moved head with no new run. Gap 19.
- **The tree.** `ratchet-git` makes the landing commit: the head's tree with exactly the proposal's files, as a merge
  whose first parent is the head and whose second is the proposal's commit, so its commits stay in the history. The
  core takes it only if its manifest's root is the head's with the change, and pushes it with the block atomically. A
  push that loses to another landing plans again on the head that one made.
- **Checking after.** Nobody ran the merged tree. With `check_after_land`, `land` runs that command on it (keys kept
  out of its environment) and records a `ratchet.check` event, pass or fail, naming the block. `status` reads checks
  from seats that may order the commons: while the latest failed it says `broken`, naming the landing above the last
  pass. Reverting stays a person's call: propose the revert, or a fix, and `ratchet check-landed` again. CI can run
  `ratchet --key-env RATCHET_CI_KEY --push origin check-landed` on every push to `main`, as a step of the team's own
  workflow.
- **Default.** On. Nothing lands that the kernel wouldn't match, an overlap is refused before anything is signed, and
  for a team landing many changes a day, re-proposing and re-approving every open proposal after each landing costs
  more than the semantic conflicts it catches, which the check after landing catches too, a landing later.
- **A merge made elsewhere.** `observe` names a proposal in the block it reports when the branch's tree is the
  proposal's own, or exactly a moved head with the proposal's change and the decision open there (unless
  `fast_forward_only`), so a merge button's commit onto a moved `main` is matched as `land` would have made it.
- **`status <p>`** says, for a proposal off the head, whether it lands there, overlaps (with the names), or is
  closed on the landed tree, and why.

## The daemon: `ratchet serve`

One daemon per clone keeps the ledger moving between member machines with no server of its own, and runs the
machine's share of the work. Everything else stays as it was: a command run beside it, as `ratchet approve`, writes
the store as always, and the daemon notices the store moved.

```toml
[serve]
listen = "tailscale"      # this machine's tailnet address; or an address, as "127.0.0.1:7417"; unset: dial only
port = 7417               # the team's port, for "tailscale" and for peers found there
discover = "tailscale"    # dial the machines `tailscale status --json` names that match below
tag = "tag:ratchet"       # and/or hosts = ["build-box"], users = ["someone@example.com"]; one is required
peers = []                # TCP addresses always dialed, as "build-box:7417"; iroh tickets go in the peers file
transports = ["tcp"]      # "tcp", "iroh", or both: what this daemon listens on and dials over
# remote = "origin"       # the git remote synced every remote_every seconds; [sync]'s by default; "" for none
remote_every = 60
compare_every = 30        # how often each pair compares what it holds
settle = 3                # with no remote, seconds a work claim waits for others' before it is read back

[serve.iroh]              # when "iroh" is among the transports
bind = ["0.0.0.0:7417", "[::]:7417"]   # the UDP addresses it binds; by default every interface, on `port`
relay = "none"            # "none"; "default", iroh's public relays (n0 runs them); or a team's own, as "https://relay.example.org"
discovery = "none"        # "none"; or "n0": publish this node's addresses to n0's DNS (pkarr), and look node ids up there
portmap = false           # ask the router to forward a port (UPnP, NAT-PMP, PCP)
external = []             # addresses this machine is reachable at that it can't see itself, as a forwarded port

[serve.work]              # slots per action; RATCHET_SERVE_WORK or --work override per machine
review = 2
respond = 1
```

`RATCHET_SERVE_LISTEN`, `RATCHET_SERVE_PEERS` (comma-separated), `RATCHET_SERVE_TRANSPORTS`,
`RATCHET_SERVE_IROH_BIND` and the flags override per machine; `RATCHET_TAILSCALE` (or `[serve] tailscale`) names the
`tailscale` binary when it isn't on the `PATH`.

- **Peers.** Each connection is first a Noise `NNpsk0` handshake (X25519, ChaCha20-Poly1305, SHA-256) whose
  pre-shared key is derived from the ledger id, which gives the two ends keys of their own and a hash naming the
  session; everything after is sealed with those keys. A machine that doesn't know the ledger can't finish it,
  so it learns nothing, not even which key would have answered. Then
  the dialer sends `hello`: the protocol, the ledger id, its public key, an id of this run of its daemon, and a
  signature, for a purpose of its own (`application/vnd.ratchet.peer-hello.v4+text`), over those, its role and the
  session's hash. A relay reads nothing, and a machine that runs a handshake of its own with each end holds two
  sessions, so no signature carries from one to the other. The dialed end answers only when the dialer's key is a
  live member's in its own copy of the ledger (a seat's, or a share that may still sign) and its signature holds;
  anyone else is told `refused`. The signature is checked before membership, so how long a refusal takes says
  nothing of whether a key is a member. Then it sends its own `hello`, checked the same way. A peer whose grant
  ends is dropped. Before a peer has proven itself it gets 8 KiB, three seconds for its first frame and ten in
  all; at most 32 that arrived may be proving themselves at once, four from one address, and the daemon's own
  dials have places of their own, so strangers holding connections open can't cut it off.
- **What peers swap.** `new` announces paths as soon as they are stored, `want` asks for them and `items` carries
  them. Every `compare_every` each end sends a `sum`: a fingerprint of the paths it holds (the XOR of a hash of each,
  with their count). When the two differ, the end that dialed starts a set reconciliation over the sorted paths:
  `ranges` carries ranges of paths, each with its fingerprint, or its list of paths when it holds at most 16. The
  other end answers each range whose fingerprint isn't its own, split in 16 by its own paths, or as its list when
  small; they go back and forth until every range differing is a list, and an end that gets a list gives what the
  other lacks there and asks for what it lacks. Two peers holding 5,000 paths and differing by five exchange about
  13 KB comparing, where one list of them all is 380 KB; on 50,000 paths, a few KB for each path one side lacks,
  against 3.8 MB for the list. An item is kept only at its own path: an event whose digest is its path's and
  which the kernel admits on this machine's ledger (one that refers to events not here yet waits in the kernel, up
  to an hour, the oldest kept); a detail whose digest is its path's under a purpose details are kept for (an
  evidence's detail, a ruling's reason, an obligation's question), once an event names it. A genesis is never
  taken, nothing already held is replaced, bytes a grant held here didn't sign are never taken, and a forged copy of
  an event waiting beside the honest one can't keep the honest one out. Each connection's reply is merged alone once
  it has come, each item after what it names, within bounds in all and for each member's seat, so one member can't
  fill the daemon for the rest (Daemon sync, below). Messages are at most 16 MiB, at most 32 MiB of them wait for
  the daemon at once, a `ranges` message holds at most 4,096 ranges and lists of at most 16, and one key may hold
  four connections. Each connection's writer has a queue of its own and says `ping` when quiet, so a peer that
  stops reading is dropped rather than holding the daemon up, and a daemon busy with a long hook keeps its peers.
- **Tailscale.** `listen = "tailscale"` listens on this machine's tailnet address; `discover = "tailscale"` dials the
  online machines a tag, host name or owner picks, so tailnet ACLs decide who can reach the port and the ledger
  decides who gets past `hello`. A filter is required, so a daemon never dials a whole company's tailnet. Tailscale's
  coordination finds machines and carries the connection; nothing of the ledger passes through it but the tunnel.
- **Hooks.** What arrives from a peer fires the hooks a `sync` does (`status-changed`, `signal-added`), so a member's
  machine binds an adopted line's revision to its checks, or a revision to its open blocking findings, moments after
  it is proposed, and the binding reaches the author's machine the same way. What hooks sign is published to the
  remote when there is one.
- **The git remote**, when there is one, is synced every `remote_every`, hooks and `after-sync` included: the
  always-available copy, for machines that were asleep, and where landings go.
- **Work slots.** A free slot starts `ratchet work run --actions <action>` as its own process, at once when the ledger
  moved, else every `work_every` (60 s); each run's output goes to `<git dir>/ratchet/serve/logs/`. A run still going
  when the daemon stops goes on and ends its own claim. With no remote to order claims, runs wait `settle` seconds
  before reading claims back, so two machines that claimed one item at once agree on its holder. With
  `ratchet mux run` as the `[work.run]` command ([`plugins/mux`](../../plugins/mux/README.md)), each run's agent
  is a session in the machine's tmux, Rex or Herdr, which a person can attach to while the log has the rest.
- **Transports.** The encrypted channel runs over any duplex byte stream with a way to dial and to accept
  (`serve/transport.rs`): TCP, and iroh, each address dialed over its own (a ticket over iroh, `host:port` over
  TCP), with `transports` choosing which this daemon listens on and dials over. Two connections to one run of a
  peer, one over each, end as one, as two over TCP do.
- **iroh**, for teams without a tailnet or a VPN, or that want to be less known to one: QUIC between nodes
  addressed by a node id, the public half of a key of the endpoint's own in `<git dir>/ratchet/serve/iroh.key`
  (made at mode 0600 the first time, refused when others may read it; never in `ratchet.toml` or the ledger), so
  a restart keeps it. A node id is only an address: iroh's TLS proves the other end holds it, and agrees its keys
  by X25519 with ML-KEM-768 (aws-lc-rs, the hybrid offered first, so two daemons always agree on it; the classical
  groups follow only for a relay or DNS over HTTPS that doesn't speak it), so what is recorded on the way can't be
  read later by whoever breaks X25519 alone. Everything above is as over TCP, the Noise handshake, the signed `hello`, membership from the ledger and every bound, on one
  bidirectional stream of one QUIC connection. `ratchet serve ticket` prints where this machine is now,
  `iroh:<node id>.<addresses>` (the node id in hex as `serve status` shows it, then the direct addresses and the
  relay, packed in base32, with nothing a shell or a chat treats specially), for a teammate to add with `ratchet
  serve peers add <ticket>` to their clone's own peers file, `<git dir>/ratchet/serve/peers`: never committed,
  since a ticket names a machine's addresses, which change, and which a team that wants to stay less known keeps
  out of its history. `[serve] peers` refuses tickets for that reason; `--peer` and `RATCHET_SERVE_PEERS` take them.
  A running daemon reads the file again when it changes. Nothing is contacted that isn't configured: no relay, no
  discovery and no port mapping by default. Without a relay, a peer is reached only at the addresses its ticket
  names, so at least one end of each pair must be reachable directly (a public address, a forwarded port given as
  `external`, `portmap`, or one network); with one, connections start through it and iroh punches a direct path
  where the NATs allow, the relay carrying only bytes the Noise channel sealed. Before a QUIC connection has
  opened its stream it gets five seconds, at most 32 may be at it at once, and until the other end proves itself
  the connection holds at most 64 KiB of its bytes; the caps on connections proving themselves count a direct
  connection by its IP address, one through a relay by its node id. The transport runs a small async runtime of
  its own; its streams are blocking `Read` and `Write`, and the rest of the daemon is threads as before. Cargo's
  `iroh` feature, on by default, builds it: about 200 more crates, a clean release build about 2.5 times as long,
  and a binary of 16 MB stripped where it is 5 MB without; `--no-default-features` builds without it.
- **One key, two machines.** A peer proving itself with this machine's own key, from another run, is warned of once,
  in the log and in `serve status`: two machines signing with one key can fork its chain when no git remote orders
  them (gap 4). Give each machine a key of its own, as a share under the seat.
- **Status.** A lock in `<git dir>/ratchet/serve/` held while the daemon runs, so one clone runs one daemon;
  `<git dir>/ratchet/serve/status.json`, rewritten every second: the seat, the address, the iroh node id and
  ticket, each peer, the transport it came over (and its node id, over iroh), and what it sent and received, in items and in bytes (in all, and of comparing), each address being dialed and why it
  failed, the remote's last sync, each slot, and warnings. `serve status` reads it, and so does the board (below). `serve stop` asks the daemon to stop.
- **Log, pause and notifications.** What the daemon says also goes to `<git dir>/ratchet/serve/serve.log`, each line
  with its time, rotated at `[serve] log_max` bytes (1 MiB) into `serve.log.1` up to `log_keep` (3). With
  `ratchet-ops` installed, a paused machine or fleet starts no work run, and the status says why; with `[ops.notify]`
  set, a notification pass runs every `every` seconds ([operator controls](#operator-controls)).

### The board

A page on this machine that shows the team's work, assembled from plugins: every process lives in one, so the board
does too. Off by default; `[serve.board]` turns it on, and `ratchet board` opens it.

```toml
[serve.board]             # serve the board on 127.0.0.1 while `ratchet serve` runs
port = 7418               # on 127.0.0.1 only, never another address; 0 for any free port; RATCHET_BOARD_PORT overrides
refresh = 15              # it is composed at most this often, however many pages ask
# actions = false         # read-only: no panel's action runs
# order = ["ratchet.lines", "review", "work.claims"]   # panel ids, or a plugin's name for all of its panels, first
# hide = ["ratchet.history", "linear.intake"]
# people = ["dev/*"]      # the seats the filter offers; by default those that may approve and aren't a source's
# queue = "review"        # whose `queue` answers lines of work; by default the first plugin that declares it
# timeout = 20            # seconds a plugin has to answer `ui`
# frame_ancestors = ["chrome-extension:"]   # what may frame the page; nothing by default
```

- **Panels.** The core's own: **lines of work**, a card for each in a column by what it waits on first (implement,
  review, respond, evidence, decide, land), each wait named, blue when on agents or CI and amber when on a person,
  with which person; **machines and peers**, from this daemon's status; **recent history**, the ledger's latest
  events; **usage and cost**, what review rounds recorded. Then every `[plugins]` plugin's that answers the `ui`
  query: `ratchet-review`'s findings and queue, `ratchet-work`'s claims, `ratchet-github`'s pull requests and their
  statuses, `ratchet-linear`'s linked issues and intake, `ratchet-session`'s sessions, holds, questions and usage.
  A panel is data in the schema of [plugins](../../docs/plugins.md) §13a, which the core checks; the page renders it
  as text, with no code of the plugin's. `ratchet board data [--json] [--who me|<seat>]` prints the same, and a note
  for each panel or row refused.
- **Filters.** Everyone, mine, or one person: rows that name the person, and rows that name nobody.
- **Actions.** A panel declares each as a Ratchet command and the shape of each argument (`docs/plugins.md` §13a):
  `Approve` on a line waiting on a decision, `Land` on one that may land, `Give back` on a claim, `Release` on a held
  session, `Answer` on a session's question; with `ratchet-ops`, `Recheck`, `Take`, `Skip` and `Now` on each line,
  `Pause here` or `Resume here`, `Give back` on a line taken by hand, and `Release` on a held claim or a failed item
  (`ratchet hold release`). One runs only as a row of the board as composed now offers it, with its
  bound values and typed values that fit, as `ratchet <command>` with the daemon's own key options, so every rule and
  refusal of the core holds. Each is logged in `<git dir>/ratchet/serve/board.log`.
- **Why a page on loopback can't be turned against its person.** It listens on `127.0.0.1` only. Every request's
  `Host` must be the board's own, so a site that rebinds its own name to 127.0.0.1 gets nothing; an API request with
  another site's `Sec-Fetch-Site` or `Origin` is refused. Reads need no token: they show what `ratchet board data`
  shows anyone on the machine, and composing signs nothing (the core is read-only while plugins answer `ui`). An
  action is a POST that must carry this run's token (random, written at mode 0600 to
  `<git dir>/ratchet/serve/board.token` and put in the page), `X-Ratchet-Board: 1`, a JSON body and the board's own
  `Origin`: a form on another site can send none of those headers, a script there can't read the page to learn the
  token, and no preflight is ever answered. The page loads only its own embedded script and style, under a policy
  of `default-src 'none'` and `frame-ancestors 'none'` unless the team names sources.
- **Composition** runs as `ratchet board data` in a process of its own, as work slots do, so a slow plugin never
  holds the daemon's peers.

## The signer: `ratchet signer`

A key file signs for whatever reads it, and every process of its user can: a plugin, the code a check runs, an agent.
The signer is a process that holds keys so nothing else does, and signs with each only what that key's policy allows.
The core uses it when `RATCHET_SIGNER` is set (`default`, or a socket's path), with `--signer <socket>`, or when the key
file it would read names a signer instead of holding a secret:

```toml
# <config>/keys/default.key: no secret here
name = "default"
public = "ed25519:..."    # the signer must answer with this key, or nothing is signed
signer = "default"        # <config>/signer/socket, or a socket's path
```

`--key` (or `RATCHET_KEY`) then names the key in the signer; with none, the signer's `default`, or its only key.
`--key-env` still picks a key of its own. The trait behind this is `client::keys::KeyHolder` (a public key, an event's
bytes signed, `sign_for` a purpose): `Key` is a key file, `client::signer::Remote` the signer, and `Me`, `Signer`,
`publish` and the daemon's handshake sign through whichever holds the key.

The signer's own config, `<config>/signer.toml` (or `--config`), never the repository's `ratchet.toml`:

```toml
# Run when a policy says to confirm: the question is its last argument, and in RATCHET_CONFIRM_TEXT, with
# RATCHET_CONFIRM_KEY, RATCHET_CONFIRM_SUBJECT and RATCHET_CONFIRM_LEDGER. Exit 0 is yes; anything else, or
# no answer in confirm_timeout seconds, is no. On macOS, a dialog:
confirm_command = ["osascript", "-e", "on run argv", "-e",
  "display dialog (item 1 of argv) with title \"ratchet signer\" buttons {\"Deny\", \"Sign\"} default button \"Deny\" cancel button \"Deny\"",
  "-e", "end run"]
confirm_timeout = 120
# socket = "default"      # <config>/signer/socket

[key.default]             # a member
file = "held/default.key" # read once at start; relative to this file. Or `stdin = true`
ledgers = ["01ab..."]     # ledger ids, as `ratchet log` prints them; "*" is any
allow = ["*"]
confirm = ["ruling", "charter", "proposal/charter"]
peer = true               # signs `ratchet serve`'s handshakes, for these ledgers

[key.agent]               # an agent: what its share needs, and nothing a person must confirm
file = "held/agent.key"
ledgers = ["01ab..."]
allow = ["proposal/main", "evidence/inspection", "flow.*", "review.*"]
```

CI's signer reads its key from standard input, so it is in no file and in no process's environment, and signs evidence
and nothing else; the steps after it, which run the code under test, reach the socket and nothing more:

```
printf '%s' "$RATCHET_CI_KEY" | env -u RATCHET_CI_KEY ratchet signer serve --config ci-signer.toml &
#   ci-signer.toml: [key.ci] stdin = true, ledgers = ["01ab..."], allow = ["evidence"]
RATCHET_SIGNER=default ratchet evidence run --obligation tests -- cargo test
```

- **What it is asked.** Each event's bytes are decoded with the kernel's `Event::read`; bytes it can't decode are
  never signed. Its subject is `ruling/<action>` (`ruling/approve`, `ruling/veto`, `ruling/waive`, `ruling/set-aside`),
  `proposal/<commons>` (`proposal/charter` is a charter change), `evidence/<kind>`, `block/<commons>`, `charter` for a
  new charter, and the kind for the rest (`share`, `unshare`, `obligation`, `signal`, `flow.intent`, ...). A pattern
  takes a subject when it is `*`, the subject, the subject up to a `/` (`ruling` takes every ruling), or a prefix
  ending in `*` (`flow.*`). The event must be on a listed ledger, its subject must match `allow`, and if it matches
  `confirm` the person must say yes first. The only other bytes it signs are a peer's handshake under the daemon's
  purpose (`application/vnd.ratchet.peer-hello.v4+text`), for a key with `peer = true`: exactly the daemon's
  transcript, naming this key and a listed ledger.
- **Confirmation.** The question is what the signer decoded, never what the requester says: the action and its
  target's id, the grant, the place on the chain, the ledger. One question at a time; a request while one waits is
  refused rather than queued, so a flood of requests is no flood of dialogs. A decision confirmed is signed again
  without asking for five minutes, at most eight times, since publishing signs it again on a newer chain when the
  remote moved; the decision is the ledger, kind, grant and body, not the chain's `seq`, `prev`, `seen` or time.
- **The socket.** In a directory only the user may open: made 0700, and the signer refuses one that is another
  user's or that others may open. The socket is 0600, and each connection's user is checked with the OS's peer
  credentials (`getpeereid`, `SO_PEERCRED`); another user's is dropped. A socket left by a signer that died is
  replaced only if it is a socket and nothing answers on it. The conversation is a line of JSON each way
  (`client::signer`): `public`, `sign` (a purpose and the bytes, in hex), `status` and `stop`. The core checks
  every signature it is given against the key's public half, so a process that took the socket's place can refuse,
  but not sign as anyone.
- **Status.** `signer status` shows each key, where it is held, its policy, and what was signed and refused lately;
  `signer serve` prints each as it happens. `signer stop` asks it to stop. Unix only: on Windows the core keeps file
  keys.

**What a process of the same user can do now.** It can't read a key held from standard input, sign a kind or action
its policy doesn't allow, sign for another ledger, sign bytes the kernel can't read or for another purpose, or have a
ruling or a charter change signed without the person's yes. It can still ask for anything the policy allows, as often
as it likes: CI's evidence, a pass on anything; a member's proposals. It can stop the signer. It can ask, within five
minutes of a person's yes, for that same decision again, which places it elsewhere on the chain, and it can branch a
key's chain by asking for two events at one `seq`, since the signer keeps no chain (a chain that branches can only
close things, foundations §4). With `peer = true` it can prove itself to peers as that member, though anything it
sends them must still be signed. It sees what is signed, as every member does. It can drive the confirm command if it
can script the screen (a dialog is no separate device), and a key held in a file is only as safe as that file: a
process that can read it, or rewrite `signer.toml` before the signer next starts, gets the key or its policy. A file
key behind the signer helps where agents and checks run in a sandbox or container that reaches the socket but not the
file; for the rest, `stdin` now, and a hardware key later. A Secure Enclave, a security key or a phone signer is
another `KeyHolder`, named by another field of `[key.<name>]`, behind the same policy and socket; none is built.

## Live checks and machine resources

Some checks need a machine rather than a clean checkout: a running stack, a browser, a device. Two plugins:

- [`ratchet-gate`](../../plugins/gate/README.md) keeps named per-machine resources: gates with a number of slots
  (`[gate.browser] slots = 2`), each slot with a value such as a port, and conditions (a command that must succeed,
  memory use under a threshold, a pool kept free); and leases, a resource with `up`, `ready` and `down` commands,
  brought up once, shared, and brought down after an idle time, the slot's name handed to the team's cleanup. The
  counts come from `ratchet.toml` with a machine's own `gate.toml` over them. A slot whose process is gone is
  reclaimed. `ratchet gate run <names> -- <cmd>` and the library a runner calls defer with exit 75 when a resource
  won't open in time.
- [`ratchet-live`](../../plugins/live/README.md) runs the frozen criteria whose command starts `live:<tool>`, which
  CI and `intent check` leave alone, under the tool's gates and lease, and signs one evidence event per criterion:
  retried before a fail is called one, compared with the commons' head, narrowed to what it read so a later
  revision that didn't touch those names carries it, and naming its screenshots by digest and by links pinned to
  their content in an artifact store (a repository pushed to, a forge's API, a directory, or a command). Criteria
  that need a person are listed for the user and left open. Gaps 34 to 36.

## Operator controls

What a person runs on a machine, on the fleet, and on a line of work. Each command is idempotent, and is what a
board calls through the core, as `ratchet` does.

| Command | Does | Plugin |
| --- | --- | --- |
| `pause [reason] [--stop]`, `resume` | This machine claims nothing new: its daemon starts no work run, `ratchet work` takes nothing; running sessions go on, or with `--stop` stop until resumed | `ratchet-ops` |
| `pause --fleet ...`, `resume --fleet [<pause>]` | Every machine, by a signed `ops.pause` from a seat holding `[ops] pause_by` (`refine`) or named in `pause_seats`; never a share | `ratchet-ops` |
| `holds [--json]`, `hold release <id> [--force]` | Every hold across work and sessions (held sessions, held claims on any machine, items that failed too often, questions, gates, budgets, takes, the pause): its cause, item, since, and what releases it. Releasing is retry-safe | `ratchet-session` |
| `notify [--once] [--dry-run]`, `notify test` | What waits on a person, sent once per key until its cause clears, through the machine's multiplexer (Herdr's `notification show`, Rex's OSC 777, tmux's `display-message`), a command, or nowhere | `ratchet-ops` |
| `status --machine [--json]` | The daemon, the pause and why, gates and leases, sessions and holds, the queue, this key's recent outcomes, and the tail of `serve.log` | core |
| `recheck <proposal>` | A `recheck` item for the author's voice: a sweep of every open item, not just the delta | `ratchet-ops` |
| `adopt <proposal> [--issue K]`, then `--accept <draft>` or `--checks FILE` | A member's own proposal brought into the flow: checks the `drafter` role writes from the issue, frozen by a member, bound to the proposal and every later revision of its line | `ratchet-flow` |
| `take <item\|proposal> [--lease DUR]`, `give-back <item\|proposal>` | A person does a line's work by hand: no machine takes those actions there; each push renews the lease, and giving back records a watermark, so signals before it don't count again | `ratchet-ops` |
| `review-only <proposal> [--off]` | By its author: reviews, and no agent round for the author | `ratchet-ops` |
| `skip <item\|proposal> [--undo]`, `now <item\|proposal>` | Nobody takes the item; or it goes past its waits now: the quiet window, the wait to ask a waiting agent again, and failures counted before it | `ratchet-ops` |

**The fleet's pause is a ledger event, not a file on the default branch.** A committed file would be reviewed and
visible, but it lands through the process it means to stop, so it waits on an approval or on someone who can push
past it; machines see it only by fetching that branch, which peers syncing over their daemons may never do; and it
says that someone could push, not who decided. A signed `ops.pause` reaches every peer in moments, names the seat
that decided, and is checked against that seat's capability by every reader, with nothing to land. What that
costs is gap 38: who may pause is each reader's check against its own `ratchet.toml`.

**Adoption** names a line of work, where an agent's intent names its share: a member's own proposal works under no
share, so `flow.adopt` records the author's seat and the branch the domain found, with criteria frozen as an intent's,
by a seat holding `refine`. Every proposal of that line is then bound to them by `obligation` events, signed by the
first clone holding `oblige` that sees it (an agent's proposals carry their share's instead, gap 17), and CI's per-check
jobs, `intent check`, `ratchet live` and the session self-check read them as they read an intent's. Obligations only close a
decision, so an adoption can make a proposal harder to land, never easier
([ratchet-flow](../../plugins/flow/README.md#adoption-a-persons-proposal-in-the-flow)). The line is the client's
grouping, though: gap 37.

Configuration is `[ops]` and `[ops.notify]` ([ratchet-ops](../../plugins/ops/README.md)), `[work] admit` (the
plugin `ratchet-work` asks before it claims; `ops` by default), `[session] pause_poll`, and `[serve] log_max` and
`log_keep`.

## Daemon sync

How the daemon keeps what peers send. These are the client's decisions (P315, P316, P318, P319, P321), built on the
kernel's waiting set and `arrange` ([formats](../../docs/formats.md) §3); a kernel promises nothing about them.

- **Taking an item.** `take()` keeps an item only at its own path, not held already, within the bounds for all and
  for the account that sent it. An event must be of this ledger, with its path's digest, and not refused already by
  what the kernel's precheck can read (a bad signature under a grant held here is never taken). A detail must be its
  path's digest under a purpose details are kept for (an evidence's detail, a ruling's reason, an obligation's
  question). The account is the sending key's member seat, whatever keys it signs with (P316).
- **Copies of one path.** At most `COPIES` (3) copies of one event wait to be tried, from every connection, and at most
  one from one account, so one member's forged copies can't fill the room the honest copy needs. The same bytes are
  taken once. Only a copy whose grant was held when it came counts as had: an unsigned copy never stops the daemon
  asking peers for the path (P313).
- **Batches.** What a connection sends waits in that connection's batch. A batch is merged alone once nothing has been
  taken from its connection for 2 s, or its first item has waited 30 s; and when the events waiting to be tried, from
  every connection, reach half of 512 MiB, the largest batch is merged. An `items` message that brings nothing
  taken moves no batch's quiet time. Merges are at least a second apart. A drain the kernel owes after a reload, or
  details kept back that may now be kept or dropped, are merged without waiting for any batch (P319).
- **A merge.** Each batch due is offered alone, in the order `arrange` gives, with a drain after each offer that admits
  when one is due (`drain_due`), and a drain at the end; then one new version holds what was admitted, and the hooks
  fire as after a sync. An event missing what it refers to waits in the kernel, under the account that sent it; a
  charter block held for a version this kernel lacks is kept in the store, at most 16 for one maker's seat, counted
  from the store at each reload (P318). A reply that arrives within 30 s without a pause of 2 s is one batch, so no
  event of a catch-up that holds all it names waits (P315).
- **Details.** A detail is kept once a stored or kept event names it by its body: a ruling's reason, evidence's
  detail, an obligation's question (its own or a proposal's), or the digest an unknown kind's body is given by. While
  a copy whose signature was checked, waiting to be tried or in the kernel, names it so, it is kept back, an hour at
  most; otherwise it is dropped at its batch's merge, so details nothing names hold no room. Which events name which
  details is indexed as events are taken, never read again from what waits, and pruned at each comparison. Details
  count toward no merge trigger (P321).
- **Bounds.** To be tried: 512 MiB, 64 MiB of it from one account. In the kernel: 10,000 copies and 512 MiB of
  charge in all, a share of 8 (1,250 copies and 64 MiB of charge an account), 3 copies of one id, and an hour, after
  which a copy is released. What would be admitted at once is never refused for them.
- **Reloads.** Every move of the store takes a copy of the ledger the core holds, advanced by what the move added, to
  know its members, and moves what waits in the kernel to it, oldest first (P312); a drain follows at the next merge.
  A copy stored at a path that the kernel doesn't admit counts as missing: the daemon asks peers for the path, and a
  copy the kernel admits replaces it (Two copies at one path, above).
- **Replies.** `give` sends events before details, so a detail comes after what names it, in messages of about 1 MiB
  of hex; an item alone goes in a message of its own. Messages are at most 16 MiB, so an item is at most 8 MiB less
  64 KiB: a larger one is neither sent nor taken, and travels only by the git remote.

## What is deliberately simplified

- **File keys** are person-signing at its lowest grade, K0 ([person-signing](../../docs/person-signing.md)), whether
  the core reads the file or the signer does; the signer limits what a key signs, and a key from its standard input
  is in no file, but there is no hardware key yet. Agents' shares are the only shares made.
- **Full-view slices by default.** Evidence names the whole proposed manifest (O3), so it counts only on exactly its
  tree. A seat holding `narrow/<kind>` can name what a run read instead, with `evidence run|record --reads <pattern>`
  (repeatable, or `--reads-from <file>`, or `reads` in the obligation's table), and its evidence then carries to every
  version where those names are unchanged: a rebase onto a moved `main`, or a revision that touched other files. How
  honestly a run reports what it read is the team's; a fail that carried wrongly is cleared by a marked set-aside.
- **State is loaded in full once per process**, and every run re-describes the plugins it uses. Across processes
  the store's bytes are cached, and so is each signature check, as a keyed record (gap 21, closed): a run checks
  only the signatures no earlier run of the same user checked. On 50,000 events a load took about 1.8 s on a
  laptop, checking every signature: 1.07 s of it signature checks, 0.35 s the rest of admission, 0.25 s reading
  objects from git (0.09 s through the cache), 0.08 s CBOR, 0.04 s listing. Advancing by ten new events takes
  0.05 s. `ratchet approve`, which loaded four times, took 7.8 s and took 1.9 s with the memo and the advance;
  `ratchet status` took 1.9 s and 1.7 s once the cache is filled. Kept checks, measured on a slower and noisier
  machine at 50,000 events: a load through the cache from 3.2 s to 1.8 s, `status` from 4.5 s to 2.6 s, `status
  <p>` from 4.4 s to 2.4 s and `approve` from 5.1 s to 2.8 s; at 10,000, `status` from 1.4 s to 0.74 s and
  `approve` from 1.7 s to 1.1 s. What is left is reading the store and the rest of admission, so the memo and the
  advance within a process stay. `cargo test --release -p cli --test scale -- --ignored --nocapture` measures it.
- **No strength report, no verdicts, no charter amendments** beyond checkpoints; one line followed.
- **Overlap by name**: a proposal lands onto a moved head only when no file it changes moved there, and nothing tests
  the merged tree before it lands; the check after landing finds a semantic conflict one landing late. Same files
  changed identically still count as an overlap, as the kernel's change requires.
- **What is missing** is the client's reading of the rule beside the kernel's decision, which is authoritative.
- **Plugins run as the user.** Keys stay out of their environment and messages, but it is no sandbox: a plugin can
  read a key file the user can, and reach the signer's socket, where it gets what the key's policy allows.
- **The daemon's framing is simple.** Messages are JSON and items go as hex; a binary framing would halve what
  items take. Items over 8 MiB less 64 KiB travel only by the git remote. Over TCP, peers need to reach each other's
  port, on a tailnet or a VPN; over iroh with no relay, one end of each pair must still be reachable at an address
  its ticket names, and only a relay (iroh's public ones or a team's own) gets two machines behind NATs to each
  other. Tickets travel by hand, in a team's chat; nothing finds a peer whose addresses changed but discovery, which
  publishes them to n0.

## Gaps the trial found

What a domain needed that the kernel or the text doesn't give. Those closed since say how.

**Closed in kernel version 2, for ledgers that move to it.** The kernel implements version 2, rules carried forward
(decisions P250 to P279): a decision holds every rule on its proposal's span, and a block's first pin judges each first
report again whatever the rule, and with the blocks below read as final. That closes a proposal carried out twice (round
3's R3: a landing above read a block below as unmatched that ended matched at its pin) and an orderer behind a charter
change landing past a tightened rule, an obligation or a seat's end it hadn't seen (H2). A trial ledger keeps version 1,
and both holes, until a charter block sets `kernel` to 2, judged under 1. Its genesis must list 2 (`[ledger] kernel =
[1, 2]` in `ratchet.toml` before `init`); one that lists only 1 moves by starting a new ledger. A new ledger lists `[3]`
by default, so it starts under version 3, which is 2 with a share's obligations added (gap 17).

1. **A commons can't start from an existing state.** Genesis gives every commons an empty manifest, so adopting
   Ratchet on a living repository takes an `uncertified` import block at the bottom of every chain.
2. **A body is at most 64 KiB, with a change inline** (formats §3): about 500 to 1,000 file paths. A first import
   takes several blocks, and a large refactor can't be one proposal.
3. **A proposal can't name what it came from.** A block has an outside id; a proposal has none, so its revision
   travels in an unknown-kind event whose claim must be checked against the tree.
4. **One key, several machines.** A grant has one chain; parallel signing branches it unless the transport
   serializes. Making a share is itself an event on the parent's chain, so shares contend the same way.
5. **"Missing" isn't something the kernel says.** A `Judgment` gives the decision and states, not which term failed.
6. **Genesis refusal has no reason.** `Genesis::read` returns `None`; the client guesses why. Closed in the kernel by
   `Genesis::parse`, which gives one of formats §9's typed reasons; `init` says it.
7. **Judging §7's two-waiver rule reads wider than it is**: the kernel applies it only to obligations on the charter
   commons.
8. **Seats' keys and capabilities aren't readable from the kernel**; the client decodes genesis bytes itself. Closed in
   the kernel by `Genesis::seat`, `rules`, `obligations`, `commons` and `manifest`, and `Ledger::grant` for any seat or
   share; `Charter::read` decodes nothing now.
9. **The kernel doesn't hold what is missing; the caller does**, though formats §3 says a kernel holds it. Closed in
   the kernel by formats §3's order of checks (a bad signature under a known grant is refused at once, never missing)
   and `Ledger::offer`, `drain`, `release` and `take_waiting`, with bounds the caller sets (each account a share of
   the totals); `State::load` and the daemon retry nothing.
10. **The author is the signer's voice.** The trial found this is half of "on behalf of": a share is its grantor's
    voice, so an agent working under a member's grant is that member for `apart: author`, enforced by the kernel. What
    stays missing is a human author whose work someone else, or another member's agent, proposes.
11. **Finality needs the charter's orderer**, and two checkpoint makers who can't see each other fork the charter.
12. **Flaky checks are permanent on a tree**: a fail stays current, and only a marked set-aside clears it.
13. **`seen` holds at most 64 events**, with no rule for what a landing cites past that.
14. **No deadline, no "lazy consensus"**, and no grant that ends at a time, until attested time (O11).
15. **The kernel admits unknown kinds from any key.** Who may emit a signal, and in what shape, is the client's
    allowlist and schema; a capability action for unknown kinds would let the constitution say it.
16. **Signals belong to no commons.** They are events nothing is judged by; whether a `signals` commons should hold
    them, with its own rule, is open.
17. **A share can't carry obligations.** An intent's frozen checks reach the agent's proposals only by `obligation`
    events someone with `oblige` signs after each proposal exists, so a proposal is briefly bound to less than its
    intent froze. Obligations a share's proposals must carry, checked by the kernel, would close it.
    **Closed by kernel version 3** (decisions P281 to P289, P323 and P324): a share lists obligations, and every proposal made
    under it, or under a share below it, carries them from admission. `intent ready` freezes the checks into the
    share it makes, and its maker names them; `intent bind`, the flow's binding hook for agents' proposals, CI's
    bind step and the defenses around who names a check first are gone, and a check's name counts only from a
    grant that wrote it into what binds the proposal. A ledger needs version 3 or later in force: new ledgers list
    `[3]` by default, the client refuses to freeze checks into a share under 1 or 2, and a ledger whose genesis lists
    no 3 needs a new ledger that does (O102). After round 1's attack (P356 to P361): a share's checks are defined on
    the one commons its capabilities name, and one naming several is refused; the client refuses under a version it
    doesn't implement; an intent made ready before this keeps its checks, shown as not on the share and run by CI
    where an `obligation` event bound them; a name from a share's maker counts only where its list binds; a summary
    reads the path's list once; and the daemon keeps a share's kept questions. After round 2 (P364 to P368): a name
    counts only for the share or `obligation` event it was given for, from its signer, read where the states shown
    were made; an `obligation` event a revocation dropped binds nothing in the client either, so a new binding
    signs; CI runs only the checks that bind, and the flow says when a share's listed checks bind nothing (another
    version, or a change outside their names); a summary indexes its list and evidence by obligation; and a share
    draft is refused in one order, a capability without a commons naming every one. After round 3 (P399 to P402):
    a key's work is signed only under its newest share, never falling back to an older one, and a freeze that would
    let a key's work shed another live share's checks is refused, so a second `intent ready` for one agent key can't
    move its first intent's work off its checks; a member's sync says when a proposal's key holds another share whose
    checks don't bind it; a landing, and so a name and a share's binding, is read where the kernel lands it; a name
    comes only from a definition touching the change; and a share's definitions are read as it is planned. After round
    4 (P409 to P417): what a key's shares carry is read off their paths, the newest is the one admitted last, never
    the one claimed last, a cut or ended share counts for nothing, each refusal names a remedy that works, and a
    member's sync says when an agent's key is stuck; `prove` anchors a landed decision at its landing report; and a
    share may sign a share only where the kernel lets it. After round 5 (P418 to P422): a key's newest share is the one
    no other of its live shares names, and of several made beside one another, the one carrying the others' checks,
    so no claimed time chooses; a share names every live share of its key through `seen`'s cap; `ratchet
    unshare` revokes a share in a key's way, the first remedy each refusal names where it frees the key; and each newest
    share that was cut is noted as one run out is. After round 6 (P423 to P428): an `unshare` fits in a body or is
    refused naming `--honor own`, and is signed under a grant above the share; what a key's shares name is read in one
    walk; of several newest, none is taken where one run out carries more or where they differ in anything P425
    lists; and a share names its key's newest cut shares. After round 7 (P429 to P438): a cut share never blocks a
    key's new share, and the rest of `seen` comes from the frontier; only an intent naming a share records it; reach
    walks only the shares' own ancestry; capabilities compare as a set; a sync names only the checks nothing bound;
    each refusal names only remedies that free the key; a draft notes every older share it leaves live; and newest
    shares under different seats split the key. After round 8 (P439 to P444): a share supersedes only its own seat's
    shares, and a key speaks for the seat its machine names (`ratchet key seat`), so no other seat's share takes it
    or holds it; a sync reads every key's shares in one pass and one reach; a refusal's remedies are tried off that
    reach; past 64 newest the refusal names a plan whose revoking frees the key; past the cap a share names the
    frontier before the key's older shares; and the round's blind readings are worded as the code reads them. After
    round 9 (P445 to P454): a sync's reach keeps each share's names among its own key's shares; a key's seat setting
    belongs to a ledger, `RATCHET_SEAT` is read wherever the setting is, and the seats file reads as people write it,
    under a lock; another seat's share is noted once in a clone, by whichever command first sees it; a member's
    `unshare` signs under its seat whatever its setting; each refusal names what is true of its remedy, every id of a
    plan included; a key's other shares are read per seat; and the blind readings and the compare's are worded as the
    code reads them. A member's own work still runs under no share (gap 37).
18. **A key beside someone else's code.** A key in a process's environment, or in a file its user can read, is
    readable by any process of that user, so running a proposal's code (`evidence run`, `intent check`, `finding
    repro`) next to a key exposes it. `intent check` and `finding repro` refuse when the key came from the
    environment; the rest is where they run. On GitHub that is closed for every frozen check and reproduction, as
    for `tests`: each runs as a job of the unprivileged workflow, listed by a job that runs none of the pull
    request's code, and the guarded workflow signs each job's conclusion, found by a name it computes itself. What
    stays open is that a check still runs the pull request's code, which can make its own check pass (only key
    exposure is solved); that a check whose obligation isn't bound when the guarded job runs, or that the plan
    listed before its intent reached the remote, is passed over or `unable` until the workflow runs again; and, off
    GitHub, a key file the user's processes can read. The signer closes the key's half: held there, from its
    standard input, the key is in no file or environment that code can read, and what code beside it can have signed
    is what the key's policy allows, with rulings and charter changes waiting on a person. It doesn't close the
    other half: code that reaches the socket can ask for anything the policy allows, as CI's evidence for any
    proposal, and can branch the key's chain. Kernel support would narrow that: a share bound to one proposal, so a
    check's key signs for nothing else.
19. **Evidence can't say "on the proposal's tree" for a landing.** At a landing the kernel judges the decision on
   the landed tree (judging §7), and evidence on the whole proposed tree counts only there (§3). A team that accepts a
   proposal's own tests for a landing onto a moved head, and checks `main` after, has no way to say so: only evidence
   that narrows what it read carries. An obligation whose evidence is judged on the proposal's own version at landing
   would say it, marked as such; until then the trial lands onto a moved head only where evidence carries.
20. **A signer sees digests, not decisions.** A ruling names its target and its reason by digest, so a signer that
    holds no ledger can show "approve proposal 1a2b3c4d5e" but not what that proposal changes, what its evidence
    says, or why. Showing the decision, as a phone signer would (person-signing §5), takes the ledger, or a proof of
    the target the signer can check alone; nothing in the formats carries a ruling's context to a signer.
21. **A ledger can't be kept between runs.** `Ledger` can only be built by admitting every event, each signature
    checked again, so no process starts from what the last one admitted. Any one of these would let a client keep
    it: `Ledger` written to bytes and read back (`to_bytes`/`from_bytes`, bound to the genesis and the set of event
    ids, so a reader checks it holds what the store does); or an admission that takes an event's id as already
    verified (`admit_verified(wire, &Verified)`, with `Verified` made only by the kernel's own check, as
    `Event::verify(wire, &key)`, so a client can check signatures in parallel or keep a keyed record of which it
    checked); or `admit_many` that checks a batch's Ed25519 signatures together. The first ends the cost, the second
    divides it by the cores, the third roughly halves it. Admission order also isn't the kernel's: a client offers
    events sorted by claimed time and path, the kernel admits each once everything it names is in, and readers that
    take the first of something read that order; which share of a key is its newest no longer does (decisions P418). Closed in the
    kernel by kept checks (formats §3, Kept checks; decisions P290 to P298): `Ledger::admit_verified` and
    `offer_verified` take a `Verified` in place of the signature check where it is of the bytes and their grant's
    key, either a check the kernel made apart (`Verified::check`, on any thread) or a keyed record of one under the
    caller's secret (`Verified::recorded`); the client keeps a record of each check under a secret in the user's
    config directory, so a command checks only what is new, at 50,000 events `status` from 4.5 s to 2.6 s. The records
    are sealed under the secret, so whoever writes the cache without it adds nothing a load reads: each change costs a
    check of each signature once, and a lock held costs each load while held at most a second and every signature
    checked (decisions P342, P397). No answer of the kernel changes, and the order
    stays the client's. The first option was rejected as trusting the file for
    every answer, the third as halving the cost at best with a check sound only up to a chance.
22. **A session is not a grant.** Every session an agent's machine runs signs under the one share its key holds, on
    one chain, so two sessions at once contend for it (gap 4) and nothing on the ledger says which session signed
    what. Claims and questions carry the session's id in their bodies, which anyone can write. A share made per
    session, scoped to its item and ending when it does, would say it, if making one weren't itself an event on the
    granting member's chain for every session.
23. **The ledger can't forget.** A blocked session's question, on the default channel, is text in an event that
    every clone keeps for good, as is its answer: conversation, which [building on](../../docs/building-on.md)
    keeps out. The trial bounds it (2,000 characters) and lets a team send questions elsewhere (Linear); a detail
    that may be dropped once answered, its digest kept, would let a question travel by the ledger and not stay in it.
24. **A hosted agent has no key.** A hosted agent's work arrives as a branch the runner fetches; the runner's key
    (the agent's share on that machine) proposes it, so the ledger says the share's voice made work that someone
    else wrote. That is "on behalf of" again (gap 10), from the other side: the agent that wrote it can't sign, and
    nothing binds the branch to the hand-over.
25. **An approval can't be withdrawn.** A set-aside of a ruling counts for nothing in `none` and changes no count
    or `by` (judging §4), and nothing undoes a set-aside, so a member who approved and changed their mind can only
    veto, which only a member who may set it aside clears. GitHub lets a reviewer move from approving to requesting
    changes and back; mirrored, the first move is a veto and the move back can't be. A ruling that withdraws its own
    maker's earlier ruling on a proposal (counting for nothing from then on, for that voice only, and itself
    withdrawable) would mirror it.
26. **A rule can't tell how an approval was signed.** A mirror key is a share under the member's seat, so its
    approvals are the member's voice, as they must be; but a rule can't ask for one approval a person confirmed
    beside mirrored ones, since it reads seats, not grants. And a signer can't know which program asks it: a
    policy that let "the mirror" sign unconfirmed would let any process of the user. A share that holds a ruling
    only with a confirmation the kernel can check (a person-signing grade, person-signing §3), or rule terms over a
    grant's kind, would let a team say "mirrored approvals count, but not alone".
27. **Outside time.** A quiet window, a settle wait and a signals event's watermark (`read_to`) are the poller's
    clock and GitHub's timestamps, which the kernel never reads; a member's poller could claim any watermark. They
    only make work, so a wrong one costs a round or delays one; a watermark the kernel could check waits on attested
    time (O11), as gap 14 does.

28. **A finding doesn't say what it asks of a person.** A question for the human, something to look hard at, or
    something out of the ordinary is a free-text `category` on a finding, which the GitHub brief maps to its
    sections by configuration; nothing checks that reviewers use the words the configuration names, so a finding
    can fall to a collapsed section. A closed list in the finding's schema, as `severity` is, would make it
    checkable.
29. **A finding's lines don't follow the work.** `path` and `lines` are as they were on the proposal it was found
    on, and are carried unchanged to every later proposal of the line it binds, so an inline comment on a revised
    head can point at a moved line. An anchor that survives a revision (the blob and its lines, or a digest of the
    lines' text) would let a reader find them again or say they changed.
30. **A seat has no outside identity.** Asking a person to review, excluding the author and naming an owner need
    GitHub logins, which the ledger neither holds nor signs: they come from a `logins` table in a configuration
    file, which anyone who can edit it can point elsewhere. Requesting a reviewer decides nothing, so this is safe,
    but a signed binding of a seat to an account would let a reader trust it.
31. **A member's machine signing on an outside trigger looks like the member.** Mirroring an approval made in
    Linear, a member's machine signs the intent with the member's key because their Linear user commented; the
    kernel sees the member's signature either way. Nothing in the formats says "signed by this member's machine on a
    rule" apart from "signed by the person", and no grant narrower than `refine` on a commons can be given to that
    rule: a share holding `refine` for one intent, or a mark on a signature naming the policy that made it
    (person-signing's grades), would let a reader weigh such a freeze for what it is.
32. **A freeze isn't held to its draft.** The kernel admits an intent whatever criteria it names. That a freeze keeps
    every check of the reviewed draft, or names in `dropped` what it left out, and that a review only added and
    tightened checks, are the client's rules; a reader can recheck them from the drafts' digests, but a constitution
    can't require them. A kernel rule over unknown kinds (gap 15) could.
33. **A plugin's kind can't carry a detail.** The store keeps content behind digests only for the kernel's own
    purposes (an evidence's detail, a ruling's reason, an obligation's question). A draft's checks and plan are held
    by digest, their text in the clone that drafted them and in the tracker, so a member on another machine freezes
    a draft only with its checks file in hand. A detail purpose for plugin kinds, opted into in the constitution as
    `store_content` is, would let the text travel with the draft.
34. **A live check reads what no commons holds.** It reads the running system: the stack's images and data, a
    browser's version, the accounts it signs in as. Formats §8 can say that only by `unpinned`, which never
    carries, so `ratchet live` names only the tree's slices it read and treats the environment as outside them, as
    CI's evidence treats its toolchain. A slice of a named outside input, as a digest of the stack's images and
    lockfiles, would let a change of environment stop a pass carrying the way a change of the tree does.
35. **A fail can't say it isn't the change's.** A fail on a proposal counts the same whether the commons' head fails
    too. `ratchet live` runs the head and records "pre-existing" or "regression" in the detail, then signs `fail`,
    current until what it read changes or a marked set-aside, or, configured, `unable`, which counts for nothing
    and leaves the obligation unmet. Evidence relative to a base, judged as "not a regression", needs the kernel to
    compare two versions' results.
36. **Retries and deferral leave nothing the kernel reads.** One event per criterion: the attempts before a pass, a
    flaky pass, and a run deferred for want of a slot are in the detail or nowhere, and a pass after a failed
    attempt counts as fully as a clean one. Gap 12 is the other half: a fail, once signed, stays. A result a rule
    could weigh, or an outcome for "passed on a retry", isn't in the formats.

37. **An adoption binds a line the client draws.** A member's own proposal works under no share, so `ratchet adopt`
    names its line by the author's seat and the branch the domain found, and its checks reach each proposal of the
    line by `obligation` events signed after the proposal exists (the window gap 17 closed for shares). Nothing the
    kernel reads ties a later proposal to the adoption: one proposed from another branch is another line, and carries
    none of it. Obligations a member's own work must carry, bound to an intent the kernel reads (as a share's could
    be), would close it.
38. **Who may pause the fleet is the client's.** `ops.pause` is a kind the kernel admits from any key (gap 15), so
    each machine checks its signer's capability (`[ops] pause_by`) and the seats its own `ratchet.toml` names;
    machines whose files differ disagree on whether the fleet is paused. A capability action for a kind of the
    process layer, checked by the kernel, would make it the constitution's.
39. **A pause stops runners, not keys.** A fleet pause is honored by every machine that runs `ratchet-work` and
    `ratchet-session` with `ratchet-ops`; an agent already running, or a key used by hand, still signs and
    proposes, and the kernel counts it. A grant suspended by an event until another lifts it (a share's, or every
    share under a seat) would make the kill switch bind the keys themselves; today only ending a share does, for
    good.
40. **The author's decision binds nothing.** A `review.decision` (fix, defer, won't fix on a finding that doesn't
    block) is an unknown kind the kernel admits from any key; that it counts only from the voice of the finding's
    line, and only the first, is the reader's rule, as for every process kind (gap 15). It clears nothing, as it
    must; but nothing in the formats lets a rule see that the author declined a finding with a reason, so a human
    reviewer's approval is the only place that judgment lands. A ruling-like event an author may sign on their own
    work, counted by no rule but checkable by its kind and its target, would let a constitution name it.
41. **Where a finding is isn't checkable.** `where` (on the delta, on code an earlier round changed, a first-round
    miss) comes from the reviewer's machine diffing the revisions by line; a change in the formats names files and
    digests, not lines, so a reader can recheck it only by file, and a finding's lines don't follow the work (gap
    29). Scoring first rounds by their misses rests on the reviewer's word for where each later finding was.
42. **Verification and batching are the reviewer's report.** A finding's `verdict` and the reproduction behind it
    are what the reviewer's verifier role said, rerun on the reviewer's machine; only CI's `repro` evidence is
    checked by anyone else. And that a round left a pass due (`then`), which holds the author's work until it
    answers, is a field of a `round` event anyone who isn't the author can sign: it only makes work, but it can
    delay it. A pre-existing CI failure is read from the forge by the signals poller, and counts for nothing in the
    kernel either way (gap 35).
43. **A sandboxed agent can't reach its runner.** An agent that sandboxes itself (Codex's `workspace-write`) writes
    the worktree and nothing else, so `ratchet session report` (which writes the session's directory under the git
    common dir), a commit (the common dir's objects) and a push (the network) need the sandbox widened by config.
    Widening it to the session's directory lets the agent touch the files the runner made read-only for it. A report
    that reached the runner by something other than a file the agent writes, as a socket the runner listens on, would
    let the sandbox stay narrow.
44. **An agent's budget is counted per clone.** `agent-codex`'s daily cap of runs is the core's `kv`, which is one
    clone's: two clones on one machine, or two machines on one account, each count their own, and the account's
    real limits are only known after a session records them (or by asking the app server). A budget shared by a
    team would need a count every machine reads, as `ratchet-gate`'s slots are for one machine.
45. **A hosted agent's interface is assumed, not tested.** `agent-linear` is written from Linear's public GraphQL
    schema as known (`delegate`, `agentSessions`, their `activities`) and tested only against a fake; which session
    is the agent's for a hand-over is matched by agent, issue and time, and the branch it produced by an attachment's
    metadata or the issue's branch name. Each document can be replaced from config, but a hosted agent's result
    naming the commit it produced, which the runner could check after fetching, would make the match exact.
46. **A board shows what plugins say.** The core checks a panel's shape (`docs/plugins.md` §13a), never its truth: a
    row saying a claim holds or a pull request's checks pass is its plugin's word. An action still goes through the
    core, so nothing is signed on a panel's say-so, but a panel that misleads can lead a person to approve. A panel
    could cite the events its rows come from, for the page to check against `status`; none does yet.
47. **Who a line waits on is inferred.** The kernel says what is missing (an obligation's evidence kinds, a count of
    approvals apart from the author), not which person is asked. The board's "a decision by someone other than dev/a"
    is the seats that may approve, less the author; a team's reviewer rota or an owner per path isn't on the record
    (gap 30), so "which person" is only as narrow as the constitution makes it.
48. **A page's yes isn't a signature's.** An action's confirmation is the page's own dialog, and any process of the
    user that reads the 0600 token file can act as the page. The token keeps other sites out, not the user's own
    processes, which could run `ratchet` themselves. With the signer (`--signer`), a ruling still asks the person in
    the signer's own dialog; with a key file, the board's POST is the last question asked.
49. **The daemon's sync is bounded, not settled** (Daemon sync). What remains open:
    - A reply is one batch only by timing: a peer that pauses 2 s, or takes over 30 s, splits it, and the parts are
      recovered at later comparisons. Set reconciliation gives what one side lacks range by range, so only a real
      batch boundary (a `more` mark on `items`) would make the batch the reply itself.
    - Members acting together, `share` (8) or more of them, can fill the kernel's totals, and four can fill half of
      what waits to be tried, which merges the largest batch at once: then no copy that would wait is kept, and a
      long reply may be cut, though what is admitted at once is never refused.
    - The charge (1,280 for a copy, 160 for each reference) is measured on the reference kernel's memory: each kernel's
      constants are its own, so the daemon's bounds bound another kernel's memory only as well as its charge does.
    - [decisions](../../docs/decisions.md) O100 (bytes naming the ledger id where it is no reference: missing, never
      kept waiting, or not an event) and O101 (the reasons as vectors a second kernel is checked against).

## Tests

All offline: git repositories in temp directories with a bare local remote; GitHub and Linear through fakes that
record each request; a feedback API and the intake on localhost. No real API, remote or token.

```
cargo test --release                # the whole workspace: it builds every plugin and the fake one these tests start
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

| File | Covers |
| --- | --- |
| `crates/client/src/tests.rs` | Rules and capabilities as the kernel reads them, the default constitution as a genesis, schemas, JSON and CBOR, HMAC against RFC 4231, namespaces, union in either order |
| `crates/cli/tests/e2e.rs` | Init, propose, failing and passing CI, approvals that count and don't, land and fast-forward, proofs; sync in both orders; two CI clones at once |
| `crates/cli/tests/cli.rs` | A merge on the host observed `matched`, a push past the process `uncertified`, a flaky fail set aside, keys out of repositories, a refused constitution, a large tree |
| `crates/cli/tests/signals.rs` | GitHub signals through a fake: a failed check waiting for the quiet window and the head's other checks, advisory and ignored checks, the author's machine taking the work and another's not, an item counted once; people's comments and a review's lines as one round, never a bot's, the agent's or marked output; a conflict once per base; an unanswered blocking thread; a label's sweep; a question's reply, by marker or a team's classifier; suggested edits as a mechanical round and the next review sized so; causes on the event and the round; a watermark answering what came before; sources turned off reading nothing; no text or login in the ledger, and no decision changed |
| `crates/cli/tests/approvals.rs` | GitHub approvals per team: a member's own approval of the exact head mirrored as their voice, and not one of an older commit, someone unmapped's, or the member's own work's; landing by `ratchet land` as a fast-forward to the head; a later request for changes a veto that approving again can't undo, a dismissal only said; `off` reading nothing; `reflect` posting one COMMENT review and never an approval; through the signer, the member's key refused without their yes and a mirror key's grant signing approvals unasked and refused a proposal; a merge on GitHub onto a moved main recorded as the landing only where the kernel matches it |
| `crates/cli/tests/github.rs` | Status and comment request shapes, the guard, a run from another path or head, after-sync dispatch |
| `crates/cli/tests/github_surface.rs` | The review surface through a fake GitHub: a dry run writing nothing; the brief's sections from real findings and a round, one COMMENT review with the blocking finding on the diff's right side and the head read again before it, the lineless one only in the brief, labels added and removed, contexts, a covered area asked again after new commits; a rerun writing nothing; a moved head getting no review; a finding answered, so the brief edited, a note posted and the earlier one minimized, the thread replied to and resolved; marked replies kept to one; reviewers picked the same way twice, the away skipped for a backup; labels checked and created |
| `crates/cli/tests/ci_jobs.rs` | A job per check on GitHub: the plan's matrix for an intent's checks and a finding's reproduction; CI signing each from a fake run's jobs, passing, failing, missing, named twice, impostors named like a check, another run's, cancelled; a reproduction that never reproduced; a run of another workflow or head signing nothing; a changed test workflow, or one without check jobs, signing `unable` |
| `crates/cli/tests/linear.rs` | Keys from branches and by hand, the exact GraphQL requests, Done on a landing |
| `crates/cli/tests/intake.rs` | Intake against a fake Linear that keeps state and Python stand-ins for agents: the configured query, a blocked issue passed over, a start cut short finished and not redone, another machine not taking it again, the drafter reading the rendered issue, a reviewer tightening and one that drops a check refused, a seat without `refine` refused, a member's removal needing `--allow-removal`, the freeze; the owner's own comment naming the draft freezing on their machine and others' or a stale one's not; the key from a command; no drafter leaving it to a person; parallel reviewers folded; a drafter answering later |
| `crates/cli/tests/protocol.rs` | The fake plugin as a process: describe and its version, missing and slow plugins, declared commands, drafts refused by schema and constitution, keys kept from plugins, hook order |
| `crates/cli/tests/prepush.rs` | The pre-push hook through a real `git push`: proposes and syncs, idempotent, never blocks, leaves another hook alone |
| `crates/cli/tests/sources.rs` | The Python feedback source: idempotent pulls, a schema refusal, an unconfigured seat ignored, the HMAC on push, `signal-added` order |
| `crates/cli/tests/copies.rs` | A member who can push: a forged copy ground to sort below an honest event, and an agent's, judged by the share's key; a forged detail; events dropped from the remote; each put right by the next sync and pushed back; joins in any order agreeing, and two forgeries keeping the lower; a clone that only saw the forged copy put right by a peer's daemon |
| `crates/cli/tests/serve.rs` | Daemons on loopback: a proposal and an approval carried both ways with no remote between them; strangers and another ledger told only `refused`; a relay in between reading nothing; an unsigned copy sent ahead of an event, paths in capitals or with a space, a detail that isn't its digest's and a genesis not kept, and the honest copy kept after; a copy under a grant nobody here holds not stopping the daemon asking another peer for that event; junk and silence before proving dropped; strangers holding connections open while the daemon's own dial goes through; a restarted peer back at once, and a second machine on one key dialed again after it restarts; one daemon per clone; a store read only at canonical paths; peers found by tag through a stand-in `tailscale`; the remote synced; work slots one run at a time; an agent's proposal reaching a member's clone by peers already carrying its checks, with nothing signed for it there; two stores of 5,000 paths differing by five agreeing in about 13 KB of comparing, counted by both ends; a machine meeting its own key on another warning once. Over iroh (`tests/serve/over_iroh.rs`, loopback only, no relay, no discovery, no port mapping): two daemons gossiping by ticket, each peer's transport and node id in the status; TCP and iroh side by side on one daemon, a proposal carried from a TCP peer to an iroh one, and a TCP-only daemon saying why it doesn't dial a ticket; a node offering only X25519 with ML-KEM-768 finishing QUIC's handshake; a stranger that is a valid iroh node told only `refused`, another ledger not finishing the handshake; a restart keeping its node id (key file at 0600, refused at 0644) and the old ticket reaching the new run; `serve ticket` into another clone's peers file, dialed while running, replaced and removed, refused as not a ticket and in `ratchet.toml`; junk and silence on the stream dropped, a connection that opens no stream dropped, another ALPN unanswered, and strangers holding connections proving themselves while the daemon's own dial goes through |
| `crates/cli/tests/serve_batches.rs` | The daemon's batches (round 4's attacks): another peer's trickle not splitting a reply of 3,000, kept in one version; empty `items` holding back no drain; a junk copy keeping no details, and a detail a signed waiting copy names kept with it; one account's forged copies leaving room for the honest one; a reply giving events first and no message past the limit |
| `crates/cli/src/serve/ticket.rs` | Tickets read back as written (IPv4, IPv6, a relay, a node id alone) with only shell-safe characters; what isn't a ticket refused: TCP addresses, capitals, short ids, bad base32, unknown versions and records, a relay that isn't a URL |
| `crates/cli/tests/scale.rs` | A state advanced by new events, a command's approval, an event waiting for one held back and then taken, the same as a load of each version; rounds of events claiming times before, between and after those held, two in one millisecond and later ones on a chain claiming earlier times, put where a load puts them; a version that drops a path loaded in full. Ignored: the timing of a load and of commands on 10,000 and 50,000 events |
| `crates/cli/src/serve/recon.rs`, `crates/client/src/cache.rs` | Reconciliation to its end between sets of 50,000 differing by 2 to 200 paths, sets far apart, messages past their bounds refused; git's blob ids, and cache entries that don't match theirs or are cut short passed over |
| `crates/cli/tests/board.rs`, `crates/cli/src/board/` | The board: the core's panels and a fake plugin's composed, a refused panel and row noted, a link that isn't one dropped, the plugin's signing refused while it answers, order, hiding and filters; the page and its reads from loopback, a rebound `Host` and another site's reads refused, the token at 0600; actions refused without the token, the header, the `Origin` or a JSON body, a preflight unanswered, undeclared actions and values no row offered refused, a declared one run and logged, a read-only board running nothing; an approval through the core; the shipped plugins' panels against fakes, a claim given back; the daemon serving it; the page naming only embedded assets, with no inline script or style |
| `crates/cli/tests/work.rs` | The work runner: the agent taking only its own intent, a reviewer the review and never its own voice's work, the team's command run with the item's fields, a finished item not taken twice, two machines that claimed one item unseen agreeing on its holder, a run's environment only the identity's and `[work] env`, and an item waiting on its agent taken again with its handle, never failed |
| `crates/cli/tests/mux.rs` | `ratchet mux run` through the binary, against fakes of tmux, Rex and Herdr that record their arguments: the exact commands each gets, the command's status passed on (0, 3, a signal), a person closing the session told apart (129), `work run` through it, refused labels, a foreign session never closed, kept sessions, worktrees made and removed, the backend chosen; and a real tmux on a server and socket directory of its own |
| `crates/cli/tests/agents.rs` | Two agents on one role through the binaries: `agent-codex` against a stand-in Codex and `agent-command` against a stand-in script, both ready in `session doctor`, each run in turn in its own worktree in the fake tmux, both answers kept with each one's usage |
| `plugins/agent-codex/tests/codex.rs`, `plugins/agent-command/tests/commands.rs`, `plugins/agent-linear/src/lib.rs` | Codex's unattended launch, a resume by the session it recorded in the worktree, login, limits from its session files and its app server, the threshold and the daily cap, tokens, and a read-only ask held to a schema; a command agent's templates and groups, its check three ways, a usage parser, an ask answered now and later, a hosted one's commands; a Linear agent delegated, polled (running, waiting with its question, done with a branch and text), prompted in its thread, stopped, and asked a text role's task answered later, through the HTTP fake |
| `crates/cli/tests/session.rs` | The session runner through the binary, against a fake agent plugin (`fake_agent.py`, local or hosted) and the fake tmux: an author's private branch pushed and torn down, settings and charter rendered read-only, the prompt sent again, restarts then a hold that closes the item until released, the memory of earlier attempts, a question on the ledger answered and typed in, a deferral until a gate opens, a dirty worktree held, the self-check refusing `ready` until a frozen check passes, the cap on sessions, an agent not ready and one out of budget, a hosted agent from hand-over to a fetched branch, Linear as the ask channel (in-process, through the fake), a role with no agent, a drafter named like any role and asked through its agent plugin, answering later, and a pause that stops a running session until it is lifted |
| `crates/cli/tests/attacks.rs` | Participants with plugins of their own: an agent's own intent dropping no checks, a reviewer's share binding checks first and not naming them, findings two reviewers made unseen kept apart across a revision, checks refused with the key in the environment |
| `crates/cli/tests/signer.rs` | The signer in a thread on a temp directory's socket: an approval signed through it only once a stand-in dialog says yes, and pushed with compare-and-swap; CI's signer, through a key file naming it, signing evidence and refusing another kind; refusals of a kind not allowed, another ledger, bytes the kernel can't read, another purpose, a ruling unconfirmed or unanswered; one question for a decision signed again; the socket 0600 in a 0700 directory, and a directory others may open refused; a daemon proving itself to its peer with a handshake the signer signed, and handshakes for another key or ledger refused (Unix only) |
| `crates/cli/tests/triage.rs` | The triage source against a stand-in command printing customer text: none of it in the ledger's bytes, values off their lists as `other`, unreadable items skipped and counted, a problem linking two signals to an issue the intent then names |
| `crates/cli/tests/review.rs` | Review: a reviewer granted `oblige` alone, the author refused its own review, a blocking finding closing the decision, the reviewer unable to clear it, the round, the finding bound again on a revision, the queue and a scoped round's delta, CI's reproduction clearing it, the landing |
| `crates/cli/tests/onto.rs` | Landing onto a moved head: two proposals from one base on disjoint files landing in either order, the second `matched` and its commit exactly the head with its change; overlapping ones refused with the names, identical changes included; a pass on the whole proposed tree not counting on the landed one; `--ff-only` and `fast_forward_only`; the check after landing reporting a broken main and the landing that broke it, and a later pass clearing it; two landings racing, both on the chain |
| `crates/cli/tests/narrow.rs` | Narrowed evidence: CI's pass on `src/*` carrying to the proposal rebased onto a moved `main`, and not past a change under `src/`; a seat without `narrow/ci` refused |
| `crates/cli/tests/checks.rs` | Frozen checks: criteria with the intent, the agent unable to bind or drop them, bound on a member's sync and again on a revision, CI running a check's command, the author's inspection not counting and another member's counting |
| `crates/cli/tests/flow.rs` | The whole flow: signal, issue, intent, agent refused without and outside its grant, CI, the grantor's approval not counting, land, Done, the signal resolved |
| `crates/cli/tests/live.rs` | Live checks through `ratchet`, against stand-in scripts for a stack and a browser runner: CI's `intent check` skipping a live criterion and `live check` refusing a key in the environment; the plan; deferred (75) while another process holds the only browser, run once it is gone and its slot reclaimed, under the gate's port and the lease's slot; one event for the one criterion run, naming its reads and its screenshot's digest and link, kept in a local bare repository; a docs-only revision carrying it with no run; a regression failing twice and passing on main, then not run again; a flaky pass on its retry; the lease down with its cleanup told the slot's name; `gate run` passing on its command's status and deferring when full |
| `crates/cli/tests/ops.rs` | Operator controls, against stand-ins for a notifier, tmux, Herdr and Rex's terminal: a machine's pause and the fleet's, refused from a share and CI's seat, which lacks `refine`, honored after a sync and lifted; `status` and `status --machine` saying why; a line taken by hand, refused to another, given back, renewed by a push; skip and its undo; review-only by its author alone, keeping the author's round; a recheck asked once; an item that failed too often listed by `holds` and released by a person's `now`, again harmlessly; notifications once per key, again after their cause cleared and came back, a dry run sending nothing, the last mile once reviewed and CI passed; the daemon starting no run while paused, its log stamped, notification passes, and runs once resumed; `adopt` from a checks file, again binding nothing new, a revision bound, a share refused, and from a stand-in drafter's draft frozen by a member. `crates/cli/src/serve/log.rs`: lines stamped and rotated |
| `plugins/gate/tests/gates.rs`, `plugins/live/tests/store.rs` | Gates and leases through the library (`plugins/gate/README.md`); artifact stores: a directory, a local bare repository, a forge's API through the HTTP fake, a command |
| `crates/cli/tests/templates.rs` | `plugins new` in Python, TypeScript and Rust; the Python and TypeScript handshakes, and a new Python plugin through the core |
| `crates/cli/tests/pipeline.rs` | The brief and respond pipelines through the binaries, against `fake_agent.py` and the fake tmux: two reviewer roles at once merged into one list, a nit dropped and a shared finding kept once at its higher severity, the verifier's verdicts, a confirmed high blocking and the unverified mediums asked; the author's decision refused from a reviewer, on a blocking finding and without a reason; a respond round's items in the configured order, replies through a stand-in reply command, its decision recorded once, its head proposed, the watermark moved; the re-brief on the delta, the decided finding not raised or asked again, a first-round miss counted and not asked; the second opinion due and the author's work batched until it answers; a round that changed nothing held |
| `crates/cli/tests/signals_base.rs` | A failed check against the base's current head through a fake GitHub: failing there too, pre-existing and no round; passing there, a round; no result there, a round by default and none with `base = "passed"`; the base turning green making the head's failure a round |
| `plugins/*/tests/describe.rs`, `plugins/github/tests/workflow.rs` | Each plugin's handshake as a process; the rendered workflows, the plan and check jobs and the per-check signing step included |
