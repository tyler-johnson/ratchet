# `ratchet-github`

GitHub as a mirror of the ledger ([plugins](../../docs/plugins.md)). Roles: `service`. Not normative. Nothing read from
GitHub changes a ruling, and a review there is not a signature.

| Command | Does |
| --- | --- |
| `github status --pr N` or `--sha S` | `POST /repos/{repo}/statuses/{sha}` with context `ratchet`: `success` when open or landed, `failure` when something stands against it, `pending` otherwise |
| `github comment --pr N` | One summary comment, marked `<!-- ratchet:summary -->`, posted once and edited after; it names the intent an agent's proposal works under |
| `github refresh` | Both, for every open pull request into the commons' branch |
| `github init-workflow [--force]` | `ratchet-test.yml` and `ratchet.yml` (below) |
| `github sign --result R --sha S ...` | CI's signing step: signs nothing for a run of another path or head, `unable` with a reason if the pull request changed the test workflow or `ratchet.toml`, else drafts the evidence |

**Hook `after-sync`.** With `GITHUB_TOKEN` set, and outside GitHub Actions, a sync that sent the remote something new
starts `ratchet.yml` by `workflow_dispatch`, so a status shows an approval at once.

**Environment.** `GITHUB_TOKEN`; the repository from `--repo`, `[github] repo`, `GITHUB_REPOSITORY` or the remote's URL;
`GITHUB_API_URL` for GitHub Enterprise.

**The workflows.** `ratchet-test.yml`, on `pull_request`, runs the pull request's code with no secrets and a read-only
token. `ratchet.yml`, on `workflow_run`, `push`, `schedule` and `workflow_dispatch`, runs as the default branch defines
it, never checks out the pull request's code, and names the environment `ratchet-ci` (`[github] environment`) in every
job that reads a secret. Create that environment with "Selected branches: main" and keep `RATCHET_CI_KEY` there, never
as a repository secret. Require the status check `ratchet`, from GitHub Actions.
