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
  already gave a result on, or one that doesn't bind the proposal, is passed over. Nothing binds them first: an
  agent's proposal carries its intent's checks from its share.

What this closes is the key beside the code: no job that runs a proposal's code can read the CI key, and nothing a job
prints, names or writes decides which obligation its conclusion counts toward. What it doesn't close: a check still
runs the pull request's code, which can make its own check pass, as it can make `tests` pass. Keep the plan and check
jobs' lines as `init-workflow` writes them; steps that set up a toolchain may go before the check's command.

## The review surface

What a human reviewer works from on a pull request, rendered from the ledger: `ratchet-review`'s findings and rounds
(its `findings` query), the proposal's summary and its intent. Every write is keyed by a hidden marker
(`<!-- ratchet:... -->`, the prefix `[github.surface] marker`), so a rerun edits what it posted before and never
posts it twice, and Ratchet's output is told apart from people's. Every command takes `--dry-run`, which reads, says
each write it would make with its body, and makes none.

| Command | Does |
| --- | --- |
| `github brief --pr N` | One comment, marked `<!-- ratchet:brief -->`, posted once and edited in place. After an edit that changes what it shows (`[github.notes] on`), a short update note, since GitHub notifies nobody of an edit, and every earlier note minimized as outdated (GraphQL `minimizeComment`) |
| `github inline --pr N` | One review, always `COMMENT`, never `APPROVE` or `REQUEST_CHANGES`, with an inline comment for each open blocking finding whose lines are on the diff's right side: the whole span when it is in one hunk, else one line of it. A comment posted before is edited, not posted again. The head is read again right before the review is posted, and nothing is posted to a head that moved. A finding with no line on the diff is only in the brief |
| `github threads --pr N` | Each unresolved thread that a finding's comment starts, once the ledger shows that finding `met` (`[github.threads] resolve_on`): a marked reply (`reply`, `""` for none), then `resolveReviewThread` |
| `github reply --pr N --body T [--to ID \| --finding F] [--key K]` | A marked reply on a thread (a review comment's, or finding F's) or on the pull request. Its key, a digest of where it goes and what it says unless `--key` names one, makes a rerun edit it. With `[github.reply] top = "brief"`, one on the pull request is folded into the brief's "From the author" block instead; with `[github] mention_self = false`, `@` before the pull request's author's login is dropped |
| `github labels --pr N` | Each `[[github.labels]]` added when its `when` holds and removed when it doesn't; no other label is touched |
| `github labels --check \| --create` | Whether the repository has every configured label, or create the missing ones |
| `github reviewers <pr>` | Human reviewers by code area (below), and one request for them; none while the line waits on its author's ready |
| `github draft --pr N` | With `ratchet-review`'s `[review] ready = true`: a pull request whose line has no ready for the proposal at its head is made a draft (`convertPullRequestToDraft`), and once its person says ready it is marked ready for review (`markPullRequestReadyForReview`). One put back by hand gets a marked reply per head saying what's still open (`[github.draft] reply = false` for none). Off, it touches nothing |
| `github contexts --pr N` | Each `[[github.contexts]]` on the head; a context already showing the same state and description is left alone |
| `github surface [--pr N]` | All of them, for one pull request or every open one into the commons' branch, in the order of `[github.surface] parts` |

**The brief.** Above the fold: blocking findings, questions for the human, what to look hard at, what's worth a
look, what's out of the ordinary. Collapsed: what the author decided (each finding with its decision, `fix`,
`defer` or `won't fix`, and the reason, folded so the human reviewer sees it without its being asked again), the
intent and its checks, a risk map (the changed files by area, with
lines changed and findings by severity), verified and unverified findings, low ones, cost per round where a round
recorded one, and dropped (refuted) ones. Each finding goes to the first section, in order, whose `match` takes it,
and one that no section takes goes to "Other findings". A `match` is a list of tables, any of which may take a
finding, each requiring every one of `blocking`, `open` (not settled by the ledger), `decided` (the author decided
it), `severity`, `verdict`, `category` and `reviewer` it names; the built-in sections above the fold take only
undecided findings. A finding found on code unchanged since the line's first round is tagged as the first round's
miss, and a failed check the signals pass found failing on the base too is named as pre-existing under the
summary. Findings reach the human sections by `category` (`question`, `look-hard`,
`worth-a-look`, `unusual`) or by severity, so a team's reviewers mark what they mean with `finding add --category`.

