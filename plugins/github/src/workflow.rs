//! The two GitHub workflows `ratchet github init-workflow` writes.
//!
//! `on: pull_request` runs a workflow as the pull request has it, so anything it holds, a pull request
//! from a member can rewrite: print a secret, or make a test job that always succeeds. So the work is
//! split. `ratchet-test.yml` runs on `pull_request`, runs the pull request's code with no secrets and a
//! read-only token, and reports only its conclusion. `ratchet.yml` runs on `workflow_run` of it, which
//! always uses the default branch's definition; it never checks out or runs the pull request's code, and
//! takes the head commit, the pull request's number and the conclusion from the `workflow_run` payload.
//! Before it signs, `ratchet github sign` checks that `ratchet-test.yml` and
//! `ratchet.toml` at the head commit are the base branch's byte for byte, and that the base's test
//! workflow runs the command the base's `ratchet.toml` gives; otherwise it signs `unable`, and the
//! status says a member must run the evidence. Nothing the pull request controls (its title, its
//! branch's name) appears inside a `run:` script: only through `env:`. And signing publishes with
//! compare-and-swap, so parallel runs never branch the CI seat's chain.
//!
//! Two more holes stay shut. Repository secrets reach every pull request's workflows, one a member adds
//! included, so the CI key lives in a GitHub environment whose deployment branches are the default branch
//! only: a pull request's runs (on `refs/pull/N/merge`) can't read it, and only the jobs that name the
//! environment, which run on the default branch, can. And `workflow_run` matches workflows by name, so a
//! pull request could add an always-passing one named `ratchet-test`: `sign` runs only for a run of
//! `ratchet-test.yml` at its own path and for the pull request's head, and the guard checks both again.
//!
//! **Per check.** With `ratchet-flow` or `ratchet-review` in use, the test workflow also runs each
//! frozen acceptance check that names a command, and each open blocking finding's reproduction, as a
//! job of its own, so each has a conclusion GitHub reports. A `plan` job lists them: it checks out the
//! default branch, never the pull request's code, installs ratchet from the pinned revision and never
//! from a cache (an earlier run of this pull request ran its code, which could have written to this
//! pull request's cache), reads the ledger, and writes the matrix. Each `check` job then checks out its
//! revision and runs its command, with no secrets and a read-only token. On the guarded side,
//! `github sign --checks` lists the same checks again from its own ledger, computes each job's name
//! itself (a digest of the proposal, the obligation, the revision and the command), reads that run's
//! jobs through the API, and signs one evidence event per check by the job of exactly that name, or
//! `unable` with the reason.

/// Where each workflow goes.
pub const TEST_FILE: &str = ".github/workflows/ratchet-test.yml";
/// Where the signing workflow goes.
pub const MAIN_FILE: &str = ".github/workflows/ratchet.yml";

/// The lines the base's test workflow must hold, as `init-workflow` writes them, before `sign --checks`
/// believes a job of it ran a check: the plan, the job's name from the matrix, its revision and command.
pub const CHECK_LINES: [&str; 6] = [
    r#"run: ratchet github checks --sha "$HEAD_SHA" --output "$GITHUB_OUTPUT""#,
    "matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}",
    "name: ${{ matrix.job }}",
    "ref: ${{ matrix.revision }}",
    "CHECK_COMMAND: ${{ matrix.command }}",
    r#"run: eval "$CHECK_COMMAND""#,
];

/// A command as the test workflow's `run:` line writes it.
pub fn command_line(command: &[String]) -> String {
    command
        .iter()
        .map(|a| shell_quote(a))
        .collect::<Vec<_>>()
        .join(" ")
}

/// What every job that runs ratchet installs.
fn packages(checks: bool) -> &'static str {
    if checks {
        "cli ratchet-git ratchet-github ratchet-linear ratchet-flow ratchet-review"
    } else {
        "cli ratchet-git ratchet-github ratchet-linear"
    }
}

