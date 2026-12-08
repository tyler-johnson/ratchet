# Verdicts

Status: draft 33. Proposed as normative, and built in `crates/kernel`, drafts 12 to 21 included: a block's bare status,
which judging §4 reads below every bare result; the bare charter line: the version, the rule, the block judged and the
re-judgment at a pin, bare (sections 2, 4 and 6); an act's bare answer (section 6); a verdict judged by what a charter
ruling changed is unknown bare, and so is what rests on it (section 4, judging §4), exactly: a verdict onto a block the
bare chain doesn't hold in its own reach is unknown bare, and its judged decision bare there isn't read (section 4); and
a kernel lacking a version judges no decision whose landing a held block may be (section 2); and it reads, in the
judgment against which marks are found, a verdict's judged decision in its own reach with the line as it
is, and lists liveness where the proposal was made among the known tests of section 4 (P130); and a decision whose
sides differ names the marks of the judged decision, in its own reach, of each verdict whose currency differs, so a
ruling that closed a verdict's own reach shows (section 4, P133); and a verdict false with rulings only by the result it
signed has unknown currency bare where a ruling in its own reach changed its judged decision, and is known not to count
where none did (section 4, P137). Draft 20 is modeled and built: a verdict false with rulings by its block, rule or
version is known not to count bare only where that holds on the bare line too, and otherwise has unknown currency
(section 4, P141); and a decision that differs has the marks of every verdict on it true but for its result, its own
judged decision's states' included, whether or not its currency differs (section 4, P142). Draft 21 is modeled and
built: those marks include every own ruling of that judged decision's states, changing them or not (section 4,
P145); the bare certificate is null wherever any verdict of a `certified` term has unknown currency, whatever its voice
(section 5, P146); and a verdict P141 makes of unknown currency is read no further, so none of the known tests on its
result applies to it (section 4, P148). Draft 22 is modeled and built: a verdict brings the closure of its
judged decision, at every depth, to every judgment whose rule reads it, whether or not that judgment differs (section 4,
judging §4, P152); and the bare certificate is over the bare rule's `certified` terms in the vectors as in the text
(section 5, P153). Draft 23 changes no rule: the vectors pin that the promise of marks is single-ruling, a waiver in
the own reach of a verdict only a rule between the two lines would count named nowhere, the gate of section 4 as it
was (A311, judging §9, P156), and hold worlds for the port's survivors (A312, A313, P157). Draft 24 makes the edits
[proofs](proofs.md) §13 asked of this text: a first report naming a proposal of another commons is unmatched and judged
nowhere, in its own reach or at its pin, adds no marks and is never held (section 6, A314, P158), which is modeled and
built; a proof's answer names the certificate (section 5); and proofs are settled there (section 9). Draft 25 is
modeled, not yet built: the pin's re-judgment no longer waits on a `certified` term. [Blocks](blocks.md) §5 now judges
every first report again at its first pin whatever the rule, and section 6's details hold for every rule (P250); and the
judged decision, the certificate and the gate on a verdict's marks read every rule on the proposal's span, as judging
§7 now does (sections 2, 4 and 5, P251). Round 4 of the strength report found the gate's cost: an orderer behind a
tightening of an uncertified rule landed under the older one, matched and final (H2). Draft 26, from round 1 on draft
25, is modeled: at the pin a report's judgments read the blocks below as pinned, its own made again wherever one reads
otherwise (section 6, P256); unmatched comes first from whatever is known, bare too (P257); a side whose span lacks
the rule entry somewhere reads no rules, for the gate and the certificate (sections 4 and 5, P259); and the race a
plain note change can win is stated (section 10, P260). Draft 27, from round 2, withdraws the first of those (P262):
each judgment of a report reads the blocks below as its own set has them, so a pin only closes (section 6). Draft 28,
from round 3, restores its closing half (P265): at the pin a report is also judged in its own reach with the blocks
below read as final, the synced judgment reads them so too, and every judgment made must be open (section 6). Draft
29, from round 4, changes no rule: it states the test for a block below reading otherwise as blocks §5 does, bounded to
the blocks below the report's own line hasn't pinned (section 6, P271), and names the limit of P270. Draft 30 adds
kernel version 3, a share's obligations ([judging](judging.md) §2), and says what this kernel implements: versions 1, 2
and 3, holding every other (section 2, P281, P323).
Draft 31 is draft 30 after a round of attack, a blind build and a comparison: a block's first pin made under a version
a kernel lacks re-judges what it can, as before, and finds the block unmatched where one of those judgments is closed,
but held, never matched, where they would match it, since no text says what that version's pins judge (section 2, P350); and a
version in force with rulings that a kernel lacks, beside one in force bare that it implements, leaves the bare side
judged and none with rulings (section 2, P355).
Draft 32 is draft 31 after a second round: a proposal carried out there with rulings, which such a kernel holds, keeps
the bare states its bare landing was made with, as one not yet carried out has each bare state, since a side held for a
version a kernel lacks judges nothing and leaves the other side as it is (section 2, P363); and the judgments a first pin
under a version a kernel lacks makes are named: version 2's, the synced judgment of each first report and the judgment
with the blocks below as final, each under its own set's version (section 2, P370).
Draft 33 is draft 32 after a third round, and changes no rule: a first report naming a proposal of its commons whose
change isn't the block's is judged, held under a version a kernel lacks, as section 2's table and proofs §6 have it,
not unjudged as a report naming no proposal is (section 6, P404); and a held block below that doesn't name the
proposal changes nothing a lacking kernel answers (section 2, P405).
Verdicts, certificates, the `certified` term, acts and `uncertified`: how several judges stand between an orderer and a
landing. It answers [blocks](blocks.md) §8, "what a charter block reaches is its maker's choice", and settles the first
item of [judging](judging.md) §8. The model is `research/verdicts/model.py`, on top of the judging model, which it
doesn't change. The bytes are in [formats](formats.md). It is built in `crates/kernel`, which agrees with draft 24's
model on every world section 12 lists.
Drafts 1 to 10 each went to an attacker, who never broke the bound in section 5. From draft 2 on, a second implementer
wrote each draft from the text alone, and its answers were compared with the model's; against draft 11 they agreed in
29,480 worlds. Section 11 lists what broke, and this text settles each place where the second implementer had to guess.

Out of this draft, and designed to fit later: the strength report, indexing, and forks of a ledger. Section 9 says how.
Proofs and checking without the ledger are settled in [proofs](proofs.md).

## 1. Promises

1. A verdict states what the kernel computes in its own reach, or it counts for nothing. No verdict sets a state, and
   its result closes nothing. Like any event, it can keep closing what it cites ([blocks](blocks.md) §4).
2. Where a rule asks for verdicts from t judges, a block on it reaches every counted judge's whole reach. So an event
   that any counted judge had when it signed is judged at the block. To leave an event out, the block must count t
   judges, its maker apart, none of whom had it when they signed: unaware, or colluding.
3. A verdict counts only where the decision is what it signed: the same proposal put onto the same block, still `open`,
   under the rule and kernel version it signed, in force all the while. Whatever changes one of those, judges sign
   again, and nothing else makes them: a verdict signs the outcome, never how it was reached.
4. A count of t judges can't be made by fewer than t voices. Rotating a key never adds a judge, and the voice that makes
   a block is never one of its judges.
5. A judge that has ended, been revoked or branched its chain certifies nothing where that is known. Verdicts only open.

They hold in every reach, with no clock. Section 10 says what's given up, first of all that judges who signed before a
veto existed are unaware of it.

## 2. Verdicts

A verdict is an event:

| Field | Is |
| --- | --- |
| `proposal` | What it judges |
| `at` | The block it puts the change onto. For the charter, the charter's **last change**: the last charter block on the line that changed an entry, or genesis. Otherwise any block of the proposal's commons, not only the head |
| `rule` | The digest of the `rule/<commons>` entry in force: the entry's digest as the charter's manifest holds it, of its content alone. Or none |
| `kernel` | The kernel version in force |
| `result` | `open` or `closed`: the judged decision, with its rulings |

> **Its cut is its own reach.** A verdict judges its proposal in its own reach, itself left out, with the change put
> onto `at`, as [judging](judging.md) §7 judges a landing on top of that block. For the charter, it judges under the
> charter in force there, which may be a checkpoint above `at`.

- **The judged decision** is the proposal's decision with every `certified` term replaced by its rule (section 4),
  nested ones included, in every rule on its span (judging §7). That is what a verdict signs. Verdicts never count
  verdicts, so a verdict's result never waits on another's.
- **`rule` names the entry in force,** one digest, though the decision reads every rule on the span. A verdict counts
  only where the rule it signed was in force at every charter block from its own reach to where it is counted
  (section 4), so wherever it counts, the span holds the same rules as where it was signed. No format changes (P254).
- **True:** `at` is the charter's last change there, or a block on the chain there, and `rule`, `kernel` and `result`
  are those of the judged decision in its own reach. A verdict whose commons has no chain there (not in the charter in
  force) is false, `closed` or not. Where no rule is in force the decision is closed, so a `closed`
  verdict naming no rule is true, and is never current. Otherwise the verdict is **false**: it is kept, counts for
  nothing, and with its reach proves that its signer signed what the kernel doesn't give (A109). Truth is fixed once
  the verdict is an event.
- **A false verdict is still an event.** Whether bytes are an event never depends on judging, so kernels of two versions
  agree on what is an event even where they can't agree on a result. What isn't an event is listed in
  [formats](formats.md) §6.
- A verdict needs `verdict` on every name the proposal changes.

**Why only the outcome.** Anything a verdict signs, it must match where it is counted, so anything that can change it
can stale every verdict. Drafts 1 and 2 signed the rulings that mark it, and draft 3 bare results and states: a
redundant waiver changed the first, and a key that may only give evidence changed the second by passing under a share
and revoking it, over and over, with the outcome never moving (section 11). So a verdict signs what nobody can change
without changing the outcome or the ground it stands on:

| Signed | Changed only by |
| --- | --- |
| `proposal` | Nothing |
| `at` | A block landing on the proposal's commons, or a charter change of an entry: an orderer moving the world |
| `rule`, `kernel` | A charter change |
| `result` | Whatever opens or closes the judged decision. That is the outcome |

Marks are the block's: judging computes them where the block is judged (judging §4), and a verdict never carries them.
Judges attest that the decision is open, not how; a decision that comes to rest on a ruling after they signed still
counts them, and is marked (A108, section 10).

**Why the charter's last change.** A checkpoint changes no entry, so it doesn't move `at`, and no orderer can stale
charter verdicts with one. Whatever else a checkpoint changes (which events a charter block reached, and so levels and
which fails are heard) changes nothing a verdict signs unless it changes the result. Its pins move the heads of other
commons, which no verdict binds (section 10).

**Kernel versions.** Genesis lists every kernel version the ledger may name ([formats](formats.md) §9).

- **The version in force** is the charter's `kernel` entry, genesis's included, or without one the first in the list.
  An entry naming a version the list lacks doesn't read: a charter block that sets one is invalid, and a genesis that
  holds one is not a ledger. A version the list lacks takes a fork (guarantee 10). So a mistyped version is refused, and
  can't stop all judging (A122).
- `kernel` is never a free name (judging §7), like `rule/charter`: whether a change to it can be adopted depends on the
  list.
- **A kernel implements a set of versions.** Every judgment in a reach is made under the version in force there, so a
  charter block is judged under the version in force before it, and the block that names a new version is judged under
  the old one (A119). To follow a ledger across an upgrade, a kernel implements both. `crates/kernel` implements 1, 2
  and 3, and lacks every other: genesis may list a version no text yet defines, and where a charter block puts one in
  force, the kernel holds as the table below says (P323, A769). A model, which knows one set of rules, judges every
  version under it.
- **Version 2 carries rules forward:** P250 to P274, this draft's sections 2, 4 to 6 and blocks §5, judging §7 and
  proofs §3 as they now read, are how version 2 judges. Version 1 judges as the drafts before them did, and a ledger in
  force under 1 is judged so until a charter block sets `kernel` to 2 (P275). The version is read where each judgment
  is made and never carried: a decision judged under 2 holds every rule on its span, one judged under 1 the rule in
  force there alone (P276). A pin judges under the version in force before it: under 2, each first report again
  whatever the rule and with the blocks below as final, and the status combined as section 6 says; under 1, again
  only under a `certified` rule (P277). Each judgment at a pin is under the version of its own set (section 6).
- **Version 3 is version 2 with a share's obligations** (P281 to P289): a proposal carries the obligations of every
  share on its grant's path, from admission ([judging](judging.md) §2). Nothing else changes: the span carries what it
  carries under 2, and pins judge as under 2. Under 1 and 2 a share's list binds nothing, and a share can carry one
  only on a ledger whose genesis lists 3 or more ([formats](formats.md) §4). As with 2, the version is read where each
  judgment is made: a proposal made under 2 and judged under 3 carries its share's list, and one judged under 2 doesn't,
  whatever its span crossed. Bare, the version in force bare: where a block that sets 3 is in force only through a
  ruling, the share's obligations bind with rulings and not bare, and the line's marks name the ruling.
- **The version in force bare** is the bare charter's `kernel` entry, or the list's first ([judging](judging.md) §4). A
  block that set a version only through a waiver or set-aside isn't in force bare, so bare judgments in its reach are
  made under the version before it (A206). A version in force bare and not with rulings was in force with rulings until
  a change of version that isn't in force bare, and that change was judged under it; so a kernel that admitted the reach
  implements it, and only the version in force at the end of the line, either way, can be one it lacks. Where the bare
  line is unknown (judging §4), so is the version in force bare, and no bare judgment is made there. Where the version
  in force with rulings is one a kernel lacks and the one in force bare isn't, as when a waiver puts a version it lacks
  in force, it judges the bare side under the version in force bare and makes no judgment with rulings: a decision
  there is not open, has no state with rulings, and has each bare state (P355, A779). So too where it was carried out:
  a side whose landing is held for a version a kernel lacks judges nothing, and the other side is kept, so a proposal
  carried out with rulings past a block held there, and bare by one it can judge, has its bare landing's states, and
  where it stands is closed with them (P363, A800). Only where both sides are held does it judge none.
