# Proofs

Status: draft 1. Proposed as normative. Not built: the model is `research/proofs/model.py`, on top of the verdicts
model, which it doesn't change. What a proof can say, what it is, its bytes and how it is checked without the ledger. It
makes [foundations](foundations.md) §6's last paragraph exact, and settles the first item of [verdicts](verdicts.md) §9.
The bytes are in the style of [formats](formats.md). Section 15 lists what the model checked; this draft has gone to no
attacker and no second implementer yet.

Out of this draft, and designed to fit later: a proof lighter than a reach, which can only rest on some key's word
(section 10, O29); the strength report (section 11); forks of a ledger.

## 1. Promises

1. A proof's answer is what the kernel computes in the reach of its anchors, or the proof is refused. A checker takes
   nothing on anyone's word but the genesis hash it holds, and its line if it holds one.
2. Nothing in that reach can be withheld. A proof that leaves out any event its anchors reach is refused, so absence in
   it is proved: no fail, veto, revocation, waiver, obligation, branch or report that the answer doesn't account for is
   there.
3. Every ruling that changed an outcome a proof states shows in it, by id, with what the outcome would have been without
   the rulings (foundations guarantee 7).
4. A status a proof shows as final is the status in every reach on that line that holds the proof's anchors. Any other is
   shown as provisional.
5. Missing information fails closed. What a checker can't check in full it refuses, or holds if it lacks a kernel
   version. Nothing is accepted in part.
6. A proof says what is in its reach and nothing more. It names its line. A checker shown one line learns nothing about
   another, and nothing about what the reach's makers left out (foundations, "Not guaranteed").
7. From given anchors, a question has one proof: one encoding.

They need no clock and no server. Section 12 says what's given up, first of all size.

## 2. What a proof is

> A **proof** is genesis, its **anchors**, every event they reach as the bytes on the wire, a **question** and its
> **answer**. Its **reach** is the anchors' reach. Its answer is what the kernel computes there.

- **Anchors** are 1 to 64 events. Their reach is the union of each one's reach (formats §3), and must hold one line
  ([blocks](blocks.md) §2). One anchor is usual: a block's first pin, a report, a verdict. Several let someone who can't
  sign anything ask about what a few events knew together.
- **Foundations' parts are all there.** The block, its certificate, the grants behind each signature and the events
  relied on are in the reach, and the answer names the certificate and every ruling that marks it. The Merkle paths are
  the references themselves: every event in the reach is named by id by another, back to an anchor.
- **The checker is the kernel.** It admits every event in its own reach, as any kernel does, and answers the question
  there. No rule of judging is new. What's new is that it refuses what is missing: a kernel holds bytes until their
  references arrive, and a checker has nothing more coming.
- **Anyone may make a proof** from events they hold, and nobody signs it. Its events are signed, and its answer is
  computed.
- **Content stays by digest.** Reasons, details, slices and large bodies are digests in events (formats §3), and judging
  reads none of their content, so a proof carries none, and erasing content (A20) never breaks one.

**Why the whole reach.** Judging needs absence. A decision is open only if no fail, veto or obligation closes it; an
event is full only if no cut drops it and its chain hasn't branched; a block is matched only if no other first report
sinks it. Part of a hash DAG shows presence, since a reference proves what it names, and never absence. Any reference the
checker hasn't followed could name anything. And what matters needn't refer to what it affects: a standing obligation
binds proposals it never saw (judging §2), a vouch changes every count, a revocation of a judge's share or a co-orderer's
report can be concurrent with everything else the answer uses, and nothing orders them. So without the whole reach,
absence rests on whoever committed to what's missing (section 10). With it, absence is free: a reach is closed under
references and every reference is a hash, so a set that holds every reference of every member, back from the anchors, is
exactly the reach.

**What it costs.** The reach, not the ledger: what came after the anchors and every other line are left out. But every
charter block reaches the one before it, so a reach that holds the charter in force holds the whole line, and with it
most of the history before it. In
the model's worlds a proof held 83% of the events on its line. Formats §10 estimates 16 weeks of a busy repository at
about 123,000 events and 60 MB, so a proof of a landing late in it is up to that size, and by the measurements there takes
about 24 seconds and 1.7 GB to check on one laptop core. A checker that follows a ledger takes deltas, which cost what is
new (section 9).

## 3. What a proof can claim

