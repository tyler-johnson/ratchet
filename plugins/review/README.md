# `ratchet-review`

Review on the record, kept to what a reviewer may do ([plugins](../../docs/plugins.md) §12). Roles: `process`. Not
normative.

A reviewer, a person or an agent under a member's grant, can only escalate. It adds findings, and a blocking
finding adds an obligation to the proposal it is about, so the decision stays closed until a member other than the
author answers it, CI shows its reproduction now passes, or a member waives it, which is marked. A reviewer agent's
grant holds `oblige` and nothing else, so its judgment never clears anything.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `finding` | The proposal, a name made from the finding (`F3a9c`, so two reviewers who didn't see each other never share one), `severity`, `verdict` (confirmed, unverified, refuted), whether it blocks, a `summary` of at most 140 characters, a digest of the whole claim, and optionally `category`, `path`, `lines`, `repro` (a command that fails while it holds and passes once it's fixed), which `reviewer` found it, `clears`: the evidence kinds its obligation takes, and `where` it was found against the line's earlier rounds (`first`, `delta`, `earlier`, `miss`: code unchanged since the first round, `unplaced`) | Any member, or a share under one |
| `round` | That a reviewer looked at a proposal: `scope` (full, scoped, mechanical), `since` (the earlier proposal of the same work), the `delta` in files, how many findings and blocking, the reviewers, a cost, its `cause` (`review`, `finding`, `ci`, `conflict`, `push`, `request`), and optionally its `pass`, the pass due next (`then`), the findings it puts to the author (`asks`) and its first-round `misses` | The same |
| `review.decision` | The author's decision on a non-blocking finding: the finding's event and name, the proposal it was decided on, `fix`, `defer` or `wontfix`, and a `reason` of at most 140 characters. It clears nothing | The voice of the finding's line of work (its author's seat, or a share under it), the first per finding |
| `review.ready` | The line's person says it is ready for review, or (`undo`) takes that back: the line's latest `proposal`, the `asks` still open when signed, and a `note` of at most 280 characters | The seat whose voice the line is, by its own key, never a share |
| `review.signals` | Outside events since a line of work's last round that give its author work: the proposal, the `source` and its opaque `ref` (`owner/name#12`), an `action` (`respond`, `recheck`, `reply`, `mechanical`), `items` (a type and an id each, as `ci:<head>:<check>`, `comment:<id>`; never text or names), the watermark `read_to` and `base`, and the `causes`. One with no items is a watermark alone. Any forge's or CI system's plugin drafts it (`ratchet-github` does); nothing judges by it | The same |

