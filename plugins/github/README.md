# `ratchet-github`

GitHub as a mirror of the ledger ([plugins](../../docs/plugins.md)). Roles: `service`. Not normative. Nothing read from
GitHub changes a ruling, and a review there is not a signature: a team that wants GitHub approvals to count has each
member's own machine sign them with that member's key ([approvals](#approvals-per-team)).

| Command | Does |
| --- | --- |
| `github status --pr N` or `--sha S` | `POST /repos/{repo}/statuses/{sha}` with context `ratchet`: `success` when open or landed, `failure` when something stands against it, `pending` otherwise |
| `github comment --pr N` | One summary comment, marked `<!-- ratchet:summary -->`, posted once and edited after; it names the intent an agent's proposal works under |
| `github refresh` | Both, for every open pull request into the commons' branch |
| `github init-workflow [--force] [--checks \| --no-checks]` | `ratchet-test.yml` and `ratchet.yml` (below); with a job per check when `ratchet-flow` or `ratchet-review` is installed, or `--checks` |
| `github sign --result R --sha S ...` | CI's signing step: signs nothing for a run of another path or head, `unable` with a reason if the pull request changed the test workflow or `ratchet.toml`, else drafts the evidence |
| `github checks --sha S [--output FILE]` | The test workflow's matrix for a head: one job per frozen check that names a command, two per open blocking finding's reproduction; with `--output` (the plan job's `$GITHUB_OUTPUT`), `matrix=` and `count=` lines. Signs and runs nothing |
| `github sign --checks --run-id R --sha S ...` | CI's per-check step: reads run R and its jobs (`GET /actions/runs/{R}`, `GET /actions/runs/{R}/jobs`), and signs one evidence event per check, by the job of the name it computes |
| `github signals [--once] [--pr N] [--mark]` | One pass: what happened on GitHub since each pull request's last round, as `review.signals` work for its author ([below](#signals-outside-events-that-create-work)) |
| `github approvals [--once] [--pr N]`, `github approvals grant --key K` | One pass: this member's own GitHub approvals mirrored as their ledger approvals, or the ledger's reflected, as `[github.approvals] mode` says; a mirror key's grant ([below](#approvals-per-team)) |

**Hook `after-sync`.** With `GITHUB_TOKEN` set, and outside GitHub Actions, a sync that sent the remote something new
starts `ratchet.yml` by `workflow_dispatch`, so a status shows an approval at once.

**Environment.** `GITHUB_TOKEN`; the repository from `--repo`, `[github] repo`, `GITHUB_REPOSITORY` or the remote's URL;
`GITHUB_API_URL` for GitHub Enterprise.

**The workflows.** `ratchet-test.yml`, on `pull_request`, runs the pull request's code with no secrets and a read-only
token. `ratchet.yml`, on `workflow_run`, `push`, `schedule` and `workflow_dispatch`, runs as the default branch defines
it, never checks out the pull request's code, and names the environment `ratchet-ci` (`[github] environment`) in every
job that reads a secret. Create that environment with "Selected branches: main" and keep `RATCHET_CI_KEY` there, never
as a repository secret. Require the status check `ratchet`, from GitHub Actions.

**A job per check.** `intent check` and `finding repro` run the proposal's code, so they refuse with the key in the
environment. On GitHub they don't run at all; the two workflows split the work as they do for `tests`:

- **`plan`** (in `ratchet-test.yml`) runs none of the pull request's code. It checks out the default branch, installs
  ratchet from `RATCHET_REV` and never from a cache (an earlier run of the pull request's own code could have written
  to that pull request's cache), fetches the head to read it, and runs `ratchet github checks`: the checks come from the
  ledger as the default branch's ratchet and `ratchet.toml` read it, the frozen criteria the refining member signed and
  the findings reviewers signed, never from anything the pull request holds.
- **`check`**, a matrix over that list with `fail-fast: false`, so each job has its own conclusion: each checks out its
  revision (the head, or for a reproduction's first half the revision it was found on) and runs its command, which
  comes by `env:` and was shell-quoted by the plan. No secrets, a read-only token, no ratchet.
- **`sign --checks`** (in `ratchet.yml`'s guarded job) checks the run through the API: of `ratchet-test.yml`, for the
  head, a `pull_request` run; otherwise it signs nothing. It refuses as `sign` does when the pull request changes
  `ratchet-test.yml` or `ratchet.toml`, and when the base's test workflow lacks the plan and check jobs' lines, signing
  `unable` on every check. Then it lists the checks again from its own ledger, and computes each job's name itself:
  `check C1 <key>`, `repro F3a9c before <key>`, where the key is a digest of the proposal, the obligation, the job's role,
  the revision and the command. A check counts only by the one job of exactly that name that GitHub reports for this run
  and head: `success` is `pass`, `failure` is `fail`; no such job, two of them, one of another run, or one cancelled or
  skipped is `unable` with why. A reproduction is `pass` only if its first half failed where it was found and its second
  passes now. Each is signed as the obligation's kind (`ci`, `repro`) toward that obligation, once: an obligation CI
  already gave a result on, or not yet bound to the proposal, is passed over. Before it, `intent bind` binds the
  proposal to its intent's checks if no member has yet.

What this closes is the key beside the code: no job that runs a proposal's code can read the CI key, and nothing a job
prints, names or writes decides which obligation its conclusion counts toward. What it doesn't close: a check still
runs the pull request's code, which can make its own check pass, as it can make `tests` pass. Keep the plan and check
jobs' lines as `init-workflow` writes them; steps that set up a toolchain may go before the check's command.

## Signals: outside events that create work

`ratchet github signals [--once] [--pr N] [--now T]` reads, for each open pull request into the commons' branch (or
one), what happened since its last round, and signs a `review.signals` event for the proposal at its head when a
round is due. `ratchet-review`'s queue turns that into work for the author's voice; nothing judges by it, and
nothing read from GitHub changes a ruling. `--mark --pr N` records a watermark with no items, which answers what
came before it: a round runs it when it finishes. With `[github.signals] on_sync = true` the `after-sync` hook runs a
pass at most every `every` seconds (120), so `ratchet serve`, which syncs its remote every minute, polls with no
command of its own.

```toml
[github.signals]
quiet = 10                         # minutes with no new signal before a round starts
agent_logins = []                  # the agent's own GitHub logins: never a person's comment
bot_markers = ["<!-- ratchet:"]    # text that marks bot output; every comment ratchet writes has it
# on_sync = true                   # poll after each sync; every = 120

[github.signals.ci]                # `ci = false` turns a source off, as `enabled = false` does
advisory = []                      # checks that count only at `failure`, never cancelled or timed out
ignore = []                        # checks that never count; the `ratchet` status never does
settle = 30                        # when failed CI is the only signal: minutes to wait for the head's other checks

[github.signals.conflict]          # can't merge into its base: once per base sha

[github.signals.comments]
per_review = true                  # a review with its line comments is one item, one round
questions = ["[question]"]         # a comment that only asks, by this marker, gets a reply, not a round
classify = []                      # or a command: the comment on its stdin, `question` on its stdout
suggestions = true                 # a comment of suggested edits only is a mechanical round

[github.signals.threads]
markers = ["<!-- ratchet:blocking -->"]   # a thread whose first comment carries one is blocking
author_side = []                   # logins that answer for the author, beside the author's and the agent's

[github.signals.labels]
names = []                         # labels asking for a sweep: `recheck`, once per head
```

| Item | Counts |
| --- | --- |
| `ci:<head>:<check>` | A check run or status on the head that failed, was cancelled or timed out, completed since the watermark |
| `conflict:<base>` | GitHub says the pull request can't merge, at a base no earlier item named |
| `comment:<id>`, `review:<id>` | A person's comment, or review with its lines, since the watermark: no bot, none of `agent_logins`, no `bot_markers` |
| `reply:...`, `suggest:...` | The same, only asking (a marker, or `classify` saying `question`; unsure is a round), or only suggested edits |
| `thread:<id>` | A blocking thread nobody on the author's side (the author, `agent_logins`, `author_side`) answered |
| `label:<name>:<head>` | A label of `names` on the pull request |

- **One round for what's new.** Each event's `action` covers all its items: `recheck` if a label asked, `reply` when
  every item only asks (answered, nothing pushed), `mechanical` when every item is a suggested edit (applied as it
  is; the next proposal's review is sized `mechanical`, with no reviewers), else `respond`. Its `causes` say why
  (`review`, `finding`, `ci`, `conflict`, `request`), and `review done --cause` records the same on a round, `push`
  for a review of the author's own push, so rounds per change and what started each can be counted later.
- **The watermark is the event.** Each records `read_to` (the time this side read to) and `base`; the next pass
  reads from the last for the same pull request (`owner/name#N`), and an item any earlier one listed never counts
  again. It lives on the ledger, not in `work.done`, so every machine reads the same one whoever polled, a person
  responding by hand moves it as an agent does, and it outlives the clone. The watermark is the reader's claim of
  its own clock, which nothing judges by.
- **Privacy.** Items are ids, shas and check names. No comment's text and no login reaches the ledger; a classifier
  reads the text where it runs.
- **Other forges and CI systems** write the same kind: `review.signals` is `ratchet-review`'s, with `source` and an
  opaque `ref`, so a plugin for another system drafts it and the queue needs nothing new.

## Approvals: per team

```toml
[github.approvals]
mode = "off"          # the default; "mirror", "reflect", or ["mirror", "reflect"]
# reflect = "status"  # or "review": a COMMENT review, never an approval
# revoke = "veto"     # the member's own later request for changes, after a mirrored approval: "veto" or "report"
# dismissed = "report" # a dismissal of it: "report", or "revoke" to veto as well
# on_sync = true      # mirror after each sync, at most every `every` seconds
# mirror_events = 500 # how many events a mirror key's grant may sign
```

**Mirror.** `ratchet github approvals --once [--pr N]` runs on each member's own machine and mirrors that member
alone. The GitHub login is the member's own setting, `login = "..."` (or `[repo."owner/name"] login`) in
`github.toml` in their ratchet config directory, `RATCHET_GITHUB_LOGIN` or `--login`; never `ratchet.toml`, where
whoever edits it would choose whose clicks are whose voice. For the member's latest APPROVED, CHANGES_REQUESTED or
DISMISSED review, as GitHub reads them:

- APPROVED, of exactly the head the proposal names: an `approve` signed with the member's own key (or a mirror
  key under their seat), through the signer if one holds it. Of an older commit, nothing. On the member's own
  voice's work, nothing: it wouldn't count.
- CHANGES_REQUESTED after a mirrored approval: a veto (`revoke = "veto"`), since the kernel can't take an approval
  back (gap 25). Approving again can't undo the veto; a member who may set it aside does.
- DISMISSED: said, not signed, since anyone with write access can dismiss a review. `dismissed = "revoke"` vetoes.

The core signs a plugin's ruling only for `approve` and `veto`, only from a plugin that declares `ruling/approve` or
`ruling/veto` in `emits`, never with a source's key, and only where the signer holds `rule/<action>`.

**The signer.** By default a member's key keeps `confirm = ["ruling", ...]`, so each mirrored approval is a
question on the member's screen, as `ratchet approve` is: the GitHub click is the prompt, the member's yes the
signature. A policy that let "the mirror" sign without asking can't be told apart from any other process of the
user: the socket checks the user, not the program, and the real mirror pointed at a fake `GITHUB_API_URL` asks for
whatever it is told. So instead of a carve-out, a member who wants no dialog makes a mirror key, grants it under
their own seat `ratchet github approvals grant --key <its public key>` (a share holding only `rule/approve` and
`rule/veto` on the commons, ending after `mirror_events`), gives it to the signer with `allow = ["ruling/approve",
"ruling/veto"]` and no `confirm`, and runs the mirror with `--key mirror`. Its approvals are the member's voice,
counted once with theirs; any process of the user can then have it approve anything on the commons, which is
exactly what an unconfirmed approval means, but nothing else, and the member ends it with `unshare` without
touching their own key.

**Reflect.** `approvals` with `mode = "reflect"` sets the status `ratchet/approvals` (`[github.approvals] context`)
on each pull request's head, naming the seats that approved on the ledger, or posts one COMMENT review saying so,
again only when the set changes. Never an APPROVE: a bot's approval would be a voice nobody signed.

**What someone with GitHub write access and no Ratchet key can do.** Off: nothing reaches the ledger. Mirror: they
can't approve as anyone, since a machine mirrors only its own member's login, and only an approval GitHub
attributes to that login; pushing to the branch moves the head, so an approval of the old one no longer counts;
dismissing a member's approval is only said. They can open, close and comment, which is work (signals), never a
ruling. With the member's GitHub account itself (a stolen session or token with `repo` scope): under confirmation,
each forged approval is a question the member can refuse; under a mirror key, it is an approval in the member's
voice, which is the trade a team makes for no dialog. Reflect: they can post statuses and comments that look like
ratchet's, which decide nothing; branch protection requires only `ratchet`, from GitHub Actions.

## Landing

`[github] land` says how a team lands; the default is `"ratchet"`.

- **`ratchet`**: `ratchet land` makes the block once the decision is matched and pushes the branch, a fast-forward to
  the pull request's head or, onto a moved head, a merge commit whose second parent is that head; GitHub marks the
  pull request merged by itself, since its head is in the base. Keep the merge button off, or let branch protection
  require `ratchet`, which only an open decision makes `success`.
- **`github`**: people press merge once `ratchet` is `success` (its description says `open: merge on GitHub`), and `ratchet.yml`'s `observe` job, as the CI seat
  (which holds `order`), records the push to the branch. It names the proposal when the tree is the proposal's
  own (a fast-forward, a squash or a merge on an unmoved base), or exactly a moved head with the proposal's change
  and the decision open there, so the kernel matches the block; otherwise it is an uncertified block naming no
  proposal, on the record as a push past the process.