Every answer is relative to the reach: "in what these anchors reach". Each also names the reach's **line**, the charter
block in force there or the ledger id, and the **kernel version** in force there.

| Question | Answer | Settled by |
| --- | --- | --- |
| **Status** of a block of a commons other than the charter | Its status, its bare status, whether it is final, whether it is on the chain, each first report with its own judgment and, where the first pin judged it again, that judgment, and the block's marks | [blocks](blocks.md) §5, verdicts §6 |
| **Decision** on a proposal | If a block naming it carried it out: that block's event and the judgment it landed with. On the charter, the charter block; elsewhere, of the first matched block on the chain whose first reports name it, the one naming it with the lowest id. Otherwise the judgment where the reach stands: on its base, nobody apart | [judging](judging.md) §7 |
| **Truth** of a verdict | True or false | Verdicts §2: fixed in its own reach |
| An act **permitted** | Whether the certificate permits it to a grant, and the judgment that grant's report onto the head would get, if the report could be an event | Verdicts §6 |
| **Level** of an event | Full, closing or none | Blocks §4 |
| **Standing** of a grant | Whether its next event, reaching the reach, would be full so far as its grant goes, and its capabilities | Section 3, below |
| **In** the reach | Whether an event is in it | Formats §3 |

A **judgment**, wherever an answer has one: open, open bare, its mark, each obligation on the proposal with its state,
bare state and mark, and its certificate: every current verdict of every `certified` term in the rule, with rulings and
bare (verdicts §5), the maker apart where a block is being judged. Every term counts toward the certificate whether or
not evaluating the rule reaches it, so it doesn't depend on the order terms are read.

- **Bare status.** A first report is matched bare when it names a proposal on that commons for exactly the block's
  change, the decision in its own judgment is open bare, and, where its first pin judged it again, open bare there too.
  The bare status combines the first reports as the status does (blocks §5): `matched` if every one is matched bare,
  `uncertified` if there are some and none names a proposal, `unmatched` otherwise. It is what the block's status would
  have been with no waiver and no set-aside. Where it differs from the status, the block's marks name the rulings.
- **Final**: section 4. **On the chain**: whether the block is on its commons' chain in the reach (blocks §5).
- **Standing** holds when the grant is covered, its next event would be within `max-events`, its seat is live in the
  charter in force, no cut in the reach, firm or not, is on any grant of its path, every share on its path is full there,
  strictly, and its chain hasn't branched there. It is the test of an act's actor (verdicts §6) without `order` and the
  commons. Its capabilities are the grant's, or none if it isn't covered.
- **That an event is an event** needs no question. Every event in an accepted proof is one: a charter block valid, a
  report valid, a verdict an event whatever its truth.

The candidates for what a proof can claim, and where each went:

| Candidate | Here |
| --- | --- |
| A block's status, with its marks | Status |
| An obligation's state at a version | Inside each judgment. The version is the one the reach judges: the proposal's base, or for a landed proposal the block before its landing. A state at any other version is asked from a reach that judges that version, such as a report's |
| A decision open or closed | Decision |
| A verdict's truth | Truth |
| An act permitted | Permits |
| A grant's authority at a point | Standing, and the level of any event done under it |
| This event is in this reach | In, and its absence too |

**What a proof can't claim**, and why:

- **That its reach holds everything that happened.** A reach is what its makers chose to cite. An orderer can leave a
  veto out of its block (blocks §8), and the proof shows what was reached (A146). That validators were shown everything
  isn't guaranteed (foundations §2).
- **Which line is the group's.** It is known, not computed (blocks §8). A proof names its line; a checker that holds one
  can refuse others (section 5).
- **That anything stays.** No clock, so a proof can be old, and an answer is as of its reach. Only what an event's own
  reach fixes is settled: whether bytes are an event, a verdict's truth, a report's own judgment, and a final status.
- **That an event doesn't exist, or a decision went otherwise elsewhere.** Absence is only within the reach.
- **That evidence is true, that the world obeyed, that a check is deterministic, or who holds a key** (foundations §2).
- **What a judge held and left out** (verdicts §3). That is conduct.
- **Anything under a kernel version the checker lacks.** It holds (section 6).
- **The strength of the constitution.** Not in this draft (section 11).

## 4. Final and provisional

Blocks §5 and verdicts §6 settle a block at its pin. Its first reports are fixed at the first charter block on the line
that pins its commons at its height or above, on any branch, and are those in that block's reach. Its first pin, if it is
on the chain that pin settles, judges each first report again under any charter change the report left out. Neither
changes later. So:

