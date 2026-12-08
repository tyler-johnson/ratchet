# Proofs

Status: draft 22. Proposed as normative. Built through draft 15: `crates/kernel`'s `proof` module is the prover and the checker, and
gives the model's outcome on every proof of the vectors (section 15). The model is `research/proofs/model.py`, on top
of the verdicts model, which it doesn't change. What a proof can say, what it is, its bytes and how it is checked without the ledger. It
makes [foundations](foundations.md) §6's last paragraph exact, and settles the first item of [verdicts](verdicts.md) §9.
The bytes are in the style of [formats](formats.md). Drafts 1 to 10 each went to an attacker, and to a second implementer
who wrote a checker from the text alone. Against draft 4 the two agreed on 194,564 of 196,142 items, and every
difference had a cause; against draft 5, every difference was the second implementation's. Draft 5's worst break was
again judging's: bare moved every later event onto the bare line, and so said what nobody had said. Judging §4 (draft
10) and verdicts (draft 15) read every event as it was made, and where it read what a charter ruling changed, bare is
unknown: the answer says the record can't say, and names the ruling. Against draft 6 the comparison found unknown written
as an upper bound, which two checkers comparing bytes can't share: judging §4 (draft 11) and verdicts (draft 16) now
define it exactly. Against draft 7 neither found a known bare value that was false, and the model never disagreed with
the oracle; what was left was exactness, where unknown evidence could only silence a pass, which block evidence names
bare, how a waiver and a set-aside mark a state together, and a truth's judged decision bare: judging §4 (draft 12),
verdicts §4 (draft 17) and section 3 now say each. Against draft 8 neither found one either; what was left was two marks
left out, an obligation's own rulings that change its state only on the bare line and a ruling that closed a verdict's
own reach, and one unknown forced by a proposed version in doubt: judging §4 (draft 13), verdicts §4 (draft 18) and
formats §8 (draft 10) now say each, and the oracle checks worlds with verdicts. Against draft 9 the attacker found the
first known bare value that the text can't support: a judge who signed `open` onto a decision a set-aside in its own
reach closed was false with rulings, and so never counted bare, though bare that decision was open and nobody can say
what the judge would have signed. Verdicts §4 (draft 19) now makes its currency unknown there, and the oracle builds
both. Two more marks were left out, an obligation's own rulings put back only as they apply bare and only where it
surely binds: judging §4 (draft 14) puts back each as it applies with rulings, as if it binds. Against draft 10 the
attacker found one more known bare value of that kind: a judge who signed the rule, version or block the bare charter
has, against a change a waiver landed, was false with rulings by it and so known not to count bare, though in the world
without the waiver it was true; the decision and status proofs said so, and the checker accepted them. Verdicts §4
(draft 20) makes its currency unknown there unless the mismatch holds bare too. And rulings that cancel in a verdict's
own reach, or in the decision of a charter block in force bare, went unnamed where a decision differed for another
reason, against section 12's last promise: judging §4 (draft 15) and verdicts §4 name them. Against draft 11 the
attacker found that promise broken once more, by two of one obligation's own rulings that cancel inside its state, and
a false known certificate: a voice with one verdict that counts bare and another of unknown currency, whose certificate
was given as the first verdict alone. Judging §4 (draft 16) names every own ruling of a differing decision's states,
and section 3 and verdicts §5 (draft 21) null the certificate wherever any verdict has unknown currency. The model also
gave a landing on a commons the bare charter lacks a version the kernel and the text didn't, and the checker accepted
its status proof; judging §4 now gives it none. Against draft 12 the attacker found section 12's promise broken a third
time running, each time one place further out: rulings that cancel two blocks below, in the own reach of a verdict on a
proposal below or of a charter verdict, and in a charter block not in force bare whose decision is the same both ways,
and the checker accepted a proof missing the ruling. Judging §4 (draft 17) now states once what a judgment gives
whatever reads it, its closure, at every depth, and the line's marks are closures; verdicts §5 (draft 22) and the
vectors read the bare certificate off the bare rule's terms. Against draft 13 neither found a hole: no ruling that alone
changes a result was missing from its mark, in thousands of worlds built to nest them, and the comparison found no
fault. What was left was how far section 12's promise reaches: one ruling at a time, which is what every check here
makes. Two rulings that change a result only together, through a rule neither line holds, may not both be named, and
judging §9 (draft 18) and section 12 now say so (P156). Draft 14 changes no rule. Draft 15 makes the edits section 13
proposed to other documents, and section 13 now records them. One is a rule: verdicts §6 (draft 24) judges a first
report naming another commons' proposal nowhere, which this model had taught its own copy alone, and the verdicts and
judging models now do (A314, P158). Here, an event in a proof carries the type number 1, as formats §1 and the kernel
have it (section 7), and an event whose `ledger` field isn't a digest isn't one, at step 3 (A315). Draft 16 follows
blocks draft 6, judging draft 20 and verdicts draft 25 (P250, P251): a first pin judges again every first report that
left out a change of an entry, whatever the rule (section 4), and a certificate is over the `certified` terms of every
rule on the proposal's span (section 3). A proof needs nothing more for either: every charter block of a span, and every
left-out block a pin syncs with, is on the line its reach holds (A640, A641). Draft 17 followed blocks draft 7, judging draft 21 and verdicts draft 26 (P256 to P258), and gave a status answer's
report a third judgment, its own made again at the pin with the blocks below as pinned. Draft 18 follows blocks draft 8,
judging draft 22 and verdicts draft 27, which withdraw P256 (P262): a pin only closes, and the report goes back to two
judgments (sections 3 and 7, A670); a checker still keeps each judgment at a pin once made (section 4, P258). Draft 19
follows blocks draft 9, judging draft 23 and verdicts draft 28 (P265 to P267): the report has its third judgment back,
its own made again at the pin with the blocks below as final, and every judgment given must be open, so a pin only
closes (sections 3, 4 and 7, A670). Draft 20 follows blocks draft 10, judging draft 24 and verdicts draft 29 (P270,
P271): no rule changes; section 4 names a first report of a block below added after a landing among the ways a
provisional status changes, and A740 proves such a landing unmatched from its pin. Draft 21 follows judging draft 26
and verdicts draft 31 (P350): a status that isn't unmatched or uncertified also needs the version in force before the
block's first pin, since under a version a checker lacks that pin holds a block it would otherwise match (section 6).
Draft 22 follows judging draft 27 and verdicts draft 32 (P363, P373, P374): section 6 says a checker reads the version
before a pin from the line, which needs no implementation, so it knows whether the pin judged and what before it needs
any version's rules; and that P355's side with rulings has no form in a decision answer: a decision needs that side's
version, so a prover lacking it makes no proof and a checker lacking it holds.
Section 14 lists what broke, and section 15 what the model checked.

Out of this draft, and designed to fit later: a proof lighter than a reach, which can only rest on some key's word
(section 10, O29); the strength report (section 11); forks of a ledger.

## 1. Promises

1. A proof's answer is what the kernel computes in the reach of its anchors, or the proof is refused. A checker takes
   nothing on anyone's word but the genesis hash it holds, and its line if it holds one.
2. Nothing in that reach can be withheld. A proof that leaves out any event its anchors reach, but those its base
   reaches, is refused, so absence in it is proved: no fail, veto, revocation, waiver, obligation, branch or report that
   the answer doesn't account for is there.
3. Every ruling that changed an outcome a proof states shows in it, by id, with what the outcome would have been without
   the rulings, or that the record can't say (foundations guarantee 7), the charter's included. Every answer that rulings can change, a status, a
   decision, a verdict's truth and an act, carries its judgments with their marks and bare results; a decision both its
   landings, and an act, a level and a standing their bare values; and every answer names the version in force bare and
   the rulings that make its charter line differ bare.
4. A status or a landed decision that a proof shows as final is the same in every reach on that line that holds the
   proof's anchors. Any other is shown as provisional.
5. Missing information fails closed. What a checker can't check in full it refuses, or holds if it lacks a kernel
   version. Nothing is accepted in part.
6. A proof says what is in its reach and nothing more. It names its line. A checker shown one line learns nothing about
   another, and nothing about what the reach's makers left out (foundations, "Not guaranteed").
7. From given anchors, base and question, a proof has one encoding, up to the signature each event carries.
8. A refusal is the same at every checker, except the few that depend on the checker's own limit, line, holdings or
   versions, which section 8 names. Held is never final.

They need no clock and no server. Section 12 says what's given up, first of all size.

## 2. What a proof is

> A **proof** is genesis, its **anchors**, every event they reach as the bytes on the wire, a **question** and its
> **answer**. Its **reach** is the anchors' reach. Its answer is what the kernel computes there.

- **Anchors** are 1 to 64 events. Their reach is the union of each one's reach (formats §3), and must hold one line
  ([blocks](blocks.md) §2). One anchor is usual: a block's first pin, a report, a verdict. Several let someone who can't
  sign anything ask about what a few events knew together.
- **Foundations' parts are all there.** The block, its certificate, the grants behind each signature and the events
  relied on are in the reach, and the answer names the certificate and every ruling that marks it. The Merkle paths are
  the references themselves: every event in the reach but the anchors is named by id by another, back to an anchor.
- **A seat is no reference.** Its id is one digest of the charter block that made it and its name (formats §9), which no
  checker can follow, and on the wire it looks like any other grant id. Whatever names a seat holds that block in its
  reach some other way: an event done under it by formats §3 rule 5, a vouch by §6, an `honor` map through the event it
  names on that chain, and an `ended/` entry in a charter block because the seat it ends is on that block's line. So a
  checker resolves a seat only from genesis and the charter blocks it has, and a grant that is neither an event it has
  nor such a seat is missing (section 8, A212). Anywhere else a seat is only a value: a proposal's `ended/` content may
  name a seat whose block its reach doesn't hold, and judging reads that content only once a charter block adopts it,
  whose line holds the block (A187). So a seat adds nothing to a reach.
- **The checker is the kernel.** It admits every event in its own reach, as any kernel does, in any order that puts each
  after what it refers to, and answers the question there. No rule of judging is new. What's new is that it refuses what
  is missing: a kernel holds bytes until their references arrive, and a checker has nothing more coming.
- **Anyone may make a proof** from events they hold, and nobody signs it. Its events are signed, and its answer is
  computed.
- **Content stays by digest.** Reasons, details, large bodies and the content of manifest entries are digests in events
  (formats §3), and judging reads none of their content, so a proof carries none, and erasing content (A20) never breaks
  one. Slices are inline: judging reads their roots, and a fail whose slices were only a digest would hide whether it
  contradicts a pass (formats §3 says so, section 13).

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
most of the history before it. In the model's worlds a proof held 70% of the events on its line. Formats §10 estimates
16 weeks of a busy repository at about 123,000 events and 60 MB, so a proof of a landing late in it is up to that size,
and by the measurements there takes about 24 seconds and 1.7 GB to check on one laptop core. A checker that follows a
ledger takes deltas, which cost what is new (section 9).

## 3. What a proof can claim

Every answer is relative to the reach: "in what these anchors reach". Each also names the reach's **line**, the charter
block in force there or the ledger id, the **kernel version** in force there, and the line bare: the **version in force
bare**, or null where the bare line is unknown, and the **line's marks**, the closure of the decision of every charter
block on the line that isn't known to be in force bare: every ruling that decides whether it is a charter block
(judging §4, P152).

**Unknown.** A bare value the record can't say (judging §4: it rests on evidence or a verdict that read what a charter
ruling changed) is null in the answer: a judgment's open bare, a state's bare code (5, since null is a state that doesn't
bind), a bare status, a decision's bare side, a bare certificate, an act's, a level's and a standing's bare value, and the
version in force bare. It is never a guess, either way. **Unknown is exact** (judging §4, verdicts §4): those rules say
which values are unknown and leave nothing to choose, so every conforming checker computes the same answer, and one that
nulls more or less than they do refuses an honest proof as `differs` (step 12). In the answer:

- an obligation that binds bare only through a block below whose bare status is unknown has bare state 5, not null;
- a decision's bare side on an unknown line is a landing a pin before that line became unknown fixed, or null; it is
  never judged where it stands there (A258, Q70);
- the bare certificate is null where the bare line is unknown in the judgment's reach, or where any verdict of a
  `certified` term of the bare rule there has unknown currency, whatever its voice, so also where another verdict of
  that voice counts (A291, P146); otherwise it is the list over the bare rule's terms, not those of the rule with
  rulings, empty where that rule has no `certified` term (A258, A306, P153), and empty for a bare judgment with no
  version (Q109). A verdict's judged decision has none, so both its lists are always empty;
- on an unknown line a judgment's bare half lists exactly the obligations its half with rulings lists, each with bare
  code 5, and nothing else: an obligation absent there claims nothing bare, and where no version can be made with
  rulings the list is empty (judging A231, P149);
- a truth's judged decision is unknown bare, its open bare null and every bare state 5, where the verdict's `at` is a
  block of another commons than the charter that the bare chain doesn't hold in the verdict's own reach, since verdicts
  §4 reads that decision bare only where it does: it is never judged onto another block (A266). Its mark names the
  rulings, as any judgment unknown bare does.

A judgment unknown bare is marked, and its mark names rulings; an answer holding any value unknown bare names the line's
marks, so the ruling that made it so is in every such proof.

