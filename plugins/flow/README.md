# `ratchet-flow`

The process layer of [building on](../../docs/building-on.md), kept small ([plugins](../../docs/plugins.md) §12).
Roles: `process`. Not normative.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `signal` | `source`, `external_id`, `digest`, a `summary` the source writes, optional `severity`, `tags`, `key`, `observed`, `about` (what it is about), `replay` (exact, partial, none: whether the scenario can be replayed) and `sensitivity` (public, internal, personal); `content` only if the source sets `store_content` | A seat whose `[source]` lists `signal` |
| `problem` | Signals framed as one: a `key`, the signals, a `summary` its framer writes, a `verdict` (confirmed, suspected, not-a-bug, duplicate, unclear), and optionally `layer`, `replay`, a `reproduction` reference and digest, the `issue` and what it duplicates | Any member |
| `intent` | The issue, linked signals, a digest of the criteria, the agent's key, its names and events, and its share. Its signer must hold `refine` | Any member |
| `criterion` | One acceptance check frozen with an intent: its issue, id (`C1`), method (test, analysis, inspection, demonstration), a digest of its text and its first 140 characters, the command that runs it if it names one, and the obligation it becomes. Its signer must hold `refine` | The intent's own signer, for that intent |
| `flow.link` | A signal and a target: an issue key or a proposal | Any member |

| Command | Does |
| --- | --- |
| `signal list [--all]` | Trusted signals and what they're linked to; `--all` shows the untrusted, marked |
| `signal show <id>`, `signal link <signal> <proposal or issue>` | One signal; a link |
| `problem open <KEY> --signals a,b --summary T --verdict V [--layer L] [--replay R] [--reproduction REF] [--issue ISSUE]` | Frames signals as one problem; with an issue, links each signal to it |
| `problem list`, `problem show <KEY>` | The problems framed, latest per key |
| `intent ready <ISSUE> --agent <key> [--names P] [--events N] [--notes T] [--checks FILE]` | Signs a share for the agent's key with `propose` only on the names, ending after N events and listing each check's obligation (kernel version 3 or later in force), refused where the key holds another live share with events left carrying a check this one wouldn't, and saying of each of the key's newest shares that has run out or was cut carrying checks this one won't, and of each older share it leaves live (P413, P421, P436), a criterion per check in the file, and the intent naming them |
| `intent show <ISSUE>` | Its intents, who refined them, and their checks |
| `intent check [<proposal>]` | Runs each check that names a command in a checkout of the proposal, and signs the result toward it |
| Hook `status-changed` | Binds a new proposal of an adopted line to its checks, when the signer may; an agent's proposal carries its share's, and one under an intent made ready before checks went into shares, bound to none of them, is said aloud (decisions P357), as is one its share's listed checks bind nothing: under a version other than 3 or later where it was judged, or whose change touches none of their names (P367); and one bound to none of the checks of another share of its key it might have been meant for, a live one newer, beside it or with events left, or each newest before its own, run out or cut (P421), read among the shares under its own share's seat, another seat's with events left being said as another seat's where the key is split by seat and its path carries a check nothing bound that the proposal's share's lacks (P452, P464) and each seat's newest before its own, run out or cut, read per seat, said as its own seat's is (P455, P462), since a proposal carries the checks on its own share's path and no other share's (P399, P414). The core's sync says when an agent's key is stuck, signing nothing though a live share has events left, and what a member can do, first `ratchet unshare` of a share in the way where that frees it (P414, with P412's remedies) |
| Query `checks` | For `{ proposal }`: the checks of its intent that name a command, live ones aside, each with its id, its obligation's id and the command; what `intent check` runs, and `ratchet-github` runs a job for each |
| Query `criteria` | For `{ proposal }`: every check of its intent, with its method, obligation id and kinds, its command, and for a live one its tool and the command after it; what `ratchet live` reads |
| Hook `after-land` | Asks the source of each signal linked to the landed proposal, or to its intent's issue, to report it addressed |

An intent counts only if the grant that made its share signed it, holding `refine`, and of those the first: anyone
can sign a kind the kernel doesn't know, so an agent could sign an `intent` naming its own share with no checks, and
readers ignore it. `intent check` refuses to run where the signing key is in the process's environment (`--key-env`,
`RATCHET_KEY`): the proposal's code it runs could read it there.