> A status is **final** in a reach when a charter block on the reach's line pins the block's commons at the block's
> height or above. Then it is the status in every reach on that line that holds the anchors. Otherwise it is
> **provisional**. The checker computes which; a proof can't say.

- **A proof of a final status** needs that charter block in its reach. Any anchor whose reach holds it will do; the
  block itself is the smallest. The re-judgment at the first pin reads the report's own reach and the reach of the last
  left-out charter block that changed an entry, and the chains that pin settles. All of them are inside the pin's reach,
  so the proof covers it, with nothing more.
- **A provisional status can still change**, both ways: another first report appears, and any that isn't matched sinks
  the block (verdicts A137, A151 here); a revocation drops a first report; a rival halts the commons below it; or the
  first pin judges a report again under a change it left out (A149). A provisional answer claims what it shows: these
  first reports, each with its own judgment, which never changes because it is made in the report's own reach. It
  doesn't claim the set is complete.
- **A stale anchor** gives a provisional answer, which says so; a proof that calls it final is refused (A149).
- **After the pin**, nothing changes it: a later co-report, or the revocation of the reporter, is outside what the pin
  fixed (A150). In the model, every one of 1,150 final statuses was the status on the whole line. Of 2,092 provisional
  ones, 1,236 had another answer there, most for first reports and judgments the pin later fixed, and 167 another
  status.

## 5. Lines, forks and branches

- **One line.** A reach holds one line. Anchors whose reaches hold two are refused (`two-lines`). The answer names the
  line by the charter block in force.
- **Another line** gives a correct proof about that line. A checker may **hold its line**: the ids of the charter blocks
  from genesis to one it trusts, learned as a member, or as an outsider from whoever admitted it (blocks §8). It refuses a
  proof whose charter in force is neither one of those nor has the last of them on its line (`off-line`). A checker that
  holds no line accepts any, and learns from the answer which it was.
- **A fork the checker hasn't seen** changes nothing it was shown. Two accepted proofs of one ledger whose lines differ
  show a fork, and where it parted: the last charter block on both. If the first block after it on each line was signed
  under one grant, the pair proves that grant forked the group (blocks §2). Neither proof says which line is the group's.
- **Branches of a chain.** Both sides of an equivocation are in the reach or not. Inside, neither can be withheld, and
  levels are computed with both. Outside, the reach is judged as it is: a judge whose other branch the reach doesn't
  hold counts there, and counts for nothing in a reach that holds both (A164). Both proofs are right about their reaches.
- **A checker who isn't shown everything learns what is in reach and nothing more.** That is promise 6, and the most a
  proof can do.
- **Forks of a ledger**, a genesis with a parent, aren't built; such a genesis is refused as no ledger (formats §9).

## 6. Kernel versions

- **The version in force** is computed from the reach's line, by verdicts §2: the charter's `kernel` entry, or the first
  of genesis's list. The answer names it. Genesis, inside the proof, lists every version the ledger may name.
- **Every judgment** the answer needs is made under the version in force in its own reach: a report's in the report's
  reach, a re-judgment's in its synced set's (verdicts §6), a verdict's truth in the verdict's reach. One proof can need
  several versions.
- **A checker that lacks one holds.** If admitting an event (a charter block naming a proposal, verdicts §2) or any
  judgment the answer needs is under a version the checker doesn't implement, the outcome is `held`, naming the version.
  It is neither accepted nor refused, and brands nothing (A158).
- **Held is all or nothing.** Verdicts §6 lets a kernel that lacks one report's version still call a block `unmatched`
  from another report. A checker can't verify an answer that includes the judgment it can't make, so it holds the whole
  proof. A proof whose question needs no judgment, such as a level, is checked as usual, so long as every event of its
  reach can be admitted.
- In the model, 504 honest proofs were given to a checker lacking one of their line's versions: 282 were held and the rest
  accepted with the same answer. None was refused.

## 7. The bytes

Deterministic CBOR, strictly read, as formats §1. A proof isn't signed: its events are, and its answer is computed.