| Question | Answer | Settled by |
| --- | --- | --- |
| **Status** of a block of a commons other than the charter | Its status, its bare status, whether it is final, whether it is on the chain, each first report with its own judgment and, where the first pin judged it again, that judgment, and the block's marks | [blocks](blocks.md) §5, verdicts §6 |
| **Decision** on a proposal | Two sides, with rulings and bare. Each: if a block naming it carried it out, the event that did, whether that is final, and the judgment it landed with, whole. On the charter, that charter block, always final; bare, only one in force bare. Elsewhere, of the blocks on the chain whose first reports name it and that are matched, or for the bare side matched bare, the lowest; of its first reports naming it, the one with the lowest id; final when that block's status is. Otherwise the judgment where the reach stands, both its halves made there, nobody apart, never final: on the charter in force for a charter proposal, on its base for any other. Then, where the sides differ, the marks of the blocks that make them differ | [judging](judging.md) §4 and §7 |
| **Truth** of a verdict | True or false, and the judged decision it states, in its own reach, where its `at` names a block it can be judged on; none where it doesn't. Bare, that decision is unknown where its `at` is a block the bare chain doesn't hold there | Verdicts §2: fixed in its own reach; verdicts §4 |
| An act **permitted** | Whether the certificate permits it to a grant, the judgment that grant's report onto the head would get, if the report could be an event, and whether it is permitted bare: the same test on the bare line, onto the bare head. On the charter, never either way, and no judgment | Verdicts §6 |
| **Level** of an event | Full, closing or none, and the same bare | Blocks §4, judging §4 |
| **Standing** of a grant | Whether its next event, reaching the reach, would be full so far as its grant goes, its capabilities, and whether it would be bare | Section 3, below |
| **In** the reach | Whether an event is in it | Formats §3 |

A **judgment**, wherever an answer has one: open, open bare, its mark (judging §4: where it differs, its closure, every
own ruling of each of its states and the closure of everything it reads, the blocks below it reads, the judged decision
in its own reach of each verdict its rule reads and every charter block on its line, at every depth), each obligation on the proposal either way with its state, bare state and
mark, a state being none where the obligation doesn't bind that way, on a line known bare (judging §4), and its
certificate: every current verdict of every `certified` term in every rule on the proposal's span, the rules with
rulings for the list with rulings and those on the bare span for the bare one (P153, P251), wherever the term sits, inside a `changes` that doesn't apply too, as two lists, with rulings and bare (verdicts §5), each the union over
the terms in rising order. Every term counts toward the certificate whether or not evaluating the rule reaches it, so it
doesn't depend on the order terms are read. The maker apart is, for a report's own judgment and its re-judgment at the
pin, the report's maker; for a landed decision, the landing's; for an act, the actor; and for a decision where it
stands and a verdict's judged decision, nobody. A verdict's judged decision has no `certified` terms (verdicts §2), so
its certificate is empty, and setting anyone apart would change nothing (A197).

- **First reports.** One that names no proposal, by null or by naming an event that isn't one, has null for its proposal
  and all three judgments. One that names a proposal of another commons names it, and has null for all three: it is
  unmatched, no judgment of it is made, here or at the pin, and it needs no kernel version (verdicts §6, section 13).
  Otherwise its first judgment is its own, made in its own reach; its second is the first pin's in its synced set where
  verdicts §6 judged it again there with rulings, null where it didn't; and its third is the first pin's in its own
  reach with the blocks below as final, where blocks §5 made it, a block below reading otherwise there, null where it
  didn't (P265). The report is matched only if each judgment given is open: a pin only closes. Each is a whole judgment, both halves
  made in the same set. Where the pin judged it again only bare, or the bare line's re-judgment differs, that shows in the bare
  status alone, which reads the bare line's re-judgment.
- **Bare status.** A first report is matched bare when it names a proposal of that commons whose change is exactly the
  report's, the decision in its own judgment is open bare, and, where its first pin judged it again, open bare there
  too. The bare status combines the first reports as the status does (blocks §5): `unmatched` if there are none,
  `uncertified` if there are some and none names a proposal, `matched` if every one is matched bare, `unmatched`
  otherwise: verdicts §6's bare status. Each judgment's bare result leaves out every waiver and set-aside, those that
  gave the blocks below their statuses included: bare, it reads them by their bare statuses, all the way down (judging
  §4). So a waiver that landed one proposal, and whose standing obligation closes the next, marks the next one's
  decision and block, and its answer says it would have been open (A186). Where the bare status differs from the
  status, the block's marks name the rulings. Bare is through the charter too: on the bare line, under the version and
  rules in force bare, with first reports, chains and the pin's re-judgment as the bare line has them (judging §4,
  verdicts §6): a first report is one bare when admission would find it valid on the bare line, every rule of blocks §5
  read there. Its pins stand, so first pins, and whether a status is final, have no bare reading (section 4).
- **A landed side's judgment** is the landing report's own, made in its reach (judging §7, P267). The pin's judgments of
  that report are its block's status's, shown in the status proof's report; a decision proof shows the landing, and
  that it is final, through the status of the block that carried it out.
- **A decision's two sides.** The bare side is found as the other is, by bare statuses on the bare line, so a landing
  matched only through a ruling says landed with rulings and where it stands bare, and names the ruling (A208); a
  landing only bare says where it stands with rulings and landed bare, keeping that landing's judgment, whole (A209). A
  side judged where it stands is judged there both ways: its half with rulings doesn't see the other side's landing
  (A221). The sides differ when they landed by different events, or one landed and the other didn't. Then the marks are
  those of the blocks that make its change whose two statuses differ, and, where the line differs bare, the line's, on
  every commons (judging §4, A223). On the charter no block makes a change but the one naming it, so they are the
  line's.
- **The bare line in every answer.** A checker computes the bare line from the reach alone: it holds every charter block
  on the line and each one's reach, and each is judged bare there. So a proof needs nothing more. The answer names the
  version in force bare and the line's marks, so a ruling that made a charter block land shows in every proof on its
  line, of a level as much as of a decision, and so do two that cancel in the decision of a charter block not in force
  bare, which together decide whether it is one (A210, A302). Computing them judges each charter block on the line in its own
  reach, under the version before it either way, which a checker that admitted the block implements (section 6), so a
  level, a standing and `in` still need no version.
- **Final**: section 4. **On the chain**: whether the block is on its commons' chain in the reach (blocks §5). A block
  no report of which is valid with rulings in the reach is no subject of a status proof, `no-subject`, whatever it is
  bare: a block valid only bare, on an unknown line, can't be asked about (Q112, P150).
- **Standing** holds when the grant is sound, each share on its path having lain within its parent when it was made
  (formats §4); its next event, at one past the highest `seq` it has in the reach, would be within `max-events`; no cut in
  the reach, firm or not, is on any grant of its path, so its seat is live in the charter in force; every share on its
  path is full there, strictly; and its chain hasn't branched there. That is verdicts §6's test of an act's actor without
  what only a report needs: `order`, the commons, and the bar on a share with an `at-block` ending, which stands until
  its ending fires. Its capabilities are the grant's own, in the order its seat's entry or its share lists them, or none
  if it isn't sound (A193). A grant that made events outside the reach has its next event there anyway: the answer is
  about the reach, and an event at that `seq` would branch its chain where the reach doesn't look (promise 6). Bare, the
  same test on the bare line, a seat that only a ruling's charter block set never standing.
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
  reach fixes is settled: whether bytes are an event, a verdict's truth, a report's own judgment, and a final status or
  landing.
- **That an event doesn't exist, or a decision went otherwise elsewhere.** Absence is only within the reach.
- **That evidence is true, that the world obeyed, that a check is deterministic, or who holds a key** (foundations §2).
- **What a judge held and left out** (verdicts §3). That is conduct.
- **Anything under a kernel version the checker lacks.** It holds (section 6).
- **The strength of the constitution.** Not in this draft (section 11).

## 4. Final and provisional

Blocks §5 and verdicts §6 settle a block at its pin. Its first reports are fixed at the first charter block on the line
that pins its commons at its height or above, on any branch, and are those in that block's reach. Its first pin, if it is
on the chain that pin settles, judges again each first report naming a proposal of that commons that left out a charter
block changing an entry, whatever the rule (blocks §5, verdicts §6; draft 15 read "where a `certified` term is in the
rule in force at the report or at any block it left out", the gate P250 removed). Neither changes later. So:

> A status is **final** in a reach when a charter block on the reach's line pins the block's commons at the block's
> height or above. Then its whole answer, the status, bare status, place on the chain, first reports with their
> judgments, and marks, is the same in every reach on that line that holds the anchors. Otherwise it is **provisional**.
> Pins stand bare, so finality has no bare reading. A status or landing final where the bare line was still known keeps
> the bare value fixed there, though the bare line is unknown later (A243).
> A landed decision is final when its landing is: on the charter always, elsewhere when the block it names has a final
> status. A decision where it stands is never final. Each side of a decision is final or not on its own. The checker
> computes which; a proof can't say.

- **A proof of a final status** needs that charter block in its reach. Any anchor whose reach holds it will do; the
  block itself is the smallest. The judgments at the first pin read the report's own reach and the reach of the last
  left-out charter block that changed an entry, the chains that pin settles, and the blocks below as final, each fixed
  at its own first pin, at or before this one. All of them are inside the pin's reach, so the proof covers it, with
  nothing more. A checker keeps each judgment at a pin and each status fixed at a pin once made, as a kernel does
  ([blocks](blocks.md) §5, P258); otherwise checking nests, exponentially in stacked stale landings.
- **A provisional status can still change**, both ways: another first report appears, and any that isn't matched sinks
  the block (verdicts A137, A151 here); a revocation drops a first report; a rival halts the commons below it; the
  first pin judges a report again under a change it left out (A149); or a block below ends otherwise at its own pin
  than the report read it, and the pin judges the report again with it as final, which can only close it (P265, A670):
  by its status, by its bare status, or by its first reports, a revocation dropping one or another appearing, signed
  after the landing (judging A680; judging A699, where the new one names another proposal for the same change, whose
  standing obligation then binds the report).
  A provisional answer claims
  what it shows: these first reports, each with its own judgment, which never changes because it is made in the
  report's own reach. It doesn't claim the set is complete.
- **A provisional landing can turn out never to have happened.** From the report, a proposal landed, open; from the
  pin, its block is unmatched, the proposal was never carried out, and it is judged where it stands, closed, with its
  change already applied (A171). Once its block is final, the landing is the same from every later reach: the blocks
  below are pinned too, so the first matched one naming it, and its first reports, are fixed.
- **A stale anchor** gives a provisional answer, which says so; a proof that calls it final is refused (A149, A171).
- **After the pin**, nothing changes it: a later co-report, or the revocation of the reporter, is outside what the pin
  fixed (A150). In the model, every one of 1,964 final statuses and 319 final landings was the answer on the whole
  line. Of 4,708 provisional statuses, 2,585 had another answer there, most for first reports and judgments the pin
  later fixed, and 167 another status; of 131 provisional landings, 71 had another answer. Draft 5's runs, with worlds
  for rulings on the charter too, give the same: 2,734 final statuses and 667 final landings, 0 different (section 15).

## 5. Lines, forks and branches

- **One line.** A reach holds one line. Anchors whose reaches hold two are refused (`two-lines`). The answer names the
  line by the charter block in force.
- **Another line** gives a correct proof about that line. A checker may **hold its line**: the ledger id, then the ids
  of the charter blocks from genesis to one it trusts, learned as a member, or as an outsider from whoever admitted it
  (blocks §8). It refuses a proof whose charter in force is neither one of those nor has the last of them on its path
  back to genesis (`off-line`). A reach at genesis, whose line is the ledger id, is on every line. A checker that holds
  no line accepts any, and learns from the answer which it was.
- **A fork the checker hasn't seen** changes nothing it was shown. Two accepted proofs of one ledger show a fork when
  neither's charter in force is on the other's line, and where it parted: the last charter block on both. Where one's is
  on the other's line, that proof is only later. If the first block after it on each line was signed
  under one grant, the pair proves that grant forked the group (blocks §2). Neither proof says which line is the group's.
- **Branches of a chain.** Both sides of an equivocation are in the reach or not. Inside, neither can be withheld, and
  levels are computed with both. Outside, the reach is judged as it is: a judge whose other branch the reach doesn't
  hold counts there, and counts for nothing in a reach that holds both (A164). Both proofs are right about their reaches.
- **A checker who isn't shown everything learns what is in reach and nothing more.** That is promise 6, and the most a
  proof can do.
- **Forks of a ledger**, a genesis with a parent, aren't built; such a genesis is refused as no ledger (formats §9).

## 6. Kernel versions

- **The version in force** is computed from the reach's line, by verdicts §2: the charter's `kernel` entry, or the first
  of genesis's list. The answer names it, and the **version in force bare**, the bare charter's. Genesis, inside the
  proof, lists every version the ledger may name.
- **Every judgment** the answer needs is made under the version in force in its own reach: a report's in the report's
  reach, a re-judgment's in its synced set's (verdicts §6), a verdict's truth in the verdict's reach. Its bare side is
  made under the version in force bare there, and none where the bare line is unknown. One proof can need several
  versions.
- **A version in force only bare** is one the line was under with rulings until a change of version that isn't in force
  bare, and that change, naming a proposal, was judged under it. So a checker that admits the reach implements every
  bare version, but perhaps the one in force bare at the end of the line, which it holds for like any other (A211).
- **What needs a version.** Admission needs, for each charter block naming a proposal, the version in force before it
  (verdicts §2). Genesis's adoption is one rule under every version (verdicts §8), and needs none. Of the answers:
  - a status needs every version it reads, both ways: of each first report naming a proposal of that commons, and of
    each re-judgment at the pin, each judgment both halves, with rulings and bare; and bare, those of the bare line's
    first reports and re-judgments; and, where the status isn't `unmatched` or `uncertified`, the version in force
    before the block's first pin, since under one a checker lacks the pin holds a block that would be matched (verdicts
    §2, P350). Each way reads its own version before the pin: bare, the version in force bare there (A802);
  - a decision needs, each way, the status of each block on that way's chain, from the first up to the one that carried
    it out that way, whose first reports name the proposal, then each side's landing's version, or where it stands the
    version in force, both halves;
  - a verdict's truth needs the verdict's;
  - an act needs the version in force either way, whatever the answer, `[false, null, false]` on the charter included
    (A195);
  - a level, a grant's standing and whether an event is in the reach need none.