The share is what the kernel enforces: with no intent there is no grant, and the agent can't propose. That the
signer holds `refine`, and the schemas, are the client's checks.

A checks file is a Markdown list, one item per check, each starting with its id and an optional tag:

```
# Acceptance checks: ENG-9

- **C1** (unit test) Logging in on 2.3 works, run: `cargo test login`
- **C2** (inspection) The login page reads well on a narrow window
```

The tag sets the method: one naming an inspection, a screenshot or a manual look is an inspection, a demo or
"for the user" a demonstration, an analysis, review, lint, typecheck or other check an analysis, and anything else a
test. `[flow.methods.<method>]` says what each becomes (`kinds`, `by`, `apart`, `at_least`, `names`); by default a test
or an analysis is CI's `ci` evidence, and an inspection or a demonstration is a member's `inspection` evidence from
someone other than the author. The criterion records that obligation when it is signed, so a later change to
`ratchet.toml` changes no check already frozen.

## Drafts: checks an agent wrote, frozen by a member

`intent ready --checks` freezes checks a person wrote. Drafts let an agent write them first, with a person in charge
of what is frozen.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `flow.draft` | A version of an issue's checks and plan: the role and agent that wrote it, the round, the version it revised, each check as a criterion has it (id, method, digest, first words, command), and digests of the checks text, the plan and the issue as the drafter read it. Nothing is frozen | Any member |
| `flow.review` | One plan reviewer's answer to one version: `approved`, `revised` (naming the new version), `refused` (naming what it weakened) or `failed` | Any member |

| Command | Does |
| --- | --- |
| `intent draft <ISSUE> [--text FILE] [--again]` | The `drafter` role drafts, then the `plan-reviewer` role reviews; the issue's text from `[flow.draft] tracker`'s `issue-text` query (`linear`), or a file |
| `intent drafts [<ISSUE>]` | Each draft, its reviews, and whether it was frozen |
| `intent accept <draft> --agent <key> [--names P] [--events N] [--checks FILE] [--allow-removal]` | Freezes a draft, as `intent ready <its issue> --draft <draft>` does |
| Query `draft` | `{ issue, text, description }`: what a tracker's intake runs |
| Query `accept` | `{ draft, agent, names, events }`: a tracker's plugin mirroring an approval, on the approver's machine |

**Roles, not agents.** Every agent is configured, and none is built in or preferred. A role names none, one or
several, where every role's agents are named ([`ratchet-session`](../session/README.md)), and each is an agent
plugin ([plugins](../../docs/plugins.md) §8a), asked its `ask` method through the core:

```toml
[session.role.drafter]
agents = ["agent-one"]                     # tried in order until one answers; none: a person writes the checks
[session.role.plan-reviewer]
agents = ["agent-two", "agent-three"]      # none: no plan review
```

`[flow.roles]` and `[flow.agents]` stay as an alias: where `[flow.roles] <role>` is set it names the role's agents
instead, and a name with a `[flow.agents.<name>] command` is that command rather than a plugin:

```toml
[flow.roles]
drafter = ["agent-one"]

[flow.agents.agent-one]
command = ["my-drafting-agent", "--issue", "{issue}"]   # {issue}, {role}, {input} (a file holding the document)

[flow.draft]
review_rounds = 2              # at most this many rounds
review_mode = "turn"           # each reviewer reviews the last one's version; "parallel": all review one version
# drafter_prompt = "..."       # or drafter_prompt_file; plan_reviewer_prompt(_file) likewise; defaults are generic
# tracker = "linear"           # the plugin whose `issue-text` query `intent draft` asks
```

