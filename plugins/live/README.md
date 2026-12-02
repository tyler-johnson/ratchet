# `ratchet-live`

Live checks as evidence: an intent's frozen criteria that need a machine's resources (a running stack, a browser,
a device) rather than a clean checkout, run on a machine that has them, each under its tool's gates and lease
([`ratchet-gate`](../gate/README.md)), and signed as one evidence event per criterion through the core's evidence
path. Files a check leaves behind, as screenshots, go to an artifact store; the evidence names each by digest and
by a link pinned to its content. Roles: `service`. Not normative. It defines no kinds and drafts only `evidence`.

## Marking a criterion live

In the checks file `intent ready --checks` freezes, a check's command starts with `live:<tool>`:

```
- **C1** (e2e) Signing in shows the dashboard, run: `live:browser specs/sign-in.spec`
- **C2** (e2e) The upload dialog fits a small window, run: `live:visible upload`
- **C3** (inspection) The empty state reads well
```

Nothing else in the format changes: the criterion's `command` is `["live:browser", "specs/sign-in.spec"]`, frozen
with the rest. `ratchet-flow` reads the prefix: `intent check` and the per-check jobs CI runs on GitHub (its
`checks` query) leave live criteria out, since they'd fail where no stack runs, and with `[flow.live]` a live
criterion becomes an obligation of its own kind rather than CI's:

```toml
[flow.live]                 # what a live check becomes when frozen; without it, its method's ([flow.methods])
kinds = ["live"]
by = "dev/*"                # a member's machine, or a seat of the team's live machines
apart = "author"
```

A seat that runs live checks needs `evidence/live main`, and `narrow/live main` for its evidence to name what it
read. An agent's share is its grantor's voice, so with `apart = "author"` the grantor's machine running the check
for its own agent doesn't count, and another member's does.

## Commands

| Command | Does |
| --- | --- |
| `live plan [<proposal>] [--json]` | For each open proposal under an intent (or the one named), each live criterion and each one for a person: what its obligation's state is and what `check` would do |
| `live check [<proposal>] [--only C1,C2] [--reads P,Q] [--wait S]` | Runs each live criterion that is due, under its tool's gates and lease, and signs one evidence event per criterion run; exits 75 when one was deferred because a gate or lease wouldn't open |
| `artifact put <file>... [--json]` | Keeps files in the artifact store and prints each one's digest and link |

`live check` refuses to run where the signing key is in the process's environment (`--key-env`, `RATCHET_KEY`), as
`intent check` does: it runs the proposal's code. Use a key file or the signer.

## What decides a run

The kernel's state of the criterion's obligation on the proposal, as `status` gives it:

| State | `live check` |
| --- | --- |
| `unmet` | Runs it |
| `met` | Doesn't: evidence current here already counts, made here or carried from an earlier revision whose reads are unchanged. A docs-only or tests-only change carries a narrowed pass with no run |
| `refuted`, `disputed` | Doesn't: a current fail stays current whatever passes later (judging §3), so a pass would only dispute it. A change to what it read, or a marked set-aside, is the way past; that is gap 12 |
| `waived` | Doesn't |
| doesn't bind | Doesn't: its change misses the check's names, or it is an adopted line's revision no member's sync has bound yet |

## Tools

```toml
[live]
wait = 0                    # seconds a check waits for its gates and lease; 0 defers at once (exit 75)

[live.tools.browser]
command = ["scripts/e2e"]  # put before what the criterion names after `live:browser`
gates = ["browser"]         # [gate.*] resources a run holds a slot of
lease = "stack"             # a [gate.*] lease a run uses, brought up when it isn't
reads = ["web/*", "api/*"]  # what a run reads, when neither --reads nor the command says
retries = 2                 # run a fail again, up to this many times, before calling it one
flaky = "pass"              # what a fail and then a pass signs: pass (the default), fail or unable
compare_base = true         # run a fail on the commons' head too: a regression, or broken there already
pre_existing = "fail"       # what a fail that fails on the head too signs: fail (the default) or unable
timeout = 1800              # seconds; a run stopped for time is unable, not a fail
artifacts = true            # files left in $RATCHET_LIVE_ARTIFACTS go to the store

[live.tools.visible]
person = "needs a visible window"   # never run here: for the user
```

The names, commands and paths above are examples. A criterion naming a tool this machine has no `[live.tools.*]`
for is not run, and says so.

**The run.** The command runs in a checkout of the proposal's revision the domain makes, its output on standard
error, with the environment `ratchet` was given, the gate's and lease's variables (`RATCHET_GATE_<NAME>_VALUE`,
`RATCHET_LEASE_<NAME>_VALUE`, ...), and:

| Variable | Is |
| --- | --- |
| `RATCHET_LIVE_CHECK`, `RATCHET_LIVE_TOOL`, `RATCHET_LIVE_PROPOSAL` | The criterion's id, the tool, the proposal |
| `RATCHET_LIVE_REVISION`, `RATCHET_LIVE_DIR`, `RATCHET_LIVE_SIDE` | The revision and checkout it runs on, and `proposal` or `base` |
| `RATCHET_LIVE_ATTEMPT` | 1, then 2 and on for retries |
| `RATCHET_LIVE_ARTIFACTS` | A directory for files to keep, as screenshots |
| `RATCHET_LIVE_READS` | A file the command may write name patterns to, one a line: what it read, more precisely than the tool's `reads` |

**What is signed per criterion.** One `evidence` event toward the criterion's obligation, of the first kind it takes
that the key may give, `pass`, `fail` or `unable`:

- **Result.** A pass on the first attempt is `pass`. A fail and then a pass is `flaky`'s word. Every attempt
  failing is `fail`; with `compare_base`, the command runs once more on the commons' head, and a fail there too is
  `pre_existing`'s word, its note saying "pre-existing", a pass there making it a regression. A run that couldn't
  start, or was stopped for time, is `unable` with why: it counts for nothing, and the obligation stays `unmet`, so
  the next `live check` runs it again.
- **Reads.** `--reads`, else what the command wrote to `RATCHET_LIVE_READS`, else the tool's `reads`. With
  `narrow/<kind>` the evidence is judged by those names only, so it carries wherever they are unchanged; without
  it, the run is signed on the whole tree and says so.
- **Detail.** The note (`live:<tool> <command> on <proposal>: <result>`, with attempts and the comparison), and
  under `extra.live`: the check, the tool, the command, each attempt (`on`, `result`, how it ended, its time), the
  base's result and the classification, and each artifact's `name`, `digest`, `bytes` and `link`.

Criteria that run nothing aren't signed: those met, refuted, disputed or waived, those deferred, and those for the
user.

**For the user, and left open.** A criterion that needs a person (a tool with `person`, or one shown by inspection
or demonstration) is never run here, and nothing is signed for it: `live plan` and `live check` list it as "for the
user" with why, and its obligation stays `unmet`, so the decision stays closed until a person records what they saw
(`ratchet evidence record --obligation C2 --result pass`). Signing `unable` instead would change nothing the kernel
judges (judging §3: unable never counts), would put an event on the record beside the person's later one for every
revision, and needs a key that may give that kind, which a machine's seat for live checks usually may not
(`inspection`, apart from the author). What a person must do is already said by the frozen criterion; the plan
repeats it.

**Deferred.** When a tool's gate or lease won't open within `--wait` (or `[live] wait`), the criterion is
deferred: nothing is signed, the reason is said, and `live check` exits 75, which a runner reads as "try later".

## Artifacts

```toml
[live.artifacts]
store = "git"                                   # git, github, dir or command
repo = "git@forge.example.org:team/evidence.git"   # any URL or path git can push to
branch = "evidence/{yyyy}-{mm}"                 # one branch a month; default artifacts/{yyyy}-{mm}
path = "{digest}/{name}"                        # the default: the path is the content's
link = "https://forge.example.org/team/evidence/blob/{commit}/{path}"
author = "evidence bot <evidence@example.org>"
```

| Store | Keeps a file by | Its link |
| --- | --- | --- |
| `git` | A commit on the branch, pushed through a bare cache (`RATCHET_ARTIFACTS_CACHE`, `[live.artifacts] cache`, or the state directory); the same bytes at a path already there aren't committed again | `link` filled, or `<repo>@<commit>:<path>` |
| `github` | A forge's contents API (`api`, default `https://api.github.com`; `repo` as `owner/name`; `token_env`, default `GITHUB_TOKEN`), making the branch from `from` (default `main`) when it isn't there | `link`, default `<web>/{repo}/blob/{commit}/{path}` |
| `dir` | A copy under `dir` | `link` filled, or `file://` |
| `command` | The team's `command`, with `{file}`, `{digest}`, `{short}`, `{name}` and `RATCHET_ARTIFACT_FILE`, `_DIGEST`, `_NAME` | The first line it prints |

Templates take `{digest}`, `{short}`, `{name}`, `{yyyy}`, `{mm}`, `{dd}`, and for links `{path}`, `{branch}`,
`{commit}`, `{repo}` and `{dir}`. A link names a commit, so it is pinned twice: by the commit and by the digest in
the path. The ledger holds the digest and the link, never the file: a screenshot can show personal data, so the
store is the team's to choose and to keep private.

## Tests

`tests/store.rs`: a directory; a local bare repository, a month's branch, the same bytes committed once, and
another clone's push in between kept; a forge's contents API through the HTTP fake, the branch made when missing and
a file already there found by its commit, with the exact requests; a command printing the link.
`crates/cli/tests/live.rs`: the whole flow through `ratchet`, against stand-in scripts for the stack and the
browser runner. Not tested: `flaky = "unable"`, `pre_existing = "unable"` and a base that fails too, a run stopped
for time inside a check, `--only` and `--wait`, the real memory readings (only their parsing is), and the `github`
store against a real forge.