| Command | Does |
| --- | --- |
| `review grant --agent <key> [--events N]` | A member's share for a reviewer agent: `oblige` on the commons and nothing else |
| `finding add <proposal> --severity S --summary T [--verdict V] [--blocking \| --no-block] [--path P] [--lines L] [--site P:L ...] [--category C] [--reviewer R] [--claim TEXT] [--repro CMD] [--decision F]` | Signs a finding; a confirmed high or critical, or one marked `--blocking`, also adds an obligation named like it. Refused when the signer is the proposal's own voice, unless `--own` |
| `finding list [<proposal>] [--json]` | The findings on a line of work, with each blocking one's state on its latest proposal |
| `finding recurring [--json]` | The finding categories review keeps catching: each with `[review] recurring_min` (3) or more findings on two or more lines of work, landed ones included, refuted findings left out, with its latest finding. It decides nothing |
| `finding decide <F> fix\|defer\|wontfix [--reason T] [--rule T [--applies-to P,Q]] [--proposal P]` | The author's decision on a finding that doesn't block, once: refused from anyone but the line's voice, on a blocking finding, and without a reason for `defer` and `wontfix`; deciding again says what was decided |
| `finding repro [<proposal>]` | With `[review] repro = true`, on a seat that gives `repro` evidence: runs each open blocking finding's reproduction, if `[review] repro_programs` allows its program, first on the proposal it was found on, where it must fail, then on the latest, and signs that result. Refused where the signing key is in the environment |
| `review done <proposal> --scope S [--reviewers a,b] [--cost C] [--cause a,b] [--pass P] [--then Q] [--asks F1,F2] [--misses N] [--decisions F1,F2]` | Records the round: with which pass it was (`brief`, `second`), the pass due next on the same proposal, the findings it puts to the author, and how many were on code unchanged since the line's first round. Refused on the signer's own voice's work; such a round wouldn't count anyway |
| `ready <proposal> [--note T] [--undo]`, `ready --list [--json]` | With `[review] ready = true`: the line's person says its latest proposal is ready, once `[review] ready_requires` is settled, or takes it back; `--list`, the lines waiting on this seat's ready and what each has open. Refused from a share, from another seat, and on a proposal that isn't the line's latest |
| `review queue [--json]` | What each open line of work waits on: `implement`, `review` (with the round's size), `respond`, `answer`, `ready`, `evidence`, `decide`, `land`, and from outside signals `respond`, `recheck`, `reply` or `mechanical` |
| Hook `status-changed` | Binds a new proposal to each blocking finding still open on the one before it, when the signer may |
| Query `repros` | For `{ proposal }`, with `[review] repro = true`: what `finding repro` would run there, each finding's obligation, the revision it was found on and the command; `ratchet-github` runs two jobs for each |
| Query `findings` | For `{ proposal }`: every finding on its line of work, with its state on the line's latest proposal, and the line's rounds; `ratchet-github`'s brief is rendered from it |
| Query `recurring` | What `finding recurring` lists: `{ recurring: [{ category, findings, lines, latest }] }`; the board's Recurring findings panel shows it |

**A line of work** is the proposals made under one share, or else by one author from one branch. A finding's
obligation asks, by digest, the finding's own id, so every proposal of the line it binds gets the same definition,
and evidence that carries (narrowed, see the trial's README) carries.

**A round's size** comes from the delta since the last round: the names either proposal changes whose content differs
between them. With no round yet, a delta past `[review] scoped_max` (20 files), or the drift since the last full round
past `[review] drift_budget` (60): full. A smaller delta: scoped. None at all: no review, only evidence. Sizing
decides effort, never acceptance: the kernel still needs evidence valid for the final version on every obligation.

**What clears a finding.** By default only a member other than the author (`answer`) or a marked waiver. With
`[review] repro = true`, a finding signed with a reproduction can also be cleared by CI's `repro` evidence, but only
from a reproduction that failed on the proposal it was found on: one that never reproduced shows nothing. Its
arguments are plain words, never options, and the program must be on `[review] repro_programs`. A reproduction
names a test in the author's tree, so the author can still change what it runs: turn it on where that's acceptable.

**Findings that recur** ([decisions](../../docs/decisions.md) O130). A category found again and again across lines of
work is one review keeps catching by hand. A lint rule or a test that an obligation runs would catch it before review,
so `finding recurring` lists such categories, and the board shows them. It changes nothing: making one an obligation
is `[obligation.<name>]` in `ratchet.toml` and `ratchet charter propose`, decided like any other charter change.
Findings with no `category` aren't grouped.

**Re-binding** doesn't depend on the order of a line of work: a new proposal is bound to every blocking finding of
its line that no proposal of the line has met or waived.

**Answering.** A member other than the author records `ratchet evidence record --obligation F3a9c --result pass`
with their `evidence/answer` capability; CI's `evidence/repro` comes from `finding repro`; a member's `ratchet waive
<p> --obligation F3a9c -m <why>` gets past one, marked wherever it counts.

**Outside signals.** The last `review.signals` naming a line's latest proposal, if it lists items, is work for the
author's voice: `respond` adds `signals:<event>` to what the author responds to, and `recheck` (sweep the whole
change), `reply` (answer, push nothing) and `mechanical` (apply suggested edits as they are) are actions of their own.
The item carries the `signals`, their `cause` and `signals_ref`. A later signals event with no items, a watermark a
round left, answers it, and so does a new proposal: its review is then due, sized `mechanical` when the round
before was. Signals only make work; a ruling still needs a member's key.

**Asking each question once.** A round's `asks` are findings put to the author. Each one no decision answers is
`ask:<name>` in what the author responds to, until the author decides it (`finding decide`); a decided finding is
never asked again, and the `findings` query gives each finding's `where`, its decision and reason, and the line's
pending `asks`. A decision is a `review.decision`, not an answer: an answer is evidence on a blocking finding's
obligation from a member other than the author, and clears it; a non-blocking finding has no obligation, and the
author's choice about it must move nothing the kernel decides. Readers take a decision only from the voice of the
finding's line, and only the first.

**Passes and batching.** A round may name the pass due next on the same proposal (`then`, as a second opinion once a
brief passed): `review` waits again, with `pass`, until a round of that pass is recorded. While any review pass on a
line's latest proposal is due, the author's work from findings (blocking findings, refuted checks, asks) waits, kept
in the item's `batched`, so every reviewer's answer on a head reaches the author in one round. `[review] batch`:
`true` (the default), `"all"` (outside signals wait too), `false`.

**Answers only a person gives.** `[review] person_answers` names finding categories (`[]` by default) whose
decisions count only from the line's seat by its own key. `finding decide` on one of them from a share is refused,
and readers ignore such a decision. A pending ask in one of them is `answer` in the queue, the person's, and isn't
among the asks the author's agent is given; it is batched as the others are.

**The author's ready** ([design](../../docs/ready.md) §5). With `[review] ready = true` (off by default, and then
nothing here changes anything), a line whose review rounds are done waits on `ready` until its seat says so. The
item's `ready` says whether it is, and `ready_open` what `[review] ready_requires` would refuse, each as
`<condition>:<name>`.

```toml
[review]
ready = true
ready_requires = ["asks", "blocking"]   # any of asks, blocking, evidence, review; none by default
ready_on_push = "drop"                  # or "keep" (until undone), "keep-mechanical" (over `none` and `mechanical` rounds)
ready_obligation = false                # true: bind each proposal to `ready`, met only by the line's seat's `ready` evidence
person_answers = []                     # finding categories only the line's person decides, as ["question"]
```

With `ready_obligation`, the binding hook binds each proposal to an obligation `ready` whose `by` is the line's seat,
and `ratchet ready` records that seat's `ready` evidence toward it, so landing waits on the author in the kernel. The
seat needs `evidence/ready` on the commons for that. Another member's `ready` evidence doesn't meet it.

**Sites and rules** ([design](../../docs/ready.md) §2 and §3). A finding may name every place it is about:
`--site P:L`, repeated, kept as `sites` with its own `--path` and `--lines` first. A decision may say what it makes
true (`--rule`, at most 140 characters) and the names it reaches (`--applies-to`, patterns as a share's names are
written: `src/*`, or one name). A decision with `applies_to` that no round has named in its `decisions` makes a
review due with cause `decision`, sized `rule`: the delta and every name on the latest proposal its patterns take,
listed in the item's `rule_names` (at most 500) and counted in its `delta`. `[review] decision_scope`: `"rule"` (the
default), `"full"`, or `"delta"` to only list the decisions. A finding against a decided rule names it with
`--decision F`.
