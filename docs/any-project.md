# Any project

Status: draft 1.

The tool is always software. **Who uses it and for what is open:** any group of people, agents or
both, working on anything. This document walks work that isn't engineering through the design and
records what breaks.

## Five projects on paper

| | Book with an editor | Research study | Community fund | Festival | Neighborhood bylaws |
| --- | --- | --- | --- | --- | --- |
| What is shared | The manuscript | Protocol, data, claims | Money | A plan, then a real event | An agreement |
| A proposal | Revised chapter | Analysis or claim | Grant | Book the venue | New text |
| What must be shown | The editor thinks it works | Preregistered analysis, replication | Budget holds, recipient is eligible | Contract signed, permit issued | Quorum met, objections heard |
| Who decides | Editor | Authors, then reviewers | Vote | Organizer | Members |
| Can it be undone | Until it prints | A retraction, costly | Rarely | No | By amendment |
| Executable checks | Almost none | Some | Arithmetic | Few | Counting |

## What holds up

- Signed chains, membership, constitutions, rulings, amendments and forks need no change. **Governance
  is the universal part.**
- Splitting acceptance from landing fits acts in the world: decide first, then observe that it
  happened.
- Authority decides outcomes and never facts.
- The examinee does not write the exam. Preregistration in research is the same rule.
- Undo cost sets how much a decision asks for. Irreversible acts sit at the far end of that dial.

## What breaks, and the fix

Since draft 2 of the foundations, most of these are handled above the kernel.

**1. Evidence isn't always executed.** A passing test and an editor's approval are both legitimate,
and they aren't the same. Evidence has a **kind**. The
kernel treats it as opaque, and a process might use these three:

| Basis | Example | A second party can |
| --- | --- | --- |
| Executed | Test, recount, replicated analysis | Run it again |
| Observed | Permit issued, venue booked, sensor reading | Look for themselves, or check the source |
| Judged | "This chapter works" | Judge separately. Disagreeing proves nothing wrong |

Neither counts as the lesser one. The policy says which kinds an obligation needs, and the proof
shows which it got.

**2. Criteria can't always be written first.** Creative and exploratory work discovers what it wants.
What can be fixed beforehand is **who judges, and the question they answer.** An intent says which
kind it is: meet these criteria, or explore and then answer to this judge.

**3. The commons doesn't always order things.** Main moves one change at a time, so it ordered
acceptances for free. Money, plans and agreements have no such thing. Each shared thing declares its
**orderer**: an outside system (git's main), the transport's compare-and-swap, a named member, or a
quorum. Order matters only within one shared thing. It matters most for **scarce** ones: two grants
that each fit the budget and together don't are a double spend. Things that must agree belong in one
commons.

**4. A proposal can be an act.** Sending, paying, publishing and demolishing can't be reverted. An act
has a decision before it and an observation after it, with nothing to roll back in between.

**5. Validators can't re-execute taste.** They can verify **procedure**: the right members judged the
right version, under the right rules, and nobody was left out. This is the guarantee that holds for
every project.

**6. Decisions are often votes.** Majority, ranked choice, consent, and lazy consensus (silence
assents after notice) are rules the constitution must be able to express. Silence can
settle an outcome and never a fact. Secret ballots conflict with signed events and need separate
work.

**7. Deadlines are real.** "Voting closes on Friday" can't be counted in blocks. Attested time moves
from a side issue to a requirement (O11).

**8. Not every group uses git or a terminal.** The phone app can be a client and not only a signer. A **shared folder** is a first-class transport: one append-only file per writer avoids
conflicts in any file-sync service a group already has.

**9. A permanent record of people can do harm.**

- Names live outside the ledger, erasable, behind pseudonymous principals.
- Deliberation stays off the record unless the group chooses otherwise. The ledger keeps proposals,
  evidence and decisions, not conversations.
- Standing is off by default outside engineering. It measures whether evidence reproduced, and is
  never a score of a person.
- Groups need a way to mark a matter closed without erasing it.

## Words

The kernel uses plain words. Domains keep theirs.

| Engineering word | Kernel | In software |
| --- | --- | --- |
| Baseline | Commons: what the group shares and changes only by decision | Main branch |
| Change | Proposal | Pull request |
| Check | Criterion | Test |
| Gate | Decision | Merge |
| Evidence, obligation, signal, ruling, constitution | Unchanged | |

## What this must not become

- **A replacement for trackers and chat** a group already has. The record connects to them. Where
  there are none, anything can be [built on the kernel](building-on.md).
- **A legal instrument.** A record of a decision is not a contract, and a vote here may have no legal
  force.
- **Ceremony.** A group of three planning a dinner should need almost none. The smallest
  constitution is one line: anyone may, unless someone objects.

## The risk

A system for everyone can end up useful to nobody. The guard: the kernel is universal and **each
domain is specific**. Software comes first, because executed evidence makes the strongest case and
its makers use it daily. The second domain must be as far from it as possible, and the first
all-agent group should be running early, because it uses every part at once.
