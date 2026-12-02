# `ratchet-pipeline`

The pipelines that produce Ratchet's review events: the brief, respond and implement, each step a session-runner
role ([`ratchet-session`](../session/README.md)), and everything signed through the existing commands (`finding
add`, `review done`, `finding decide`, `propose`). Roles: `service`. Not normative. It defines and emits no kinds,
and it knows no agent, forge or team: roles name their agents (`[session.role.<role>] agents`,
[plugins](../../docs/plugins.md) §8a), the steps' prompts are generic and replaced by files, and every threshold is
configured.

| Command | Does |
| --- | --- |
| `pipeline run [--kind review\|respond\|implement] [--proposal P]` | The pipeline for the work item in `RATCHET_WORK_ITEM` (its action picks the kind); exits 0, `held_exit` (76) for a person, or 1 |
| `pipeline show` | What each pipeline runs, as configured |
| Query `capacity` | For `ratchet work` with `[work] capacity = "pipeline"`: room and an agent for every role a pipeline starts with, as the session runner says of each |

It is the `[work.run]` command for the actions it runs:

```toml
[work]
capacity = "pipeline"

[work.run]
review = ["ratchet", "pipeline", "run"]
respond = ["ratchet", "pipeline", "run"]
implement = ["ratchet", "pipeline", "run"]
```

## Configuration

```toml
[pipeline]
ratchet = ["ratchet"]      # how it calls ratchet: session run, finding add, review done, ...
push = "origin"            # each signing command pushes there; "" for none. Steps never push: they run at once
held_exit = 76             # `[work] held_exit` must match

[pipeline.review]          # the brief
reviewers = ["reviewer.code", "reviewer.security", "reviewer.intent"]   # any roles, in parallel
verifier = "verifier"      # checks each finding; "" leaves every finding unverified
block = "high"             # a confirmed finding at or above this blocks
ask = "medium"             # a non-blocking finding at or above this is put to the author; "blocking": none is
late = "high"              # a later round's finding off the delta reaches the author only at or above this
drop = [{ category = ["nit", "style"] }]   # a finding any rule takes is dropped (severity, category, reviewer, path)
near = 5                   # lines apart that are one place, for deduplicating
similar = 60               # percent of shared words that make two summaries one finding
rerun = true               # a confirmed finding's reproduction is run here too, and must fail
# rerun_programs = ["cargo"]   # only these programs, when set
# rerun_timeout = 600
max = 40                   # findings signed in one round, at most

[pipeline.review.second]   # a second opinion once the brief passes
reviewers = ["second-opinion"]
verifier = "verifier"      # never one of its reviewers: refused if it is

[pipeline.respond]
role = "responder"
order = ["conflict", "ci", "blocking", "threads", "asks", "comments"]   # and "requests" (labels); unlisted kinds go last
reply = ["ratchet", "github", "reply", "--pr", "{pr}", "--body", "{body}"]
reply_to = ["ratchet", "github", "reply", "--pr", "{pr}", "--to", "{to}", "--body", "{body}"]
mark = ["ratchet", "github", "signals", "--pr", "{pr}", "--mark"]
hold = true                # a round that shrinks neither the open findings nor the delta is held

[pipeline.implement]
planner = "planner"        # skipped when the role names no agent
role = "author"
propose = true

[pipeline.prompts]         # what each step is asked, after its role's own prompt
# reviewer_file = ".ratchet/prompts/review.md"      # every reviewer role
# "reviewer.security_file" = ".ratchet/prompts/security.md"   # one role
# verifier, planner, author, responder: likewise

[session.role."reviewer.code"]    # each role names its agents where every role does
agents = ["some-agent"]
[session.role."reviewer.security"]
agents = ["some-agent", "another-agent"]   # in turn, as any role's
[session.role.verifier]
agents = ["another-agent"]
[session.role.second-opinion]
agents = ["a-third-agent"]
worktree = "detached"      # roles named `reviewer.*` and `verifier*` read a detached checkout by default; others say so
```

## A step

Each step is `ratchet session run --role <role> task=... input=... output=... result_file=...`, a process of its
own, so it gets everything a session does: room on the machine, its worktree, settings and a charter it can't edit,
restarts, questions to a person, gates, holds and teardown. Its task follows the role's prompt (or goes where the
prompt says `{task}`); `{input}` is a file the pipeline wrote and `{output}` (also `RATCHET_OUTPUT`) where the step
writes its answer, as JSON; a hosted agent's text result lands there. A held step holds the pipeline and a failed
one fails it, with nothing signed.