- **Reading a version needs none.** The version in force anywhere on the line is an entry of the charter, read as
  data ([verdicts](verdicts.md) §2), so a checker reads the version before a block's first pin, either way, to know
  whether the pin judged again and how (under 1 only under a `certified` rule, under 2 or later always) without
  implementing it. It needs to implement only the versions it judges under, those listed above (P373).
- **A decision with a side it can't judge.** Where the version in force with rulings is one a kernel lacks and the
  bare one isn't (verdicts §2, P355, P363), the decision has no form in an answer that leaves its side with rulings
  out: a decision answer names both sides, so it needs that side's version, a prover lacking it makes no proof, and a
  checker lacking it holds (P374).
- **A checker that lacks one holds**, naming the lowest version it lacks. The outcome is `held`: neither accepted nor
  refused, and it brands nothing (A158).
- **Held is all or nothing.** Verdicts §6 lets a kernel that lacks one report's version still call a block `unmatched`
  from another report. A checker can't verify an answer that includes a judgment it can't make, so it holds the whole
  proof. That includes a status a decision reads: passing over a held block on the chain, as if it weren't matched, let a
  checker that lacked the newer version find a landing higher up that a full checker never reaches, and accept it
  (A169). It holds both ways: a block the walk with rulings passes, or never reaches, can be held on the bare walk, and a
  first report can be one only bare (A218).
- **Which versions a checker needs.** Every charter block that changes the version is judged under the one before, so a
  checker that admits a reach implements every version its line was under before the last change of version. The only
  ones it can still lack are those in force at the end of the line, with rulings and bare, and only an answer that needs
  a judgment there holds. To follow a ledger through an upgrade, a checker must implement both versions.
- In the model, 678 honest proofs were given to a checker lacking one of their line's versions: 390 were held and the
  rest accepted with the same answer. None was refused.

## 7. The bytes

Deterministic CBOR, strictly read, as formats §1. A proof isn't signed: its events are, and its answer is computed.

```
proof      = { 0: 2, 1: genesis, 2: [+ event-id], 3: [* event], 4: question, 5: answer, ? 6: [+ event-id] }
genesis    = bytes                                genesis's encoding (formats §9); its digest is the ledger id
event      = [ 1, body, signature ]               exactly as on the wire (formats §1); 1 is the event's type number
question   = [0, commons, block-id]               status
           / [1, proposal-id]                     decision
           / [2, verdict-id]                      truth
           / [3, proposal-id, grant-id]           permits
           / [4, event-id]                        level
           / [5, grant-id]                        standing
           / [6, event-id]                        in the reach
grant-id   = seat-id / share-event-id                one digest either way (formats §9)
answer     = [ line, kernel-version, result, kernel-version / null, [* ruling-id] ]   and bare: the version, the line's marks
line       = charter-block-id / ledger-id          the charter in force in the reach
```

2 is the anchors, 1 to 64. 3 is every event of their reach, less the reach of 6, the **base** (section 9). 6 is left out,
never empty, if there is no base. The base may hold any number of events, and events outside the anchors' reach, where it
takes away only what the two reaches share. The results:

```
status     = [ status-code, status-code / null, final, on-chain, [* report], [* ruling-id] ]   the status, bare, the block's marks
status-code = 0 matched / 1 unmatched / 2 uncertified
report     = [ report-id, proposal-id / null, judgment / null, judgment / null, judgment / null ]   its own judgment; at
                                                its first pin, synced; at its first pin, its own with the blocks below as final
decision   = [ side, side / null, [* ruling-id] ]                                   with rulings, bare, and what makes them differ
side       = [ 0, null, false, judgment ] / [ 1, event-id, final, judgment ]       where it stands / landed, by that event
truth      = [ bool, judgment / null ]                                              true, and the judged decision it states
permits    = [ bool, judgment / null, bool / null ]                                  and permitted bare
level      = [ level-code, level-code / null ]                                     with rulings, bare
level-code = 0 none / 1 closing / 2 full
standing   = [ bool, [* cap], bool / null ]                                         stands, what it may do, stands bare
in         = bool
judgment   = [ open, open-bare / null, [* ruling-id], [* obligation], [* verdict-id], [* verdict-id] / null ]   mark; certificate, bare
obligation = [ obligation-id, state / null, state / null, [* ruling-id] ]          state, bare state, mark
state      = 0 unmet / 1 met / 2 refuted / 3 disputed / 4 waived / 5 unknown
```

- Every id is a digest of a hash the kernel knows (formats §2). Ids, anchors, the base and events are each in rising
  order as byte strings (formats §8), none twice; reports by report id; obligations by id; capabilities in the order
  the grant lists them. A status's commons is a name, as bytes (formats §1). An obligation's state is null where it
  doesn't bind that way: only with rulings, or only bare (judging §4).
- **Null in a bare place is unknown** (section 3): the record can't say. A state that doesn't bind that way is null, and
  one unknown bare is 5.
- Section 3 says which reports have null for their proposal or judgments. A `permits` judgment is null where the grant's
  report couldn't be an event, or the proposal is the charter's. A `truth` judgment is null where the verdict's `at`
  names no block it could be judged on.
- **Signatures.** An event carries the signature it was found with. Some schemes have more than one valid signature on
  the same bytes, ECDSA's two forms of `s` and a wrapped signature's device data (formats §2), which is why ids leave
  signatures out. So two proofs from the same anchors, base and question can differ in their signatures, and in nothing
  else (promise 7). Asking for one form of each would refuse bytes that are an event everywhere else, and a prover can't
  remake a wrapped signature without the device; what is computed has one encoding.
- **Type:** `application/vnd.ratchet.proof.v1+cbor`, for transport. An export may wrap a proof in an in-toto statement
  whose subject is the block or the manifest root (P6). The wrapper's signatures add nothing the checker reads.
- Question 7 is reserved for the strength report (section 11). Until it is defined, it is `malformed`.

## 8. Checking

A checker holds the ledger id, the kernel versions it implements, and the events of every proof it has accepted. It may
hold its line (section 5) and a limit on size. It checks a proof in this order. The first step that fails names the
refusal; within a step, the checks are in the order written.

1. **Read** the proof strictly: one encoding, known keys, key 0 equal to 2 (P279), genesis as bytes, anchors 1 to 64 and the base
   non-empty, each rising and none twice, every event `[1, bytes, bytes]`, the question one of section 7's forms, every
   anchor, base entry and id the question names, a status's block id and a seat's block included, a digest of a hash the
   kernel knows, and the answer of section 7's five parts. Otherwise `malformed` (A191). A result that doesn't
   fit its question can't equal the one computed, and is refused at step 12. Then, more events than its limit:
   `too-large`, which is the checker's own and says nothing about the answer.
2. **Genesis** is the ledger's: its digest is the ledger id. Otherwise `other-ledger`. It is a ledger (formats §9, judging
   §7). Otherwise `not-a-ledger`.
3. **Order and bodies.** The events' ids, each `H(PAE(event type, body))`, rise strictly. Otherwise `not-canonical`. Every
   body reads strictly as one event, with exactly the fields of its kind, each of its type (formats §1, §3 rule 1 and
   §6): `seen` rising, none twice, a change's names rising, none twice (formats §5), and every id a digest of a hash the
   kernel knows, the event's `ledger` included (A315). A block's outside id is bytes, not an id, and isn't read as one
   (formats §6, A213). Otherwise `not-an-event`, naming the lowest such id (A188). That is what the bytes alone show.
   Whatever needs another event, such as a verdict's proposal, a set-aside's target or formats §3 rule 6, is
   admission's (step 8). A kind the kernel doesn't know reads as any strict CBOR, and refers to nothing but what its
   envelope names (formats §3).
4. **Ledger.** Every event's `ledger`, a digest by step 3, is the ledger id. Otherwise `other-ledger`.
5. **Base.** Every base id is an event the checker holds. Otherwise `no-base`.
6. **References.** Every reference of every event in the proof (formats §3: its `prev`, its `seen`, its grant unless that
   is a seat, every event its body names, and a charter verdict's `at`, formats §6) is to an event in the proof, or, for
   a proof with a base, one the checker holds. A proof with no base is read alone. A grant id is a seat only if it is
   the seat id of a `seat/` entry of genesis or of a charter block among those events; one that is neither that nor
   such an event is missing (A212). Admission, not this step, resolves it for good: a seat is the event's only if that
   block is in the event's own reach (step 8). A seat is no reference (section 2), nor is the ledger id, where an `at`, a base or a
   charter block's `prev` names it: genesis is key 1 (A192). A proposal's content names
   events only on the charter; on any other commons a manifest entry is a digest (A196). Otherwise `missing`. Then
   every anchor is in the proof, or for a proof with a base held. Otherwise `no-anchor`.
7. **Exactly the reach.** The proof's events are the anchors' reach less the base's reach. One outside it: `extra`. Then
   one of it absent, which only a delta can be past step 6: `missing`.
8. **Admission.** Every event of the anchors' reach, in any order that puts each after what it refers to, is an event
   (formats §3, blocks §3 and §5, verdicts §2): its grant's key signed it, and every rule holds in its own reach. A seat
   it names resolves only from genesis and the charter blocks in its own reach, whatever else the checker holds: one
   under a seat whose block is carried but outside its reach isn't an event, and a seat in a proposal's content is then a
   value (A225, formats §9). One that fails in its own reach isn't an event, and neither is whatever cites one. A charter block naming a proposal under a
   version the checker lacks is held, and so is whatever cites one, unchecked, only if it fails for want of that version
   alone: if, with its decision deemed open, it would be an event. So the checker checks first everything else that
   makes a charter block one, none of which needs a version: its signature, its maker's grant (`order`, full in its
   reach as Q46 reads it, with no level read, so a branched chain is no bar, as blocks §3 says; no share on its path
   with an `at-block` ending), its `prev` the charter in force in its reach, its proposal a
   charter proposal with exactly its change, that change applying and giving its `root`, its `ended/` entries, a
   `kernel` entry genesis lists, adoption (verdicts §8), and its pins. Failing any, it isn't an event, at every checker
   (A189). If any event isn't one: `not-an-event`, naming the lowest id of those that fail though every event they
   refer to is one. Otherwise, if any is held: `held`, naming the lowest version wanted, and checking ends. Each event's
   outcome is fixed by its own reach, so none of this depends on the order.
9. **One line.** The anchors' reach holds one line. Otherwise `two-lines`.
10. **Its line.** If the checker holds a line, the charter in force in the reach is the ledger id or a block of it, or the
    last block of it is on the path from the charter in force back to genesis. Otherwise `off-line`.
11. **The answer**, computed in the reach (section 3). The question's subject must be in the reach: for a status, a report
    valid with rulings of that block on that commons (a status of the charter has none); the proposal, verdict or event it names;
    for a grant, a seat whose charter block is in the reach, genesis's always, ended or not, or a share whose event is;
    for an act, both. Otherwise `no-subject`. `In` has no subject to find. Then, a judgment it needs under a version the
    checker lacks (section 6): `held`, naming the lowest.
12. **The same answer**, byte for byte. Otherwise `differs`.

Then the proof is **accepted** with its answer, and the checker keeps its events. A proof refused or held leaves nothing
kept.

- **What a refusal says.** A proof is refused at whichever step fails first, and each step is necessary, so
  implementations agree on the outcome and on what it names. A refusal is final for those bytes, at every checker,
  except where it depends on the checker: `too-large` on its limit, `off-line` on its line, and for a delta `no-base`,
  `missing` and `no-anchor` on what it holds; and which event `not-an-event` names on the versions it lacks, since
  whatever cites a held block is held unchecked: a forged event citing only such a block is named by a full checker,
  and one lacking the version names the next (A190), or holds if there is none. A proof with no base is read alone, so
  its `missing` and `no-anchor` are final too. For a delta, every other refusal is final among checkers that hold its
  base, since the base's ids fix the base's reach. `held` is never final: a checker that implements the version may
  accept the same bytes.
- **A carried copy.** A proof may carry an event the checker holds: a delta, outside the base's reach (section 9), or a
  proof with no base, which is read alone. The bytes carried are what is checked: a bad signature on them refuses the
  proof, `not-an-event`, and leaves the event the checker holds as it was (formats §2: a bad signature seen for an id
  never blocks a good one). Keeping events never replaces a copy the checker holds, also once the proof is accepted
  with another valid signature on the same bytes (A194).
- **A charter verdict's `at`** is a reference only if its proposal is a charter proposal, so step 6 reads the proposal
  first. A verdict whose proposal is missing is `missing` for the proposal.

## 9. Deltas