- **A held block below that doesn't name the proposal,** one landing another proposal for the same change or one
  whose proposal's own list holds a standing definition touching the change, is read as held where a judgment reads it
  as a block below, as one naming the proposal is: that judgment is held too, so a kernel lacking a version never
  answers open or matched through it where one implementing the version answers closed (held is all or nothing,
  [proofs](proofs.md) §6, A169; P405).
- **A kernel that lacks the version in force holds,** as for an event with a missing reference, and brands nobody:

| Under a version it lacks | It |
| --- | --- |
| A charter block naming a proposal | Holds it. Its validity needs a judgment |
| A checkpoint | Admits it. It needs none |
| A report on another commons | Admits it, since validity needs no judgment, and gives the block the status **held** until it can judge, a first report naming a proposal of its commons whose change isn't the block's included: that report is judged as any other (section 6, P404). A held block carries nothing out |
| A verdict | Admits it, with its truth unknown. It counts for nothing there, and is never shown false |
| Any decision | Judges none |
| A block's first pin, made under it (the version in force before the pin) | Makes the judgments version 2's pin makes (section 6) that it can: of each first report, the synced judgment and the judgment with the blocks below as final, each under the version of its own set, so the block is unmatched or unknown as they and its reports make it, a pin only closing. Where they would make it matched, it is **held** instead: no text says what that version's pins judge, and they may judge more (P350, P370, A777). Each side reads its own version before the pin: bare, the version in force bare there, so a pin held with rulings can match bare (A777) |
| A proposal landed by a block naming it | Gives it the judgment its landing was made with, in the landing's own reach and under the version in force there, since nothing is judged where it stands; unless the walk to the landing meets a held block whose first reports name the proposal, which may be where it landed: then it judges none (A240, P118). A held block below that doesn't name it, one landing another proposal for the same change or whose proposal's list holds a standing definition touching the change, is held where a judgment reads it as a block below, as one naming it is, so that judgment is held too (P405) |

## 3. The cut rule

[Foundations](foundations.md) §6: a key that knows an event outside the cut that would change the result must not sign.
With the cut being the verdict's own reach:

| | |
| --- | --- |
| Checked | A verdict's result is computed over its cut, so it can't misstate it and still count (section 2) |
| Checked | A cut holds everything its signer's own chain had reached, since `prev` is in it. Leaving out what one's own earlier events saw takes another grant or a branch. A branch counts for nothing where both sides are known ([blocks](blocks.md) §4) |
| Checked | Where a verdict is counted, anything it missed that changes the block judged, the rule, the kernel version or the result stops it counting (section 4) |
| Conduct | Putting into `seen`, before signing, every event you hold that bears on the proposal. Nothing on the record shows what a judge held and left out |

So: **sync, then sign, and cite what you hold.** The verdict's own `seen` says which events it considered.

## 4. The rule language: `certified`

```
rule = ... / certified(by, at-least, rule, apart)    rule holds, and the voices with a current verdict count for at least that many
```

- **Holds** in a reach R when its `rule` holds in R, and the voices with a **current** verdict on the proposal, in `by`
  and not set apart, count for at least `at-least` by the count rule ([judging](judging.md) §5). Those set apart, and
  the maker of the block being judged (section 5), are taken out of the graph first. The term's own `rule` is judged as
  any other, with nobody taken out for being the maker.
- **The block judged in R** is, for the charter, the charter's last change there; at a landing, the block before;
  elsewhere, the proposal's base (judging §7).
- **Current, with rulings,** in R: full in R; its voice live where the proposal was made and live in the charter in
  force in R (who may vote, judging §6); true; it names the block judged in R; the rule entry and kernel version it
  signed were in force at **every** charter block on the line from the one in force in its own reach to the one in force
  in R; it signed `open`; and in R the judged decision is `open`.
- **Current is a test of R alone.** A verdict that stopped counting while a fail or a veto closed the decision counts
  again once a ruling or fresh evidence reopens it, on the same block, under the same rule and version. Only the
  rule and the version are tested across the span.
- **Current, bare:** the same, but for the result it signed, and read on the bare line. With rulings, its block, rule
  and version are tested as for being true: those of its own reach, so it is **true but for its result**, a test with
  rulings (Q95). In place of having signed `open`, the judged decision was
  open bare **in its own reach**, which the kernel computes and nobody signs, and is open bare in R. Whether it was true with
  rulings, and which result it signed, then decide only this:
  - **True with rulings,** it signed what the kernel computed in the world where the rulings happened, so it may have
    signed either result: bare it counts by the judged decision bare in its own reach. So a verdict signed after a
    set-aside that closed the decision counts bare for what the decision would be without it, and the set-aside is
    marked (A123), as is one made after the verdicts.
  - **False with rulings only by its result,** it signed the other result than its judged decision in its own reach.
    Where that decision is the same both ways, it signed against it both ways, and is known not to count bare. Where a
    ruling in its own reach changed it, the decision bare there differing from the one with rulings or unknown, nobody
    can say what its signer would have signed without the ruling: its currency is unknown bare (A275, P137). So a judge
    who signed `open` after a set-aside closed the decision, which bare is open, may count bare, and the decision is
    unknown bare, marked by the set-aside through the verdict. A verdict is never counted bare by its judged decision
    alone, whatever it signed: one that signed `closed` onto a decision open both ways would then count bare only, and
    no ruling would be named.
  - **False with rulings by its block, rule or version,** it is known not to count bare only where that holds on the
    bare line too, in its own reach: the rule entry or kernel version it signed isn't the bare charter's there, or the
    block it names isn't, for the charter, the bare line's last change there, and otherwise on the bare chain there. Where
    none of them fails bare, or the bare line is unknown there, the mismatch is what a charter ruling made, and as for a
    verdict under a rule in force only through a waiver (A205), nobody can say what its signer would have signed without
    the ruling: its currency is unknown bare (P141). So a judge who signed the rule or version genesis has, after a waiver
    landed another, or named genesis on the charter after a waiver landed a note, may count bare, and the decision is
    unknown bare, marked by the waiver (A279, A280); one who signed a rule, version or block that neither charter has
    doesn't count either way (A280, A286). Each of the three is tested bare, whether or not it failed with rulings: one
    that holds with rulings and fails bare is a known mismatch too (Q98); and a verdict made where the bare line is
    unknown in its own reach is never known not to count by them (A295, Q99). One of unknown currency by this test is
    **read no further:** none of the known tests below on the result it signed or on its judged decision applies to it,
    since the ruling changed what it was signing against too. So one that signed `open` onto its own reach closed both
    ways is unknown, though every world without the rulings closes it there: coarse, and exact; and one that signed
    `closed` onto it open both ways is unknown, as those worlds give it both ways (A293, P148, Q97).

  It is marked through the verdict: under a rule with a `certified` term with rulings or bare, any rule on the span in
  R either way (Q103, P251; a side whose span lacks the entry somewhere reads no rules, and opens nothing, A661, P259),
  or where the bare line is unknown in R, a judgment's closure (judging §4, P152) has the
  closure of the judged decision in its own reach, bare and where marks are found, its marks, its states' marks and the own rulings
  of its states included, changing them or not, and the closure of everything that judged decision reads (Q102, P145),
  of **every** verdict on the proposal in R true but for its result, or false with rulings only by a block, rule or
  version the bare line doesn't refute, whether or not its currency differs (A268, A275, A281, P133, P137, P142); where
  the decision's two sides differ, its mark has its closure. So whatever reads a judgment takes the verdicts its rule
  reads, whether or not that judgment differs: a decision reading a block below, matched both ways, names the rulings
  that cancel in the own reach of a verdict on that block's proposal (A304), and one on a line holding a charter block
  in force bare those in the own reach of a verdict on that block's proposal (A305). A verdict's judged decision takes
  no verdict's marks, and its closure holds none, the bare line unknown or not: its rule has no `certified` term
  (section 2), so it reads no verdict, and no ruling in another verdict's own reach can change it. The gate above is for
  a judgment whose rule, with rulings or bare, may have one. Its signer signed `closed`, truthfully, so nothing else in R
  names the set-aside. And two rulings in its own reach can cancel in its judged decision, the same both ways there and
  so unmarked, while either alone changes what its signer would sign: only the states' marks of that judgment, or its
  marks where they are found, name them (A281); and two of one obligation's own rulings there can cancel inside its
  state, the same both ways, and only that judgment's own rulings name them. A ruling that applies in the verdict's own
  reach and not in R, a set-aside of a fail or a waiver by a share revoked since, is named through the verdict alone
  (A288, A294 to A299). Who can change whether a verdict counts bare changes only the block's
  mark, never whether it lands. Bare, the rest is read on the bare line ([judging](judging.md) §4): the
  block judged in R is the bare one, for the charter the bare line's last change, and the rule entry and kernel version
  it signed must be the bare charter's at every block of the span. A verdict says what it said, as any event does bare,
  and is never read on the bare line:

  > A verdict is **unknown bare** when it was judged by what a charter ruling changed: where the bare line is unknown in
  > its own reach; on the charter, when the block its `at` names isn't known to be in force bare, or holds bare a
  > charter that differs in any entry from the one it holds with rulings; elsewhere, when the block its `at` names isn't
  > on the bare chain in its own reach (genesis always is), or the charter in force in its own reach holds its rule entry
  > or kernel version otherwise bare.

  Its judged decision bare in its own reach is put onto the block its `at` names, and is read only where that block is
  on the bare chain there, or for the charter; elsewhere it is unknown. A verdict's currency bare is unknown where the
  verdict is unknown bare, or its judged decision is unknown bare in its own reach or in R, or it is false with rulings
  only by its result and its judged decision in its own reach differs bare, or it is false with rulings by its block,
  rule or version and none of them fails on the bare line, unless one of these known tests, and only
  these, says it doesn't count: it isn't full in R, its voice wasn't live where the proposal was made or isn't live in
  R, it is out of the term's scope, set apart or the maker's, it isn't true but for its result and one of its block,
  rule and version fails on the bare line too (above), it signed the other
  result than its judged decision in its own reach both with rulings and bare, or its judged decision is closed bare in
  its own reach. The last two are tests of a verdict true but for its result: one false with rulings by its block, rule
  or version that none of them refutes bare is of unknown currency before them, and they don't apply to it (P148). A
  verdict
  whose currency is unknown is read no further: its `at`, its rule and its version across the span aren't compared
  (Q73). The tests are read as written: a verdict that signed `closed` onto a judged decision open with rulings and
  unknown bare in its own reach is of unknown currency, though no value that decision could take would count it (Q96):
  unknown is coarse here, and exact. Liveness, where the proposal was made and in R, is read bare on the bare line, both times (Q84). As in
  judging §4, unknown is exact: these tests decide it, and no others. So a verdict onto a block that bare is on no
  chain, reported under a seat only a waiver set, is unknown, never known not to count because its judged decision has
  no version there (A254); and a charter verdict naming a change that is in force bare, but whose bare charter lacks
  what a waiver let in, is unknown too: the same charter is every entry the same (A255, Q72). A `certified` term counts
  bare by Kleene's rules: it holds where the voices known current count for `at-least`, fails where those and the
  unknown ones together fall short, and is otherwise unknown (A238). So a verdict under a rule or version in force only through a waiver counts with rulings, is unknown bare, and
  the waiver marks the decision (A205, A206); a charter verdict naming a change in force only through one is unknown
  bare, and so is the change it certifies (A216); a verdict on main before or after a waiver that changed nothing it
  was judged by counts bare as made (A237); and one from a seat admitted after the proposal, in force both ways, is known
  not to count however it was judged (A265). The bare chain is the one judging §4 reads for evidence: a block a charter
  block in force bare pins is on it, with or without a report of it valid bare (judging A262).
- **Where marks are found** (judging §4), with every waiver and set-aside left out and the charter line as it is, a
  verdict is read the same way, its judged decision in its own reach made there too, never on the bare line, no
  verdict is unknown there, and one false with rulings counts for nothing there; the judgment there has in its closure,
  whether or not it differs, that judged decision's closure found the same way, of every verdict on it true but for its
  result, and so does its mark where it differs (Q107). So a
  verdict onto a block the bare chain doesn't hold counts there as it does with rulings, and a set-aside that changes no
  decision there adds nothing to that judgment's mark (A264); where that verdict's own judged decision names it, it is
  named through the verdict (A268).
- **The whole span.** A rule or a version that changes and comes back doesn't bring old verdicts back, so a charter
  change in between ends a late-veto window for good (section 10, A118). The test is that of lifting in judging §2.
- **A term on an earlier rule of the span** counts verdicts as any term does: those current where it is judged, which
  name the rule in force there. So after a change of the rule, a term that the old rule had still binds a proposal made
  under it (judging §7), verdicts signed before the change count for nothing, and judges sign again; their verdicts
  count for every term of every rule on the span (A631). Where any rule on the span has a `certified` term, with
  rulings or bare, a judgment reads the verdicts on its proposal for its closure, as below (A632).
- **Each `certified` term needs its own rule to hold.** Judges sign the whole judged decision, so under
  `any[certified(a/, 1, r1), certified(b/, 1, r2)]` a judge in `a/` signing `open` because r2 holds doesn't make the
  first term hold.
- `by` is a range of seat names or `subjects`; `apart` takes the flags of `count`, and may be left out in this notation,
  which means none. **Verdicts sponsor nobody:** a seat admitted under a certified charter is sponsored by the voices
  whose counted rulings admitted it.
