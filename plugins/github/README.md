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