```
proof      = { 0: 1, 1: genesis, 2: [+ event-id], 3: [* event], 4: question, 5: answer, ? 6: [+ event-id] }
genesis    = bytes                                genesis's encoding (formats §9); its digest is the ledger id
event      = [ type-number, body, signature ]     exactly as on the wire (formats §1)
question   = [0, commons, block-id]               status
           / [1, proposal-id]                     decision
           / [2, verdict-id]                      truth
           / [3, proposal-id, grant-id]           permits
           / [4, event-id]                        level
           / [5, grant-id]                        standing
           / [6, event-id]                        in the reach
grant-id   = seat-id / share-event-id
answer     = [ line, kernel-version, result ]
line       = charter-block-id / ledger-id          the charter in force in the reach
```

2 is the anchors, 1 to 64. 3 is every event of their reach, less the reach of 6, the **base** (section 9). 6 is left out,
never empty, if there is no base. The results:

```
status     = [ status-code, status-code, final, on-chain, [* report], [* ruling-id] ]   the status, bare, and the block's marks
status-code = 0 matched / 1 unmatched / 2 uncertified
report     = [ report-id, proposal-id / null, judgment / null, judgment / null ]   its own judgment, and at its first pin
decision   = [ 0, null, judgment ] / [ 1, event-id, judgment ]                     where it stands / landed, by that event
truth      = bool
permits    = [ bool, judgment / null ]
level      = 0 none / 1 closing / 2 full
standing   = [ bool, [* cap] ]
in         = bool
judgment   = [ open, open-bare, [* ruling-id], [* obligation], [* verdict-id], [* verdict-id] ]   mark; certificate, bare
obligation = [ obligation-id, state, state, [* ruling-id] ]                        state, bare state, mark
state      = 0 unmet / 1 met / 2 refuted / 3 disputed / 4 waived
```

- Ids, anchors, the base and events are each in rising order as byte strings (formats §8), none twice; reports by report
  id; obligations by id; capabilities as the grant lists them.
- A report naming no proposal has null for its proposal and both judgments; one the first pin didn't judge again has null
  for the second. A `permits` judgment is null where the grant's report couldn't be an event.
- **Type:** `application/vnd.x.proof.v1+cbor`, for transport. An export may wrap a proof in an in-toto statement whose
  subject is the block or the manifest root (P6). The wrapper's signatures add nothing the checker reads.
- Question 7 is reserved for the strength report (section 11).

## 8. Checking

A checker holds the ledger id, the kernel versions it implements, and the events of every proof it has accepted. It may
hold its line (section 5) and a limit on size. It checks a proof in this order. The first step that fails names the
refusal.

1. **Read** the proof strictly: one encoding, known keys, anchors 1 to 64 and the base non-empty, each rising and none
   twice. Otherwise `malformed`.
2. **Genesis** is the ledger's: its digest is the ledger id. Otherwise `other-ledger`. It is a ledger (formats §9, judging
   §7). Otherwise `not-a-ledger`.
3. **Order.** The events' ids, each `H(PAE(event type, body))`, rise strictly. Otherwise `not-canonical`. More events
   than its limit: `too-large`, which is the checker's own and says nothing about the answer.
4. **Ledger.** Every event's `ledger` is the ledger id. Otherwise `other-ledger`.
5. **Base.** Every base id is an event the checker holds. Otherwise `no-base`.
6. **References.** Every reference of every event in the proof (formats §3, and a charter verdict's `at`, formats §6) is
   to an event in the proof or one the checker holds. Otherwise `missing`. Every anchor is in one or the other. Otherwise
   `no-anchor`.
7. **Exactly the reach.** The proof's events are the anchors' reach less the base's reach. One outside it: `extra`. One
   of it absent: `missing`.
8. **Admission.** Every event of the anchors' reach, each after what it refers to, is an event (formats §3, blocks §3 and
   §5, verdicts §2): its grant's key signed it, and every rule holds in its own reach. Otherwise `not-an-event`, naming
   it. A charter block held for want of a version: the outcome is `held`.
9. **One line.** The anchors' reach holds one line. Otherwise `two-lines`.
10. **Its line.** If the checker holds a line, the charter in force in the reach is a block of it, or the last block of
    it is on the reach's line. Otherwise `off-line`.
11. **The answer**, computed in the reach (section 3). The question's subject must be in the reach: the block (with a
    valid report there), proposal, verdict, event or grant it names. Otherwise `no-subject`. `In` has no subject to find.
    A judgment it needs under a version the checker lacks: the outcome is `held`.
12. **The same answer**, byte for byte. Otherwise `differs`.

Then the proof is **accepted** with its answer, and the checker keeps its events.