- `certified` may nest. Each level counts toward the depth of 8, and every level takes the same maker out. It is
  monotone in verdicts.

Presets, as illustrations:

| Preset | Rule |
| --- | --- |
| Council, judged | `certified(council/, 2, all[met, count(approve, council/, 3), none(veto, council/, subjects)], author)` |
| Maintainer, or judged | `any[by(owner, approve), certified(*, 2, met, author)]` |
| Only the rules are judged | `all[met, count(approve, *, 1), changes("rule/", "rule0", certified(*, 2, met))]` on the charter |

## 5. Certificates

> A **certificate** for a proposal, in a reach, is, for each judgment (with rulings, and bare), every current verdict
> of that judgment in the `by` of each `certified` term of every rule on its span that isn't set apart and isn't the
> maker's (P251). It is computed. There is no certificate event. A proof's answer names it ([proofs](proofs.md) §3).
> Where the entry is absent anywhere on a side's span, that side reads no rules, and its list is empty (A661, P259).

- **The maker is apart.** Where a block is judged, a charter block or a report on another commons, the voice of the key
  that signs it is taken out of every `certified` term's count: every key of that voice, its other shares and rotated
  keys included, and out of the graph, as `apart author` takes out the author. A key that both orders and judges would
  otherwise be the lone orderer again. A block has one maker, apart in every term. Where nothing is being made, nobody
  is apart.
- **Bare, per verdict.** The bare certificate is null wherever the bare line is unknown in the judgment's reach, or any
  verdict of a `certified` term of the bare rule there has unknown currency bare, whatever its voice: where a voice has
  one verdict that counts bare and another of unknown currency, the world without the rulings may count either, or both,
  so the list is unknown, though the count, by voices, is known (A291, P146). Otherwise it is the list, empty where those
  rules have no `certified` term. Its terms are those of the rules on the bare span: where a ruling changed a rule, a
  term only the rules with rulings have counts nothing bare, and one only the bare rules have counts bare alone (A306,
  P153). A bare judgment
  with no version (judging §4, P147) is closed bare, and on a known line its bare certificate is empty (Q109).
- **Unordered.** P4's certificate is the verdicts, which are events like any other, in any order.
- **Matching.** Verdicts match when they sign the same proposal, block, rule, kernel version and result. The current
  verdicts with rulings in a reach match each other. Those current bare may differ from them where the decision is
  marked.
- **A closed verdict closes nothing.** What made it closed is in its reach, so a block that reaches it reaches that too,
  and is judged with it. As a veto it would let one judge's stale judgment stop a decision for good, and the orderer
  could still leave it out. A group that wants a judge's word to stop a change gives it `none(veto, ...)`.
- **The bound.** A block's reach holds the reach of every verdict it counts. So an event left out of it was left out by
  every counted judge. By the count rule, if c of those voices are captured (counting), at least t − c honest judges
  signed without it.

## 6. Blocks, acts and `uncertified`

- **Charter blocks.** A charter block is valid only if its decision is open in its reach, itself left out
  ([blocks](blocks.md) §3). Under a certified `rule/charter` that takes a certificate in that reach, its maker apart.
  So one orderer can't make a charter change that leaves out a veto or a revocation any counted judge had (A106). A
  checkpoint names no proposal and needs no verdicts.
- **Other commons.** A report is matched when the decision is open in its reach, itself left out, as of the block
  before (blocks §5, judging §7). Each report needs its own certificate, its own maker apart. A block's status is as
  before, `matched` if every first report is, with one more condition once it is pinned.
- **Another commons' proposal.** A first report naming a proposal of another commons is unmatched. No judgment of it
  is made, in its own reach or at its pin; it adds no marks, and it is never held. It still names a proposal, so its
  block isn't `uncertified` (A314, P158).