- **A checker keeps events, never conclusions.** Validity is in an event's own reach, so an event it checked stays one
  in any proof, and the reach of every event it holds is held too.
- **A delta** names a base: events the checker holds. It carries the anchors' reach less the base's reach, and is
  checked as any proof, over what it carries and what the checker holds. An event the checker holds that is outside the
  base's reach is still carried, so a delta has one encoding.
- **Following a commons** is taking each pin's proof as a delta against the last pin taken. In the model's worlds, a
  delta between two charter blocks of a line held 38% of its full proof's events, in worlds of a few dozen
  events. In formats §10's busy world each landing is about six events, so a delta per landing is a few kilobytes.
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
- **This draft takes the whole reach.** No event changes, and of blocks, judging and verdicts only one rule does here: a
  report naming another commons' proposal is judged nowhere (verdicts §6, section 13). Two others, that a bare result
  reads the blocks below bare and the charter line bare, were judging's own faults, and are made there (judging §4). The kernel already computes every part of
  every answer (`View::status`, `marks`, `rejudged`, `judge`, `certified`, `permits` and `level`, and `Ledger::truth`);
  standing, the bare status, a landing's finality and a truth's judged decision are new combinations of what it has. The
  bare line is new: a second reading of the line, and of what reads it, with every waiver and set-aside left out.
  What it costs is size, bounded by deltas for anyone who follows.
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
  reach: an act permitted there may not be permitted from a later one (A163), and a provisional landing may turn out
  never to have happened (A171).
- **Final is per line.** A final status or landing is final on the line the proof names.
- **Held is all or nothing** (section 6), and a checker that lacks the version in force at the end of a line holds
  every answer that needs a judgment there.
- **Bare is over the same events** (judging §9). Without its ruling a charter block that landed through one wouldn't
  exist, nor what cites it; bare reads it as a checkpoint and keeps every event as it was made, so a bare answer says
  what the rules give without the rulings, with everyone else's events as made, or that the record can't say, and never
  what anyone would have done instead.
- **Unknown is easy to cause and lasts** (judging §9). After a charter change in force only through a ruling, a later
  change reviewed by everything makes the bare line unknown for good, and every bare answer on it is null, levels and
  standings included, though most read nothing the ruling changed. Each such answer names the ruling.
- **Unknown is coarse, so that it is exact** (judging §9). A finer rule would leave each checker a judgment to make, and
  two that made it differently would refuse each other's honest proofs.
- **Rulings that cancel go unmarked** (judging §4). An answer the same with rulings and bare names nothing, though one of
  two rulings alone would have changed it. A marked decision names those that cancel anywhere in what it reads, at every
  depth, by its closure: inside its own states, in the blocks below, in the own reach of the verdicts it reads, and in
  every charter block on its line (judging A290, A302, A303, verdicts A304, A305, P145, P152).
- **Marks over-approximate** (judging §9). On a line that differs bare, every marked answer names the line's marks,
  the closure of every charter block not known to be in force bare, whether or not that charter change made its
  difference; a marked decision names its closure, every own ruling of its states, changing them or not, and the
  closure of everything it reads, whether or not that block's status, that verdict's currency or that charter block's
  force differs (judging §4, verdicts §4, P142, P145, P152). It names no set-aside of evidence that can reach the state
  it is toward none of judging §4's ways (P154). No ruling that changes a marked result alone is left out: in the
  models' worlds, in 10,000 worlds that nest two rulings that cancel at random depth, and in 7,800 more that judge again
  at pins, fork the charter line and read every judgment a proof shows, removing each waiver and set-aside alone, every
  one that changed a result was in its mark.
- **Marks are complete one ruling at a time** (judging §9). Every waiver and set-aside that alone changes a marked
  result is named. Rulings that matter only together, through a rule or line that neither the answer with rulings nor
  the bare one holds, may not all be: a waiver in the own reach of a verdict that only a rule between the two would
  count is named nowhere, though left out with the line ruling that replaced that rule it decides the result (verdicts
  A311). The answer is still marked, by the line ruling, and its bare value given, which is what guarantee 7 asks; the
  honest proof's mark is the one the checker computes, and a proof naming the waiver too is refused like any other
  wrong mark (P156).
- **A checker holding no line accepts any line,** and learns it from the answer. Holding one is the checker's business.
- **No proof of non-existence,** past the reach.
- **Holding a line to a block says nothing past it.** A checker whose line ends at T accepts proofs from any line that
  holds T. Holding a later block narrows it.
- **One encoding is up to signatures** (section 7). Whoever wants to tell two proofs apart compares them without their
  signatures.
- **Retiring an algorithm** (formats §2, not built) will be the first place a proof rests on a commitment: what came
  before the retiring block stands on its word, which is the charter's decision. Proofs across one are designed with it.

## 13. Edits made to other documents

Drafts 1 to 14 proposed these, and draft 15 makes them, but for the event's type number, which formats and the kernel
already fix at 1 (section 7): foundations draft 3, verdicts draft 24, formats draft 11, blocks draft 5, judging draft 19
for item 5's model, the constitution, decisions, scenarios and the README.

1. **Foundations §6,** the last paragraph, now reads: "A **proof** is the reach of an event, whole: the block, its
   certificate, the grants behind each signature and every event the judgment relied on, each named by hash by another
   back to that event. Anyone holding the genesis hash can check it without the ledger ([proofs](proofs.md))."
2. **Foundations §2,** guarantee 7, reads "...with what it would have been, or that the record can't say", by the
   owner's decision (P116, made before draft 15). Every proof's answer that rulings can change carries the marks and the
   bare result, through the charter too, or null where the record can't say.
3. **Verdicts §9,** the "Proofs" item, now reads: "Settled in [proofs](proofs.md). A proof is its reach, whole. t
   verdicts with their grants and paths can't show marks, co-reports or cuts complete, so they are testimony by t
   judges, not a proof." The status line's "Out of this draft" no longer lists proofs and checking without the ledger,
   and points here.
4. **Verdicts §5:** "A proof carries a part of it: t of them, with t disjoint paths" is now "A proof's answer names it
   (proofs §3)".
5. **Verdicts §6,** first reports, gains: "A first report naming a proposal of another commons is unmatched. No
   judgment of it is made, in its own reach or at its pin; it adds no marks, and it is never held. It still names a
   proposal, so its block isn't `uncertified`." This is the one rule among these edits. The verdicts model now judges
   such a report nowhere, as this model's copy alone did, and the judging model leaves it out of a block's marks and
   closure; A314 pins it in both, and in the verdicts vectors (P158). Judged on the other commons' chain at the report's
   height, the judgment has a version wherever that chain has a block below that height, so it can be open and marked:
   the mutants draft 4 deleted as equivalent, such a report judged again at its pin or marking its block, weren't, and
   are the verdicts and judging models' now, caught by A314. The kernel now judges such a report nowhere too, and agrees
   on the vectors; before, it marked the block with that judgment's marks, judged it again at its pin, and held it under a
   version it lacked ([verdicts](verdicts.md) §12).
6. **Constitution,** "Strength is stated": "A proof carries the constitution's hash and this summary" is now "Every
   proof names the charter in force, whose root is the constitution's hash, and lets its checker compute this summary".
7. **Decisions,** P11, now reads: "The kernel reports a constitution's strength, and every proof lets its checker
   compute it."
8. **Formats:** the type `application/vnd.ratchet.proof.v1+cbor` beside the event's in §1, and the event's type number
   there, 1, as the kernel's `WIRE_EVENT`, `vectors/events.json` and `vectors/check.py` have it (drafts 2 to 14 proposed
   0); in §3, "Only reasons, slices, manifest entries and unknown kinds may be digests" loses "slices", since judging
   reads their roots. That changes no refusal: the kernel reads a slice only as its five fields, and the models have no
   form for a slice given as a digest. In §10, a row for `research/proofs/model.py`. Formats draft 5 made two others: an
   outside id isn't an id, and the stale `ending` form in §4 is gone; and says that a seat is one digest on the wire.
   Draft 6 says a seat resolves from the event's own reach; draft 7 drops draft 6's reading of evidence's slices by
   range on the bare line, since bare reads every event as made; draft 8 says that evidence that read nothing a ruling
   changed is read on the version its `at` names on the bare line; draft 9 says that, bare, a base or head that is a
   block event names the block it reports; draft 10 that it is one bare by what the evidence's own reach holds.
9. **Blocks §8:** "An outsider needs one block they trust, and can then check everything after it" gains "with proofs
   whose line holds it ([proofs](proofs.md) §5)".
10. **Scenarios,** A49: "shown in every proof" is now "computable from every proof".
11. **README:** "Proofs... are designed to fit later" is now "Proofs are designed and modeled".
12. **Blocks §5:** "Once a charter block on the line pins it or a block at a greater height, on any branch" is now
    "Once a charter block on the line pins a block of its commons at its height or above, on any branch", as section 4,
    verdicts §6, the models and the kernel read it. The two differ where a rival at the same height is pinned.
13. **Formats §6,** the verdict row: a charter `at` "is a reference" gains "unless it is the ledger id"; and §3's
    "every event its body names" gains "a manifest entry names events only in a charter proposal's `ended/` content".

Judging §4 (drafts 7 to 13) and verdicts (drafts 12 to 18) were edited before: a bare result reads the blocks below by
their bare statuses and the charter line bare, a block has a bare status, an obligation's state can be none, an act has
a bare answer, and every event is read as made, unknown bare where it read what a charter ruling changed (section 14).

## 14. What broke

Newest first. Each draft goes to an attacker's scripts and to a second implementation written from the text alone; each
row is now a scenario or a check in `research/proofs/sim.py` that fails if the rule comes back. "Later" marks a fix that
a later draft replaced.

**Draft 18,** from round 3 of the attack ([judging](judging.md) §10 has the rest):

| Rule | What happened | Now |
| --- | --- | --- |
| A report with two judgments, the blocks below read as each set has them | From the pin, a landing that escaped a final block's standing obligation by leaving out its pin was proved matched and final, and accepted (round 3's R1) | Unmatched, its own judgment with the blocks below as final in the report's third place; without it, or claimed matched, refused (A670) |

**Draft 14.** No attack. Writing the contract for a port (`research/proofs/dump.py`, section 15), from the text, the
model and the kernel side by side, found three places where they said different things, which the owner settled:

| Rule | What happened | Now |
| --- | --- | --- |
| Section 7's event type number | Section 7 and its proposed edit to formats §1 said 0; formats named none, and the kernel's wire, `vectors/events.json` and `vectors/check.py` fix 1 | 1, as the kernel has it (section 7, formats §1) |
| Step 3's "every id a digest", for the `ledger` field | The model's step 3 read the field only as text, so an event whose `ledger` isn't a digest was `other-ledger` at step 4; the text, and a kernel reading events strictly, say `not-an-event` at step 3. No vector held one | The text: not an event, named (A315), and the contract carries one |
| A report naming another commons' proposal, judged nowhere | Only this model's copy of the verdicts model judged it nowhere; verdicts §6 hadn't been edited, so the verdicts model and the kernel judged such a report, marked its block with that judgment and held it under a version a kernel lacks. Draft 4 had deleted the mutants that tell this apart as equivalent, arguing the judgment has no version; it has one wherever the other commons has a block below the report's height | Verdicts §6 (draft 24) says it, and the verdicts and judging models do it (A314, P158). The kernel doesn't yet |

**Draft 13.** Attacker, with the oracle and checks of its own, and the second implementation. Round 13 found no shared
hole. The attacker found no ruling that alone flips a differing result missing from its mark, in 7,800 worlds that
nest them under pins, forks and charter lines that differ bare or go unknown, over 1.9 million single removals, a
million and a half of them against judgments the oracle doesn't remove rulings from; the kernel gave the models'
answers on 3,768 of them; no known bare value was false. The comparison found no fault in the models, and no sentence
left open, in 499,347 items:

| Rule | What happened | Now |
| --- | --- | --- |
| Section 12's "no ruling that changes a marked result alone is left out", read as every ruling that decides | A waiver landed a rule with a `certified` term between a bare rule and a later one that have none; a share's waiver on p sat in the own reach of a verdict only the rule between counts, and was named nowhere. Alone it changes nothing, nor does the later line ruling; out together they leave the rule between, the judge signs `closed`, and p closes. The decision proof names the line rulings, and was accepted | Section 12 and judging §9 say the promise is per ruling, and the vectors pin it, the verdict gate unchanged (verdicts A311, P156) |

The second implementation's questions Q113 to Q120 found the text read as the model reads it; Q113, Q115 and Q116 are
settled in judging §4. The port's surviving mutants C16, C17, C19 and C22 have worlds in the vectors (verdicts A312,
A313), C15 is caught by the kernel's test asking each view other heights first, and C03, C05, C13 and C21 are argued
equivalent (judging §10, P157).

**Draft 12.** Attacker, with the oracle and checks of its own, and the second implementation. The attacker found no
false known value in its fuzzed worlds, the kernel gave the models' answers on every one it ran, and the oracle flagged
the four worlds it built where rulings cancelled one judgment further out than draft 12 named; the checker accepted a
proof missing the ruling. Its own comparison found a bare certificate read off two rules; the comparison found no
fault in the models, in 466,804 items, its new question, each proposal's decision at the whole world's reach,
reaching P142's verdict marks, and left one sentence open, a judged decision's verdict marks (verdicts §4):