/// `ratchet-test.yml`: runs the obligation's command on the pull request's head; with `checks`, also
/// lists the frozen checks and reproductions with the default branch's ratchet and runs each as a job.
pub fn render_test(obligation: &str, command: &[String], branch: &str, checks: bool) -> String {
    let mut out = TEST
        .replace("@OBLIGATION@", obligation)
        .replace("@COMMAND@", &command_line(command));
    if checks {
        out.push_str(
            &CHECK_JOBS
                .replace("@BRANCH@", branch)
                .replace("@PACKAGES@", packages(true)),
        );
    }
    out
}

/// `ratchet.yml`: signs, mirrors, observes and refreshes, always as the default branch defines it; with
/// `checks`, also signs each check's job.
pub fn render_main(
    branch: &str,
    obligation: &str,
    remote: &str,
    environment: &str,
    checks: bool,
) -> String {
    let install = INSTALL
        .replace("@PACKAGES@", packages(checks))
        .replace(
            "@BINARIES@",
            if checks {
                "\n            ~/.cargo/bin/ratchet-flow\n            ~/.cargo/bin/ratchet-review"
            } else {
                ""
            },
        )
        .replace("@KEY@", if checks { "-checks" } else { "" });
    MAIN.replace("@INSTALL@\n", &install)
        .replace("@ACTIONS_READ@\n", if checks { ACTIONS_READ } else { "" })
        .replace("@CHECK_STEPS@\n", if checks { CHECK_STEPS } else { "" })
        .replace("@BRANCH@", branch)
        .replace("@ENVIRONMENT@", environment)
        .replace("@OBLIGATION@", obligation)
        .replace("@REMOTE@", remote)
        .replace("@TEST_FILE@", TEST_FILE)
}