A proof is refused at whichever step fails first, and each step is necessary, so implementations agree on the outcome
and on the refusal named. Every refusal is final for those bytes. `held` isn't: a checker that implements the version
may accept them.

## 9. Deltas

- **A checker keeps events, never conclusions.** Validity is in an event's own reach, so an event it checked stays one
  in any proof, and the reach of every event it holds is held too.
- **A delta** names a base: events the checker holds. It carries the anchors' reach less the base's reach, and is
  checked as any proof, over what it carries and what the checker holds. An event the checker holds that is outside the
  base's reach is still carried, so a delta has one encoding.
- **Following a commons** is taking each pin's proof as a delta against the last pin taken. In the model's worlds, a
  delta between two charter blocks of a line held 37% of its full proof's events, in worlds of a few dozen events. In
  formats §10's busy world each landing is about six events, so a delta per landing is a few kilobytes.
- Nothing is trusted that wasn't checked: the base is the checker's own.

## 10. What was weighed

| | Format change | Kernel work | Proof size | A lying orderer | A withholding prover |
| --- | --- | --- | --- | --- | --- |
| **The whole reach** (this draft) | None | None: the checker is the kernel, refusing instead of holding | The reach, about the history before the anchors; a delta what is new | Chooses what its block reaches, as everywhere (blocks §8). Can't include an event and deny it | Can't leave anything out. Chooses the anchors, which the answer names; for a final status, every anchor holding the pin gives the same |
| **Reach index in charter blocks**: each commits to a trie over the events of its reach, keyed so that each scan judging makes is a range | `charter` gains a root, checked at validity | A persistent trie per charter block, updated with what each reaches beyond the one before | Paths per scan | Includes an event and leaves it out of the index: a light checker is fooled, a full kernel refuses the block, and two paths prove the lie | A report's reach isn't a charter block's, so absence where a report is judged stays unproved. Every share revoked after a report, which is every session's end, leaves an answer about it unknown |
| **Reach index in every block and verdict** | `block`, `charter` and `verdict` gain roots | A trie per event that judges, and a second checker answering judging's scans by queries. Citation (blocks §4) asks which events reach a given one, which no key indexes, so a dropped closing event always fails closed | Hundreds of paths, each logarithmic | Each maker is trusted for absence in its own reach, and its lie is provable. Under a certified rule a light checker trusts t judges for their verdicts and the maker for everything else | Can't fake absence without a maker's lie |
| **State trie in charter blocks** | `charter` gains a state root | State isn't a map: levels, citation, marks and re-judgment are per reach, and a root of computed state changes with every kernel version | Small | Trusted for all of it | Can't |
| **Verdicts as the proof**, verdicts §9's sketch: the block, t verdicts, grants and paths | None | None | t verdicts, their grants, t disjoint paths | Trusted t judges for truth, and nobody for what verdicts don't sign: marks, co-reports, cuts. So it can't show marks complete (guarantee 7) or a grant uncut (guarantee 8) | Leaves out a mark or a co-report, undetected |
| **Witnessed answers**: an event by which a member signs an answer it computed, its truth checked like a verdict's | A new kind | Its truth, once | t signatures | Trusted t witnesses | Can't, past t witnesses |
| **A group's checkpoint**: a charter entry commits to a reach's root, approved under the charter's rule with evidence from keys that recompute it, as retiring a hash does (formats §2) | An entry and its kind of evidence | Evidence that recomputes | The reach since the checkpoint | The charter's rule, which the strength report states | Can't, past the rule |

- **No proof lighter than its reach is sound without trust.** A commitment to a reach is made by keys, and only someone
  holding the reach can check it. So a lighter proof is a statement by those keys: worth having, and of the same kind as
  the trust a charter already states, but a different promise from foundations'.
- **This draft takes the whole reach.** No event changes, so blocks, judging and verdicts cost nothing. The kernel already
  computes every part of every answer (`View::status`, `marks`, `rejudged`, `judge`, `certified`, `permits` and `level`,
  and `Ledger::truth`); standing and the bare status are new combinations of what it has. What it costs is size, bounded
  by deltas for anyone who follows.
- **Whether to add a lighter form, and on whose word, is the owner's** (O29). If one is added, reach indexes in every
  block and verdict are the strongest: they fail closed wherever citation matters, and a lie is shown by two paths. They
  cost three format changes and a second checker.

## 11. The strength report

