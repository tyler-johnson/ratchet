# `ratchet`: the first trial of the software domain

Status: a trial. Not normative. Nothing here changes the kernel or what the documents in `docs/` say; it is
one way to build the software domain on the kernel's public API ([building on](../../docs/building-on.md)), made
so a small engineering team can try Ratchet on a real repository with git, GitHub and Linear, and find out
what a domain needs that the kernel or the text doesn't give. Those findings are the last section.

What it is, in the words of [any project](../../docs/any-project.md):

| Engineering word | Kernel | Here |
| --- | --- | --- |
| Baseline | Commons | A git branch, `main` by default |
| Change | Proposal | A commit against the branch's head: the change from the head's tree to the commit's |
| Check | Obligation, evidence | `tests`, whose evidence of kind `ci` must come from the seat named `ci` |
| Review | Ruling | `ratchet approve`, a signed event. **A GitHub review is not a signature** |
| Merge | Decision, block | `ratchet land`: a block reported when the decision is open, then a fast-forward |

There is no server. Events live in the repository's own git objects, under `refs/ratchet/events`, and travel
with `git push` and `git fetch` to whatever remote the team already has, GitHub included.

## Build

```
cargo build --release -p cli          # target/release/ratchet
cargo install --path crates/cli       # or onto your PATH
```

`ratchet` shells out to the `git` binary, which must be on the `PATH`. It runs on Windows (with Git for
Windows) and Linux.

## Quick start for a team

### 1. Keys

Each member, and once for CI:

```
ratchet key new                 # writes <config>/ratchet/keys/default.key and prints the public key
ratchet key new --name ci       # CI's key, made by whoever sets up CI
```

