# `ratchet-github`

GitHub as a mirror of the ledger ([plugins](../../docs/plugins.md)). Roles: `service`. Not normative. Nothing read from
GitHub changes a ruling, and a review there is not a signature.

| Command | Does |
| --- | --- |
| `github status --pr N` or `--sha S` | `POST /repos/{repo}/statuses/{sha}` with context `ratchet`: `success` when open or landed, `failure` when something stands against it, `pending` otherwise |
| `github comment --pr N` | One summary comment, marked `<!-- ratchet:summary -->`, posted once and edited after; it names the intent an agent's proposal works under |
| `github refresh` | Both, for every open pull request into the commons' branch |
| `github init-workflow [--force] [--checks \| --no-checks]` | `ratchet-test.yml` and `ratchet.yml` (below); with a job per check when `ratchet-flow` or `ratchet-review` is installed, or `--checks` |
| `github sign --result R --sha S ...` | CI's signing step: signs nothing for a run of another path or head, `unable` with a reason if the pull request changed the test workflow or `ratchet.toml`, else drafts the evidence |
| `github checks --sha S [--output FILE]` | The test workflow's matrix for a head: one job per frozen check that names a command, two per open blocking finding's reproduction; with `--output` (the plan job's `$GITHUB_OUTPUT`), `matrix=` and `count=` lines. Signs and runs nothing |
| `github sign --checks --run-id R --sha S ...` | CI's per-check step: reads run R and its jobs (`GET /actions/runs/{R}`, `GET /actions/runs/{R}/jobs`), and signs one evidence event per check, by the job of the name it computes |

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
| `github reply --pr N --body T [--to ID \| --finding F] [--key K]` | A marked reply on a thread (a review comment's, or finding F's) or on the pull request. Its key, a digest of where it goes and what it says unless `--key` names one, makes a rerun edit it |
| `github labels --pr N` | Each `[[github.labels]]` added when its `when` holds and removed when it doesn't; no other label is touched |
| `github labels --check \| --create` | Whether the repository has every configured label, or create the missing ones |
| `github reviewers <pr>` | Human reviewers by code area (below), and one request for them |
| `github contexts --pr N` | Each `[[github.contexts]]` on the head; a context already showing the same state and description is left alone |
| `github surface [--pr N]` | All of them, for one pull request or every open one into the commons' branch, in the order of `[github.surface] parts` |

**The brief.** Above the fold: blocking findings, questions for the human, what to look hard at, what's worth a
look, what's out of the ordinary. Collapsed: the intent and its checks, a risk map (the changed files by area, with
lines changed and findings by severity), verified and unverified findings, low ones, cost per round where a round
recorded one, and dropped (refuted) ones. Each finding goes to the first section, in order, whose `match` takes it,
and one that no section takes goes to "Other findings". A `match` is a list of tables, any of which may take a
finding, each requiring every one of `blocking`, `open` (not settled by the ledger), `severity`, `verdict`,
`category` and `reviewer` it names. Findings reach the human sections by `category` (`question`, `look-hard`,
`worth-a-look`, `unusual`) or by severity, so a team's reviewers mark what they mean with `finding add --category`.

```toml
[github.surface]
marker = "ratchet"                 # the prefix of every hidden marker
parts = ["inline", "brief", "threads", "labels", "contexts", "reviewers"]

[github.brief]
title = "Ratchet brief"
marker = "ratchet:brief"
above = ["blocking", "questions", "look-hard", "worth-a-look", "unusual"]
collapsed = ["intent", "risk", "verified", "unverified", "low", "cost", "dropped"]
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