```toml
[github.surface]
marker = "ratchet"                 # the prefix of every hidden marker
parts = ["inline", "brief", "threads", "labels", "contexts", "draft", "reviewers"]

[github.brief]
title = "Ratchet brief"
marker = "ratchet:brief"
# where = "comment"                # or "check": the brief as a check run's summary (a GitHub App's token), no comment
# link = "https://board.example/line/{short}"   # a link to the line on a board; {proposal}, {short}, {pr}
above = ["blocking", "questions", "look-hard", "worth-a-look", "unusual"]
collapsed = ["decided", "intent", "risk", "verified", "unverified", "low", "cost", "dropped"]
risk_depth = 1                     # directories that make an area, where no reviewer areas are set
# footer = "..."

[github.brief.sections.questions]  # any section: its title, what it takes, what it says when empty
title = "Questions for you"
match = [{ category = ["question"], open = true }]
# empty = "Nothing to ask."

[github.brief.sections.security]   # a section of the team's own, named in `above` or `collapsed`
title = "Security"
match = [{ reviewer = ["security"], verdict = ["confirmed", "unverified"] }]

[github.notes]
enabled = true
minimize = true
on = ["blocking", "above", "state"]  # and "head", for every new head
# per = "edit"                     # or "head": one note per head at most, edited after

[github.reply]
# top = "post"                     # or "brief": a reply on the pull request goes into the brief instead

[github.inline]
max_chars = 600                    # visible characters of each inline comment
# body = "{count} blocking finding(s) from the ledger, inline."
# footer = "... {name} ... {repro} ..."

[github.threads]
resolve_on = ["met"]               # add "waived" to resolve a waived finding's thread too
# reply = "`{name}` is {state} in the ledger, so this thread is resolved."

[[github.labels]]
name = "agent wrote this"
when = ["agent"]                   # proposal, agent, human, intent, blocking, blocked, open, closed, landed,
color = "5319e7"                   # reviewed, findings; `!` negates, and every one must hold
description = "An agent's change, under a member's grant"

[[github.labels]]
name = "review only"
when = ["human", "!intent"]

[[github.contexts]]                # without any, one: ratchet/brief from `brief`
context = "ratchet/brief"
source = "brief"                   # failure while a blocking finding is open, pending before any round
[[github.contexts]]
context = "ratchet/second-pass"
source = "reviewer"                # one reviewer's pass: its round on this proposal, its open blocking findings
reviewer = "second-model"
[[github.contexts]]
context = "ratchet/round"
source = "round"                   # a round recorded on this proposal; `decision` is the `ratchet` context's
```

**Reviewers by area.** From `[github.reviewers]`, then `file` (`.github/ratchet-reviewers.toml`, committed), then
`local` (`.ratchet/reviewers.local.toml`, kept out of the repository), each TOML or JSON, a later one's top-level
keys replacing an earlier one's. A changed file belongs to the area with the longest path prefix it is under, else
the first whose keyword its path contains, else the catch-all, unless `ignore` takes it (`*` matches anything); an
area whose keyword is in the title is touched too. An area that one of its people is already asked for, or has
reviewed, is covered. Otherwise its pick is random but fixed for the pull request, a digest of `seed` (the
repository and the number by default), the area and the login, so a rerun asks the same people: primaries before
backups, never the author (the pull request's, or the login of the proposal's seat), never anyone away. With
`rerequest`, someone who reviewed an older head is asked again. `owner` adds the intent's refining member
(`"intent"`, through `logins`) or the assignee of its issue when that is one of the repository's (`"issue"`, `#12`).

```toml
count = 1                          # reviewers per area
rerequest = true
owner = "intent"                   # or "issue", or "" for none
ignore = ["*.lock", "docs/"]
away = { file = ".ratchet/away.txt", github_status = true }   # a login a line, `login until 2026-12-24`;
                                                              # and GitHub's "busy" status
# seed = "..."

[logins]                           # a seat's GitHub login, for the author and the owner
"dev/a" = "a-login"

[[area]]
name = "server"
paths = ["src/server/", "crates/api"]
keywords = ["endpoint"]
primary = ["login-one", "login-two"]
backup = ["login-three"]
# count = 2

[catch_all]
primary = ["login-four"]
```

`ratchet github reviewers 7 --dry-run` shows each area, the files in it, who was picked and as what, who was skipped
and why, and the request it would make.

**Permissions.** The token needs `pull-requests: write` and `issues: write` for comments, reviews, threads, labels
and requests, and `statuses: write` for contexts. Minimizing and resolving go through GraphQL with the same token.
`init-workflow`'s `refresh` job doesn't run `surface` yet; add `ratchet github surface` to a job of your own.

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
base = "passed-or-missing"         # a failure counts unless the same check fails on the base's current head too;
                                   # "passed": only when the base passed it; "off": the base isn't read. A failure
                                   # the base shares is pre-existing: said, kept for the brief, and no round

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
