# The constitution

Status: draft 1.

A team's rules for deciding are data in the ledger, executed by the kernel. The constitution says
who belongs, who may decide what, what each decision needs, and **how the constitution itself
changes**.

## Three tiers of rules

| Tier | Holds | Changed by |
| --- | --- | --- |
| Protocol | The guarantees in [foundations](foundations.md) | A new protocol version a team adopts, or a fork. Never by a ruling |
| Constitution | Membership, powers, decision rules, amendment, succession | Its own amendment clause |
| Policy | Classes, required evidence, thresholds, criteria | An ordinary proposal, under the constitution |

A lower tier may tighten a higher one and never relax it. The constitution also names the
protocol and kernel versions in force, because a different kernel could give a different verdict.
Upgrading either is an amendment.

## Clauses

| Clause | Answers |
| --- | --- |
| Grants | Which keys hold which powers, who may admit, and which seats are [roots](counting.md) |
| Attributes | Which attested attributes matter, and which keys may attest them |
| Decisions | What a certificate needs: how many keys, under which grants and attributes, how independent |
| Amendment | Who may propose, who ratifies, how much notice, which clauses need more |
| Emergency | Who may act alone, on what, and how it lapses |
| Succession | What happens when a person, key or quorum is lost |

Clauses are declarative. Presets are ordinary constitutions built from them, not special cases.
Illustrative only:

```toml
[amendment]
propose = "member"
ratify  = { of = "stewards", at_least = "2/3" }
notice  = { acknowledged_by = "all-stewards", or_blocks = 20 }

[amendment.entrenched]          # harder to change than the rest
clauses = ["amendment", "membership.removal"]
ratify  = { of = "members", at_least = "3/4" }

[[grant]]
to       = "owner"
may      = ["approve", "waive", "veto"]
scope    = "everything"
requires = ["hardware-held"]    # an attribute, opaque to the kernel
```

A prose preamble can sit beside it for people. The declarative form decides. If the two disagree,
that is an item for a ruling.

## How an amendment works

1. **Propose.** A signed event with the exact new text and a reason.
2. **Show the effect.** The kernel replays past blocks under the new text and lists every
   decision that would have come out differently. This is the amendment's evidence.
3. **Notice.** Those entitled to object are told and acknowledge.
4. **Ratify.** Rulings by those it names, under the **current** amendment clause.
5. **Take effect** at a block.

Dissent is recorded beside ratification. Agents ratify only where the constitution says so.

## What is fixed and what is chosen

> The protocol fixes only what keeps the record honest. Everything else is the group's choice, even
> when we'd advise against it.

| Fixed, for every amendment | Why it can't be a choice |
| --- | --- |
| Judged by the rules before it, including changes to the amendment clause | Otherwise any text could authorize itself |
| Never retroactive | Otherwise past proofs would change meaning |
| Recorded with its ratification and its dissent | Otherwise the history isn't honest |

| Default | A group may instead |
| --- | --- |
| The electorate is fixed when the proposal is made | Let whoever belongs at the end vote |
| Loosening takes a ruling | Let evidence amend |
| Work in flight is re-evaluated | Let old certificates stand |
| Notice before ratification | Waive it |
| Admission takes two sponsors | Let any member admit anyone, or nobody |
| Founders and confirmed seats are [roots](counting.md) | Make every seat a root |
| Reserved powers need their holders' consent | Not reserve any |
| The kernel refuses text nobody could act under | Seal the ledger, by saying so |

### Strength is stated, not enforced

A group is told what it's choosing. When a constitution is proposed, the kernel works out what it
would take to capture it, and says so plainly:

- "Any one seat can admit unlimited voices and then decide anything."
- "Two seats acting together can amend every clause."
- "If the owner's key is lost, nothing can change."
- "One seat can set aside any evidence."

It's a report and never a refusal. Adopting the text anyway is legitimate. **Every proof names the
charter in force, whose root is the constitution's hash, and lets its checker compute this summary,**
so someone outside can judge what the group's acceptance is worth.

## Choices left to each constitution

- **One key may hold the amendment power.** Central authority is legitimate here as elsewhere.
- **Entrenchment.** Some clauses can be harder to change, or impossible. An unamendable clause can
  be escaped only by a fork.
- **Emergency powers.** Narrow, recorded as such, and lapsing unless ratified.
- **Lost quorums.** Principals who stay silent through a set number of blocks, after notice, may
  stop counting toward thresholds.

## Forks

Everyone holds the full history, so a group that can't accept an amendment can continue from any
block under its own constitution. A fork names its parent block and its new constitution, and
the proof shows both. This limits every other power in the system.

## What code can't settle

The kernel applies the text exactly. It can't tell whether a rule is fair, whether a holder was
pressured, or who holds a key. Where judgment is needed, the constitution
says whose judgment it is.