An agent plugin's `ask` is given the role, the issue, the prompt and the document, and answers `{ "text" }`, or
`{ "waiting": handle }` to be asked again with `resume` set to it. An alias command reads the prompt and then the
document on its standard input, with `RATCHET_ROLE`,
`RATCHET_ISSUE` and `RATCHET_INPUT` in its environment, and writes its answer: the checks in the checks-file format,
then a heading `# Plan` and the plan. A reviewer may answer `APPROVED` instead. A command that exits 75 will answer
later: its output is a handle, and the next run resumes it with `RATCHET_RESUME`, as a hosted agent answering by a
comment would. `roles::runners` (`src/roles.rs`) is the one place a role becomes the things that answer for it.

**A review never weakens a check.** Read mechanically against the version reviewed: every check stays by its id, and
its text may only grow at its end, so its tag (its method) and its command, which come first, can't change. New
checks may be added. A revision that drops or edits a check is refused whole (`flow.review` `refused`, naming each)
and the version stays; in a parallel round, the revisions that weaken nothing are folded in order, and a check two
reviewers tightened in ways neither extends refuses the later. The drafter's first version is held to the checks the
issue's own description states, the same way. A round in which nobody revised ends the review; so does the last.

**Freezing.** Only a member holding `refine` freezes: the criteria and the intent need it, as with `intent ready`. The
draft's text is kept in the clone that drafted it, by digest, and in the tracker if its plugin posts it; elsewhere,
`--checks <file>` gives it, and a file equal to the draft's checks is the draft. Checks that drop or edit any of the
draft's freeze only with `--allow-removal`, the member saying so, and the intent records the draft (`draft`) and what
was dropped (`dropped`). An agent's own share can't freeze anything: it holds no `refine`.

**Live checks.** A check whose command starts with `live:<tool>`, as `` run: `live:browser specs/sign-in.spec` ``,
needs a machine's resources (a running stack, a browser) rather than a clean checkout. `intent check` and the
`checks` query leave it out, so CI never runs it, and [`ratchet live check`](../live/README.md) runs it on a machine
that has the tool, under the tool's gates and lease. `[flow.live]` (`kinds`, `by`, `apart`, `at_least`, `names`)
says what a live check becomes when frozen, as `kinds = ["live"]`, `by = "dev/*"`, `apart = "author"`; without it,
its method's. The tool is letters, digits, `-` and `_`.

## Adoption: a person's proposal in the flow

An agent's proposals carry their intent's checks because the intent names the share they work under. A member's
own proposal works under no share, so `ratchet adopt` names its line of work instead: the author's seat and the
branch the domain found, as `ratchet-review` groups proposals.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `flow.adopt` | The proposal adopted, its line (`author`, `branch`), the issue, the criterion events frozen with it, a digest of the checks, the draft and what was dropped from it | A seat's own grant holding `refine`; its criteria from the same grant; of several for a line, the first |

| Command | Does |
| --- | --- |
| `adopt <proposal> [--issue K] [--text FILE] [--again]` | The `drafter` role drafts the issue's checks and plan (the issue from the proposal's keys, or `--issue`), and the `plan-reviewer` role reviews them, as `intent draft` does; then it says how a member freezes them |
| `adopt <proposal> --accept <draft\|latest> [--checks FILE] [--allow-removal]`, or `--checks FILE` alone | Freezes them: criteria and a `flow.adopt`, by a seat holding `refine`, and the proposal bound to each by `obligation` events |
| Query `adoptions` | Every adopted line, for `ratchet-ops`'s `[ops] person_lines` |

Each later proposal of the line is bound by the first clone holding `oblige` that sees it (the `status-changed`
hook), and the queries `checks` and `criteria`, `intent check` and the session self-check read
an adopted line's checks as they read an intent's. Run again, `adopt` binds what isn't bound and signs nothing
else. Obligations only close a decision, so a member adopting their own proposal makes it harder to land; what
they drop from the draft is named in `dropped`. A revision proposed from another branch is another line, and
carries none of it (gap 37 of the trial's README).
