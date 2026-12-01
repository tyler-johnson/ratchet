# `ratchet-review`

Review on the record, kept to what a reviewer may do ([plugins](../../docs/plugins.md) §12). Roles: `process`. Not
normative.

A reviewer, a person or an agent under a member's grant, can only escalate. It adds findings, and a blocking
finding adds an obligation to the proposal it is about, so the decision stays closed until a member other than the
author answers it, CI shows its reproduction now passes, or a member waives it, which is marked. A reviewer agent's
grant holds `oblige` and nothing else, so its judgment never clears anything.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `finding` | The proposal, a name made from the finding (`F3a9c`, so two reviewers who didn't see each other never share one), `severity`, `verdict` (confirmed, unverified, refuted), whether it blocks, a `summary` of at most 140 characters, a digest of the whole claim, and optionally `category`, `path`, `lines`, `repro` (a command that fails while it holds and passes once it's fixed), which `reviewer` found it, and `clears`: the evidence kinds its obligation takes | Any member, or a share under one |
| `round` | That a reviewer looked at a proposal: `scope` (full, scoped, mechanical), `since` (the earlier proposal of the same work), the `delta` in files, how many findings and blocking, the reviewers, a cost, and its `cause` (`review`, `finding`, `ci`, `conflict`, `push`, `request`) | The same |
| `review.signals` | Outside events since a line of work's last round that give its author work: the proposal, the `source` and its opaque `ref` (`owner/name#12`), an `action` (`respond`, `recheck`, `reply`, `mechanical`), `items` (a type and an id each, as `ci:<head>:<check>`, `comment:<id>`; never text or names), the watermark `read_to` and `base`, and the `causes`. One with no items is a watermark alone. Any forge's or CI system's plugin drafts it (`ratchet-github` does); nothing judges by it | The same |

| Command | Does |
| --- | --- |
| `review grant --agent <key> [--events N]` | A member's share for a reviewer agent: `oblige` on the commons and nothing else |
| `finding add <proposal> --severity S --summary T [--verdict V] [--blocking \| --no-block] [--path P] [--lines L] [--category C] [--reviewer R] [--claim TEXT] [--repro CMD]` | Signs a finding; a confirmed high or critical, or one marked `--blocking`, also adds an obligation named like it. Refused when the signer is the proposal's own voice, unless `--own` |
| `finding list [<proposal>] [--json]` | The findings on a line of work, with each blocking one's state on its latest proposal |
| `finding repro [<proposal>]` | With `[review] repro = true`, on a seat that gives `repro` evidence: runs each open blocking finding's reproduction, if `[review] repro_programs` allows its program, first on the proposal it was found on, where it must fail, then on the latest, and signs that result. Refused where the signing key is in the environment |
| `review done <proposal> --scope S [--reviewers a,b] [--cost C] [--cause a,b]` | Records the round. Refused on the signer's own voice's work; such a round wouldn't count anyway |
| `review queue [--json]` | What each open line of work waits on: `implement`, `review` (with the round's size), `respond`, `evidence`, `decide`, `land`, and from outside signals `respond`, `recheck`, `reply` or `mechanical` |
| Hook `status-changed` | Binds a new proposal to each blocking finding still open on the one before it, when the signer may |
| Query `repros` | For `{ proposal }`, with `[review] repro = true`: what `finding repro` would run there, each finding's obligation, the revision it was found on and the command; `ratchet-github` runs two jobs for each |
| Query `findings` | For `{ proposal }`: every finding on its line of work, with its state on the line's latest proposal, and the line's rounds; `ratchet-github`'s brief is rendered from it |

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