fn shell_quote(arg: &str) -> String {
    let plain = arg
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_./=:@+,".contains(c));
    if plain && !arg.is_empty() {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

const TEST: &str = r#"# Written by `ratchet github init-workflow`. See crates/cli/README.md in the ratchet repository.
#
# Runs the pull request's code, as the pull request has this file: so it holds no secrets, its token
# may only read, and all it reports is its conclusion. The `ratchet` workflow, which runs as the default
# branch defines it, signs that conclusion, and only if the pull request changed neither this file nor
# ratchet.toml. Keep the `run:` line of the obligation's step as `ratchet github init-workflow` writes
# it from ratchet.toml; other steps (toolchains, caches) may be added.
name: ratchet-test

on:
  pull_request:
    types: [opened, synchronize, reopened]

permissions:
  contents: read

jobs:
  test:
    runs-on: ubuntu-latest
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@v4
        with:
          ref: ${{ github.event.pull_request.head.sha }}
          persist-credentials: false
      - name: @OBLIGATION@
        run: @COMMAND@
"#;

const CHECK_JOBS: &str = r#"
  # The checks the ledger froze for this pull request's proposal, and its open findings' reproductions,
  # one job each. `plan` runs none of the pull request's code: it checks out @BRANCH@, installs ratchet
  # from the pinned revision, never from a cache (an earlier run of this pull request ran its code, which
  # could have written to its cache), and reads the ledger. `ratchet.yml` lists the checks again itself
  # and finds each job by a name it computes, so keep the lines of these two jobs as written; steps that
  # set up a toolchain may be added before the check's command.
  plan:
    runs-on: ubuntu-latest
    permissions:
      contents: read
    outputs:
      matrix: ${{ steps.plan.outputs.matrix }}
      count: ${{ steps.plan.outputs.count }}
    env:
      HEAD_SHA: ${{ github.event.pull_request.head.sha }}
      PR: ${{ github.event.pull_request.number }}
    steps:
      - uses: actions/checkout@v4
        with:
          ref: @BRANCH@
          fetch-depth: 0
      - name: Install ratchet from the pinned revision
        env:
          RATCHET_GIT: ${{ vars.RATCHET_GIT }}
          RATCHET_REV: ${{ vars.RATCHET_REV }}
        run: cargo install --locked --git "$RATCHET_GIT" --rev "$RATCHET_REV" @PACKAGES@
      - name: Fetch the pull request's commits, to read, never to run
        run: git fetch --no-tags origin "pull/$PR/head"
      - run: ratchet sync --pull-only
      - id: plan
        name: List the checks as the default branch's ratchet reads the ledger
        run: ratchet github checks --sha "$HEAD_SHA" --output "$GITHUB_OUTPUT"

  check:
    needs: plan
    if: needs.plan.outputs.count != '0'
    name: ${{ matrix.job }}
    runs-on: ubuntu-latest
    permissions:
      contents: read
    strategy:
      fail-fast: false
      matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}
    steps:
      - uses: actions/checkout@v4
        with:
          ref: ${{ matrix.revision }}
          persist-credentials: false
      - name: Run the check's command
        env:
          CHECK_COMMAND: ${{ matrix.command }}
        run: eval "$CHECK_COMMAND"
"#;

const INSTALL: &str = r#"      - name: Install ratchet
        uses: actions/cache@v4
        id: cache
        with:
          path: |
            ~/.cargo/bin/ratchet
            ~/.cargo/bin/ratchet-git
            ~/.cargo/bin/ratchet-github
            ~/.cargo/bin/ratchet-linear@BINARIES@
          key: ratchet-${{ vars.RATCHET_REV }}@KEY@
      - if: steps.cache.outputs.cache-hit != 'true'
        env:
          RATCHET_GIT: ${{ vars.RATCHET_GIT }}
          RATCHET_REV: ${{ vars.RATCHET_REV }}
        run: cargo install --locked --git "$RATCHET_GIT" --rev "$RATCHET_REV" @PACKAGES@
"#;

const ACTIONS_READ: &str = "      actions: read\n";

const CHECK_STEPS: &str = r#"      - name: Bind the proposal to its intent's checks, if no member has yet (only if the CI seat may)
        continue-on-error: true
        env:
          RATCHET_CI_KEY: ${{ secrets.RATCHET_CI_KEY }}
        run: ratchet --key-env RATCHET_CI_KEY --push "$RATCHET_REMOTE" intent bind "$HEAD_SHA"
      - name: Sign each check's job and each reproduction's, found by a name this step computes
        if: always()
        env:
          RATCHET_CI_KEY: ${{ secrets.RATCHET_CI_KEY }}
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: >
          ratchet --key-env RATCHET_CI_KEY --push "$RATCHET_REMOTE" github sign --checks --run-id "$RUN_ID"
          --sha "$HEAD_SHA" --guard-workflow @TEST_FILE@ --run-path "$RUN_PATH" --pr-head "$PR_HEAD"
"#;

const MAIN: &str = r#"# Written by `ratchet github init-workflow`. See crates/cli/README.md in the ratchet repository.
#
# Set up once:
#   - an environment @ENVIRONMENT@ with deployment branches "Selected branches: @BRANCH@", holding the secret
#     RATCHET_CI_KEY (the CI seat's key file) and, optionally, LINEAR_API_KEY. Never repository secrets:
#     those reach every pull request's workflows, a member's own added one included
#   - repository variables RATCHET_GIT and RATCHET_REV: where to build ratchet from, and the exact commit
#   - branch protection on @BRANCH@: require the status check `ratchet`, expected from GitHub Actions
#
# This file runs as the default branch defines it (`workflow_run`, `push`, `schedule`), never as a pull
# request has it, and it never checks out or runs a pull request's code.
name: ratchet

on:
  workflow_run:
    workflows: [ratchet-test]
    types: [completed]
  push:
    branches: [@BRANCH@]
  schedule:
    - cron: "*/15 * * * *"
  workflow_dispatch:

permissions:
  contents: read

env:
  RATCHET_REMOTE: @REMOTE@

jobs:
  # Signs the test run's conclusion as evidence, unless the pull request changed what produced it, and
  # mirrors the status. Everything about the pull request comes from the workflow_run payload, by env.
  # It runs only for the test workflow at its own path (a pull request can add another of the same name),
  # and only for the pull request's head.
  sign:
    if: >-
      github.event_name == 'workflow_run' && github.event.workflow_run.event == 'pull_request' &&
      github.event.workflow_run.path == '@TEST_FILE@' &&
      github.event.workflow_run.head_sha == github.event.workflow_run.pull_requests[0].head.sha
    runs-on: ubuntu-latest
    environment: @ENVIRONMENT@
    permissions:
@ACTIONS_READ@
      contents: write
      statuses: write
      pull-requests: write
      issues: write
    env:
      LINEAR_API_KEY: ${{ secrets.LINEAR_API_KEY }}
      HEAD_SHA: ${{ github.event.workflow_run.head_sha }}
      PR: ${{ github.event.workflow_run.pull_requests[0].number }}
      CONCLUSION: ${{ github.event.workflow_run.conclusion }}
      RUN_ID: ${{ github.event.workflow_run.id }}
      RUN_URL: ${{ github.event.workflow_run.html_url }}
      RUN_PATH: ${{ github.event.workflow_run.path }}
      PR_HEAD: ${{ github.event.workflow_run.pull_requests[0].head.sha }}
      TITLE: ${{ github.event.workflow_run.display_title }}
    steps:
      - uses: actions/checkout@v4
        with:
          ref: @BRANCH@
          fetch-depth: 0
@INSTALL@
      - name: Fetch the pull request's commits, to read, never to run
        run: |
          if [ -n "$PR" ]; then
            git fetch --no-tags origin "pull/$PR/head"
          else
            git fetch --no-tags origin "$HEAD_SHA"
          fi
      - run: ratchet sync
      - name: Propose, if the author hasn't (only if the CI seat may)
        env:
          RATCHET_CI_KEY: ${{ secrets.RATCHET_CI_KEY }}
        run: ratchet --key-env RATCHET_CI_KEY --push "$RATCHET_REMOTE" propose "$HEAD_SHA" --if-missing
      - name: Sign the test run's conclusion, unless the pull request changed the test workflow or ratchet.toml
        env:
          # A cancelled or skipped run says nothing either way: `unable` is on the record and changes nothing.
          RESULT: ${{ github.event.workflow_run.conclusion == 'success' && 'pass' || github.event.workflow_run.conclusion == 'failure' && 'fail' || 'unable' }}
          RATCHET_CI_KEY: ${{ secrets.RATCHET_CI_KEY }}
        run: >
          ratchet --key-env RATCHET_CI_KEY --push "$RATCHET_REMOTE" github sign --obligation @OBLIGATION@
          --result "$RESULT" --sha "$HEAD_SHA" --guard-workflow @TEST_FILE@ --run-path "$RUN_PATH" --pr-head "$PR_HEAD"
          --note "ratchet-test run $RUN_URL: $CONCLUSION"
@CHECK_STEPS@
      - name: Link Linear issues named in the title
        if: always() && env.LINEAR_API_KEY != ''
        env:
          RATCHET_CI_KEY: ${{ secrets.RATCHET_CI_KEY }}
        run: ratchet --key-env RATCHET_CI_KEY --push "$RATCHET_REMOTE" linear link "$HEAD_SHA" --from-text "$TITLE"
      - name: Mirror the status to GitHub
        if: always()
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          ratchet github status --sha "$HEAD_SHA"
          if [ -n "$PR" ]; then ratchet github comment --pr "$PR"; fi
      - name: Mirror the status to Linear
        if: always() && env.LINEAR_API_KEY != ''
        run: ratchet linear sync

  # The branch moved: report the block, naming the proposal whose tree it now has, or none.
  observe:
    if: github.event_name == 'push'
    runs-on: ubuntu-latest
    environment: @ENVIRONMENT@
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
@INSTALL@
      - run: ratchet sync
      - env:
          RATCHET_CI_KEY: ${{ secrets.RATCHET_CI_KEY }}
        run: ratchet --key-env RATCHET_CI_KEY --push "$RATCHET_REMOTE" observe "$GITHUB_SHA"

  # Approvals arrive by `ratchet approve` and `ratchet sync` from members' machines, which push only
  # ratchet refs and start no workflow. This sets every open pull request's status again.
  refresh:
    if: github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'
    runs-on: ubuntu-latest
    environment: @ENVIRONMENT@
    env:
      LINEAR_API_KEY: ${{ secrets.LINEAR_API_KEY }}
    permissions:
      contents: read
      statuses: write
      pull-requests: write
      issues: write
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
@INSTALL@
      - run: git fetch --no-tags origin "+refs/pull/*/head:refs/remotes/origin/pr/*"
      - run: ratchet sync --pull-only
      - env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: ratchet github refresh
      - if: env.LINEAR_API_KEY != ''
        run: ratchet linear sync
"#;
