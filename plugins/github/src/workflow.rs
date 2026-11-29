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

/// Where each workflow goes.
pub const TEST_FILE: &str = ".github/workflows/ratchet-test.yml";
/// Where the signing workflow goes.
pub const MAIN_FILE: &str = ".github/workflows/ratchet.yml";

/// A command as the test workflow's `run:` line writes it.
pub fn command_line(command: &[String]) -> String {
    command
        .iter()
        .map(|a| shell_quote(a))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `ratchet-test.yml`: runs the obligation's command on the pull request's head, and nothing else.
pub fn render_test(obligation: &str, command: &[String]) -> String {
    TEST.replace("@OBLIGATION@", obligation)
        .replace("@COMMAND@", &command_line(command))
}

/// `ratchet.yml`: signs, mirrors, observes and refreshes, always as the default branch defines it.
pub fn render_main(branch: &str, obligation: &str, remote: &str, environment: &str) -> String {
    MAIN.replace("@BRANCH@", branch)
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
      contents: write
      statuses: write
      pull-requests: write
      issues: write
    env:
      LINEAR_API_KEY: ${{ secrets.LINEAR_API_KEY }}
      HEAD_SHA: ${{ github.event.workflow_run.head_sha }}
      PR: ${{ github.event.workflow_run.pull_requests[0].number }}
      CONCLUSION: ${{ github.event.workflow_run.conclusion }}
      RUN_URL: ${{ github.event.workflow_run.html_url }}
      RUN_PATH: ${{ github.event.workflow_run.path }}
      PR_HEAD: ${{ github.event.workflow_run.pull_requests[0].head.sha }}
      TITLE: ${{ github.event.workflow_run.display_title }}
    steps:
      - uses: actions/checkout@v4
        with:
          ref: @BRANCH@
          fetch-depth: 0
      - name: Install ratchet
        uses: actions/cache@v4
        id: cache
        with:
          path: |
            ~/.cargo/bin/ratchet
            ~/.cargo/bin/ratchet-git
            ~/.cargo/bin/ratchet-github
            ~/.cargo/bin/ratchet-linear
          key: ratchet-${{ vars.RATCHET_REV }}
      - if: steps.cache.outputs.cache-hit != 'true'
        env:
          RATCHET_GIT: ${{ vars.RATCHET_GIT }}
          RATCHET_REV: ${{ vars.RATCHET_REV }}
        run: cargo install --locked --git "$RATCHET_GIT" --rev "$RATCHET_REV" cli ratchet-git ratchet-github ratchet-linear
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
      - uses: actions/cache@v4
        id: cache
        with:
          path: |
            ~/.cargo/bin/ratchet
            ~/.cargo/bin/ratchet-git
            ~/.cargo/bin/ratchet-github
            ~/.cargo/bin/ratchet-linear
          key: ratchet-${{ vars.RATCHET_REV }}
      - if: steps.cache.outputs.cache-hit != 'true'
        env:
          RATCHET_GIT: ${{ vars.RATCHET_GIT }}
          RATCHET_REV: ${{ vars.RATCHET_REV }}
        run: cargo install --locked --git "$RATCHET_GIT" --rev "$RATCHET_REV" cli ratchet-git ratchet-github ratchet-linear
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
      - uses: actions/cache@v4
        id: cache
        with:
          path: |
            ~/.cargo/bin/ratchet
            ~/.cargo/bin/ratchet-git
            ~/.cargo/bin/ratchet-github
            ~/.cargo/bin/ratchet-linear
          key: ratchet-${{ vars.RATCHET_REV }}
      - if: steps.cache.outputs.cache-hit != 'true'
        env:
          RATCHET_GIT: ${{ vars.RATCHET_GIT }}
          RATCHET_REV: ${{ vars.RATCHET_REV }}
        run: cargo install --locked --git "$RATCHET_GIT" --rev "$RATCHET_REV" cli ratchet-git ratchet-github ratchet-linear
      - run: git fetch --no-tags origin "+refs/pull/*/head:refs/remotes/origin/pr/*"
      - run: ratchet sync --pull-only
      - env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: ratchet github refresh
      - if: env.LINEAR_API_KEY != ''
        run: ratchet linear sync
"#;