| Rule | What happened | Now |
| --- | --- | --- |
| Section 12's "no ruling that changes a result alone is left out", a third time | Two set-asides that cancel, as A290's, in the decision of a charter block not in force bare, its maker a seat only a waiver set; two blocks below; in the own reach of a verdict on a proposal below; in the own reach of a charter verdict whose block is in force bare. Each time one alone inert flipped a decision that differed for another reason, and its mark didn't name it; the decision proof was accepted. Drafts 10, 11 and 12 had each been patched one place further out | A judgment's closure, defined once: a differing decision names the closure of everything it reads, at every depth, and the line's marks are closures (judging A302, A303, verdicts A304, A305, P152) |
| The bare certificate's terms | Section 3, verdicts §5 and the proofs model read the bare certificate off the bare rule's terms; the verdicts model's dump, and so the vectors and the kernel, read it off the rule with rulings, each term judged bare. Where a waiver landed `certified(1, met)` over bare `met`, the text gives an empty known certificate and the vectors null; the other way round, the text gives the verdict and the vectors no term. A checker built on the vectors would refuse an honest proof | The bare rule's terms, everywhere (A306, P153) |
| Own rulings of evidence that can't reach the proposal | A set-aside of a fail on another proposal, whose block p doesn't read, was named in p's mark as an own ruling of its state, against judging §4's "a ruling below that the judgment doesn't read marks nothing above it" | A set-aside is an own ruling only of evidence on the proposal or that could reach its state (judging A307, P154) |

The second implementation's questions Q106 to Q112 found the text read as the model reads it; Q107, Q108, Q109 and
Q112 are settled in judging §4, verdicts §4 and §5 and section 3. The port's surviving mutants M10, M13 and M25 have
worlds in the vectors (verdicts A308 to A310), and M08, M11 and M15 are argued equivalent (judging §10).

**Draft 11.** Attacker, with the oracle and checks of its own, and the second implementation. The kernel gave the
models' answers on all but one of the attacker's 4,188 random worlds it ran; the oracle found a ruling left unnamed in 2
of its 2,400 worlds, and the attacker's own comparison of certificates, acts and judgments with their maker apart found
a false known certificate in 2 of its worlds; the comparison found no fault in the models, in 381,724 items:

| Rule | What happened | Now |
| --- | --- | --- |
| Section 12's "no ruling that changes a result alone is left out", once more | A pass on p set aside, a pass on another proposal carrying to p and a fail on a third silencing it, set aside too: T met with both set-asides and with neither, unmet with the second alone inert. p's own waiver made its decision differ, and it named the waiver alone | A differing decision names every own ruling of every one of its states, either way (judging A290, P145) |
| The bare certificate | A voice with a verdict that counts bare and another of unknown currency: the models nulled a certificate only where a voice had no verdict that counts, so it was the first verdict alone, known, where the worlds without the rulings give both or one; the checker accepted the decision proof | Null wherever any verdict of the term has unknown currency (A291, P146) |
| A landing on a commons the bare charter lacks | The model judged it bare on genesis's empty manifest: open bare, its block unmarked, and the checker accepted that status proof, which the kernel didn't give | No version there bare: closed bare, the block marked by the waiver (A292, P147) |
| In the comparison, 1,041 differing | 4 were a charter proposal whose version can't be made with rulings, on an unknown line: the model listed no obligation bare, the second implementation the review as unknown bare. The text said only that every bare value there is unknown | Section 3 says which obligations a bare half lists there: those its half with rulings lists, each 5 (P149) |

The rest were the second implementation's own, as in draft 10's, and its harness's. Its questions Q97 to Q105 found
the text read as the model reads it, and those whose sentence allowed two readings are settled in judging §4 and
verdicts §4. The attacker's own checks are now the oracle's (P150), and it checks the 16 worlds it couldn't before. A
port's hand-applied mutants left eight alive; seven now have worlds (verdicts A294 to A299), and the eighth is argued
equivalent (judging §10). The models now refuse an event that lists more than 64 events it has seen, as the kernel
does (P151).

**Draft 10.** Attacker, with the oracle, and the second implementation. The kernel gave the models' answers on every
world the attacker built and on 9,321 more from the dumps, and the oracle found nothing in 4,800 of its worlds; the
comparison found no fault in the models, in 359,884 items. The attacker found one known bare value the text can't
support, and rulings left out of marks where two cancel; both were the models' and the kernel's alike, and the oracle
caught both:

| Rule | What happened | Now |
| --- | --- | --- |
| Verdicts' "it isn't true but for its result", a known test | A waiver landed `rule/main` = `met` over `certified(1, met)`, and a judge signed `open` with genesis's rule. With rulings it is false by its rule, so it was known not to count bare: open, closed bare, though in the world without the waiver its rule is genesis's and it is true there, and the decision open. The same for a version a waiver landed, and on the charter for a verdict naming genesis, the bare line's last change; landed, a block known unmatched bare that is matched; and the checker accepted the decision and status proofs that said so. The text tested "true but for its result" with rulings and also said the rule and version must be the bare charter's. In the attacker's 1,500 worlds with judges who sign the bare rule or version, 5 | A mismatch is a known test only where it holds on the bare line too; otherwise the currency is unknown bare, marked by the waiver, and the oracle turns such a verdict over (verdicts A279, A280, P141; A287 here) |
| Section 12's "no ruling that changes a result alone is left out" | Two set-asides cancelled in a verdict's own reach, its judged decision the same both ways there, beside a decision that differed through the line: neither was named, though either alone changed what the judge would sign, and so the result. The same for a set-aside of a veto and one of a review pass on a charter proposal in force bare, beside a main decision that differed by its own waiver. The rule "those that cancel included" reached only the blocks below | Once a decision differs it names every mark in the own reach of every verdict on it true but for its result, its states' included, and every own ruling of every charter block in force bare (verdicts A281, judging A282, P142) |
| In the comparison, 1,089 differing | 28 were judging §4's "a decision is unknown bare where whether the proposal was carried out is", read alone, where no version can be made: unknown in the second implementation, closed in the model and in every inert world | The sentence says "unless it is closed some other way", by section 7's tests combined by Kleene's rules (P143) |

The rest were the second implementation's own: A234's binding, A38's approximations, A16's standing, an empty bare
certificate shown as null, A245, A207's pin, P139's codes, and the harnesses' lowest ids. As a third opinion, the
oracle again found the official model never known where its worlds are unknown, nor known and different. Its
questions, Q91 to Q96, are settled in judging §4 and verdicts §4: each of an obligation's own rulings is put back at
its level with rulings (Q91), a waiver of one that binds bare only waives it put back (Q92), "as if it binds" changes
that binding alone (Q93), a differing state takes the line's marks (Q94, A273), true but for its result is a test with
rulings (Q95), and a false verdict that signed `closed` onto a judged decision unknown bare is of unknown currency (Q96).
A port's hand-applied mutants showed seven rules no vector reached; the vectors now hold a world for each (judging
A283 to A285, verdicts A279, A280, A286, P144).

**Draft 9.** Attacker, with the oracle, and the second implementation. The kernel gave the models' answers on every
world the attacker built, 4,350 of its own and 6,255 from the dumps, and the oracle found nothing in 4,800 of its
worlds. The attacker found the first known bare value the text can't support, and two marks left out; the comparison
found no fault in the models:

| Rule | What happened | Now |
| --- | --- | --- |
| Verdicts' "current, bare: the same, true included" | A judge who signed `open` after a set-aside closed the decision in its own reach was false with rulings, so never counted bare, though bare that decision was open: closed both ways, unmarked, though the set-aside alone decided it. The oracle kept every verdict false with rulings false in every world, which the text never said | Its currency is unknown bare where a ruling in its own reach changed its judged decision (verdicts A275, P137); the oracle builds such a verdict both ways |
| Judging's put-back (P132) | Skipped where whether the obligation binds is unknown, and blind to a set-aside by a seat only a waiver set, which bare can rule nothing: two set-asides that alone decided a result went unnamed (judging A272, A273) | Each own ruling is put back as it applies with rulings, both states read as if it binds (P136) |
| Stale evidence, its charter in doubt | Kept unknown bare for good, by a fail judged by everything that with rulings carries nowhere (judging A274) | Kept, and said: the owner's decision (P138) |
| In the comparison of 345,420 items, 1,403 differing | 13 were judging §4's "known not met", which named no code; 61 a verdict's judged decision bare in its own reach (A238's world), unknown here and closed in the second implementation | The code is 5, and section 3's where no evidence is unknown (P139, A276); unknown is right for the other, as the five worlds disagree (judging §10) |

The rest were the second implementation's own: A204's read marks again, A234, A38's approximations, an empty bare
certificate shown as null, a truth at genesis and a genesis pass after a charter waiver, and the harnesses' lowest ids.
As a third opinion, the oracle found the official model never known where its worlds are unknown, nor known and
different. Its questions, Q85 to Q90, are settled in judging §4 and verdicts §4 (judging §10).

**Draft 8.** Attacker, with the oracle, and the second implementation. Again neither found a known bare value that was
false or an unknown that reached a value with rulings, and the kernel gave the models' answers on all 4,160 worlds the
attacker built. Every break was a mark left out, an unknown the text didn't need, or a sentence two checkers read two
ways:

| Rule | What happened | Now |
| --- | --- | --- |
| Judging's and verdicts' marks, and unknown bare | Two marks left out. A pass carried here and a fail that silenced it, from a seat only a waiver set, were both set aside: with the line as it is the two together changed nothing, so neither was named, though making one inert alone opened the decision (judging A267). A set-aside that closed a verdict's own reach, so that its judge truthfully signed `closed`, was named nowhere, though bare the verdict counted and the decision opened, and its landing was unmatched, matched bare, with no marks (verdicts A268); the oracle couldn't see it, as it compared no world with verdicts. One unknown forced: a fail judged by everything on a junk proposal, its proposed version in doubt "matching anything", bore on every later honest review, though its own change kept it from bearing (judging A269), and the oracle shared the reading. And formats §8 read "one bare" with no reach (A270) | Judging §4 (draft 13), verdicts §4 (draft 18) and formats §8 (draft 10) say each, and the oracle compares worlds with verdicts, each verdict true with rulings signing what its world computes in its own reach (P132 to P135); A271 is the proof of A268's landing |
| Two readings, in the comparison of 1,722 worlds, where 217,825 of 218,867 items agreed | 38 were whether the set-asides of evidence carried from another proposal mark a state; 13 whether a known fail beside a pass is refuted or disputed | Every set-aside of evidence toward the obligation is its own, carried or not; with the bare line compared too, the model names them, and 35 of the 38 now agree. Disputed: no evidence there is unknown, and a state unknown bare is 5 whatever else is current (judging §4) |

The rest were the second implementation's own, A204's read marks the most, then A234, an empty bare certificate shown as
null and a truth's judged decision on the bare chain, and the harnesses' lowest ids and claimed times. As a third
opinion, the oracle found neither model known where its worlds disagree, nor known and different, but for 8 of the
harnesses' lowest-id artifacts; both were unknown where all five agree on 714 values, which is unknown being coarse. Its
questions:

| Question | Settled |
| --- | --- |
| Q79: P129's "all of them left out at once", in which judgment | With rulings, every other ruling as it is, as the model reads it; and now bare as well, on the bare line with all of them put back (judging §4, P132) |
| Q80: silencing, "a pass current on the version judged only by carrying" | No change: the text is exact, and the second implementation approximates it |
| Q81: evidence that both bears and could silence | Either is enough alone, so the order doesn't matter |
| Q82: bare first reports fixed at a pin | Those valid on the bare line in the reach of the same charter block, since pins stand (verdicts §6) |
| Q83: a fail from a voice ended only through a ruling | Bare that voice is live, so beside a current pass it is disputed (judging §4); the second implementation's harness read the ending from the charter with rulings |
| Q84: "live where the proposal was made", for an unknown verdict's known tests | On the bare line, where the proposal was made and in R (verdicts §4) |

**Draft 7.** Attacker, with the oracle, and the second implementation. Neither found a known bare value that was false:
on four fresh seeds of 400 worlds the oracle found no mismatch, and no unknown reached a value with rulings. Every
break was exactness, unknown or a mark where the text gave another exact answer, or a sentence two checkers read two ways:

| Rule | What happened | Now |
| --- | --- | --- |
| Judging's and verdicts' rules for unknown bare | Four of judging's: a fail that could only silence a carried pass nulled a decision a pass made on its version met anyway; evidence that could count only as a pass was let silence one; a block named by an event invalid bare, or pinned with no report valid bare, left evidence unknown though the record says what it read, while a verdict naming the pinned block was known; and "one of those" let a reader take a charter proposal's proposed version as made, a known value the five worlds disagree on. Two of verdicts': the judgment against which marks are found read a verdict's judged decision on the bare line, naming a set-aside that changed no decision; and its list of known tests left out liveness where the proposal was made | Judging §4 and verdicts §4 now say each (judging A259 to A263, verdicts A264, A265, P127, P128, P130) |
| Two readings, in the comparison of 1,704 worlds, where 208,444 of 215,448 items agreed | 5,374 were the marks of an obligation's own rulings, each alone or together, spreading to every mark that reads a state's; 45 a truth's judged decision bare where its verdict's `at` is off the bare chain, unknown or judged | Together (judging §4, P129); unknown, as verdicts §4 reads it (section 3, A266, P131) |

The rest of the differences were the second implementation's own: 454 states unknown where the unknown evidence doesn't
bear, 302 an obligation binding through a block of unknown bare status shown as not binding (A234), 268 an empty bare
certificate shown as null, 219 unknown evidence given a level bare, 79 first reports bare missing, 13 Q74's fail; and 125
the harnesses' lowest ids, claimed times and mutations of a null. As a third opinion, the oracle, in both directions over
14,137 bare values a side, found the model never known where its worlds disagree, nor known and different; the second
implementation known and different on 89, and unknown where they agree on 38; both unknown where they agree on 1,428,
which is unknown being coarse. Its questions:

| Question | Settled |
| --- | --- |
| Q74: whether a fail "from a voice that could count" may be from a voice that has ended | Yes, as section 3 lets it: closing, its voice ended or not, counting as section 3 tests it (judging §4) |
| Q75: contradiction, "only by carrying, either way round" | A pass current only by carrying, silenced by unknown evidence counted as a fail, its carrying either to the pass's version or the pass to its own; the state is unknown only where silencing every such pass at once changes it (judging A259, A260) |
| Q76: a slice evidence carries but isn't judged by, read bare | Never read, bare as with rulings |
| Q77: genesis, for a commons removed or added on an unknown line | No commons is removed; an unknown line in the evidence's own reach leaves genesis no block bare |
| Q78: a state that differs only through the bare line | The line's marks alone mark it |

**Draft 6.** Attacker, with the oracle, and the second implementation:

| Rule | What happened | Now |
| --- | --- | --- |
| Judging's and verdicts' rules for unknown bare | Three breaks, none of this text's rules. An unpinned fail naming a charter head a waiver landed, which read nothing of the charter, was made on nothing bare, so a proof said open bare where the record says closed (with a contradicted pass, the reverse). A verdict onto a block the bare chain doesn't hold was always known not to count, by a judged decision that bare has no version there. And anyone who may give evidence could null a main decision's bare result where the record can say, with evidence that could bear on nothing there | Evidence known bare is read on the bare line; unknown evidence makes a state unknown only where it bears, and a fail current bare keeps it not met; the verdict is unknown and its judged decision there isn't read (judging A247, A248, verdicts A254, P121 to P123) |
| Unknown as an upper bound ("unknown over-approximates") | The comparison, in 1,680 worlds: of 210,874 items 208,585 agreed, and 1,820 of the 2,289 differences were a value one side knew and the other nulled, each within the text, and each a refusal, since answers are compared byte for byte | Unknown is exact: judging §4 and verdicts §4 define every bare value, coarse where a finer rule would leave a choice, and the null values above are listed (P120) |

The rest of the 2,289 were the second implementation's own: 373 its reading of a decision's marks (judging A204, as in
round 5), 22 a charter proposal landed only through a ruling read as carried out bare (A30), 11 a walk of three values
that gave open bare, unmarked, with nothing unknown; and 63 the harnesses' lowest ids, claimed times and mutations that
hit a null. As a third opinion, the oracle found the model never known where its worlds disagree, and unknown on 570
values they agree on; the second implementation unknown on 547 they agree on, and known on 69 they don't, 11 of them
wrongly. Its questions:

| Question | Settled |
| --- | --- |
| Q67: which unknown evidence "would count" | Every test of judging §3's table but currency, as a pass or as a fail, since it could have said either; `unable` never. It changes a state only where it bears on the version judged (judging §4, A248) |
| Q68: the test for a charter proposal's evidence | On the charter block its `at` names, its base, by the slices' ranges; and its change must apply to that block bare, or it names no version there and is unknown (judging A249) |
| Q69: the line's marks for a block unknown in force bare | Its own decision's mark: the rulings that make it unknown, its own reach's line marks among them, and a ruling of its own where one changes a state there. Nothing else |
| Q70: a decision's bare side on an unknown line, with no fixed landing | Null; never judged where it stands there (A258) |
| Q71: "whether the proposal was carried out", by a block of unknown bare status | Judging §7's test is read first: only a block it hadn't seen reported, or whose first report names it, can have carried it out (judging A250) |
| Q72: "in force bare with the same charter" | Known in force bare, and every entry the same with rulings and bare (verdicts A255) |
| Q73: the unknown verdicts a `certified` term counts | Those that none of verdicts §4's listed known tests excludes; nothing else is read of them |
| An obligation from a block below whose bare status is unknown | Binds unknown: bare state 5 (judging §4) |
| A bare certificate with no `certified` term | Empty where the bare line is known, null where it isn't; a verdict's judged decision's, always empty (section 3) |

**Draft 5.** Attacker, with the oracle:

| Rule | What happened | Now |
| --- | --- | --- |
| Bare, what each event names read on the bare line (judging §4, draft 9) | After a waiver landed `y`, an honest fail that read `y` was moved onto a charter that never had it, where it refuted every later change bare, for good: a proposal under a rule a later change set showed closed bare, which was false. A pass moved so met a change nobody had reviewed, and when a waiver of its own landed that change, every decision under its rule was open both ways, the waiver named nowhere. The oracle moved them the same way | Judging's rule, not this text's. Bare reads every event as made; what read what a charter ruling changed is unknown, and the answer says so with null and names the ruling (judging A229 to A233, P116). The oracle builds five worlds where it can't hold such evidence, and a value is known only where all agree (P119) |

The second implementation of draft 5 was compared with the model: every difference was its own, and the text was clear.

Our own, while making answers carry unknown for draft 6:

| Rule | Found | What happened | Now |
| --- | --- | --- | --- |
| A final status, bare, read where the reach stands | The seed 1 run | A status fixed at its pin before the bare line became unknown read unknown from a later reach, so a final answer differed on the whole line, against promise 4 | It keeps the bare value fixed at its pin, and so does a landing on such a block (A243) |

**Draft 4.** Attacker, with the oracle:

| Rule | What happened | Now |
| --- | --- | --- |
| Bare, each later event's version as it was made with rulings (judging §4) | A waiver landed a note. Every later honest charter change, its review read by default on the whole charter as it stood, never carried that review to the bare charter, which lacks the note; under a certified `rule/charter` its verdicts also named the last change with rulings. Nothing after was in force bare, for good, and every decision under a rule a later honest change set showed closed bare, marked by the note's waiver, which was false. The oracle agreed, since it shared the assumption | Bare is the same events, what each names read on the bare line: evidence's version, and a charter verdict's `at` (judging §4, verdicts §4, A215 to A217) |
| Held is all or nothing, read with rulings only | A block unmatched with rulings through a closing set-aside was passed by the walk; bare it was matched, its first report made under version 2. A checker lacking 2 read it as held bare, passed it, and found the bare landing higher up: it refused the honest proof and accepted a forged one. A first report that is one only bare, under version 2, crashed the model's checker | A status or decision needs every version both ways, and both walks are read (A218) |
| An act's answer, with rulings only | A seat removed only through a waiver: not permitted, though bare it could act. A seat set only through one: permitted, its judgment open both ways, though bare it has no grant | An act's answer is bare too: `[permitted, judgment, permitted bare]` (A219) |
| Rulings that cancel | A set-aside and a waiver on one landing left its block unmatched both ways; either alone would have closed a later proposal, which showed open, open bare and unmarked, its block's marks empty | Stated: a result the same with rulings and bare is unmarked (judging §4, A220) |

Its ambiguity is settled: a commons that only a waiver-landed block added has no chain bare (judging §4, A227).

The second implementation of draft 4 was compared with the model in 1,611 worlds: 194,564 of 196,142 items agreed, and
every difference had a cause. 901 were the text's: 700 the side judged where it stands, whose half with rulings it let
see the other side's landing, now judged there both ways (A221); 168 "its maker's grant full", which it read as the
block's level, now named as admission's test (judging §4, A222); 26 the line's marks on another commons' decision,
which judging §4 adds and section 3 seemed to leave to the charter, now added on every commons (A223); and 7 "a standing
obligation that would bind it", now by its region (A224). 562 were its own: 319 reading marks only from blocks below
whose statuses differ (judging A204), 227 a bare charter that kept a ruled block's endings, 9 holding a charter block
that was wrong in two ways (Q32), 7 following another commons' `ended/` content (A196). 2 were the model's: a delta
checker resolved a seat in a proposal's `ended/` content from a block it held but the proposal didn't reach, and called
the proposal no event, though its full proof was accepted; seats now resolve from the event's own reach (A225). 113 were
the harnesses' lowest ids and claimed times. The oracle, as a third opinion, disagreed with both models on 6 statuses: a
verdict that signed `closed`, open bare in its own reach, counts bare, which no world with rulings inert says; the oracle
now compares only worlds without verdicts (A226; later, from draft 9, it compares them too, each verdict signing what
its world computes in its own reach, P135). Its fourteen questions:

| Question | Settled |
| --- | --- |
| Q46: "its maker's grant full" | Admission's test of the maker, on the bare line: its grant covers `order`, its seat exists bare, no cut there drops it, no share on its path has an `at-block` ending. Its level isn't read, and its capabilities are its grant's, the same bare (A222) |
| Q47: the maker apart in the bare charter decision | Apart, as at admission |
| Q48: "its change applying", and roots | Each `from` the bare charter's, absent being null. No root is read bare, so a later block's root describes the charter with rulings and it can still be in force bare |
| Q49: a re-judgment one way only | The second judgment is the re-judgment with rulings, whole; one made only bare shows only in the bare status |
| Q50: how much of validity is read again bare | All of blocks §5, on the bare line |
| Q51: "seats ended there" | On the bare line once the block's own change is made, as it chose |
| Q52: adoption bare | On the bare graph |
| Q53: "the marks of its own judgment" | Its decision's mark, which names its states' marks wherever that decision differs |
| Q54: which states take the line's marks | Every state or decision that differs, where the line differs bare, whether or not the line made the difference |
| Q55: a decision's marks where its sides differ | Those of the blocks making its change whose statuses differ, and the line's, on every commons; on the charter, the line's. Sides differ when their landings do, which is when their encodings do |
| Q56: the judgment a bare-only landing keeps | Its whole judgment, both halves |
| Q57: versions for a level, a standing or `in` | None: the line judges each charter block under the version before it, which the checker implements |
| Q58: a seat whose block is carried but not in the event's own reach | Not an event, as it chose; `missing` where the block isn't carried at all |
| Q59: bare first pins and finality | No bare reading: pins stand |

Our own, while fixing them for draft 5:

| Rule | Found | What happened | Now |
| --- | --- | --- | --- |
| A decision's bare walk for versions | A mutant that walked only the chain with rulings survived every scenario | Where the walk with rulings stops below a block the bare walk needs, and a dropped first report sinks that block in a higher landing's own reach, a checker lacking the version found that higher landing bare and refused the honest proof | A scenario (A218) |
| A judgment's bare half needing its own version | A mutant that never asked for it survived | Nothing could tell: a version in force bare is one the line was under with rulings, so wherever the bare half's is lacking, the other half's is too | Deleted as equivalent, argued in `mutants.py` (section 6) |

**Draft 3.** Attacker, with an oracle that rebuilds each world with every waiver and set-aside inert and compares:

| Rule | What happened | Now |
| --- | --- | --- |
| A landed decision carries "the judgment it landed with" | A landing matched at its pin only through a set-aside the left-out change held: its status proof said matched, unmatched bare, marked; its decision proof from the same pin said landed, final, open both ways, the set-aside named nowhere. Bare, the proposal was never carried out | A decision has two sides, the bare one found by bare statuses, and names the marks that make them differ (A208) |
| "Bare stops at the charter" against guarantee 7, which section 13 says stands | A charter change lowering `rule/main` landed only through a waiver; a proposal under the new rule was open, open bare, unmarked. The owner's decision: keep guarantee 7 as written, and compute bare through the charter | Judging §4's bare charter line, read by every bare judgment, and named in every answer (A198, A210, P103) |
| An obligation binding one way only, waived for this proposal | Its mark, and the decision's, named only the waiver that landed the block below, not the one that waived it here | Judging's own rulings rule applies too (A199) |
| A landing only bare | A set-aside left a block unmatched, matched bare; the decision said where it stands both ways, and listed bare an obligation from a block above the bare landing | The bare side lands there and keeps that landing's judgment (A200, A209) |
| A seat in the model is (seat, block, name) | On the wire a seat is one digest. An event under a seat whose block nothing in the proof holds can't be told from one under a missing share, and the kernel says missing; the model said not an event | Seats are digests in the model too, resolved from genesis and the charter blocks the checker has; else missing (A212) |
| Step 3's "every id a digest" | Read literally, it caught a block's outside id, which formats reads as bytes, a git hash say | An outside id isn't an id (A213) |
| Formats §4's two `ending` grammars | One said `[1, time] / [2, max-events]`, the other and the kernel `[1, max-events]` | The stale one is gone (formats draft 5) |

The second implementation of draft 3 was compared with the model in 964 worlds: 119,157 of 119,228 items agreed, and
every difference had a cause. 16 were the model's: a charter block right but for a version the checker lacks, whose
charter names an event, was refused instead of held, because the model overwrote the block's root in place on first
admission and compared it again when it tried the block with its decision deemed open. It now reads the root from the
bytes (A214). 3 were the second implementation holding a block that was wrong in another way too, its known limit; 51
were "the lowest id" under each harness's ids, and 1 its placing events by claimed time. No new ambiguity turned up.

Our own, while fixing them for draft 4:

| Rule | Found | What happened | Now |
| --- | --- | --- | --- |
| A decision's marks, from blocks below whose statuses differ | The oracle, on the attack's own worlds | Two set-asides on one landing canceled in its status; removing one alone bound a standing obligation on a later proposal and closed it, and that set-aside was named nowhere | A marked decision names every mark in the blocks below it reads (judging A204) |
| Marks found against the bare line alone | The oracle, on worlds for rulings on the charter | A set-aside sank a block whose reporter existed only through a charter waiver; bare that report wasn't valid, so the block differed from nothing and the set-aside went unnamed | Marks are found against bare with the line as it is, and the line's marks join where it differs (judging §4) |

**Draft 2.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| A bare result leaves out only its own rulings: "the blocks below keep the statuses rulings gave them" | A waiver of p1's own standing obligation landed p1, and that obligation then bound p2, a later proposal in its region, and closed it. p2's decision said closed, closed bare, unmarked; its block unmatched both ways, no marks. Without the waiver p2 was open and its block matched. The waiver was in the proof and named nowhere, against promise 3 and guarantee 7 | Judging's rule, not this text's: the kernel's own judgments did the same. Judging §4 and verdicts §6 now read the blocks below by their bare statuses, all the way down. The proof says closed, open bare, marked by the waiver, the obligation on p2 only with rulings, and its block unmatched, matched bare, marked (A180 to A186) |
| "Whatever names a seat holds that block in its reach" | A charter proposal's `ended/` content named a seat whose block its reach didn't hold, as formats §3 allows. The model re-encoded the seat through that block and refused the honest proof, not an event | Only a charter block's `ended/` entry holds the seat's block; anywhere else a seat is a value (A187) |
| Step 3 reads bodies, in the model | The model didn't check that a change's names rise (formats §5). Two reports of one block, whose id leaves the change out, carried it in two orders; the model kept whichever it admitted first, and one honest proof was accepted in some orders and refused in others | Step 3 checks it. The model's own events are written with names rising, as an encoder must (A188) |
| Held "only for want of a version" | The model held a charter block under a version it lacked whatever else was wrong with it, a root that isn't the charter's included. The text and the kernel refuse it. The second implementation did the same as the model (Q32) | Step 8 lists what is checked first, none of it needing a version. The model admits the block again with its decision deemed open (A189) |
| "Implementations agree on what a refusal names" | Two forged events, the lower citing only a held charter block: a full checker named it, one lacking the version held it unchecked and named the higher | Stated: which event `not-an-event` names depends on the versions too (A190) |

The ambiguities it listed are settled: the ledger id is no reference (A192); two proofs show a fork only where neither's
charter in force is on the other's line; blocks §5's "a block at a greater height" against this text's "at its height or
above", which the models and kernel read, is an edit made to blocks (section 13); step 3 reads what the bytes alone
show, and the rest of formats §6 is admission's; standing's capabilities come as the grant lists them (A193); on another
commons, content under an `ended/` name is a digest that names nothing (A196).

The second implementation of draft 2 was compared with the model in 501 worlds: 59,872 of 68,465 items agreed. Every
difference had a cause. 6,785 were capabilities in another order, since the model's grants are sets: now listed as the
grant lists them (A193). 1,767 were an anchor or question id that isn't a digest, which the model refused as no anchor
or no subject, or answered, and the second implementation called malformed: now malformed (A191). 38 were "the lowest id"
under each harness's own ids, 2 a misread of A174, and 1 the second harness placing events by claimed time. The two
agreed with each other, and against the text, on Q32. Its nine new questions:

| Question | Settled |
| --- | --- |
| Q31: which non-events step 8 names | Only those that fail though every event they refer to is one. A citer of a non-event isn't one, and isn't named |
| Q32: what a checker lacking a version checks first | Everything that makes a charter block an event but its decision, listed in step 8 (A189) |
| Q33: a block's status beside a report naming another commons' proposal | Unmatched, as it chose |
| Q34: who is apart in a truth judgment | Nobody. It has no `certified` terms, so this changes nothing (A197) |
| Q35: a harness that admits in one order | No change: step 8's outcome is fixed by each event's own reach, and the model tries several orders |
| Q36, Q39: ids that aren't digests | `malformed` at step 1, a status's block id included, not `no-subject` (A191) |
| Q37: a carried copy in a proof with no base | Refused for a bad signature, as in a delta. Keeping events never replaces a held copy, also after acceptance; it chose to replace it (A194) |
| Q38: an act on the charter, at a checker lacking the version in force | Held, as it chose (A195) |

Our own, while fixing them for draft 3:

| Rule | Found | What happened | Now |
| --- | --- | --- | --- |
| A change's names rise, in the model's own worlds | Checking it at step 3 | The judging and verdicts sims, and A179, wrote changes in any order. Read strictly, honest events weren't events | The proofs model writes the events its worlds make with names rising |
| A landed proposal judged where it stands, bare | The seed 1 run of 300 worlds | The proofs model's judgment didn't pass on "where it stands" to the verdicts model, and failed on one world | Passed on |

**Draft 1.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| Held is all or nothing, read as "the landing's version" | The version moved to 2. A lower block naming the proposal kept only a first report made under 2; a higher one, made under 1, named it too. A checker with 1 alone passed over the lower block as not matched, refused the honest proof as differing, and accepted one saying the higher block landed it | A decision needs the status of each block it reads, and a held one holds the proof (A169) |
| A first report's "own judgment" | A report naming another commons' proposal is an event. The model failed on it and refused honest proofs as malformed, and through a re-judgment at its pin, every decision proof reading its block. Any co-orderer could cause it | It names the proposal, is unmatched, and has no judgment, here or at the pin, and needs no version (A170) |
| Promise 4 covered statuses | A decision from the report said landed and open; from the pin, its block was unmatched and final, and the proposal never carried out | A landed decision says whether it is final, and is when its landing is (A171) |
| Admission "each after what it refers to" | With a held charter block and an unrelated non-event, a checker said held or not an event by which it admitted first, and which non-event it named too. The model admitted by claimed time, which the kernel never reads, so it couldn't show it | Not an event comes first, the lowest id failing in its own reach is named, and what cites a held block is held. The model admits in any order, and the sim tries several (A172) |
| No step said where bodies are read | A signed ruling with no target was malformed in the model, from a failure at step 6, and not an event in the kernel | Step 3 reads every body: not an event, before any reference is followed (A173) |
| Every reference resolves, and the model's vouch | Seats are named by `under`, vouches and `honor` maps, and are never events, so step 6 read literally found almost every proof missing one. The model made a vouch's seat a reference, so a vouch citing nothing was an event that the kernel refuses | A seat is no reference; a vouch must reach its seat's block by its other references (A174) |
| One proof per question | ECDSA's two forms of `s` gave two accepted proofs, and so did the same anchors with and without a base | One encoding from given anchors, base and question, up to the signature each event carries (A175) |

The ambiguities it listed are settled: the order of refusals within steps 1, 3, 6 and 7; slices, which are inline; the
versions a checker needs; and standing for a grant with events outside the reach (sections 3, 6 and 8).

The second implementation of draft 1 asked forty questions. These changed a rule:

| Rule | What happened | Now |
| --- | --- | --- |
| "Every refusal is final" (Q1) | `missing`, `no-base`, `too-large` and `off-line` depend on the checker. A proof with no base whose anchor the checker held was `missing` there and `no-anchor` at one holding nothing | The refusals that depend on the checker are named, and a proof with no base is read alone (A176) |
| A verdict's truth a bare bool (Q12) | A verdict true only through a waiver showed no mark, against guarantee 7 | Truth carries the judged decision it states, with its mark and bare result (A177) |
| Standing, as a list and as "the act's actor" (Q5, Q6) | The two disagreed on the seat's block, `at-block` endings and limits; "live" was implied by the cuts | One list: an `at-block` share stands until its ending fires; the seat's liveness follows from no cut (36,044 grants in reaches agreed) |
| What steps 1 and 3 read, and `too-large` (Q19, Q20) | Whether a question or body out of form was malformed, not an event, or no subject depended on the step a checker read it at | Step 1 reads the question's form and counts events before anything is hashed; step 3 reads bodies (A178) |
| "On its base" for a charter proposal (Q7) | A charter proposal's base is ignored | Where it stands, on the charter in force |

Q2 and Q3 are the attacker's one encoding and order of admission, settled above. These were settled as the second
implementation chose, or found moot: the landing is a first report, and a held block
before it holds (Q7, with A169); a report naming a non-proposal names none, and one naming another commons' proposal
names it (Q8, with A170); with no first reports the bare status is `unmatched`, "exactly" is the same change, and the
bare result is per judgment, with blocks below as rulings left them (Q9; later: as they would be bare, draft 2's first
break); a re-judgment that wasn't made is null (Q10);
§4 now states verdicts §6's condition (Q11); the certificate is the union over every term, inside an inapplicable
`changes` too, with the maker apart as section 3 lists (Q13); an act on the charter is `[false, null]` (Q14); an act
always needs the version in force, so Q15's reading, accepting `[false, null]` without it, is not the rule; a status of the
charter, or of a block on another commons, is `no-subject` (Q16); a seat is in the reach when its block is (Q17); a reach
at genesis is on every line (Q18); a result out of form is `differs` (Q19); `extra` comes before `missing` (Q21); the base
may lie outside the reach and has no cap (Q22); genesis's adoption needs no version (Q23); held names the lowest version
(Q24); a bad signature on a carried copy refuses the proof (Q25); a verdict whose proposal is missing is `missing` (Q26);
"final" covers the whole status answer (Q27); the event's type number is 1 (Q28; drafts 2 to 14 wrote 0, against
formats and the kernel); a refused or held proof leaves nothing kept
(Q29); and Q30's wording. The model choices, Q-M1 to Q-M10, concern its harness: claimed times are never read now (Q-M2),
and the rest are outside the text.