- **What a pin sees.** A report's reach is its maker's choice, so it can leave out charter blocks: one that made its
  rule certified, changed the rule or the kernel version, ended a judge, or added an obligation, and with them a veto.
  So the block's **first pin**, the first charter block on the line whose pinned chain of the commons passes through the
  block (it pins the block or one built on it), **judges each first report again** that names a proposal of its commons,
  when the report left out a charter block that changed an entry, **whatever the rule** ([blocks](blocks.md) §5, P250).
  Drafts 4 to 24 did so only where a `certified` term was in the rule in force at the report or at any block it left
  out; under any other rule, an orderer whose key hadn't read a tightening landed under the older rule, matched and
  final (round 4 of the strength report, H2). This section's details are blocks §5's re-judgment, for every rule. A
  block off that chain has no first pin: it isn't judged again, its status stays
  as blocks §5 gives it, its first reports fixed at the first charter block that pins a block of its commons at its
  height or above, on any branch, and nothing on the chain stands on it (A144). Pins rise along one chain (blocks §5),
  so for a block on the chain this is blocks §5's first pin, whose reach gives the first reports.
  - **Left out, for each report alone:** a charter block on the line, after the one in force in the report's reach and
    before the pin, that doesn't reach the report. Once one block on the line reaches it every later one does, so the
    left-out blocks come first, and the pin, which reaches every first report, is never one of them.
  - **No report shields another.** Drafts 6 to 8 let a charter block that held one report of the block stand for all
    of them, and it was broken three times running: by a report valid only in its own reach, by one revoked after the
    change, and by an honest report of another proposal for the same change, which let a vetoed one land past its veto
    and its gate bind every later proposal. A block's status is already only as good as its worst first report (blocks
    §5, section 10), so the shield bought little. Each report answers for what it saw. So: **no rule from a charter
    block that had seen a report applies to that report.** One that had seen another report of the same block, and not
    this one, applies to this one: that report's maker synced, and this one's didn't (A134, A138).
  - **It is judged as if its maker had synced with the charter line up to the pin:** as if the report had also cited
    the last left-out block **that changed an entry**. That is the report's own reach, itself left out, and that block's
    reach. Its charter in force is that block, so the report is judged under the rules, endings, obligations and version
    it left out, and its proposal's span runs to that block: every rule on it binds, those the report read too
    (judging §7). Whatever that block held comes with it, other reports of the same block included: an `at-block` ending
    one of them triggers applies there, as it would have had the maker synced (A139). The report itself is left out of
    the set, as at landing, so such an ending honors what the set's own first reports at that height reached.
  - **Checkpoints add nothing.** A checkpoint changes no entry, so it never triggers a re-judgment, and one that comes
    after the last left-out change is not in the set: neither its reach nor its pins are read. One before it is in that
    block's reach already, and changes nothing judged there unless it changed a level by reaching an event, which that
    block's reach holds anyway (A133).
  - It is judged as of the block before, with its maker apart, as at landing. **Chains are the ones the pin settles,
    where that set's own don't hold them:** pinned blocks are final (blocks §5), and a rival or a revocation that a
    left-out block held can halt or un-back a chain in the set. On the report's own commons, where the set's chain
    doesn't hold the block before, the pin's chain is taken below the report's height (A140); it always holds the block
    before, since it passes through the block. On every other commons, where the pin's chain of it isn't a prefix of the
    set's own (the set's stops short, or turns onto a rival), the pin's chain is taken up to the highest block the set
    holds any valid report of, full there or not, genesis always counting (A143). Elsewhere the set's own
    chains stand, other commons at their heads there. The blocks below are read **as final**: by their statuses and
    first reports as fixed at their own first pins, and, bare, by their bare statuses so fixed (judging §4, P265), and
    standing obligations come only from those matched below the report (judging §7, A142). The report is matched only if it was, and the
    decision is open there (A125 to A144). Its validity isn't judged again: a left-out
    revocation of its maker is blocks §5's to judge, where the block is backed. Verdicts count there as anywhere: they
    must name the block before, under the rule and version of the last left-out block that changed an entry. Other first
    reports of the same block in that set carry nothing out there, judged as of the block before, and change nothing.
  - **What counts against it** is what the report's own reach and that left-out block held, and the blocks below as
    final. A veto, a fail, a revocation or another commons' tick that came after the landing counts against it only
    if that block held it, which its maker chose, with an approved change (section 10), or, for a revocation or a
    report, where it changes how a block below ends, which can only close (blocks §8, P266, P270). That is the sense
    in which nothing is retroactive here (foundations guarantee 6): without a clock, "before" across two keys is only
    what one had seen.
  - **A pin only closes** (blocks §5, P265). Where a block below reads otherwise as final than in a report's own reach
    (its status, its first reports, or its bare status, on the bare line or with the line as it is), which only one
    above its commons' last pin on the report's own line can (P271), the pin also judges the report again in its own
    reach, as of the block before, its maker apart, with every block below read as final, and that judgment too must
    be open. This is the same judgment as the report's own but for how it reads the blocks below; it needs no
    left-out charter block, and is made under the version in force in the report's reach; where this kernel lacks
    that version, the report's own judgment is held, and this one is held with it: it isn't made, and the held own
    judgment speaks for both (P257's order). The report's own judgment as made still stands and must be open: nothing
    at the pin frees. Draft 26 let this judgment replace the own one (P256), which let a report signed after a
    landing free it (judging A681); draft 27 dropped it (P262), which let a landing escape a final block's obligation
    (judging A690 to A692, A695). A first report that names no proposal carries nothing out (A663).
  - **The status of the block,** at its first pin: `unmatched` if any first report is unmatched, in its own reach or
    judged again, a first report that names no proposal counting as
    unmatched where another names one (blocks §5); otherwise `held` if any is held, by the version in its own reach or
    at its re-judgment (section 2); otherwise `matched`. Unmatched comes first, from whatever is known, so a kernel that
    lacks one re-judgment's version agrees with one that has it wherever another report settles it, and a report
    unknown bare in its own reach and known closed bare at its pin is unmatched bare (A660, P257). Where none is known
    unmatched, unknown comes before held, as the models have always had it (P269).
  - **Its bare status** combines the same way, each judgment by its bare result: a first report counts as matched bare
    only if it names a proposal of that commons for exactly its change and is open bare in its own reach and, where
    the pin judged it again, open bare there. So a block matched at its pin only through a ruling the left-out block
    held is unmatched bare (A185). Judging §4 reads it wherever a bare result reads a block below. Bare is on the bare
    line: the first reports are those valid there, in the reach of the same charter block that fixes them with rulings,
    since pins stand (Q82), and the pin's re-judgment is the bare line's, a left-out block that
    changed an entry only through a ruling changing nothing bare. Such a block alone triggers no re-judgment bare, and
    where others do, the synced set is with the last left-out block that changed an entry bare (A207). Where a bare
    result is unknown (judging §4), a first report counts as matched bare if it is known to be, unmatched if it is known
    not to be, and the bare status is unknown where neither settles it.
  - **First reports are always blocks §5's,** before and at the pin: the valid events for the block that are full in
    the reach judged but for revocations that aren't firm (the weak test), and that hadn't seen another. Nothing in
    this text uses stricter fullness for them. The one strict test is the act's (below), for an event not yet made.
  - **Marks.** A proposal carried out keeps the judgment its report was made with, in its own reach (judging §7), for its
    states and obligations. A block's marks are the union, over its first reports naming a proposal, of each report's
    own judgment's marks and, where the pin judged it again, that judgment's marks, matched or not; a report naming
    another commons' proposal has neither. A report unmatched in its own reach is judged again like the others, and adds
    its marks; where the version is one a kernel lacks, no judgment is made and none are added. So a ruling that the
    left-out block held and that the block's match rests on shows on it (A135), and so does one that closed it there.
  - **Under a rule with no `certified` term** the same holds, and verdicts play no part: the report is judged again in
    the synced set under every rule, obligation, ending and version on its span. Its maker is apart there too, which
    changes nothing where no rule on the span counts verdicts (A620, A630).
- **A status before its first pin is provisional.** Blocks §5 already lets first reports change until a pin; this
  lets the status change once more, at the first pin, and never after. Earlier blocks keep the status their first pin
  gave them.
- **Unmatched at its pin** means what `unmatched` always means: the block stays on the chain, its change stands, and
  it carries nothing out. Its proposal is not carried out by it, keeps no landed judgment, and its standing obligations
  don't bind. Its change already applies, so the proposal can't land again; propose afresh whatever should have
  depended on it. An act whose block is unmatched at its pin happened, without a certificate under the charter it left
  out.
- **`held` before the pin** combines as at the pin: unmatched first, then held. A report that names no proposal, or one
  of another commons, needs no judgment and is never held. A first report naming a proposal of its own commons whose
  change isn't the block's is judged as any first report naming a proposal of that commons is, in its own reach and
  at the block's first pin (section 2, P404); its change makes it unmatched where those judgments are made, and under
  a version a kernel lacks they aren't, so it is held there, as section 2's table says, and a proof needs the versions
  of both ([proofs](proofs.md) §6). Before the pin, holding is decided by the version in force in the
  report's own reach.
- **Landed states stay** (judging §7): a proposal carried out by a block naming it keeps the judgment its charter block,
  or its lowest first report naming it, was made with, counted without that block's maker. One carried out by another's
  block is judged on its base, nobody apart.
- **Acts.** An act is a proposal on a commons that records acts, ordered by whoever carries them out. Which commons
  record acts is the group's convention: any but the charter can. The change adds an entry naming what is done, by
  digest. **The certificate permits it** when the actor's next event, a report of it from what the actor holds onto the
  head there, would be a valid report and matched (A115). Valid, here: the charter block that made the actor's seat,
  and every share on its path, are in that reach; the actor's grant holds `order` and is within its limits; no share on
  its path has an `at-block` ending; no cut in that reach, firm or not, is on any grant of its path; every share on its
  path is full there, strictly, as blocks §4 judges an event (a revocation that isn't firm still forbids it); its chain
  hasn't branched; and the commons is in the charter and not halted. Matched: the decision open as a landing on that
  head, the actor apart. **Bare,** the same test on the bare line, onto the bare chain's head, the decision open bare
  there: a seat that only a block not in force bare set is never permitted bare, and one that only such a block removed
  or ended may be (A219). Where that decision is unknown bare, or the bare line is, so is the act bare (A239). The actor acts, then reports exactly that block. That block
  is the record. Carried out once holds, and an entry can't be added twice. The kernel can't stop the world, only say
  what happened.
- **`uncertified`** is as blocks §5 defines it: a block whose first reports name no proposal. One whose report names a
  proposal it has no certificate for is `unmatched`. Neither is undone (A15, A33): the commons moved, the block stays on
  the chain, and what follows builds on it. The mark carries nothing out, binds no standing obligation, and shows in
  every proof that passes through the block.

## 7. Judges who change

| Judge | Then |
| --- | --- |
| Revoked | A verdict the revocation drops isn't full, and counts for nothing where the revocation is known. One it honors still counts |
| Ended | Its voice isn't live where judged. Nothing it signed counts, though the paths it sponsored stand |
| Branched | From the branch on, its verdicts aren't full where both sides are known |
| Rotated | One voice. The old key's verdicts count as the voice's where the rotating block honored them (judging §5); signing again with the new key adds nothing (A112) |
| Admitted after the proposal | Doesn't judge it |
| Stale | Counts while the decision stays open on the block it named, under its rule and version. Rulings and evidence it missed don't matter unless they close it (A108, A121, A124) |
| Under another kernel version or rule | Counts for nothing from the first charter block where another is in force, even if its own comes back (A31, A113, A118) |
| The charter moved | A charter verdict names the charter's last change. A checkpoint doesn't move it; a change of any entry does, and the verdict counts for nothing after |
| The commons moved | Its verdict names the block before. Once another block lands, it counts for nothing at a landing on the new head: judges sign again there, after evidence that no longer carries is run again (A16). Where nothing read changed, one round of verdicts is all it costs (A46) |

## 8. Adoption

A charter whose rule has a `certified` term could open some change (judging §7) only if, for some live seat that holds
`order` on the charter, taken out as the maker, the best case holds. In the best case a `certified` term holds when its
rule holds there and the live seats in its `by` that may sign verdicts, those set apart and the maker taken out, count
for at least `at-least` on sponsorship at admission and the roots. So under `any`, a term that can't hold is passed over
when another way through holds, as for every other term, and the "Maintainer, or judged" preset is adopted with too few
judges. Over `subjects` it counts nobody, since a free name has none. One maker is tried for the whole rule; a rule
without `certified` needs none. A `kernel` entry must name a version in genesis's list (section 2).

## 9. Later

- **Proofs.** Settled in [proofs](proofs.md). A proof is its reach, whole. t verdicts with their grants and paths
  can't show marks, co-reports or cuts complete, so they are testimony by t judges, not a proof.
- **The strength report** adds, for each `certified` term: t judges, besides the maker, and that the maker of each block
  still chooses which verdicts and which reach it judges: "leaving out a veto takes t judges who signed without it".
- **Indexing.** Each verdict costs one judgment of its own reach, once. A certificate is a scan of the verdicts on one
  proposal. An index by proposal is enough.
- **Forks of a ledger.** Old verdicts are history. They name the old ledger's rules and kernel version, so they count
  in the new one only as its charter says. A fork is also how a ledger reaches a kernel version its genesis didn't list.
- **Attestations** (`attest`) are not built yet.

## 10. What's given up

- **Omission takes t judges who signed without the event,** unaware or colluding. A judge that signed before a veto
  existed is unaware of it.
- **The late-veto window.** A veto, a revocation, or the same judges' own later `closed` verdicts, made after t judges
  signed `open`, can be left out by the orderer alone for as long as nothing the verdicts signed changes. On a quiet
  commons that is indefinitely (A117). It ends for good with a move of the commons, or with any charter block where the
  rule or the kernel version differs (for the charter, any change of an entry), even if what it changed comes back
  (A118). The orderer can still land past it, by leaving those blocks out; then the first pin judges the report again
  under what it left out, with the veto if a left-out block held it, and it is unmatched (A125 to A127). A veto made
  before the landing that no left-out block held, though the pin did, doesn't count (A131): without a clock it can't be
  told from one made after. Before that pin it shows `matched`. Or it lands on the old head: a rival block that halts
  the commons, or a fork of the charter line, in plain view. Against a lone orderer with no charter change in between,
  only a move of the commons ends the window. No rule judged inside one reach can do better, since whatever would end
  the window, the orderer can leave out (O27). The remedies are outside judging: **judges sign last,** after approvals
  and evidence, on the head the orderer will land on, at its request; members **pause** before building on a block whose
  reach leaves out a veto or a `closed` verdict they hold on its proposal ([blocks](blocks.md) §7), and go on from the
  block before.
- **A verdict signed after a charter ruling is often unknown bare.** On the charter, every verdict after a change in force
  only through a ruling names a block not in force bare, so whether it would count bare can't be said, and nor can the
  change it certifies; the bare line is unknown from there (judging §9). Elsewhere a verdict stays known unless the
  ruling changed its rule or version, or the block it names.
- **A verdict can't be withdrawn,** and a closed one is no veto. A verdict stops counting when the commons moves, when
  the rule or the kernel version changes, or its judge loses authority, and for good; or while the decision is closed;
  and in no other way.
- **The maker still chooses the reach.** It lands as soon as t verdicts exist, and leaves out whatever is newer than
  all of them. Checkpoints and pins stay its alone ([blocks](blocks.md) §7).
- **Any orderer of another commons stales its pending verdicts** by reporting a block there, even one that names no
  proposal. That is the commons moving, and its status shows it: `uncertified`.
- **Judges attest the outcome, not how it was reached.** A decision that comes to rest on a waiver or set-aside after
  they signed still counts their verdicts, and the block shows the mark. Binding verdicts to marks could only stop an
  orderer that included the ruling, never one that left out what it overrode, and it let anyone stale them.
- **Evidence can close and reopen.** A voice that may give evidence can close a decision with a fail and take it back by
  revoking its share, as often as it likes, and judges sign again after each; each fail closes for real while it
  stands. That is the evidence grant (judging §9), not verdicts. Nothing short of closing the decision stales a verdict
  (A124).
- **A landing a charter change didn't reach can be unmatched at its pin,** though nothing in its own reach was wrong:
  under a new rule, kernel version, ending or obligation it never saw (A128), or with a veto, fail, revocation or tick
  that the last left-out change held, made after the landing by keys that never saw it (A130). That happens in an honest
  race, and a charter orderer holding an approved change of any entry can make it happen to any unpinned landing,
  certified or not since draft 25 (P250), by leaving out of that change's block **any one** of the block's first
  reports, and holding what would sink it: a block is only as good as its worst first report. A plain note change will
  do, if it holds a veto, a fail or a revocation made after the landing, since what the left-out block held comes with
  it (judging A652, P260). It can do that while holding another report of the same block, by pinning below it (A134).
  A checkpoint alone can't (A133), and a change that judges nothing differently and holds nothing that closes the
  decision can't (A134, A140, A143). One unsynced honest change of the kernel version, in the
  attacker's scripts, unmatched six stacked landings on two commons at one pin. Nothing repairs it afterwards: the
  change stays on the chain and can't land again, and verdicts signed after the landing was seen don't count at its pin.
  Prevention: whoever orders the charter syncs with the orderers of every commons before making a change, and pins what
  it holds. Members **pause** before building on a charter block that leaves out a landing they hold, which on the
  record it could have reached, or that **holds a landing and pins below it**. This draft gives that advice here rather
  than in blocks §7, which it doesn't change.
- **Any co-orderer can sink an honest certified landing,** for good, and before any pin. Blocks §5 makes a block
  matched only if every first report is, so any other first report of the same block that isn't matched sinks it:
  one naming no proposal, or another proposal for the same change that wasn't approved, or the same proposal from a
  reach where it isn't open (before the approval, before the verdicts, holding a later veto, or by one of the judges,
  whose voice is then apart). It needs no judge and no charter change (A137). One from an older reach that left out a
  charter change shows `matched` until the pin judges it again (A132). Each sinks a permitted act's block too. The
  kernel shows who did it; this draft keeps blocks §5 as it is. **Only giving `order` on a commons to few keys
  prevents it.**
- **Colluding includes stolen keys and fooled seats.** A key stolen from a judge is that judge colluding until its
  revocation is in the block's reach. t judges colluding make a false certificate (A14, A116), and their verdicts are on
  the record.
- **A judge's other grants.** A judge can sign with a share that hasn't seen what another of its grants has. Only
  conduct stops it.
- **Forks.** Verdicts made before a fork of the charter line certify changes on both sides.
- **Judges sign again** whenever the commons moves. On a busy commons each landing waits for t fresh verdicts on its
  head: a round of signatures, with no checks run again where evidence carries (A46). A merge queue is the natural
  shape. In the model's worlds, 257 of 1,248 landings under certified rules were matched; of the rest, 552 were closed
  on judging alone, and 439 lacked current verdicts, 204 of them having none.
- **Other commons aren't bound.** A verdict names a block of the proposal's own commons, not the heads of commons its
  evidence read. Those are judged at their heads where it lands (A56), and evidence that no longer carries there closes
  it.
- **A certified rule rests on its judges.** With fewer than t able to sign, nothing opens. Adoption checks only the best
  case. Keep more judges than t.
- **The maker strands those it alone sponsored.** With the maker out of the graph, judges who reach roots only through
  it count for nothing at its blocks. Confirm judges as roots, or have others vouch.
- **False verdicts are shown, not punished.** What follows is the group's.
- **A false verdict beside a ruling is unknown bare.** A judge who signed the other result than its judged decision in
  its own reach, where a ruling there changed that decision, may have signed what the decision is without the ruling;
  nobody can say, so its currency is unknown bare, and so is any decision it could decide (A275). Any judge can do it,
  but only after a ruling in its own reach changed the decision, and that ruling is named through the verdict. Counting
  it by its judged decision alone instead would let a judge who signed `closed` onto a decision open both ways make it
  open bare, with no ruling to name.
- **Kernels must follow the charter's version,** and a version genesis didn't list takes a fork. A version that is
  listed but that no kernel implements yet stops judging until one does: it fails closed and harms nobody, but waits.

## 11. What broke

Newest first. Each draft went to an attacker's scripts and, from draft 2 on, to a second implementation written from
the text alone and compared with the model; each row is now a scenario in `research/verdicts/sim.py` that fails if the
rule comes back. "Later" marks a fix that a later draft replaced.

**Draft 27,** from round 3 of the attack: reading the blocks below only as the synced set has them let a landing past a
final block's standing obligation, under a `certified` rule with honest judges who signed in the lander's reach too;
P265 restores the judgment with the blocks below as final, which only closes (A695; judging §10, A690 to A692).

**Draft 26,** from round 2 of the attack: its own judgment made again at the pin with the blocks below as pinned (P256)
let a revocation or a report signed after a landing sink or free it, and is withdrawn (P262; judging §10, A680 to A683).

**Draft 25,** from round 1 of an attack on it, a blind build and a comparison (judging §10 has the rest):

| Rule | What happened | Now |
| --- | --- | --- |
| The model's status returned its own-reach status early unless matched | A report unknown bare in its own reach, its verdict false by its result only, and known closed bare at its pin under a left-out tightening to count 9 or a removal, left the bare status unknown, though this section says unmatched where a report is known not to be matched | Unmatched first, from whatever is known (A660, P257) |
| Section 4's gate, "any rule on the span", where the entry is absent on the span | Read as the entries present, the gate opened on a `certified` rule before the removal, and a revoked share's waiver in a verdict's own reach marked the decision; the models read no rules | No rules on that side (A661, P259) |
| Section 10, "a change that judges nothing differently can't" | A left-out note change that held a veto made after the landing sank it | Said (judging A652, P260) |
| O60's hope that P251 closed P156's pair | With the proposal made after the second line ruling, the rule between is on neither reading's span, and the waiver in the verdict's own reach, which changes the decision only beside that ruling, is named nowhere | Kept as P156's caveat (A662) |

**Draft 24,** from round 4 of the strength report (H2):

| Rule | What happened | Now |
| --- | --- | --- |
| A pin judges again only where a `certified` term is in the rule at the report or at a block it left out (section 6, draft 4) | `rule/main`, count 1, tightened to count 2; an orderer whose key hadn't signed since landed one approval, judged under genesis's rule in its own reach: matched, and final at the pin. A left-out change of version, an obligation or an ending was dodged the same way under any rule without the term | Judged again whatever the rule (blocks §5, P250; A620, A630, judging A621, A623, A626) |
| The judged decision and the certificate read the rule in force | A proposal made under `certified(1, count 1)` landed after a change to count 1 on a verdict signed before it | Every rule on the span: judges sign again (P251; A631, A632) |

**Draft 23,** from [proofs](proofs.md) §13, whose model taught one rule to its own copy of this model alone, and whose
contract for a port found that this model and the kernel didn't share it:

| Rule | What happened | Now |
| --- | --- | --- |
| A first report naming a proposal of another commons (section 6) | Judged as any first report, in its own reach and at its pin, on the other commons' chain at the report's height. Wherever that chain has a block below that height the judgment has a version: open, marked by the proposal's own waiver, it marked a block nothing could match, and under a version a kernel lacks the report and its block were held. The proofs model judged it nowhere, and its status proofs said so; proofs draft 4 had deleted the mutants that tell the two apart as equivalent, arguing it had no version | Unmatched, judged nowhere, adding no marks, never held; it still names a proposal, so its block isn't `uncertified` (A314, P158). The kernel judges it today: 9 values in A314's six worlds differ |

**Draft 22,** from the thirteenth attack on [proofs](proofs.md), which found no shared hole: no ruling that alone flips
a differing result missing from its mark, in its nesting worlds or against any judgment a proof shows, and the kernel
the models' answers on every world it ran. Draft 23 changes no rule; each row is a sentence read wider than the check
behind it, or a rule no vector reached:

| Rule | What happened | Now |
| --- | --- | --- |
| The marks gate, "under a rule with a `certified` term with rulings or bare" (section 4), beside judging §9's promise | A waiver landed `all[certified(1, met), met]` between bare `all[by(s0, approve), met]` and a later waiver's `met`; a share's waiver of T on p, in the own reach of a verdict signed under the rule between, was named nowhere, though out with the later line ruling it closes p. Alone neither changes the result. The gate is shut both ways, as the text says | The promise is single-ruling (judging §9), and A311 pins it: the waiver named nowhere, the line rulings named. A model mutant widening the gate to any rule a charter block on the path sets is caught by it (P156) |
| The port's survivors | A landing's memory kept without whether it is a judged decision (C16), a judged decision's sides read as judgments (C19) and a landed mark without its sides' closures (C22) need a proposal landed bare only, by a report valid only bare, its judgment and judged decision asked in one view; the line closure taken from the charter block admitted last (C17) needs a fork. No vector had either | A312's two worlds and A313's rival checkpoint; and the kernel's test asks each view other heights first, which catches the blocks-below memory kept without the height (C15, P157) |

**Draft 21,** from the twelfth attack on [proofs](proofs.md), which found with judging's rulings that cancel one
judgment further out, a bare certificate the dump read off another rule, and the port's survivors:

| Rule | What happened | Now |
| --- | --- | --- |
| Verdict marks "where a decision's two sides differ" | Under `any[certified(1, met), all[by(s0, approve), met]]`, two set-asides that cancel, as judging A290's, in the own reach of a verdict on q, one by a share revoked later; q's block matched both ways, its report's judgment the same both ways and so without verdict marks; p bound by q's standing obligation differed by its own set-aside. One set-aside alone inert closed the verdict's own reach, so its judge signs `closed`, q's report closes, and p opens; p named neither. The same in the own reach of a charter verdict whose block is in force bare, where the line's own rulings took only that block's decision's own rulings | A verdict brings the closure of its judged decision to every judgment whose rule reads it, whether or not that judgment differs (A304, A305, P152) |
| The bare certificate's terms | Section 5 and proofs §3 read the bare certificate off the bare rule's `certified` terms, and so does the proofs model; the dump, so the vectors and the kernel's `View::counted`, read the terms of the rule with rulings, each judged bare. A waiver landing `certified(1, met)` over bare `met` gave an empty known certificate in the text and null in the vectors; the other way round the text gave the verdict, the vectors no term | The bare rule's terms, in the dump too: for each i, the i-th term of each rule side by side (A306, P153) |
| The marks gate "or where the bare line is unknown in R", for a verdict's judged decision | On an unknown line, the second implementation brought into a verdict's judged decision the own reach of another verdict on its proposal, a share's set-aside there named; the model brings none, since a judged decision has no `certified` term. 10 of the comparison's 466,804 items | A judged decision takes no verdict's marks, and its closure none, the line unknown or not (section 4); every ruling whose removal alone flips a judged decision is in its mark, over 412 judged decisions in 167 worlds |
| The port's survivors | Three of the port's hand-applied mutants survived every vector: a landed charter decision taking only the bare side's own rulings (M10), both sides' set-asides of rulings on the proposal (M13), and a block's marks with the line as it is taking its pin's full re-judgment (M25, the model's own survivor too) | Worlds in the vectors for each (A308 to A310); the model's survivor is caught by A310's second world, where p's state of the standing obligation takes the block's marks with the line as it is (P155) |

**Draft 20,** from the eleventh attack on [proofs](proofs.md), which found a false known certificate, a known test the
text listed for a verdict it reads no further, and with judging's a ruling left unnamed, and the port's mutants:

| Rule | What happened | Now |
| --- | --- | --- |
| The bare certificate "null where a verdict of a `certified` term ... has unknown currency" | Under `certified(1, met)` a pass was set aside; a judge signed `closed` truly, counting bare, then `open`, false with rulings only by its result, of unknown currency. The model, the kernel and the proofs model nulled a certificate only where a voice had no verdict that counts, and this voice had one: the bare certificate was the first verdict alone, known, where the worlds without the rulings give both or the first. The decision was right, the list wrong, and the checker accepted it. 2 of the attacker's 2,400 worlds | Null wherever any verdict of the term has unknown currency, whatever its voice (A291, P146) |
| The known tests of section 4, for a verdict P141 makes unknown | A judge signed the bare rule after a waiver landed another, `open` onto its own reach closed both ways, or `closed` onto it open both ways. The model read no further, as P141 said; the section listed "signed the other result than its judged decision both with rulings and bare" among the known tests, which for the second gives known not to count, while the worlds without the waiver give it both ways | Read no further: none of the tests on its result applies, and the first stays a documented unknown (A293, P148) |
| Verdict marks and own rulings that cancel inside a state | As judging A290: two own rulings of one obligation can cancel inside its state in a verdict's own reach, the state and decision the same both ways there, and either alone changes what its judge signs | The verdict's marks include every own ruling of its judged decision's states (P145) |
| The port's survivors | Seven hand-applied mutants in this model's code survived every vector, the larger sets and the attack's worlds: P141 in the half pass, genesis on the bare chain of an unpinned commons, an unknown line in a verdict's own reach read as a mismatch, a block off the chain with rulings known bare, the gate without the unknown line, and the half kind's marks taking P141's verdicts or the bare rule's gate. P145 named four of their hand worlds' rulings another way, as own rulings in R | A world in the vectors for each, its ruling a set-aside of a fail or a waiver by a share revoked since, which applies in a verdict's own reach and not in R: A294 to A297 for the first five, a block below whose report differs only with the line as it is for the half kind (A298, A299, P150) |

The second implementer's questions Q97 to Q103 are settled in section 4: a verdict P141 makes unknown is read no
further (Q97), each of its block, rule and version is tested bare (Q98), one made on an unknown line is never known
false by them (Q99), every own ruling of a charter block known in force bare is named in every differing judgment,
landed ones included (Q100, judging §4), the put-back is the only bare mark of an obligation's own rulings on its state
(Q101), a verdict brings every mark of its judged decision both ways and where marks are found (Q102), and the gate's
rule is the one in force in R (Q103).

**Draft 19,** from the tenth attack on [proofs](proofs.md), which found one more known bare value the text can't
support, and the port's mutants:

| Rule | What happened | Now |
| --- | --- | --- |
| "It isn't true but for its result", among the known tests | Under `certified(1, met)`, a waiver landed `rule/main` = `met`; a judge signed `open` with genesis's rule. With rulings it is false by its rule, so it was known not to count bare: open, closed bare, marked by the waiver. In the world without the waiver it is true and counts: open. The same with `kernel` and a judge who signed version 1, and on the charter with a verdict naming genesis, the bare line's last change; landed, the block was known unmatched bare where it is matched, and proofs' checker accepted both answers. The section said its block, rule and version are tested with rulings, and that its rule and version must be the bare charter's. 5 of the attacker's 1,500 worlds with judges who sign the bare rule or version | A mismatch is a known test only where it holds on the bare line too, in its own reach; otherwise the currency is unknown, read no further, marked by the waiver; the oracle turns such a verdict over where its block, rule and version are that world's (A279, A280, P141). A rule, version or block neither charter has is known (A286) |
| Verdict marks "of each verdict whose currency differs" | Two set-asides, of a pass and a fail, cancelled in a verdict's own reach: its judged decision closed both ways, the state unmet, disputed bare. A decision that differed through the line named neither, though with either alone inert the judge would sign `open` and it would count. And where its own reach was closed with rulings and bare, but open with the line as it is, the set-aside showed only there, and went unnamed | Every verdict on the proposal true but for its result brings every mark of its own judged decision, bare and where marks are found, its states' marks included, whether or not its currency differs (A281, P142) |
| The port's survivors | Hand-applied mutants dropping the test for true but for its result, blind to the kernel version, and the unknown line's verdict marks without that test, survived the vectors; only worlds built by hand caught them | A286 holds each: a verdict false both ways by a rule, version or block neither charter has, and on an unknown line (P144) |

The second implementer's questions are settled in section 4: true but for its result is a test with rulings, and bare
the known test is that a mismatch holds on the bare line too (Q95); and a verdict that signed `closed` onto a judged
decision open with rulings and unknown bare in its own reach is of unknown currency, as the tests are written (Q96).

**Draft 18,** from the ninth attack on [proofs](proofs.md), which found the first known bare value the text can't
support:

| Rule | What happened | Now |
| --- | --- | --- |
| "Current, bare: the same, true included, except that it may have signed either result" | Under `certified(1, met)`, a pass met the obligation and a set-aside closed it; a judge then signed `open`, false with rulings. Bare, with the set-aside left out, the judged decision in its own reach is open, so the verdict said what bare computes, but "true included" kept it out: closed both ways, unmarked, though the set-aside alone decided it. The sentence also read two ways: as here, or with the verdict's truth reading only its block, rule and version, which gives open bare. The oracle couldn't see it, since in every world it built a verdict false with rulings stayed false, which the text never said; on an unknown line the truth filter of P133 dropped it too. In the attacker's 1,600 worlds, 7 decisions known bare that no honest reading supports | A verdict false with rulings only by its result has unknown currency bare where its judged decision in its own reach differs bare, and doesn't count where it is the same both ways; on an unknown line every verdict true but for its result brings its marks. Reading truth by block, rule and version alone was refused: a judge who signed `closed` onto a decision open both ways would count bare only, unmarked. The oracle keeps such a verdict as made in each world and, where that world's judged decision in its own reach isn't the one with rulings, builds the worlds again with it turned over (A275, P137) |

**Draft 17,** from the eighth attack on [proofs](proofs.md), which again found no known bare value that was false:

| Rule | What happened | Now |
| --- | --- | --- |
| "The set-aside is marked (A123)", with no rule that marks it | Under `certified(1, met)`, a set-aside of the only pass closed the judged decision, so a judge truthfully signed `closed`; a later pass met the obligation both ways. Bare the verdict counts and the decision opens, and with rulings it doesn't: closed, open bare, with an empty mark, and landed, its block unmatched, matched bare, with no marks. Nothing in the reach where it was judged names the set-aside, against guarantee 7, and the oracle couldn't see it: it compared no world with verdicts | Where a decision's sides differ, each verdict whose currency differs, in one certificate and not the other or unknown bare, adds the marks of its judged decision in its own reach, and on an unknown line every true verdict does (A268, P133). The oracle compares worlds with verdicts: in each world it builds, a verdict true with rulings signs what that world computes in its own reach (A226, P135) |
| A264's mark | With that rule, a set-aside that changes no decision with the line as it is is named where the verdict's own judged decision names it, as its truth proof does (proofs A266) | A264 now checks that the judgment with the line as it is names nothing, and that the decision names the set-aside only through the verdict |

The second implementer's questions are settled in sections 4 and 6: liveness bare, where the proposal was made and in R,
is read on the bare line (Q84); and bare first reports are those valid on the bare line in the reach of the same charter
block that fixes them with rulings, since pins stand (Q82).

Our own, while building the oracle's verdicts: a verdict re-signed only when its truth was first asked was read before
that, since currency reads what it signed first, and a block's match was fixed at admission with its verdict as signed;
each now signs as it is admitted. And a verdict of unknown currency first added only its own judged decision's marks
found with the line as it is, which kept A264's mark as draft 17 had it; a world with a fail that read what a waiver let
in, waived, left the set-aside unnamed though alone it changed the result (A268's third world), so it adds the whole
mark.

**Draft 16,** from the seventh attack on [proofs](proofs.md), which found no known bare value that was false:

| Rule | What happened | Now |
| --- | --- | --- |
| The judgment against which marks are found, for a verdict | The model read there the verdict's judged decision bare in its own reach on the bare line, against judging §4 (P124). A verdict onto a block the bare chain doesn't hold was unknown there too, so that judgment's decision was unknown, and every state's mark joined the decision's: a set-aside of a fail by a seat only a waiver set, which changed no decision, was named beside the waiver | Read there with the line as it is, as everything there is: the verdict counts as with rulings, and the decision names the waiver alone (A264, P130) |
| The known tests "and only these" | The list left out "live where the proposal was made", which "current" asks. A seat admitted after the proposal, in force both ways, signed a verdict unknown bare: by the list its currency was unknown, and beside one other such verdict `certified(2, ...)` was unknown; the model, as "current" says, knew it doesn't count: closed both ways | The list names it (A265) |

**Draft 15,** from the sixth attack on [proofs](proofs.md), its comparison, and the kernel's porter:

| Rule | What happened | Now |
| --- | --- | --- |
| A verdict unknown bare is known not to count where "its judged decision closed bare in its own reach" | A waiver admitted a seat. It reported a block on main and an honest orderer reported one on top, restoring genesis's root; a proposal made on that root was approved, and a judge signed `open` onto the top block. Bare neither block is one, so the verdict was unknown; but its judged decision bare, onto a block the bare chain doesn't hold, had no version and was closed, so the exception always fired: open, closed bare, where the record can't say | That judged decision is read only where the block is on the bare chain in the verdict's own reach, and the verdict is unknown where it isn't (A254, P123) |
| A charter verdict "in force bare with the same charter" | Read either as the block in force bare or as the same rule and version | Known in force bare, with every entry the same both ways (A255, Q72) |
| The candidates a `certified` term counts as unknown | Two readings of which tests still apply | Only the known tests listed; nothing else is read (Q73) |
| `research/verdicts/dump.py` recorded the worlds `oracle.py` rebuilds with rulings inert | The kernel's harness had to recognize and skip them | The dump leaves them out (P126) |
| The kernel's mutants of the bare line | About nineteen survived the vectors, on paths no scenario reached: the bare line keeping an event closing where a charter block on it reached it, a side judged where it stands naming its marks, a charter verdict whose block is in force bare with another charter, a walk that meets a block held only bare, and a pin's re-judgment with the line as it is | Scenarios reach each (judging A251 to A253, A255 to A257), and the dumps carry them into the vectors |

**Draft 14,** from the fifth attack on [proofs](proofs.md), the third comparison of it, and the kernel's porter:

| Rule | What happened | Now |
| --- | --- | --- |
| Bare, a charter verdict's `at` read on the bare line | Judging's draft 9 read evidence the same way, and the attack showed that moving events onto the bare line invents what they said (judging §10). A verdict signed after a change in force only through a waiver certified the charter with that change; read as certifying the bare one, it said what its judges never signed | Read as signed, and unknown bare where it was judged by what a charter ruling changed (A216, P116). A verdict under a rule or version only a waiver set is unknown bare too, no longer closed bare (A205, A206) |
| `research/judging/dump.py` and `research/verdicts/dump.py`, where several first reports name a landed proposal | Each candidate's judgment was given as draft 7 had it, the same landing both ways, open and bare false and no marks, though since draft 8 each side keeps its own landing and its marks | Each choice of report, on each side, gives the whole answer, keyed by the reports chosen; the dumps also hold the judging sim's worlds for rulings on the charter |
| A kernel lacking the version in force, and a landed proposal | The model gives a landed proposal its landing's judgment without reading the version where it stands; the porter asked whether a kernel should, rather than none. And passing over a held block on the walk landed it higher than a full kernel does | It should, and does, unless the walk meets a held block whose first reports name it: then it judges none (A240, P118) |

Our own, for draft 15: the dump's kernel that deems one charter block's decision open, to find what a kernel lacking a
version holds, kept that block in an attribute named as evidence's version is, and failed on the first world for
rulings on the charter that held evidence.

**Draft 13,** from the fourth attack on [proofs](proofs.md) and the second comparison of it:

| Rule | What happened | Now |
| --- | --- | --- |
| Bare, a charter verdict's `at` compared as it is named | Under a certified `rule/charter`, a waiver landed a note. Every later charter verdict named, as it must, the last change with rulings, which bare was never again the bare line's last change: no later charter change was in force bare, and every decision under a rule one set showed closed bare, marked by the note's waiver, which was false. Draft 13's A205 asserted it | Bare, a charter verdict's `at` is read on the bare line, as judging §4 now reads what every event names (A216) |
| An act's answer has no bare side | A seat set only through a waiver was permitted to act, and bare it has no grant; a seat removed only through one wasn't, and bare it would be. Only the line's marks said anything | An act is judged bare too: the same test on the bare line, onto the bare head (A219) |
| Bare is checked against the world with rulings inert | A verdict that signed `closed`, its judged decision open bare in its own reach, counts bare (section 4), so its block was matched bare in both models; the inert world never counts it, and disagreed with both | Only worlds without verdicts are checked against that world; verdicts' bare currency is checked by scenarios (A226). Later: in each world built, a verdict true with rulings signs what that world computes in its own reach, and worlds with verdicts are compared (P135) |

**Draft 12,** from the third attack on [proofs](proofs.md), and the owner's decision that guarantee 7 stands as written,
so that bare is computed through the charter ([judging](judging.md) §4, P103):

| Rule | What happened | Now |
| --- | --- | --- |
| Bare, a verdict's rule and version tested against the charter line as it is | Under a rule or kernel version that a charter block set only through a waiver, a verdict counted bare as with rulings, so the decision showed open bare though without the waiver it would have been closed | Bare, the rule, version and block judged are the bare line's (A205, A206) |
| Bare, the pin judged a report again under every left-out change | A left-out change in force only through a waiver unmatched a landing at its pin, with rulings and bare alike, so nothing showed that without the waiver it would have stayed matched | The bare re-judgment is the bare line's: such a change triggers none, and the block is matched bare, marked by the waiver (A207) |

**Draft 11,** from the second attack on [proofs](proofs.md):

| Rule | What happened | Now |
| --- | --- | --- |
| A bare result read the blocks below by the statuses rulings gave them (judging §4) | A waiver that landed one proposal bound its standing obligation on the next, which showed closed, closed bare and unmarked, as did its block | A block has a bare status, combined as its status is from each judgment's bare result, its pin's re-judgments included, and every bare result reads the blocks below by it (A180 to A185) |

**Draft 11.** The kernel, ported from the text and the model:

| Rule | What happened | Now |
| --- | --- | --- |
| A re-judgment nested in another, in the model | One on the chains its pin settles reads a block below, which its own first pin judges again on chains that pin settles. The model then left the outer one with no settled chains instead of restoring them, so the judged decision its verdicts sign read the set's own chain. No random world reached it | The model restores them (A143, nested). The kernel judges each report again once, when its pin is admitted, so it never nests |

Comparing the kernel with the model found nothing else: 0 differences on the worlds in section 12.

**Draft 10.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| The pin's chain only on the report's own commons | All honest: evidence read another commons whose rival the left-out change held; there it was halted, the evidence stopped carrying, and the landing was unmatched for good | Every commons as the pin settles it, where the set's own chain doesn't extend it (A143) |
| Standing obligations from the whole chain, in the judging model | A standing obligation from a block above the report bound its re-judgment. The judging model did the same in plain judging, for a report of a block with one above it in its reach whose first report was revoked; judging §7 says "below it" | The judging model, its second computation and this one take only blocks below (judging A141, A142) |
| "If the pin's chain doesn't pass through the block before, the report is unmatched" | It could never fire for a block on the chain, and the model took as the pin the first to pin any block at that height | The first pin passes through the block; a block off that chain isn't judged again (A144) |

Questions settled: an `at-block` ending in the synced set honors the set's own first reports, the report left out
(Q45); blocks below keep their statuses in the set, with standing obligations only from those below (Q47); other
commons are settled by the pin too (Q48). The comparison of draft 11 found no differences in 29,480 worlds and 5,846
re-judgments; Q49 and Q50 were settled as both implementations read them: "extend" is the pin's chain being a prefix of
the set's, a report held is any valid one, and blocks §5's "above" is any greater height, on any branch.

**Draft 9.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| Below the report, the chain is the synced set's | All honest: a halting rival below the landing, held by an unrelated change that pinned below, left the block before off that chain, and the landing was unmatched for good | The chain the pin settles (A140) |
| "Leaving the landing, and every report of its block, out" | Without a shield, a rule or version change that held one report and pinned below sank the block | Stated: any one first report; pause on a change that holds a landing and pins below it |

The comparison found no differences in 29,192 worlds and 6,228 re-judgments. This draft's fix changes the answer to
Q31: the block before is taken as the pin settles it.

**Draft 8.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| A charter block that holds a first report of the block is left out for none | An honest report for another proposal with the same change shielded the attacker's: its proposal, vetoed, landed with no verdicts, and its standing gate closed every later proposal. It worked with every charter block honest | No shield: each report is judged against what it left out (A138) |
| A137: a rival sinks a landing if it names no proposal or its maker is a judge | Neither is needed: the same proposal from a reach before the verdict, before the approval or holding a later veto, or another unapproved proposal, all sink it | Stated fully |
| A block's marks are the union | The model never computed them | `block_marks` (A135) |

The comparison found no differences in 29,323 worlds and 5,220 re-judgments. Questions settled: a pin judgment adds
marks wherever one is made, also for a report unmatched in its own reach (Q42); first reports use blocks §5's weak
test everywhere (Q43); Q44, on what shields, is moot without a shield.

**Draft 7.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| A charter block that holds any valid report of the block, or of one above it, is left out for none | A lone orderer reported the block in advance through a throwaway share and revoked it; the approved change held that dead report, so the late landing past a veto, or past the move to certification with no verdicts, was never judged again | Only a first report of this block. Later: no shield (A136) |
| `held` before unmatched, in the model | A kernel lacking one report's version said held where a full kernel said unmatched, from another report it could judge | Unmatched first, as the text says |
| "Sinking a landing takes an approved change" | Any co-orderer sank one before the pin | Stated (A137) |

The comparison, 29,579 worlds and 5,145 re-judgments, agreed but for the order of held and unmatched. Questions
settled: a first report naming no proposal is unmatched beside a held one (Q41); a block's marks are the union over its
first reports of their own and their pin judgments' marks (Q40); Q39, on what shields, is moot since draft 9.

**Draft 6.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| Synced with the last left-out block | After a race, a later veto and a checkpoint by a key holding only `order`, both without the landing, sank it, and branded an act permitted before | The last left-out block that changed an entry (A133) |
| Left-out blocks per report | A rule change that held another report of the same block still applied to this one | A shield. Later: reversed, and stated (A134) |
| `held` and unmatched at the pin | The text didn't say which comes first, across several reports | Unmatched, then held (Q36) |
| The landed judgment's marks | A block matched at its pin only through a ruling the left-out block held showed no mark | The block carries the pin's marks (A135) |

The comparison, 29,708 worlds, found only the order of held and unmatched. Questions settled: a report's validity
isn't judged again at the pin (Q35); every first report naming a proposal is judged again (Q37); other commons are at
their heads as blocks §5 gives them in the synced set (Q38).

**Draft 5.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| Judged again over what the pin knew that didn't reach the report | After an honest race with a note, anyone vetoed, failed or revoked the lone judge's share without citing the landing, and the pin unmatched it; a permitted act was recorded as uncertified by a later event | Judged as if the report's maker had synced with the charter line up to the pin (A129) |
| The same, with other commons as the pin knew them | Another commons the evidence read ticked later, by an orderer who never saw the landing, and the evidence stopped carrying | Other commons at their heads in that set (A130) |
| A repair: a judge re-signs from a reach that holds the change but not the landing | Sound, but against "cite what you hold", and the pin's maker could drop it | Gone; stated that nothing repairs it |
| A co-orderer's older report | Matched in its own reach, it showed the block matched until the pin unmatched it | Stated (A132) |

The comparison, 19,525 worlds and 3,294 re-judgments, found the model raising an error where the block before wasn't
on the synced set's chain (Q31; draft 10 takes the pin's chain). Questions settled: under a version a kernel lacks, the
block is held (Q32); the landed judgment is the report's own (Q33); other first reports of the block change nothing
(Q34).

**Draft 4.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| A pin looks only under a rule certified at the report | A lone orderer left out the change that made its rule certified, and the veto, and landed with no verdicts; the pin kept it matched | The rule at the report or at any left-out block (A126) |
| A pin compares only the rule and the version | Left out, the ending of a stolen judge's seat, or a new obligation, changed nothing at the pin | The pin judges the report again under what it left out (A127) |
| An honest flip, "land again after" | The flip can't be repaired, its change can't land again, and it un-carries the proposal: its standing obligations stop binding. A charter orderer can cause it at will | Stated, with what it means and how to prevent it |

The comparison, 19,706 worlds and 5.59 million answers, found two model faults: an act permitted to a seat made on
another branch of the charter (the seat's block must be in the reach), and a verdict shown false under a version the
kernel lacks (unknown, before anything else is read). Questions settled: a verdict counts again when a closed decision
reopens (Q24); bare, a verdict must still be true (Q25); a held first report makes the block held, and one naming no
proposal is never held (Q26); any cut, firm or not, forbids an act (Q29); on the charter the whole span adds nothing to
`at` (Q30).

**Draft 3.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| Verdicts sign the bare result and canonical marks | A key that could only give evidence passed under a share and revoked it, again and again: a waived obligation's bare state flipped, the outcome never moved, and fed to each judge, no two verdicts ever matched | Verdicts sign only the outcome; bare counting reads the bare result the kernel computes in the verdict's reach (A124) |
| The whole span, over charter blocks in the block's reach | A lone orderer left out the veto and the charter blocks that changed the rule, or the kernel version, and landed `matched`; a later checkpoint pinned it so | The pin judges such a report again (A125) |
| Genesis's list "rising, none twice" | The model took (3, 1) and (1, 1) | Refused |

The comparison of draft 2, 13,251 worlds, agreed on judgments, certificates, statuses, matches and adoption, and found
three decoding faults in the model: a charter `at` that isn't an event, a negative `kernel` or a `rule` that is neither
a digest nor none, all admitted; and a non-charter `at` that is an event id treated as a reference. Each is now as
formats says.

**Draft 2.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| Marks are the ruling ids that mark the decision | A lone holder of `waive` added a redundant waiver, or a holder of `set-aside` set aside its own junk approval, before each judge signed: no two verdicts ever matched | Canonical marks. Later: no marks (A121) |
| A rule or version compared by value | A rule changed and changed back, and the late-veto window opened again | In force across the whole span (A118) |
| The version in force from the `kernel` entry, or from genesis's first | Verdicts and formats disagreed, and two kernels split on every verdict's truth | The entry; genesis's list is every version the ledger may name |
| Any whole number may be named as the version | A mistyped version landed, and then no kernel could judge anything, the fix included | Only a listed version reads (A122) |
| An act permitted on the decision alone | Permitted on a halted commons, to a key without `order`, and to a revoked share, none of which could report it | The report must be one that could be an event (A115) |
| A kernel without the version in force judges as usual | It called a report `unmatched` that another kernel called `matched`, and an honest verdict false | It holds (A119) |
| A notice counted in ticks (O27, an idea) | Whoever orders the time commons makes w ticks back to back | O27 says so |

The second implementation of draft 2 asked twenty-three questions. These changed or sharpened a rule:

| Rule | What happened | Now |
| --- | --- | --- |
| Bare, a verdict counts only if it signed no marks | A set-aside of a pass before the judges signed left a certified decision closed both ways, unmarked | Counted bare by the bare result in its own reach (A123) |
| "The block judged in R is the charter in force" | Contradicted `at`: after a checkpoint no charter verdict could be current | The charter's last change in R |
| Adoption: "each `certified` term's rule holds" | Read as every term, it refused the "Maintainer, or judged" preset | The usual best case |
| "Would be matched", for an act | Silent on whether the report must be valid | Section 6 gives the test |
| `kernel` a free name | A rule that let only `kernel` change was adopted | Never free |

The rest were settled as the second implementation chose: the certificate is everything current, for each judgment;
verdicts cite like any event; the maker is a voice, out of the graph, apart only from the count; one maker per block;
`subjects` counts nobody in the best case; a charter verdict judges under the charter in force; a verdict naming no
rule; rule digests of the entry's content; a verdict with no chain is false; `certified` nests; `apart` is always
present in the bytes; a halted head is judged as usual for truth; which commons record acts is a convention.

**Draft 1.** Attacker:

| Rule | What happened | Now |
| --- | --- | --- |
| Adoption as judging's, unchanged | Its walk for the ends of `changes` ranges didn't go into `certified`, so a workable certified charter was refused | The walk goes into `certified` |
| An act permitted when the decision is open where the actor stands | Counted with nobody apart and on the base, while its report is judged with the actor apart on the head | Permitted when the actor's own report onto the head would be matched (A115) |
| A charter verdict names the charter in force | Any holder of `order` made a checkpoint after each round of signatures, and t judges had to sign again, for good | It names the charter's last change (A120) |
| A kernel judges only where its version is in force | No kernel of one version could follow an upgrade | A kernel implements a set of versions (A119) |
| Verdicts "count for nothing after" a change of version or rule | The model compared by value | Across the whole span (A118) |
| The late-veto window, "until the verdicts go stale" | On a quiet commons, past two vetoes and the same judges' `closed` verdicts, a lone orderer landed months later | Stated exactly (A117) |

Our own, before draft 1 was sent:

| Rule | Found | What happened | Now |
| --- | --- | --- | --- |
| A verdict counts wherever the decision is open | On paper | After the commons moved, the orderer passed on the new head itself and landed with the old verdicts, leaving out an honest fail filed there | A verdict names the block it puts the change onto (A16) |
| The orderer's verdict counts | On paper | Under `certified(*, 1, ...)` a key that orders and judges landed past a veto alone | The maker is apart (A107) |
| Bare, the verdicts that match the ruled marks count | On paper | A set-aside of a pass closed a certified decision, and the set-aside left no mark | Later: bare by the bare result in the verdict's reach |
| A certified term holds on its verdicts | Mutant | Under `any` of two certified terms, the first term's judges certified the second's rule | Each term needs its own rule |

**Rejected:**

| Idea | Why not |
| --- | --- |
| A certificate event | A new trusted object, which the kernel would have to check against the verdicts anyway |
| Verdicts as rulings counted by `count` | A verdict's meaning is the decision in its reach. Counted inside the rule it certifies, it waits on itself |
| A closed verdict as a veto, the latest of each voice counting | One judge's stale `closed` froze a decision, and the orderer could leave it out anyway |
| A false verdict isn't an event | Whether bytes are an event would depend on the kernel version, and two versions would split the group |
| Verdicts bound to every commons' head | A ticking time commons would make every verdict stale at each tick (O28) |
| A shield: one report of the block standing for all | Broken in drafts 6, 7 and 8, and a block is only as good as its worst first report anyway |

## 12. Checked

`research/verdicts/sim.py` runs named scenarios, the judging sim's scenarios and worlds on this model, random worlds
with certified rules, honest, lying, stale and copying judges, kernel version changes, ended keys and lone orderers,
race worlds for what a pin sees, and worlds for marks at a pin and in a block's marks. It checks each judgment and
status against a second computation from this text, which reads verdicts, their truth, the `certified` term, marks and
the pin's re-judgment its own way, counts by brute force, and shares only levels, lines, chains and first reports with
the model. Every figure below is from
`python research/verdicts/sim.py 400 1`, the same with seed 2, and `python research/verdicts/mutants.py 200`,
for draft 20, on another machine than draft 19's, whose Python grows somewhat different random worlds from the same
seeds, except the kernel's, which are from `cargo test` and from larger sets made by `research/verdicts/dump.py`
with other seeds, for draft 20; the kernel's are draft 21's, which it implements. Draft 21's runs, on the same machine,
gave every random world's figure as draft 20's; its scenarios and mutants are its own, and so are draft 22's, whose
runs gave every random world's figure as draft 21's, and draft 23's, whose runs gave every random world's figure as
draft 22's, and draft 24's, whose runs gave every random world's figure as draft 23's. The vectors are draft 24's: 916
worlds, 604 of them from the scenarios, none a world `oracle.py` rebuilt (P126).

Draft 25's runs, on one machine, before and after its change, are not yet in the table below, which is draft 24's.
`sim.py 400 1` holds all 206 scenarios (191 before: A630 to A632, a second form of A297, and judging's A620 to A626
run here), Q31's world, A311 and A312 changed as P255 says, and nothing in its worlds fails. Its worlds come out as
draft 24's within a few (4,231 verdicts against 4,236; 3,477 judgments against 3,479); reports judged again at their
pin rose from 148 to 160 in the random and race worlds, 83 of them under another rule, and from 340 to 411 in the
worlds for marks. `mutants.py 200`: 134 of 134 caught (132 of 132 before). One was retired, a pin judging again only
under a rule certified at the report, since that rule is gone; three are new, and thirty moved with the code into the
judging and blocks models, run here as mutants of that code. "Verdict marks gated without the unknown bare line"
survived A297, whose certified rule now stays on its proposal's span, until A297's second form, its proposal made
after the change, caught it. The vectors are to be made again with the port.

Draft 26's runs, on the same machine: `sim.py 400 1` holds all 218 scenarios (206 before: A660 to A662,
judging's A650 to A653 run here, and A143's nested form replayed on a fresh model with the upper block first, a
form of A143's row, which says so since draft 29), and nothing fails;
every figure of its worlds comes out as draft 25's, and 5 reports there were judged again in their own reach with the
blocks below as pinned. `mutants.py 200`: 134 of 134 caught (134 of 134 before): one new (round 1's D1, by A660), six
re-aimed at judging's new status and marks code, and one deleted as equivalent, argued in `mutants.py`: since a
report's judgments at its pin first read every block below as pinned outside their own memory, and keep each status
fixed there (P258), none nests in another's.

Draft 28's runs, on the same machine: `sim.py 400 1` holds all 233 scenarios (223 before: judging's A690 to A693, A697
and A698 run here, and A695 new) and nothing fails; every figure of its worlds comes out as draft 27's, and of the 5
reports there with a block below that ended otherwise at the pin, none was closed by the judgment as final alone.
Draft 26's "218 scenarios" was 219 as run: A663 came with the fix for seed 2's crash, after that text. `mutants.py
200`: 134 of 134 caught (135 before): "a nested re-judgment drops the outer one's settled chains" is deleted as
equivalent again, as in draft 26, and argued in `mutants.py`.

Draft 27's runs, on the same machine: `sim.py 400 1` holds all 223 scenarios (219 before: judging's A680 to A683 run here) and
nothing fails; every figure of its worlds comes out as draft 26's. `mutants.py 200`: 135 of 135 caught (134 before):
"a nested re-judgment drops the outer one's settled chains", deleted as equivalent under P256, is back, since a judgment
at a pin can again first meet a block below inside another's memory, and A143's replay on a fresh model catches it.

Draft 29's runs, on Python 3.12.10 with `PYTHONHASHSEED=0`: `sim.py 400 1` holds all 237 scenarios (233 before:
judging's A699 and A741 run here, two forms each) and nothing fails; at every pinned report the text reading compares only the
blocks below its own line hadn't pinned and finds the same as comparing them all, and every figure of its worlds comes
out as draft 28's. `mutants.py 200`: 134 of 134 caught, as before.

| Test | Result |
| --- | --- |
| Scenarios: A15, A16, A31, A33, A46, A106 to A140, A142 to A144, A185, A205 to A207, A216, A219, A226, A237 to A240, A245, A246, A254 to A257, A264, A265, A268, A275, A278 to A281, A286, A288, A291 to A301, A304 to A306, A308 to A314, A286's share world, judging's A180 to A184 and A290 on this model, a re-judgment nested in another, Q24, Q28, Q31, Q32 and Q36, every attack on drafts 1 to 22 and the comparisons' model faults | 191 of 191 |
| The judging sim on this model: its 186 scenarios, A141, A180 to A184, A198 to A204, A215 to A236, A247 to A253, A259 to A263, A267, A269, A270, A272 to A274, A277, A282 to A285, A289, A290, A292, A302, A303, A307 and A314 included, and its worlds, those for rulings below and on the charter included, bare against the worlds with every ruling inert | 186 of 186; 0 failures in two seeds of 200 worlds |
| Decisions, judged decisions, marks, truth and every report's match against the second computation, two seeds of 400 worlds | 0 differences in 7,172 judgments and 8,635 verdicts, 1,048 of them counted, and in every block's status and bare status. None of these worlds' lines differs bare; where one does, the second computation checks only the result with rulings, and the inert worlds check bare. A verdict read on a bare line that differs, unknown bare or not, is checked by scenarios (A205 to A207, A216, A226, A237 to A239, A245, A246, A268) and by `research/judging/oracle.py ... verdicts`, whose inert worlds let each verdict true with rulings sign what that world computes in its own reach (judging §11) |
| A lone orderer lands past a veto or fail that every other judge saw, with 0, 1 or 2 colluding judges | 312 attacks. With no other colluder, 149 tried and none landed. With one, 35 of 140 landed, with two, 11 of 23, each needing only the colluders' verdicts |
| Every ended or revoked key signing true verdicts from any reach | 162 worlds, no decision changed |
| Every adopted certified charter, its live seats cooperating and judging | 227; something could always be changed, some orderer apart |
| Race worlds: a charter change races a certified landing; several reports of one block from different reaches, a change holding one report and pinning below, dead reports through revoked shares, trailing checkpoints; then pins | 800 worlds, 278 reports judged again at a pin, 191 of those blocks unmatched, 0 differences. Chains the pin settles (A140, A143, Q31) are reached only by scenarios |
| Mark worlds: two proposals with the same change, each with its own veto and set-aside, one named by a co-report of the block (A134, A138); a veto or fail the landing left out, set aside after it by a key that never saw it (A135); an obligation a left-out block added, waived the same way; the ruling held by a later left-out block or only by the pin | 800 worlds, 668 reports judged again at a pin, 327 of those blocks unmatched, 302 blocks with marks, 222 whose bare status differs from their status, 0 differences, in bare statuses too |
| The kernel against the model, draft 24, its `vectors/verdicts.json`: 916 worlds, 604 from scenarios and 83 on a kernel lacking a version. The dump records none of the worlds `oracle.py` rebuilds, so the comparison skips none. Each query's view is first asked every proposal at other heights, landed and as a judged decision (P157) | 0 differences in 15,527 events, 1,753 verdicts, 16,916 judgments, 2,000 verdicts counted, 203 re-judgments at a pin with 28 marks, 281 block marks, 1,788 bare statuses and 15,725 acts; 603 queries read a line that differs bare, and 2,275 bare values are unknown. The kernel now judges a first report naming another commons' proposal nowhere (section 6, P158): `Ledger::report` stores no judgment or closure of it and holds it under no version, with rulings or bare; a landing at it is none, so no block's marks or closure read it; and a pin's re-judgment skips it. Before, the draft 23 kernel differed on these vectors on 9 values, all in A314's six worlds: the block's marks (five), its re-judgment at the pin, and under a lacking version its status, bare status and report, held; every other world gave 0 differences. On draft 23's vectors, 910 worlds, 598 from scenarios and 82 on a kernel lacking a version, it gave 0 differences in 15,447 events, 1,749 verdicts, 17,019 judgments, 1,996 verdicts counted, 223 re-judgments at a pin with 35 marks, 288 block marks, 1,763 bare statuses and 15,812 acts. Against draft 22's vectors, 906 worlds, the draft 21 kernel differed on 609 values in 57 worlds: judging's scenario worlds, run twice on this model; A279's two worlds (`verdicts counted`: the bare certificate now over the bare rule's terms, P153), A298, A299's two, A301, the first world of A304, A305 and A308 (the share revoked), A306's two (certificates), A309 and A310's three; and 26 random worlds for marks and for rulings on the charter: decision, state and block marks, and in some certificates. A304's, A305's and A308's second worlds passed on it. |
| The same, 9,619 worlds, regenerated with draft 24's model: two seeds of 300 random, race, mark and charter worlds, two of 500 of judging's worlds for rulings below on this model, and two of 1,500 of its worlds for rulings on the charter alone; 6,773 of their queries read a line that differs bare: every refusal and hold, line, chain, status, bare status, level, judgment, judged decision, truth, counted verdict, re-judgment at a pin, block's marks and act, bare too | 0 differences in 241,355 events, 527,799 levels, 14,417 verdicts, 248,408 judgments, 13,947 verdicts counted, 1,364 re-judgments at a pin, 4,801 block marks, 34,387 bare statuses and 225,508 acts; 33,861 bare values unknown. Draft 23's sets, 9,599 worlds, gave 0 differences on the draft 23 kernel, in 241,081 events and 224,958 acts. With that kernel, the same on 2,382 worlds from the nesting fuzzer's generator (`nest13.py`: the cancel kit at a random depth below, in verdicts' own reaches and on the charter line; its pin layer leaves no report judged again at a pin), dumped as the vectors are, on which the draft 21 kernel differs on 4,793 values; and on rounds 10 to 12's attack worlds, 4,943 on this test and 6,002 on judging's: 0 differences. Draft 23's test, asking each view other heights first, gives every figure of the larger sets and the nesting worlds as before, and 0 differences |
| Rulings left out one at a time, round 13's nesting worlds (`nest14.py`: judgments again at pins, charter lines that differ bare or go unknown, forks read at every leaf, charter verdicts made after their landing), against the inert worlds and, with `check13.py`, against every judgment a proof shows ([judging](judging.md) §11) | The attacker's 7,800 worlds and draft 23's 2,400 and 200 at earlier views: every waiver and set-aside whose removal alone flips a differing result is in its mark. Through the kernel, the attacker's 3,768 and draft 23's 600, with forks forced in 100: 0 differences. Two rulings that matter only together, through a rule neither line holds, are A311's, which the promise leaves out (judging §9, P156) |
| Mutated kernel, draft 18: the eight of [judging](judging.md) §11's 23 hand-applied mutants that change verdict marks | 4 caught: marks from only those counted with rulings and not bare, from no verdict of unknown currency, or from none on an unknown line, and full and half marks swapped. Marks on a judged decision recurse until the tests abort. 3 survive: the union `a \| b \| u`, equivalent as `mutants.py` argues; and two no world reaches, dropping those counted with rulings and not bare, and every verdict on an unknown line however its truth |
| Mutated kernel, draft 19: the 11 of [judging](judging.md) §11's 28 hand-applied mutants in this model's code | 7 caught, by A275 and A278: a verdict false by its result never counting bare, counted by its judged decision, its currency unknown though that decision is closed bare or the same both ways, its truth's open read bare, only true verdicts' marks on an unknown line, and marks without those counted with rulings and not bare. 4 survive: the test for true but for its result dropped, or blind to the kernel version, and the unknown line's marks without the truth test, which worlds built by hand catch; and the half pass not skipping a verdict known not to count, which no world reaches. Draft 20's vectors reach all four: A286's three worlds and A279's world with version 3 the first three, and A281's fourth world the half pass, which there names a set-aside that changes no result (P144) |
| Mutated kernel, draft 20: the 28 of [judging](judging.md) §11's 40 hand-applied mutants in this model's code | 21 caught, round 10's three by A286, A281's fourth world and A279's version 3. 7 survive the vectors, the larger sets and the attack's worlds, none equivalent, each with the world that would catch it: P141 in the half pass too, where a voice of unknown currency there could make a count and the half judgment has marks to show; the bare test reading genesis as on the bare chain of a commons the bare charter doesn't pin, under a verdict that signs no rule on a commons only a ruling added; an unknown bare line in a verdict's own reach read as a known mismatch, under a verdict made after the line went unknown and false with rulings by its rule; a block off the chain with rulings read as known bare, under a verdict onto a block only the bare chain holds, its report valid bare only; the gate without the unknown bare line, where a ruling left the rule with rulings with no certified term; and the half kind taking P141's verdicts, or reading the bare rule's gate, which differ only through a block below whose landing differs with the line as it is and not bare, reaching an obligation that binds one way only through it |
| Mutated kernel, draft 21: the 7 of [judging](judging.md) §11's 25 hand-applied mutants in this model's code | 6 caught by the vectors: verdict marks as before, without the own rulings that change nothing (A300); the bare certificate by voices, or unknown only where a voice is, as draft 20's (A291); and each of the three kinds of verdict of unknown currency left out of the certificate's test, a P141 verdict (A279, A280, A293, A296), one false only by its result (A275, A291) and one of unknown currency otherwise (A205, A301 and others). 1 survives everything, as its model mirror does: a block's marks with the line as it is taking its pin's re-judgment bare, which needs a pin's re-judgment that differs only with the line as it is, reading below it a report that brings a verdict's share-made ruling (A299's shape, under a pin) |
| Mutated kernel, draft 22: the 11 of [judging](judging.md) §11's 40 hand-applied mutants in this model's code | 8 caught by the vectors: the closure without the verdicts its rule reads (A304); verdict marks, and a pin's re-judgment's closure, one deep (A304, A310); a block's marks with the line as it is taking its pin's full re-judgment, draft 21's survivor, alone or with the closure (A310); and the bare certificate over the terms of the rule with rulings, only for those terms, or none past the bare rule's last term (A279, A306). 3 survive: a block's closure with the line as it is taking its pin's full re-judgment, equivalent, since that closure holds the half one's; and a judged decision's sides read as judgments rather than judged decisions, or its landing's memory kept without the difference, which reach an answer only through a charter verdict on a proposal landed in its own reach, read on a forked line where it hasn't landed |
| Mutated kernel, draft 23: five of the nine survivors of draft 22's port that no world reached, re-run on these vectors and test ([judging](judging.md) §11) | All caught: the line closure from the charter block admitted last (C17) by A313; a landing's memory kept without whether it is a judged decision (C16) and a landed mark without its sides' closures (C22) by A312's second world; a judged decision's sides read as judgments (C19) by both of A312's, so the draft 22 row's last two survivors are caught; and the blocks-below memory kept without the height (C15) by the test's asking other heights first, 43 differences in 11 worlds |
| Mutated kernel, draft 24: the 9 hand-applied mutants of the port of section 6's report naming another commons' proposal ([judging](judging.md) §11) | 6 caught, five by A314's worlds here: the change undone, the report judged again at its pin, its landing marking its block, it held under a lacking version, and the test for another commons inverted; its block `uncertified` is caught by judging's A314 world. 3 survive the vectors and the larger sets: one equivalent, its judgment stored where nothing reads it, and two no world reaches, it held bare where its line differs bare, and its landing judged with the line as it is |
| Deliberately broken models caught | 132 of 132. Draft 24 added three, each caught by A314: a report naming another commons' proposal held, judged again at its pin, or marking its block; the first was the proofs model's, and proofs draft 4 had deleted the other two as equivalent, arguing that judgment has no version. Draft 23 added one, caught by its scenario: verdict marks gated by any rule a charter block on the line's path sets, which names A311's waiver; A299's worlds with a later proposal fail under it too. Draft 22 added six, each caught by its scenario: verdict marks, a block's every mark and the line closure of their judgments' own part alone, one deep (A304, A305, A298), a pin's re-judgment's closure its own part alone (A310's third world, where only the re-judgment on chains the pin settles reads a verdict), a closure without the verdicts its rule reads (A304), and a landed judgment's closure without its sides' (A309); and it deleted one as equivalent, verdict marks without the judged decision where marks are found, whose closure the full judged decision's holds. Two of the earlier drafts' survived a first run, the closure naming the share's waiver of A298 and A299 through the report's verdicts: the half kind's verdict marks taking P141's verdicts, or the bare rule's gate, now caught by A299's third and fourth worlds, a later proposal whose state takes the block's marks with the line as it is. Draft 21's survivor, a block's marks with the line as it is taking its pin's full re-judgment, is caught by A310's second world. Draft 21 added ten, each caught by its scenario: verdict marks without the own rulings of their judged decision's states that change nothing (A300), a block's every mark without its judgments' own rulings (judging A290 on this model), the bare certificate unknown only where a voice has no verdict that counts (A291), and the mirrors of the port's seven survivors in this model's code: genesis on every bare chain (A294), an unknown line in a verdict's own reach read as a known mismatch (A295), a verdict onto a block off the chain with rulings known not to count (A296), P141 in the half pass (A298), the half kind's verdict marks taking P141's verdicts (A299's first world), the gate without the unknown line (A297), and the half kind's gate on the bare rule (A299's second). Three of the earlier drafts' survived a first run, P145 naming their rulings as own rulings in R: verdict marks without their judged decision's states, or without it where marks are found, now caught by A300 and A301, whose rulings, made by a share revoked since, apply in a verdict's own reach and not in R; and a block's marks with the line as it is taking its pin's re-judgment bare, which A257 no longer tells apart and no world yet does: it needs a pin's re-judgment that differs only with the line as it is, reading a block below whose report brings a verdict's ruling that applies nowhere else, as A299 builds without a pin. It is not equivalent, and is the one survivor. Draft 20 added fourteen, each caught by its scenario: a verdict false with rulings by its block, rule or version known not to count bare, or unknown though false both ways (A279), its rule, version or block not compared on the bare line (A286, A279's version 3, A280's second world), verdict marks of true verdicts only, of every verdict however its truth (A275, A286), of none false with rulings only by what a ruling changed, only under a rule with a certified term with rulings (A279's last world), under any rule (A288's second world), without their judged decision's states (A281), without it where marks are found (A281's third), and a verdict false only by its result unknown where marks are found (A281's fourth). Two of those survived a first run, under any rule and the last, and so did a rewritten one of draft 18's, reading only the judged decision where marks are found; each now has a world (A288's two, A281's fourth). It rewrote three whose code moved, deleted one of draft 18's whose code went, and draft 19's two of the verdict marks went with theirs. Draft 19 added five, each caught by its scenario: a verdict false with rulings only by its result never counting bare, its truth read by block, rule and version alone, and its currency unknown though its judged decision is the same both ways (A275's first and fourth worlds), only true verdicts bringing their marks on an unknown line (A275's third), and a verdict counted with rulings and not bare adding nothing (A278); it rewrote six whose code moved. Draft 18 added four, each caught by its scenario: a differing decision naming no verdict's own reach (A264, A268), a verdict of unknown currency bare adding nothing, or only its own judged decision's mark found with the line as it is, and none added on an unknown line (A268's third and fourth worlds); it deleted a fifth as equivalent, every verdict counted either way adding its own reach's mark, argued in `mutants.py`: one counted both ways signed `open` onto a decision open bare in its own reach, whose mark is empty; and it rewrote one whose code moved. Draft 17 added two, each caught by its scenario: the judgment with the line as it is reading a verdict's judged decision on the bare line (A264), and an unknown verdict from a voice not live where the proposal was made counted as unknown (A265). Draft 16 added four, each caught by its scenario: a verdict's judged decision read onto a block the bare chain doesn't hold (A254), a charter verdict known where its block is in force bare whatever charter it holds there (A255), a kernel lacking a version passing over a block held only bare (A256), and a block's marks with the line as it is taking its pin's re-judgment bare (A257), which survived a first run while A257's set-aside was also an own ruling of the later proposal's obligation, and was caught once it no longer was. Draft 15 added eight, each caught by its scenario: a verdict judged by what a ruling changed counting as signed, or known (A205, A216), every verdict unknown (A123's scenario, which reads its result), one whose currency is unknown counting for nothing, or leaving a count unknown though all would fall short (A205, A238), a re-judgment at a pin whose result is unknown unmatching (A245), and a kernel lacking a version passing over a held block that names the proposal (A240); it retired draft 14's mutant reading a charter verdict's `at` as named, which is the rule again, rewrote nine of the term's and the pin's for three values, and deleted, before its run, one reading a verdict's own bare result in the half mode on the bare line, since the model now reads one bare result there. Draft 14 added two: a charter verdict's `at` read bare as it is named, and an act permitted bare to a seat only a ruling set, each caught by its scenario (A216, A219). Draft 13 retired five that judging's model now holds and runs with its own mutants, and added five of the bare line: verdicts current on the rule and version with rulings, a charter verdict naming the last change with rulings, a left-out change in force only with rulings judged again, the version with rulings, and a charter block's maker among its judges. Two of those survived a first run and now have scenarios (A205, A207); the last, and draft 12's bare status reading the pin's re-judgments with rulings, which the bare mode no longer reads, were deleted, argued in `mutants.py`. Two of draft 12's survived a first run, reading the blocks below by their ruled statuses and leaving a one-way obligation unmarked, because only the judging sim's scenarios reached them; they now run on this model too, and are among those retired to judging. Acts, kernels that lack a version, decoding and parts of the pin's rule, a re-judgment nested in another among them, are caught only by scenarios. Mutants of rules later drafts removed were retired with them. Six more changed nothing and were deleted: a cut that includes the verdict (the judged decision reads no verdicts), counting only where the judged decision holds (the decision implies it), `certified`'s own depth check (its rule is checked deeper), verdicts as sponsors (no ruling has that action), bare matching on the ruled marks (bare reads only the bare result), and the shape check of a `kernel` entry (the list checks it again) |
| Cost: the busy world of `cargo run --release -p sim --bin cost`, Ed25519, one core | 20,000 events: 3.5 seconds to admit, 0.02 to judge every proposal, 255 MB at most. 80,000: 15.7 and 0.09. Both grow about in proportion to the events ([formats](formats.md) §10) |

`research/judging/sim.py` and `research/blocks/sim.py` still pass unchanged: this model loads the judging model into a
private copy and teaches five of its plain functions, and its list of names never free, the new term there. As before,
the worlds depend on Python's hash order, so `sim.py` and `mutants.py` fix it, and runs repeat exactly.

**What the model simplifies,** so a kernel's own tests must cover it:

| Rule | The model |
| --- | --- |
| `verdict` on every name the proposal changes | Holds the action on every name |
| A kernel judges nothing under a version it doesn't implement | Versions are labels, judged alike. A model built with a set of versions judges no decision under others, gives a report it can't judge the status `held` and a verdict an unknown truth, and refuses, rather than holds, a charter block it can't judge |
| Genesis's list of versions | A model parameter, 1, 2 and 3 unless given |
| Rule digests, block ids, `at` | Hashes of Python values; a charter `at` is an event index |
| The chains the pin settles | Forced for the one judgment, with its own memory, and restored after a re-judgment nested in it. The kernel judges each report again once, when its pin is admitted |