## The brief

1. **Reviewers, in parallel.** Each reviewer role is given the proposal, the scope (`full` on the line's first round;
   on a later one `delta`, the files the round before didn't see), the line's findings with any decision on them,
   and the frozen criteria, and answers `{ "findings": [{ summary, severity, category, path, lines, detail, repro,
   criterion }] }`. The pipeline waits for every one before anything is signed, so the author is never asked about
   one reviewer's answer while another's is still coming.
2. **One list.** Paths placed on the tree (a diff's `b/` dropped), lines normalized; a finding two reviewers raised
   kept once, at its higher severity, with both reviewers; one the line has already (by place and by words) dropped,
   so a decided finding is never raised again; nits dropped by `drop`'s rules.
3. **The verifier**, an independent role, answers `{ "verdicts": [{ id, verdict, repro, note }] }`: confirmed,
   refuted or unverified, with the reproduction it ran where a test can show it. With `rerun`, the pipeline runs
   each confirmed finding's reproduction on a checkout of the revision (never with the signing key in its
   environment): one that doesn't fail there shows nothing, and the finding is unverified.
4. **Where.** On the line's first round, `first`. Later, against the diff since the round before (the delta) and
   since the first round, by line where git can say: `delta`, `earlier` (an earlier round changed it), `miss` (code
   unchanged since the first round: the first round missed it), `unplaced` (no file).
5. **Blocking and asked.** Blocking: confirmed at or above `block`, or a frozen criterion nothing covers, confirmed.
   Asked: not blocking, not refuted, at or above `ask`, and on new code (`first` or `delta`), or at or above `late`.
   Off new code under `late`, a finding neither blocks nor reaches the author: it stays in the brief, folded, for the
   human reviewer.
6. **Signed.** Each through `ratchet finding add` (`--where`, `--blocking` or `--no-block`, its reproduction if its
   arguments are plain), then `ratchet review done --pass brief --asks <names> --misses <n>`, with `--then second`
   when the brief passed (no blocking finding open) and a second opinion is configured.

**The second opinion** is the pass `second`: `ratchet-review`'s queue makes the review due again on the same
proposal, and the same pipeline runs `[pipeline.review.second]`'s reviewers, its findings verified by its own
verifier. While it is due, the author's work from findings waits for it (`[review] batch`), so both passes' asks
reach the author in one round.

## Respond

The queue item's outside signals, open blocking findings and failed checks, and the findings rounds put to the
author that no decision answers, sorted into kinds and handed to the responder role in `order`. It fixes and pushes,
and answers `{ "replies": [{ to, body }], "decisions": [{ finding, decision, reason }] }`. Each reply goes through
`reply_to` (`to` is `thread:<id>`) or `reply`; each decision through `ratchet finding decide`, only for a finding
it was asked; a pushed head no proposal names is proposed; and once the round answered something, `mark` moves the
signals watermark.

**Progress.** Before and after, the open findings: open blocking findings (one not bound to the new proposal yet
counts as it stood), undecided asks, and outside signals the queue still lists. A round that shrinks neither those
nor the delta (what it pushed, in files, against the delta the line's last round looked at) is held, so a person
looks before another round goes the same way. A round that pushed nothing and answered nothing is held.

## Implement

The planner role, given the intent and its frozen criteria, writes a plan; then the author role makes the change
with tests on its private branch, pushes and proposes; its `ready` waits for the session runner's self-check (the
frozen checks that name a command, at the pushed head). A pushed head no proposal names is proposed with this
machine's key, the agent's share.

## Trust

Nothing here holds a key or signs: the commands it runs sign with the machine's key, through the core, under every
check they make (a reviewer that is the author's voice is refused, a blocking finding needs `oblige`, a decision is
the author's). A reviewer's machine signs findings and rounds; an author's machine signs decisions and proposals.
What the pipeline decides (merging, places, verdicts, `where`) is the reviewer's word, as a finding always is; a
finding only escalates, and only CI's `repro` evidence, an answer from a member other than the author, or a waiver
gets past a blocking one.

## Tests

`plugins/pipeline/tests/describe.rs` (the handshake), unit tests beside each module, and
`crates/cli/tests/pipeline.rs` through the binaries, against `fake_agent.py` and the fake tmux.