What the other documents say: [constitution](constitution.md) — the kernel works out what it would take to capture a
constitution, "it's a report and never a refusal", and "a proof carries the constitution's hash and this summary"; P11,
"the kernel reports a constitution's strength, and proofs carry it"; judging §8 — "the fewest voices that make each term
hold, by the count rule, and who can waive, set aside, rotate or confirm what", whose first part is adoption's best case;
judging §9 — a key granted `oblige` can stall its region, "and the strength report says so"; verdicts §9 — for each
`certified` term, t judges besides the maker, and that the maker still chooses the reach; formats §9 — it names founders
who never signed; O16 — hard cases say "unknown".

- **It isn't part of this milestone.** It reads a charter and its graph, which are in every reach, so once it is defined
  it is one more question a complete proof answers (question 7, reserved), with nothing new in proofs.
- **Proofs don't carry it.** Whoever checks a proof holds the charter in force and the graph, and computes the report
  itself. A summary carried in the proof would be one more answer to check, at the same cost. "A proof carries the
  constitution's hash" holds already: the answer names the charter block in force, whose root is the charter's.
- **Where it fits:** after proofs and before forks of a ledger, as its own milestone. Adoption's best case (judging §7,
  verdicts §8) is its first part, and question 7 is how a proof will ask for it.

## 12. What's given up

- **Size.** A proof is its reach, about the history before its anchors. A checker that follows a ledger takes deltas; one
  that doesn't pays for the reach once. No phone checks a long history.
- **What the reach left out.** A proof can't show what its anchors' makers chose not to cite. A lone orderer that leaves
  a veto out of its block gets a proof that says `matched` (A146), as blocks §8 states. Under a certified rule the answer's
  certificate names the t judges who signed without it (A156).
- **Anchors are the prover's.** A provisional answer depends on them, and says so. An old proof stays right about its
  reach: an act permitted there may not be permitted from a later one (A163).
- **Final is per line.** A final status is final on the line the proof names.
- **Held is all or nothing** (section 6).
- **A checker holding no line accepts any line,** and learns it from the answer. Holding one is the checker's business.
- **No proof of non-existence,** past the reach.
- **Holding a line to a block says nothing past it.** A checker whose line ends at T accepts proofs from any line that
  holds T. Holding a later block narrows it.
- **Retiring an algorithm** (formats §2, not built) will be the first place a proof rests on a commitment: what came
  before the retiring block stands on its word, which is the charter's decision. Proofs across one are designed with it.

## 13. Edits proposed to other documents

None of these is made in this draft.

1. **Foundations §6**, the last paragraph: "A **proof** is the reach of an event, whole: the block, its certificate, the
   grants behind each signature and every event the judgment relied on, each named by hash by another back to that event.
   Anyone holding the genesis hash can check it without the ledger ([proofs](proofs.md))."
2. **Foundations §2,** guarantee 7, stands as written: every proof's answer carries the marks and the bare result.
3. **Verdicts §9,** the "Proofs" item: "Settled in [proofs](proofs.md). A proof is its reach, whole. t verdicts with their
   grants and paths can't show marks, co-reports or cuts complete, so they are testimony by t judges, not a proof." The
   status line's "Out of this draft... proofs and checking without the ledger" points to it.
4. **Verdicts §5:** "A proof carries a part of it: t of them, with t disjoint paths" becomes "A proof's answer names it
   (proofs §3)".
5. **Constitution,** "Strength is stated": "Every proof names the charter in force, whose root is the constitution's hash,
   and lets its checker compute this summary."
