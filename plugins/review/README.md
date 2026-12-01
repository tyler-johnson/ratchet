# `ratchet-review`

Review on the record, kept to what a reviewer may do ([plugins](../../docs/plugins.md) §12). Roles: `process`. Not
normative.

A reviewer, a person or an agent under a member's grant, can only escalate. It adds findings, and a blocking
finding adds an obligation to the proposal it is about, so the decision stays closed until a member other than the
author answers it, CI shows its reproduction now passes, or a member waives it, which is marked. A reviewer agent's
grant holds `oblige` and nothing else, so its judgment never clears anything.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `finding` | The proposal, a name in its line of work (`F1`), `severity`, `verdict` (confirmed, unverified, refuted), whether it blocks, a `summary` of at most 140 characters, a digest of the whole claim, and optionally `category`, `path`, `lines`, `repro` (a command that passes once it is fixed) and which `reviewer` found it | Any member, or a share under one |
| `round` | That a reviewer looked at a proposal: `scope` (full, scoped, mechanical), `since` (the earlier proposal of the same work), the `delta` in files, how many findings and blocking, the reviewers, and a cost | The same |

| Command | Does |
| --- | --- |
| `review grant --agent <key> [--events N]` | A member's share for a reviewer agent: `oblige` on the commons and nothing else |
| `finding add <proposal> --severity S --summary T [--verdict V] [--blocking \| --no-block] [--path P] [--lines L] [--category C] [--reviewer R] [--claim TEXT] [--repro CMD]` | Signs a finding; a confirmed high or critical, or one marked `--blocking`, also adds an obligation named like it. Refused when the signer is the proposal's own voice, unless `--own` |
| `finding list [<proposal>] [--json]` | The findings on a line of work, with each blocking one's state on its latest proposal |
| `finding repro [<proposal>]` | On a seat that gives `repro` evidence, as CI's: runs each open blocking finding's reproduction in a checkout, if `[review] repro_programs` allows its program, and signs the result |
| `review done <proposal> --scope S [--reviewers a,b] [--cost C]` | Records the round |
| `review queue [--json]` | What each open line of work waits on: `implement`, `review` (with the round's size), `respond`, `evidence`, `decide`, `land` |
| Hook `status-changed` | Binds a new proposal to each blocking finding still open on the one before it, when the signer may |

**A line of work** is the proposals made under one share, or else by one author from one branch. A finding's
obligation asks, by digest, the finding's own id, so every proposal of the line it binds gets the same definition,
and evidence that carries (narrowed, see the trial's README) carries.

**A round's size** comes from the delta since the last round: the names either proposal changes whose content differs
between them. With no round yet, a delta past `[review] scoped_max` (20 files), or the drift since the last full round
past `[review] drift_budget` (60): full. A smaller delta: scoped. None at all: no review, only evidence. Sizing
decides effort, never acceptance: the kernel still needs evidence valid for the final version on every obligation.

**Answering.** A member other than the author records `ratchet evidence record --obligation F1 --result pass`
with their `evidence/answer` capability; CI's `evidence/repro` comes from `finding repro`; a member's `ratchet waive
<p> --obligation F1 -m <why>` gets past one, marked wherever it counts.