Our own, while fixing them for draft 2:

| Rule | Found | What happened | Now |
| --- | --- | --- | --- |
| A charter's root over the model's contents | Admitting in another order | Model contents hold event indices (an `ended/` entry's honor map), so a charter block rebuilt in another order had another root, and an evidence slice reading one too. Draft 1's model hid this by admitting each event at its claimed time | On the wire a root is over the entries with events by id, as a trie of real digests is (A179) |
| `seen` with an event twice, in the model | Reading bodies strictly | Honest model events cited the proposal twice | The model's bytes list `seen` once each, rising |

Our own, before draft 1 was sent:

| Rule | What happened | Now |
| --- | --- | --- |
| An event is its content, in the model | Two model events with the same content were two events there, a branch, but one event as bytes, so an honest proof was refused | Every event carries a claimed time, as the kernel's tests do (formats §3's field 7, never read) |
| The model's lowest id is its lowest index | Arrival order would pick which first report a landed proposal keeps, and a checker admitting in another order would pick another | By id, as formats §8 says (A165). The verdicts model is unchanged: its dump gives every candidate, and the kernel's tests pick by id |
| Rebuilt in id order, in the model | Model contents hold event indices (an `ended/` entry's honor map), so a rebuilt charter's root differed and an honest proof was refused | The checker admitted each event at its first index. Later: roots on the wire name events by id, and admission is in any order |
| A certificate from the terms the rule reaches, on paper | Under `any`, whichever term was read first decided which verdicts the answer named | Every `certified` term's current verdicts |
| The proof's answer, checked by what the checker computed, in the sim | A broken checker that ignored the line and version in an answer passed every random check, since it returned its own answer | The sim checks the answer the proof states. Each mutant that survived a first run now has a scenario |

## 15. Checked

`research/proofs/sim.py` runs named scenarios, each an attack on a proof and the outcome it must have, then random
worlds: the verdicts sim's random worlds, its race worlds for what a pin sees, and its worlds for marks, in turn, each
with one of the judging sim's worlds for rulings below and one of its worlds for rulings on the charter, which land
charter changes through waivers and set-asides, versions among them (judging §11). In each,
it asks every question the world allows: every block's status from its first pin, from a report and from a later event,
proposals' decisions, verdicts' truth, acts, levels, grants, and whether events are in a reach. An honest proof must be
accepted with its answer, also when its events are admitted in another order; a final status or landing must be the
answer on the whole line; a checker lacking one of the line's versions must hold or accept, never refuse; a delta must be
accepted by the checker that holds its base, and refused by one that doesn't; a proof from another line must be refused
by a checker on this one. Then each proof is mutated twice at random, and must be refused, the same way and naming the
same event in another order of admission, or say exactly what the ledger says for its anchors and question. Every figure
is from `python3 research/proofs/sim.py 300 1`, the same with seed 2, and `python3 research/proofs/mutants.py 100`.
Draft 10 changed none of the random worlds' figures: its rules change marks, and bare values only where a verdict false
with rulings only by its result meets a ruling in its own reach, and every count below came out as draft 9's. Draft 11's
figures are from a run on another machine, whose Python grows somewhat different random worlds from the same seeds (the
blocks model's own figures, which no draft here touches, moved as much): its rules change marks, and bare values only
where a verdict is false with rulings by a block, rule or version a waiver changed, which these worlds' judges never
sign, and the figures moved by under one percent, the bare line's not at all. Draft 12's are from the same machine as
draft 11's, and every random worlds' figure came out as draft 11's: its rules change marks, a certificate where a voice
has two verdicts, one of unknown currency, and a landing on a commons the bare charter lacks, which these worlds' events
don't reach, or reach without changing a figure here. Draft 13's, on the same machine, came out as draft 12's but for
four counts of mutated proofs, each moved by one or two, where a mark the closure adds or P154 drops changed what a
mutated question or a smaller reach answers. Draft 14's, on the same machine, came out as draft 13's in every figure: it
changes no rule. Draft 15's, on the same machine, came out as draft 14's in every figure but its scenarios': its one
rule is verdicts', and changes nothing in these worlds, and no mutation here changes an event's ledger field. Draft
16's runs, `sim.py 100 1` and `mutants.py 100` on one machine before and after its change, are not yet in the table
below: all 107 scenarios hold (105 before, A640 and A641 new), nothing fails, and every figure of the 291 worlds comes
out as before but four: statuses judged again at a pin 54 (51), statuses with marks 164 (163), and provisional
landings 50 (51), 20 of them changed on the whole line (21). Mutants: 90 of 90 caught (89 of 89), the new one, a
certificate over the rule in force alone, by A641. Draft 17's, on the same machine: all 108 scenarios hold (107 before, A670 new), nothing
fails, and every figure of the 291 worlds comes out as draft 16's. Mutants: 91 of 91 caught (90 of 90), the new one,
a status without its own judgment as pinned, by A670. Draft 18's: all 108 scenarios hold, A670
changed as P262 says, nothing fails, and every figure of the 291 worlds comes out as draft 17's. Mutants: 90 of 90
caught (91 before): the third judgment's went with it. Draft 19's: all 108 scenarios hold, A670 changed as P265 says,
nothing fails, and every figure of the 291 worlds comes out as draft 18's. Mutants: 91 of 91 caught (90 before): the
third judgment's is back, a status without its own judgment as final, and A670 catches it. Round 3's proof script: a
landing that escaped a final block's obligation is proved unmatched from its pin, and a proof saying so is accepted.
Draft 20's, on Python 3.12.10 with `PYTHONHASHSEED=0`: all 109 scenarios hold (108 before, A740 new), nothing fails, and every figure of the 291 worlds comes out as draft 19's. Mutants: 91 of 91
caught, as before.
Round 4's proof script: the landing a late first report sank is proved unmatched and final from its pin, the block
below matched and final, and a proof claiming the landing matched is refused.

| Test | Result |
| --- | --- |
| Scenarios: A145 to A179, A186 to A197, A208 to A214, A218, A219, A221, A223, A225, A241 to A244, A258, A266, A271, A275, A276, A287, A291, A292, A302, A306, A315 | 105 of 105 |
| Honest proofs, two seeds of 300 worlds, each with a world for rulings below and one for rulings on the charter: 1,784 ledgers | 38,843, every one accepted with its answer: 9,294 statuses, 3,767 decisions, 1,775 truths, 895 acts, 8,940 levels, 7,020 grants, 7,152 reaches. 534 answers hold an obligation that binds one way only. A proof held 71% of the events on its line, taken over every proof |
| The bare line in answers | 5,214 answers name the line's marks. 693 answers are on a line unknown bare, their version bare null, and 229 hold a judgment unknown bare; 98 decisions have a bare side unknown, where draft 8 gave 811, 317 and 119: a proposed version in doubt now holds its change (judging A269). Each names the line's marks, and each judgment unknown bare names a ruling. 250 decisions landed one way and not the other, or by two events. Draft 5 gave 323 versions and 61 levels that differ bare, which now are mostly null |
| Honest proofs admitted again in a random order | 19,390, every one accepted with the same answer |
| Final statuses and landings against the whole line | 2,740 statuses and 667 landings, 0 different, the bare side's final landings too, also where the line is unknown bare later (A243). Of all 9,294 statuses, 325 were judged again at their pin, 859 had marks, and in 876 a ruling changed the status or left its bare status unknown |
| Provisional statuses and landings against the whole line | 6,554 statuses: 3,404 with another answer there, 170 with another status. 264 landings: 127 with another answer |
| A checker lacking a version | 679 proofs: 389 held, 290 accepted with the same answer, 0 refused |
| Deltas | 783, each accepted, and refused without its base. 7,644 events, against 17,809 in their full proofs |
| Proofs from another line | 16, each refused by a checker on this line and accepted by one with none |
| Mutated proofs, by 15 kinds of change | 74,942, each also admitted in another order, with the same outcome and the same event named. 69,777 refused: 20,508 missing, 10,254 not canonical, 10,227 not an event, 7,133 differing, 5,824 extra, 5,266 no base, 5,203 another ledger, 4,136 no subject, 1,226 no anchor. 5,165 accepted, each stating exactly what the ledger says for its anchors and question; 3,659 of those differ from the honest proof, by a moved anchor, another question or a smaller reach |
| Deliberately broken checkers caught | 89 of 89, two by random worlds alone. Draft 15 moved one out, another commons' proposal held, which is the verdicts model's now with the two draft 4 deleted, each caught there by verdicts A314; and added one, caught by its scenario: a ledger field that need only be text (A315). Draft 14 added none: it changes no rule, and the mutant that would widen the verdict gate is verdicts' (A311). Draft 13 added one, caught by its scenario: the bare certificate over the terms of the rule with rulings (A306); the closure's mutants are judging's and verdicts'. Draft 12 added one, caught by its scenario: a bare certificate unknown only where a voice has no verdict that counts (A291). Draft 11 added none: its changes are judging's and verdicts', and so are their mutants. Draft 10 added one, a disputed state answered as refuted, caught by A154 before A276. Draft 8 added one, caught by its scenario: a truth's judged decision read bare onto a block the bare chain doesn't hold (A266). Draft 7 added one, caught by its scenario: a bare certificate on an unknown line given as empty (A258). Draft 6 added seven, each caught by its scenario: an unknown bare result shown closed (A211), an unknown bare state shown as not binding and the version bare on an unknown line read as the line's (A241), an unknown bare status shown unmatched and a bare side whose landing is unknown judged where it stands (A244), and a standing or an act on an unknown line shown false bare (A242); three of those survived a first run, and A241 and A242 gained the checks that catch them. Nine of draft 5's were rewritten for null. Draft 5 added six: a decision that walks only the chain with rulings for its versions, which survived a first run and now has a scenario (A218), a status that needs only the first reports with rulings (A218), an act the same bare (A219), a side where it stands whose half with rulings sees the landing (A221), and a seat resolved from what the checker holds (A225); a sixth, a judgment's bare half needing no version, was deleted as equivalent, argued in `mutants.py`. Draft 4 added eight: an answer that doesn't show the line bare, a decision showing only its landing with rulings or naming no marks where its landings differ, a level shown the same bare, a grant never a reference, the root read from the body admission rewrote, and two that were then deleted. A first run left six alive: a seat read as genesis's (what was "a seat's block must be in the reach", retargeted since seats are digests) and a level shown the same bare now have scenarios (A174, A210); four were deleted as equivalent, argued in `mutants.py`: another commons' proposal judged again at the pin, or marking the block (judged at this commons' height it has no version, so it opens and marks nothing; wrong wherever the other commons has a block below that height, and since draft 15 the verdicts and judging models' mutants, caught by A314), a grant that names nothing read as a value (step 6 refuses it first), and a bare version a checker lacks not held (section 6). Of the earlier drafts', four changed nothing and were deleted, each argued in `mutants.py`, and eight that survived a first run have scenarios. Judging's and verdicts' mutants of the bare line are theirs (judging §11, verdicts §12), and draft 9 added none here: its changes are theirs, and so are their mutants |
| The contract for a port: `research/proofs/dump.py 30 1` writes `vectors/proofs.json` and `proofs-answers.json` | Every proof the scenarios check and every one `sim.py 30 1` hands a checker, 12,142 in 170 worlds, each written as another implementation builds it from its own copy of the world (anchors, question and base by event, the events carried, a few named changes to bytes, the answer as its prover gives it or as a value) and checked again by the model from that alone, with the outcome: none checks otherwise. 446 random mutations of a kind or a body leaf, which only the model's own values can say, are left out |
| Kernel against model: `crates/sim/tests/proofs.rs` on those vectors. Each world built again with real keys, encodings, signatures, tries and ids, each forged event from its recipe, and each proof as bytes, checked by `kernel::proof::Checker` on checkers that see the same proofs in the same order, a shuffling one admitting each reach in a seeded random order; each honest proof also made again by `proof::prove` | 170 worlds, 12,142 proofs, 0 differences: 5,493 accepted with the model's answer byte for byte and 3 more by each choice of the lowest report, 1,809 missing, 978 not canonical, 905 not an event, each naming the model's event, 712 differing, 639 no base, 554 extra, 509 another ledger, 382 no subject, 92 no anchor, 59 held for the model's version, 7 malformed, and one each too large, two lines and off-line. 2,006 honest proofs made again by the prover, byte for byte |
| Kernel against model, larger sets: `dump.py 150` with seeds 2 to 5, through the same test by `WORLDS` and `ANSWERS` | 2,113 worlds, 240,919 proofs, 0 differences: 108,984 accepted, 59 by choice of the lowest report, 523 held, 16,402 refused as not an event, every other refusal too |
| What the model simplifies, below, in `crates/sim/tests/proofs_cases.rs`, and step 1 and `not-a-ledger` in the kernel's own tests | ECDSA's two forms of `s` make two accepted proofs that differ only in a signature (promise 7); a carried copy with another valid signature is accepted and leaves the held copy, and one with a bad signature is refused and leaves it too (A194); an event of a kind the kernel doesn't know is an event in a proof, of level none; a `ledger` field that isn't a digest is not an event at step 3 (A315); a signature of 0, 63 or 65 bytes is read at step 1 and refused at step 8; a genesis whose digest is the checker's ledger id but that is no ledger is `not-a-ledger`; 64 anchors read and 65 are malformed; every malformed form of step 1, question 7 among them; the prover's bytes are their one encoding, the same from anchors in any order; and a delta is accepted carrying only what is new, refused `missing` where an event the checker holds outside its base's reach isn't carried; an event under a share that names it nowhere else carries the share; a block reported only outside the reach is no subject at the prover as at the checker; and the ledger id named anywhere but an `at`, a base or a charter block's `prev`, as a ruling's target or in `seen`, is missing at admission as in a proof (step 6) |
| Mutated kernel, the port: 83 mutants of the `proof` module and of the kernel code it reads, by the 32 groups of `mutants.py`, applied by hand to a copy; each run against the vectors and the case tests, and each survivor against the larger sets | 78 caught by the vectors, `kernel` ones among them (signatures skipped, a charter block held whatever else fails, the lowest id by arrival, a vouch without its seat's block, a change whose names needn't rise), and one more by the larger sets: a re-judgment's version not asked. Two survived the vectors and are caught by cases written for them: a grant never a reference, which needs an event under a share that names it nowhere else, and a status of a block outside the reach, which only a prover can be asked. Two survive: the reach judged over every event the checker holds, for a delta, equivalent, since what an event is and what a reach answers depend on that reach alone; and a seat resolved from what the checker holds for a proof with no base, which needs a checker holding a charter block that set a seat and a proof carrying an event under it that doesn't reach that block, `missing` and not `not-an-event` |
| Cost, `cargo run --release -p sim --bin cost` on one laptop core: a decision proved at the last charter block, whole and as a delta against the one before | 980, 3,896 and 15,803 events: 374 KB, 1.5 MB and 6.2 MB, about 390 bytes an event; proved in 0.8, 3.8 and 15 ms; checked in 0.10, 0.86 and 4.6 seconds, within 10% of admitting the same events again, so checking costs what admission does and the checker's own steps add little. The delta is about 95 KB, what came since the charter block before, and checks in the same time, since the checker builds its ledger again from the whole reach (section 9's following checker is not built). On a shared machine, 19,934 and 39,860 events: 7.9 and 15.8 MB, proved in 20 and 43 ms, checked in 6.0 and 12.5 seconds, admitted in 5.7 and 12.0 replayed: all in proportion to the events |

**What the model simplifies,** so a kernel's own tests must cover it:

| Rule | The model |
| --- | --- |
| Bytes, encodings, signatures | An event is a Python value naming events by id, its id a digest of it, its signature a digest of the id with the signer's key, one per event, so promise 7's exception never arises. A share's key is fixed by its id |
| Reading strictly | Step 3 checks each kind's fields, `seen`, at most 64 of them (P151), a change's names and that every id, the `ledger` field included, is a digest, 16 hex digits standing for one. After admission, an event whose encoding again differs from its bytes isn't one. The events the model's own worlds make are written with a change's names rising, as an encoder must |
| Capabilities | Actions, not formats §4's rectangles, in the order the seat's entry or the share lists them |
| Seats | One digest on the wire, of the charter block's id or the ledger id and the name, resolved from genesis and the charter blocks the checker has |
| The bare line | Judging's model's, computed in a bare mode on the rebuilt events; the answer's bare version and line's marks come from it, and a value unknown there is null |
| Signatures on held copies | One per id, so a carried copy with another valid signature (A194) never arises; the scenario checks that the held copy stays |
| Kinds the kernel doesn't know | The model knows none, and reads them as not an event |
| Roots | Model contents hold event indices; a charter's root and a slice's root on the wire are over the entries with each event given by id |
| Admission in any order | The rebuilt model admits each event after what it refers to, the lowest id first or at random; its indices are its own. The sim admits each honest proof again in a random order, and each mutated one, comparing the outcome and the event named |
| Judging | The verdicts model's, on the rebuilt events, a report naming another commons' proposal judged nowhere by it since verdicts draft 24 (section 13). The proofs model checks what a proof carries and what its checker does, not judging, which the other models check |
| A non-charter verdict's `at` that is an event index | A value that names no block, as the bytes would be |
| Answers | A decision's answer is tagged `landed` or `judged` where the bytes use 1 and 0 |