6. **Decisions,** P11: "The kernel reports a constitution's strength, and every proof lets its checker compute it."
7. **Formats:** a type, `application/vnd.x.proof.v1+cbor`, beside the others (which O2's name will also rename); in §10, a
   row for `research/proofs/model.py`.
8. **Blocks §8:** "An outsider needs one block they trust, and can then check everything after it" gains "with proofs
   whose line holds it ([proofs](proofs.md) §5)".
9. **Scenarios,** A49: "shown in every proof" becomes "computable from every proof".
10. **README:** a row for this document, the model's commands, and "Proofs... are designed to fit later" becomes
    "proofs are designed and modeled".

## 14. What broke

Draft 1, our own, while modeling. Each is now a scenario or a check in `research/proofs/sim.py`.

| Rule | What happened | Now |
| --- | --- | --- |
| An event is its content, in the model | Two model events with the same content were two events there, a branch, but one event as bytes, so an honest proof was refused | Every event carries a claimed time, as the kernel's tests do (formats §3's field 7, never read) |
| The model's lowest id is its lowest index | Arrival order would pick which first report a landed proposal keeps, and a checker admitting in another order would pick another | By id, as formats §8 says (A165). The verdicts model is unchanged: its dump gives every candidate, and the kernel's tests pick by id |
| Rebuilt in id order, in the model | Model contents hold event indices (an `ended/` entry's honor map), so a rebuilt charter's root differed and an honest proof was refused | The checker admits each event at its first index. The kernel names events by id, so the question doesn't arise |
| A certificate from the terms the rule reaches, on paper | Under `any`, whichever term was read first decided which verdicts the answer named | Every `certified` term's current verdicts |
| The proof's answer, checked by what the checker computed, in the sim | A broken checker that ignored the line and version in an answer passed every random check, since it returned its own answer | The sim checks the answer the proof states. Each mutant that survived a first run now has a scenario |

## 15. Checked

`research/proofs/sim.py` runs named scenarios, each an attack on a proof and the outcome it must have, then random
worlds: the verdicts sim's random worlds, its race worlds for what a pin sees, and its worlds for marks, in turn. In each,
it asks every question the world allows: every block's status from its first pin, from a report and from a later event,
proposals' decisions, verdicts' truth, acts, levels, grants, and whether events are in a reach. An honest proof must be
accepted with its answer; a final status must be the status on the whole line; a checker lacking one of the line's
versions must hold or accept, never refuse; a delta must be accepted by the checker that holds its base, and refused by
one that doesn't; a proof from another line must be refused by a checker on this one. Then each proof is mutated twice at
random, and must be refused, or say exactly what the ledger says for its anchors and question. Every figure is from
`python3 research/proofs/sim.py 300 1`, the same with seed 2, and `python3 research/proofs/mutants.py 60`.

| Test | Result |
| --- | --- |
| Scenarios: A145 to A168 | 43 of 43 |
| Honest proofs, two seeds of 300 worlds | 14,249, every one accepted with its answer: 3,242 statuses, 1,290 decisions, 1,764 truths, 283 acts, 2,980 levels, 2,306 grants, 2,384 reaches |
| Final statuses against the whole line | 1,150, 0 different. Of all 3,242 statuses, 325 were judged again at their pin, 147 had marks, and in 114 a ruling changed the status |
| Provisional statuses against the whole line | 2,092: 1,236 with another answer there, 167 with another status |
| A checker lacking a version | 504 proofs: 282 held, 222 accepted with the same answer, 0 refused |
| Deltas | 451, each accepted, and refused without its base. 3,814 events, against 10,176 in their full proofs |
| Proofs from another line | 16, each refused by a checker on this line and accepted by one with none |
| Mutated proofs, by 15 kinds of change | 27,688. 26,095 refused: 9,691 missing, 3,755 not canonical, 2,607 differing, 2,136 extra, 1,917 another ledger, 1,892 no base, 1,862 not an event, 1,733 no subject, 472 no anchor, 30 malformed. 1,593 accepted, each stating exactly what the ledger says for its anchors and question; 1,073 of those differ from the honest proof, by a moved anchor, another question or a smaller reach |
| Deliberately broken checkers caught | 40 of 40, one by random worlds alone (final once the block below is pinned). One more changed nothing and was deleted: judging over every event rebuilt, which is the anchors' reach. Four survived a first run and now have scenarios: an answer's line and version unchecked, judgments without their marks or bare result, and standing that ignores a branch |

**What the model simplifies,** so a kernel's own tests must cover it:

| Rule | The model |
| --- | --- |
| Bytes, encodings, signatures | An event is a Python value naming events by id, its id a digest of it, its signature a digest of the id with the signer's key. A share's key is fixed by its id |
| Reading strictly | Decoding a value and encoding it again must give the same id; nothing else is checked of the encoding |
| Admission in any order | The rebuilt model admits each event at the index it was first made at, its claimed time. That makes it the original restricted to the proof, which is what the comparison needs |
| Judging | The verdicts model's, on the rebuilt events. The proofs model checks what a proof carries and what its checker does, not judging, which the other models check |
| A non-charter verdict's `at` that is an event index | A value that names no block, as the bytes would be |
| Answers | A decision's answer is tagged `landed` or `judged` where the bytes use 1 and 0 |
