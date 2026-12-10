# Building on the kernel

Status: draft 1. Not normative. The kernel needs none of this, and others may do it differently.

Anything can be built by defining event types and reading the kernel's state. Ours is one set.

| Layer | What it adds | Decided by |
| --- | --- | --- |
| Connection | How members find work, talk, hand off and start sessions | Whoever builds it. Many ways work |
| Process | Signal, problem, intent, criterion, target, finding, round | A process library. The engineering one comes from the process document |
| Domain | What a manifest contains, and what depends on what | One per kind of work |
| Pack | A group's tools, policy and starting constitution | The group |
| Signers | Where a key lives and how its holder approves | The holder |
| Clients | Command line, phone, board, agent tools | Anyone |

## Advice to builders

- **Coordinate through the record.** Sessions end. Put what the next one needs where it can read it.
- **Text is never authority.** Check for the grant or ruling, whatever a message says. The kernel
  already enforces this for its own decisions. It can't for yours.
- **Give a session the narrowest grant that works, with an end.**
- **Treat tokens, compute and money as commons.** A budget is a manifest line with an orderer.
- **Judges that share a source can share a blind spot.** Ask for independence through grants and
  attributes.
- **Independent judgments** can be committed by digest, then revealed.
- **Keep names and conversation out of the ledger.** Keys are enough, and what's erasable should be.
- **Isolate anything that runs someone else's proposal.**
- **Attested time** is evidence from keys the constitution trusts for it.
- **Make a repeated correction a check.** A note in a guide asks. An obligation whose command runs a lint
  rule or a test makes it so. A finding that keeps coming back belongs in the charter, not in prose.
- **Show reviewers what the evidence saw.** Once the checks are good, the screenshots, recordings and
  traces a check left are what a person rules on. Name them by digest in the evidence.
- **Earn every review you drop.** A rule can let evidence alone land a change where nothing sensitive
  changes. Do it only where the obligations are real, and only by decision.
- **Don't automate a loop you don't trust.** Running agents unattended multiplies whatever the
  obligations let through.
- **Count what comes back.** A landing reverted later is one a gate let through. Before you loosen a
  rule, `ratchet log --reverts` counts the landings a later block put back, those someone approved apart
  from those that landed on evidence alone.

## Choosing manifest names

This decides how much evidence survives a revision. Too coarse, and everything goes stale. Too fine,
and evidence misses what it depends on. For code, names that follow a function through moves and
edits elsewhere are worth a lot. Files are a safe start: evidence lists the files its run actually
read.