The config directory is `RATCHET_CONFIG_DIR` if set, else `%APPDATA%\ratchet` on Windows, else
`$XDG_CONFIG_HOME/ratchet` or `~/.config/ratchet`. A key is never written inside a repository; `key new`
refuses. Pick a key with `--key <name|path>`, `RATCHET_KEY`, or `--key-env <VAR>` for a key held in an
environment variable (CI's). Use each key from one clone: a seat has one chain of events, and signing from two
clones that haven't synced branches it (see "Storage and sync").

### 2. `ratchet.toml`

```
ratchet init --template         # writes the default, with your key in the first seat and a fresh nonce
```

Put each member's and CI's public key in it, adjust the rules, and commit it to the branch. The default, for a
code repository:

```toml
[ledger]
nonce = "<32 hex digits>"          # makes the ledger's id unique; written by --template

[[seat]]                           # a seat is one voice; add one per member
name = "dev/a"
key = "ed25519:<64 hex digits>"
caps = [
  "propose main", "rule/approve main", "rule/veto main", "rule/waive main", "rule/set-aside main", "order main",
  "propose charter", "rule/approve charter", "rule/veto charter", "order charter",
]

[[seat]]
name = "dev/b"
key = "ed25519:..."
caps = [ ...the same... ]

[[seat]]                           # CI: gives `ci` evidence, and reports blocks when the branch moves
name = "ci"
key = "ed25519:..."
caps = ["evidence/ci main", "order main"]

[commons.main]
branch = "main"
rule = "all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]"

[charter]
rule = "all[count(approve, dev/*, 2), none(veto, dev/*)]"

[obligation.tests]
commons = "main"
kinds = ["ci"]
by = "ci"
question = "The test suite passes on the proposed tree"
command = ["cargo", "test"]        # what CI runs; not part of genesis

[sync]
remote = "origin"

[github]
# repo = "owner/name"              # default: GITHUB_REPOSITORY, then the remote's URL
# context = "ratchet"              # the commit status's name
# environment = "ratchet-ci"       # the GitHub environment holding the CI key, limited to the default branch

[linear]
teams = []                         # issue key prefixes to find, as ["ENG"]
# landed_state = "Done"            # move a linked issue here when its proposal lands
```

The decision on `main`: every obligation met, an approval from one member other than the author, and no
member's veto. Seats and their capabilities, commons and their rules, the charter's rule and obligations are
what `ratchet init` writes into genesis ([formats](../../docs/formats.md) §9). Every seat is a root (`root =
false` to change that), so each member counts as one voice.

- **A capability** is `"action commons [names]"`: `rule/*` is every ruling, `*` every commons or name, a
  trailing `*` a prefix (`src/*`), `a..b` a range. It becomes a capability rectangle (formats §4).
- **A rule** is the kernel's rule language (formats §8, [judging](../../docs/judging.md) §6) in text: `all[...]`,
  `any[...]`, `met`, `count(action, seats, n[, apart])`, `share-of(action, seats, num/den[, apart])`,
  `by(seat, action)`, `none(action, seats[, apart])`, `changes(names, rule)` and `certified(seats, n, rule[,
  apart])`. Seats are a name pattern or `subjects`; `apart` is `author`, `sponsors` or `subjects`, joined by `+`.
  The CLI checks that the kernel reads every rule it writes.
- **An obligation** is a definition: `commons`, `names` (default `*`), `kinds`, `by` (a seat pattern),
  `at_least`, `apart` and `question`, whose digest is its id (formats §8).

After `init`, editing those sections changes nothing: this trial has no command to amend a charter. `status`
warns when `ratchet.toml` on the branch no longer describes the ledger's genesis. `[sync]`, `[github]`,
`[linear]` and an obligation's `command` are read on every run.

### 3. Init

With `ratchet.toml` committed and pushed, one member (whose seat may `order main`):

```
ratchet init                    # genesis, then the branch as it stands, imported
ratchet sync                    # publishes the ledger to the remote
```

Every commons starts empty at genesis, so `init` reports the branch's current tree as a block naming no
proposal: `uncertified`, which is the truth, since nothing decided the starting tree. A tree too large for one
64 KiB body is imported in several blocks, the last naming the commit. Everyone else runs `ratchet sync`.

### 4. The day-to-day loop

```
git switch -c fix-login && ...commit...
git push -u origin fix-login
ratchet propose                 # the commit at HEAD against main's head; idempotent
ratchet sync                    # publish it

ratchet status                  # every open proposal, and what each is missing
ratchet status fix-login        # one, by branch, commit or id (10 hex digits are enough)

ratchet evidence run --obligation tests -- cargo test    # if your seat may give that evidence
ratchet approve 1a2b3c4d5e -m "reviewed"                 # someone other than the author
ratchet veto <proposal>   /   ratchet waive <p> --obligation tests -m why   /   ratchet set-aside <event> -m why
ratchet sync

ratchet land fix-login          # reports the block if the decision is open, pushes main and the events
ratchet land fix-login --checkpoint   # and pins it with a checkpoint, so its status is final
ratchet log                     # main's chain: each block, its commit, its status
ratchet prove fix-login         # a proof of the decision, checked before it is written
ratchet check-proof ratchet-1a2b3c4d5e.proof
```

`propose` refuses a commit that doesn't descend from the head's commit: rebase first. `land` reports the block
only if the kernel judges the decision open at the next height, then pushes the branch and the events in one
atomic push, and fast-forwards the local branch. If `main` moved since the proposal, `land` refuses: rebase,
propose again, and get evidence and approval for that. Signing commands keep their events in this clone until
`sync`, unless given `--push <remote>`; `land` pushes unless `--local`.

### 5. GitHub

```
ratchet github init-workflow    # writes .github/workflows/ratchet-test.yml and ratchet.yml
```

Commit both to the default branch, which should be the commons' branch: `workflow_run` and `schedule` only
run workflows defined there. Then, in the repository's settings:

- **Environment `ratchet-ci`** (or `[github] environment`), under Settings, Environments, with deployment
  branches **"Selected branches: main"**. Put the secret **`RATCHET_CI_KEY`**, the CI seat's key file, there:
  `gh secret set RATCHET_CI_KEY --env ratchet-ci < <config>/ratchet/keys/ci.key`, and `LINEAR_API_KEY` too, if
  used. **Never as repository secrets**: those reach every pull request's workflows, including one a member adds
  on their own branch to print them. An environment limited to `main` is readable only by jobs that run on
  `main` and name it, which `sign`, `observe` and `refresh` do; a pull request's runs, on `refs/pull/N/merge`,
  can't read it.
- **Variables `RATCHET_GIT` and `RATCHET_REV`**: where the workflow builds `ratchet` from, and the exact commit.
- **Branch protection on `main`**: require the status check named **`ratchet`** (the commit status the signing
  workflow sets, not the `test` check of `ratchet-test`), with GitHub Actions as its expected source, so a
  status set with someone's personal token doesn't satisfy it. Then GitHub enforces the decision: a pull request
  merges only when the ledger has opened it.

Two ways to land, then. With "require a pull request before merging" on, merge on GitHub once `ratchet` is
green, and CI's `observe` reports the block. Without it, a member runs `ratchet land`, whose atomic push moves
`main` and publishes the block together; GitHub accepts the push because the commit's required check passed,
marks the pull request merged, and if GitHub refuses the push, nothing is published.

**Why two files.** `on: pull_request` runs a workflow as the pull request has it. A member's pull request could
edit a workflow holding the CI key to print it, or make its test step always succeed, and then sign passing
evidence for anything. So the work is split:

1. **`ratchet-test.yml`**, on `pull_request`: checks out the pull request's head with no secrets and a read-only
   token, and runs the obligation's `command`. Its conclusion is all it reports. The code under test, and the
   file itself, can be anything the pull request likes; neither can read a secret or set a status.
2. **`ratchet.yml`**, on `workflow_run` of `ratchet-test` (completed), which always runs as the default branch
   defines it. Its `sign` job never checks out or runs the pull request's code: it checks out `main`, fetches the
   pull request's commits only to read them, and takes the head commit, the pull request's number and the
   conclusion from the `workflow_run` payload. `workflow_run` matches workflows by name, and a pull request could
   add an always-passing one called `ratchet-test`, so `sign` runs only when the run's `path` is
   `.github/workflows/ratchet-test.yml` and its `head_sha` is the pull request's head; the guard checks both again
   (`--run-path`, `--pr-head`, from the payload by `env:`) and signs nothing if either is wrong. Pull requests from
   forks carry no pull request in that payload, so CI signs nothing for them: a member runs the evidence. It `sync`s, runs `propose <head> --if-missing` (a no-op unless
   the CI seat may propose; in the default it may not, so the author proposes), and then
   `evidence record --guard-workflow .github/workflows/ratchet-test.yml`:
   - **The guard**: `ratchet-test.yml` and `ratchet.toml` at the head commit must be byte-identical to the base
     branch's, and the base's `ratchet-test.yml` must run the command the base's `ratchet.toml` gives the
     obligation, so the command always comes from the base. If not, CI signs `unable`, with the reason that the
     pull request changes the test workflow or the constitution, so a member must run the evidence (`ratchet
     evidence run`); the `ratchet` status is `failure` with that message until the decision opens.
   - Otherwise it signs the conclusion (`success` is `pass`, `failure` is `fail`, anything else `unable`),
     publishes it, and sets the status and the comment.
3. On a push to `main`, `observe` reports the block for the new head: naming the proposal whose tree it now
   has, so a merge on GitHub of an open proposal is `matched` (any merge method, if the pull request was up to
   date with `main`: the tree is the same); or naming none, so a push past the process is `uncertified`.
4. Every 15 minutes, and by hand, `refresh` sets every open pull request's status again. Approvals arrive by
   `ratchet approve` and `ratchet sync` from members' machines, which push only ratchet refs and start no
   workflow, so this is how GitHub learns of them. `gh workflow run ratchet` makes it immediate.

Nothing a pull request controls, its title or its branch's name, appears inside a `run:` script: payload fields
reach scripts only through `env:`. A team may add setup steps (toolchains, caches) to `ratchet-test.yml`, keeping
the obligation's `run:` line as `init-workflow` writes it; changing either file on `main` is a change like any
other.

Commands, with `GITHUB_TOKEN` set (and `GITHUB_REPOSITORY`, `[github] repo`, `--repo` or a GitHub remote
naming the repository; `GITHUB_API_URL` for GitHub Enterprise):

| Command | Sends |
| --- | --- |
| `github status --pr N` (or `--sha S`) | `GET /repos/{repo}/pulls/{N}`, then `POST /repos/{repo}/statuses/{sha}` with `state`, `description` (at most 140 characters), `context: "ratchet"` and, in Actions, `target_url` |
| `github comment --pr N` | `GET /repos/{repo}/issues/{N}/comments`, then `POST` a comment, or `PATCH /issues/comments/{id}` the one starting `<!-- ratchet:summary -->`; nothing if unchanged |
| `github refresh` | `GET /repos/{repo}/pulls?state=open`, then both of the above for each pull request into the commons' branch |

The status is `success` when the decision is open or landed, `failure` when something stands against it that
only new evidence or a ruling clears (a failing check, a veto, a base gone), and `pending` otherwise, `no
proposal` included. The comment shows the decision, each obligation with its evidence, the rulings, what is
missing, and a proof's link if given with `--proof-url`.

**Pull requests and proposals** are matched by the head commit's tree: a pull request's proposal is the one
whose proposed manifest is that tree's, preferring one based on the head. No event records the pull request.
The kernel decides on the tree, so the tree is the honest key; a force-push of the same tree keeps its proposal
and its evidence.

### 6. Linear

Set `[linear] teams = ["ENG"]`, and optionally `landed_state`. Then:

- `propose` finds issue keys like `ENG-123` in the branch's name, the commit messages since the head, and
  `--title`, and records them with the proposal.
- `ratchet linear link <proposal> ENG-123` links one by hand; `--from-text "<pull request title>"` finds them in
  text (the workflow does this with the title).
- `ratchet linear sync` (with `LINEAR_API_KEY`) keeps one comment per issue and proposal, found again by the text
  `ratchet-proposal:<id>`, and moves the issue to `landed_state` once its proposal lands. `--dry-run` sends
  nothing; `--no-move` doesn't move. It speaks GraphQL to `https://api.linear.app/graphql`: `issue(id:)`,
  `commentCreate`, `commentUpdate` and `issueUpdate`, with the key as the `Authorization` header.

The issue is context, not authority: nothing read from Linear is signed, and nothing in Linear changes a ruling.

## Commands

| Command | Does |
| --- | --- |
| `key new [--name N]`, `key show` | Makes an Ed25519 key file in the config directory, prints the public key |
| `init --template`, `init [--new-nonce]` | Writes the default `ratchet.toml`; makes genesis from it and imports each commons' branch |
| `propose [<rev>] [--title T] [--if-missing]` | Proposes a commit against the commons' head, and links it to the commit and any issue keys |
| `approve`, `veto <proposal> [-m R]` | Signs a ruling on a proposal, with its reason kept by digest |
| `waive <proposal> --obligation O`, `set-aside <event>` | The two rulings the kernel reads itself; both stay marked |
| `evidence run --obligation O [--proposal P] -- <cmd...>` | Runs a command in a temporary worktree of the proposal's commit and signs pass or fail |
| `evidence record --obligation O --result R [--guard-workflow F --run-path P --pr-head S]` | Signs a result found elsewhere, as CI's test run; behind the guard, `unable` if the pull request changed `F` or `ratchet.toml` |
| `status [<proposal>] [--all]` | The kernel's decision and states, the rulings and evidence, what is missing |
| `land <proposal> [--checkpoint] [--local]` | Reports the block when the decision is open, fast-forwards the branch, pushes both at once |
| `observe [<rev>]` | Reports the block for where the branch is: naming the proposal with that tree, or none |
| `checkpoint` | An empty charter block pinning every commons' head, so their statuses are final |
| `log [--all]` | The chain of blocks, each with its commit and status; `--all` every event and the charter |
| `prove <proposal> [--out F]` | Writes a proof of the decision that `kernel::proof::Checker` accepts, and checks it |
| `check-proof <file> [--ledger ID]` | Checks a proof without the ledger, against this repository's ledger id or the one given |
| `sync [<remote>] [--pull-only]` | Fetches the remote's events, joins them, pushes; joins again if the push is refused |
| `github status`, `comment`, `refresh`, `init-workflow` | Section 5 |
| `linear link`, `linear sync` | Section 6 |

Every command takes `-C <dir>`, `--key`, `--key-env` and `--commons`.

## Manifests

A commit's tree is a manifest ([foundations](../../docs/foundations.md) §5): each **name** is a file's path, as
git stores it, and each **value** is

```
H(PAE("application/vnd.ratchet.git-file.v1", mode || 0x00 || content))
```

SHA-256 over the file's git mode in ASCII octal (`100644`, `100755`, `120000`), a zero byte, and the blob's
bytes; a symlink's content is its target, and a submodule's its commit id in ASCII hex. The content is hashed
again rather than reusing git's object id: most repositories still use SHA-1, the ledger's digests stay
SHA-256 throughout, and a manifest doesn't depend on a repository's settings. The mode is in it because an
executable bit changes what a file does. Digests are cached by object id and mode in `.git/ratchet/digests`.
Files are names, the safe start [building on](../../docs/building-on.md) recommends.

A proposal is `{commons, base-root, change}`: the head's root and the change from its tree to the commit's. A
block's outside id is the commit's id in ASCII hex, so each block names the commit it is.

## Storage and sync

- **The store** is a commit under `refs/ratchet/events` whose tree holds `genesis`, every event as its wire bytes
  at `events/<id>`, and the content behind digests events carry (reasons, evidence details, questions) at
  `details/<digest>`. Paths are named by content, so two stores join by the union of their trees.
- **State is rebuilt on every run** by admitting every stored event into `kernel::Ledger`, in claimed-time order,
  holding back what refers to events not yet admitted and trying it again (the kernel admits in any order and
  says what is missing). What never becomes an event is listed by `ratchet log --all` and changes nothing.
- **`sync`** fetches the remote's `refs/ratchet/events` to `refs/ratchet/remotes/<remote>/events`, joins it with
  the local store (a fast-forward where one holds the other, else a merge commit of the union of the trees, the
  same tree whichever side joins which), and pushes. A refused push means the remote moved: fetch, join, push
  again. Two stores with different geneses are never joined. No server beyond the git remote is needed.
- **Publishing with compare-and-swap.** With `--push`, and always for `land`, an event is signed on top of what the
  remote holds and pushed atomically with anything that must move with it (the branch, for a landing). If the
  remote moved, the push is refused, the event, which nobody has seen, is dropped, and it is signed again on the
  union. So parallel CI runs with one key never put two events at one `seq` of its chain: equivocation
  ([foundations](../../docs/foundations.md) §4) can't happen through the remote. It can still happen by signing
  in two clones and syncing later, so use each key from one clone.
- **Domain events** of kinds the kernel doesn't know, which it keeps and gives no effect (formats §3):
  `git.commit` `{0: proposal, 1: commit, 2: branch, 3: [issue keys]}` links a proposal to the commit it was made
  from, and `linear.link` `{0: proposal, 1: key}` links an issue. Each names its proposal in `prev` or `seen`, so
  the proposal is in its reach. Anyone may write one, so a `git.commit` link counts only once the commit's tree
  is checked to be the one the proposal proposes.

## What is deliberately simplified

- **File keys** are person-signing at its lowest grade, K0 in [person-signing](../../docs/person-signing.md):
  whoever reads the file signs as the seat. No shares, no phone signer, no rotation command.
- **Full-view slices.** Evidence names one slice, the whole proposed manifest in full view (open question O3,
  [evidence inputs](../../docs/evidence-inputs.md)), and no seat is granted `narrow/`, so evidence counts only
  on exactly the tree it ran on. Every rebase needs CI again.
- **State is rebuilt on start**, admitting every event: fine for a trial's hundreds or thousands of events.
- **No strength report**, no verdicts or `certified` terms signed (a rule may name one; nothing here signs
  verdicts), no charter amendments beyond checkpoints, no forks of a ledger, one line followed.
- **Fast-forward only.** A proposal lands only onto the block it was based on, so the branch can move by
  fast-forward; the kernel would also land it on a newer head that left its names alone.
- **What is missing** is the CLI's reading of the rule beside the kernel's decision, which is authoritative.
- **CI proposes nothing** in the default: the kernel's author of a proposal is its signer, and the rule sets the
  author apart, so a CI-signed proposal would let the human author approve their own change.

## Gaps the trial found

What a domain needed that the kernel or the text doesn't give. None is fixed here: the kernel is unchanged.

1. **A commons can't start from an existing state.** Genesis is block 0 of every commons with an empty manifest,
   so adopting Ratchet on a living repository takes an `uncertified` import block (or an approved import
   proposal) at the bottom of every chain. A genesis manifest per commons, or a stated convention for
   imports, would say this once.
2. **A body is at most 64 KiB, and a block or proposal carries its whole change inline** (formats §3). That is
   about 500 to 1,000 file paths: a first import of a real repository takes several blocks, and a large
   refactor can't be one proposal. Content by digest is allowed only for unknown kinds, reasons and manifest
   entries; a change by digest, or a stated way to split one decision across blocks, is missing.
3. **A proposal can't name what it came from.** A block has an outside id (the commit); a proposal has none, so
   the commit a proposal was made from travels in an unknown-kind event whose claim must be checked by
   recomputing the tree. An opaque `outside` on proposals would carry it in the signed proposal itself.
4. **One key, several machines.** A grant has one chain, so a key that signs from parallel CI runs branches it
   unless the transport serializes signing. Formats §4 says sessions are shares, "so starting an agent never
   waits for anyone", but making a share is itself an event on the parent's chain, so parallel share-making contends the
   same way. The trial serializes with git's compare-and-swap; the text gives no guidance.
5. **"Missing" isn't something the kernel says.** A `Judgment` gives open or closed and each obligation's state,
   not which term of the rule failed or which rulings were counted, so every client re-derives it from the
   rule, approximately (sponsorship, levels and the electorate are the kernel's). A read-only, term-by-term
   evaluation would let clients say exactly what is missing.
6. **Genesis refusal has no reason.** `Genesis::read` returns `None` for a constitution that can't be adopted;
   the CLI guesses at why. A reason, as `Refused::NotAnEvent` gives for events, would help anyone writing a
   constitution.
7. **Judging §7's two-waiver rule reads wider than it is.** "For each `oblige/` entry on the charter" reads as
   every obligation the charter holds; the kernel applies it only to obligations whose region is the charter
   commons. The trial's first refusal explanation had it wrong. The text should say "on the charter commons".
8. **Seats' keys and capabilities aren't readable from the kernel.** `Genesis::seats()` gives names and ids, not
   keys or capabilities, so a client decodes genesis bytes itself to find which seat a key holds and what it may
   do. A read-only accessor would do.
9. **The kernel doesn't hold what is missing; the caller does.** Formats §3 says a kernel holds bytes with a
   missing reference until it arrives. `Ledger::admit` returns `Missing` and keeps nothing, so every client
   writes the queue. The text and the reference kernel describe different layers; the text could say which.
10. **The author is the signer.** `apart: author` sets apart the proposal's signer, so the domain needs the code's
    author to sign the proposal; a CI that proposes for them turns the author's own approval into one that
    counts. There is no "on behalf of", and a domain can't express "not the commit's author".
11. **Finality needs the charter's orderer.** A status or landing is final only once a charter block pins it
    (proofs §4). CI, which reports blocks, would need `order charter` to make them final, and two checkpoint
    makers who don't see each other fork the charter (blocks §8). The trial makes checkpoints only as published,
    compare-and-swap pushes, by members.
12. **Flaky checks are permanent on a tree.** A fail stays current on its version, and a later pass makes the
    obligation `disputed`, never `met`: a re-run that passes doesn't clear a flaky fail; a set-aside, marked, does.
    That is the design (no pass silences a fail), but a CI domain needs to say so, and to report an interrupted
    run as `unable`, which the workflow does.
13. **`seen` holds at most 64 events**, and a landing must reach every approval and piece of evidence that
    matters. Past 64 unreferenced chain tips, a client has to choose what a landing cites. The text gives no rule
    for choosing; the trial cites the newest.
14. **No deadline, no "lazy consensus".** "Approve unless someone objects within a day" needs attested time
    (O11). The trial's rules can't say it.

## Tests

All offline: git repositories in temp directories with a bare local remote, and GitHub and Linear through a fake
that records each request. Nothing reaches a real API or a real remote, and no token is real.

```
cargo test --release -p cli       # unit tests, end to end, GitHub, Linear and the rest
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

| File | Covers |
| --- | --- |
| `src/tests.rs` | The rendered workflows: triggers, no secrets or write access in the test workflow, the environment on every job that reads a secret and no secret outside one, the `workflow_run` wiring and its path and head conditions, the guard before the signature, no expression inside a `run:` script; rules and capabilities as the kernel reads them, the default constitution as a genesis the kernel adopts, file digests, issue keys, remote URLs, union in either order |
| `tests/e2e.rs` | Init, propose, a failing and a passing check from CI's clone, an author's approval that doesn't count, the other member's that does, land with the branch fast-forwarded here and on the remote, a proof accepted by `proof::Checker` and a damaged one refused; sync in both orders to the same tree and state; two CI clones signing at once without branching the chain |
| `tests/github.rs` | The exact requests for status and comment, pending, success and failure, a commit nobody proposed, refresh, no token, both workflows written, the guard (`unable` and a failing status when a pull request changes the test workflow or `ratchet.toml`), and nothing signed for a run from another path or for another head |
| `tests/linear.rs` | Keys from a branch name and by hand, a dry run sending nothing, the exact GraphQL requests, comment once then edit, and a move when the proposal lands |
| `tests/cli.rs` | A merge on the host observed as `matched`, a push past the process as `uncertified`, a flaky fail set aside and marked, keys kept out of repositories, a refused constitution explained, a large tree imported in several blocks |
