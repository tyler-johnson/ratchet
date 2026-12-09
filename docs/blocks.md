# Blocks and the charter

Status: draft 10. Proposed as normative. Draft 1 chose between rival charters by counting votes, and a review
broke all its promises. Draft 2 stopped choosing, and two more rounds closed smaller holes. Section 9 lists them.
Draft 5 makes two edits [proofs](proofs.md) §13 asked for: first reports are fixed by the first charter block that pins
a block of their commons at their height or above, as the models and the kernel read it (section 5), and an outsider
checks what follows a trusted block with proofs (section 8). Draft 6 makes a report answer for the charter its maker
didn't read: at its block's first pin, every first report that left out a change of an entry is judged again as if
its maker had read the line, whatever the rule (section 5, P250). Drafts 4 to 5 did this only under a `certified` rule
([verdicts](verdicts.md) §6), so an orderer whose key hadn't signed since `rule/main` was tightened landed one
approval, matched and final (round 4 of the strength report, H2). A decision also holds every rule in force on its
proposal's span, as an obligation does ([judging](judging.md) §2 and §7, P251). Draft 7, from round 1 on draft 6:
at its first pin a report reads the blocks below by their statuses as pinned, in its own reach where one reads
otherwise and in its synced set, so that a status is final at the pin and computed from the blocks below as pinned
(section 5, P256); and a kernel keeps each judgment made at a pin, and each status fixed there, once made (P258).
Draft 8, from round 2 on draft 7, withdraws P256: a report's judgments read the blocks below as the set they are made
in has them, so a pin only closes, and nothing a key signs after a landing frees or sinks it, except through a charter
block the report left out (section 5, P262). Draft 9, from round 3 on draft 8, restores P256's closing half: at its
first pin a report is also judged in its own reach with the blocks below read as final, wherever one reads otherwise
there, and it is matched only if every judgment made of it is open, so a pin only closes (section 5, P265). A block
below that ends matched can then sink a landing above it at that pin, a liveness limit (section 8, P266). Draft 10,
from round 4 on draft 9, which broke no safety promise, names a first report of a block below added after a landing as
such a limit too (section 8, P270), and compares only the blocks below that a report's own line hasn't pinned (section
5, P271). Modeled; not yet built.
The bytes are in [formats](formats.md).

## 1. Promises

1. Whatever any key does later, a charter block that a record stands on stays, and means the same.
2. A key that has been ended or revoked opens nothing on that record, by backdating or otherwise. It can close
   something only if someone still standing, who could have done the same, cites it. At most it takes back what its
   own events had opened and nothing has yet landed or pinned.
3. What closes something where a charter block reached it closes it for good on that line. Before that, it stays
   closing while anyone else who could have done the same, and still stands, has cited it.

They need no clock, no server and no consensus. Section 8 says what's given up.

## 2. Lines

**A charter block is an event,** and its id is the event's id. It names the charter block before it.

> **An event's reach holds at most one line of charter blocks.** An event that reaches two that don't follow
> one another isn't an event.

So rivals never meet inside anyone's reach. Two charter blocks on one block are a **fork**: two lines that
share a past, and nobody's events can stand on both. The kernel never chooses between them. A member stays on
the line they've built on, which is what they already know. Nothing signed later, by any key, can move them.

- **The charter in force** in a reach is the last charter block in it. An old one can't be cited.
- **A set of events** is judged on one line: the events whose reach holds only blocks of that line. Given
  events from several, a kernel reports the lines, and where they parted.
- **Two blocks by one key on one block** prove that key forked the group.
- **Whoever is fooled onto a rival line** rejoins by signing again from their last event on the true one.

This is the same thing as leaving (guarantee 10). What a group calls its ledger is the line it follows.

## 3. The charter

A charter block is **valid** when all this holds in its own reach, itself left out. An invalid one isn't an
event.

| | |
| --- | --- |
| Place | `prev` is the charter in force there |
| Signer | Its grant covers `order` on the charter, no share on its path has an `at-block` ending, and **no cut drops it** (section 4). A branched chain is no bar: the decision is what opens things, and a key that branches must be able to order its own ending |
| Change | Empty, naming no proposal, or exactly that of a proposal whose decision is open there ([judging](judging.md) §7: among the rest, the proposal is full, so a proposal whose author's chain branched opens nothing, though a branched signer is no bar, P396) |
| Content | It applies to the charter before it and gives `root`. If it changes anything, the result can be adopted |
| Pins | Section 5 |

- **It is judged by the charter before it,** once, when it's made. Nothing later changes it.
- **An empty block is a checkpoint.** It needs no decision. Its reach becomes part of the line. **Make one
  after revoking a key that held `order` on the charter**: until then, that key can still extend the line.
- **Can be adopted** means every `seat/`, `commons/`, `rule/` and `ended/` entry reads; no commons is removed;
  `rule/charter` is there; at least one seat holds `order` on the charter, at least one holds `propose` there, and
  at least as many hold `rule` there as `rule/charter` asks. Those may be different seats. It looks only at the
  charter's text. With the rule language, the last condition becomes "its rule could open some change", which also
  reads the sponsorship graph ([judging](judging.md) §7). A charter that sets `sealed` skips this, and after it only `ended/` entries can be set.
- **A proposal is carried out once.** Its decision is closed on a line where some charter block makes exactly its
  change and the proposal hadn't seen that block. A change that sets a name to what it had, or names one twice,
  doesn't read.
- **A decision takes effect after its block.** A seat can vote on its own ending.

**Seats.** Setting `seat/<name>` ends the seat that was there and makes another, with a new id, even if the
content is the same. Removing the entry ends it. A seat's id is the charter block that set it and its name. The
first event under a seat must reach that block, or it isn't an event.

**Ending a seat** is a cut by that charter block (section 4). It honors everything in the block's reach.
**`ended/<name>`** is another cut, for a stolen key. It names the id of a seat this block or an earlier one on
the line ended, and the events it honors on each chain. It may come later, when the theft is found out. It must
be under that seat's own name, list each grant once, and name for each an event on that grant's chain, or the block
is invalid. It stays a cut whatever the entry says later. An `unshare` that names an event on another chain isn't
an event.

## 4. What an event is worth

This replaces the levels in formats section 4.

**Cuts.** A cut on a grant is a revocation of it, the ending of its seat, an `ended/` entry for it, or an ending
by block. A cut **drops** every event done under its grant, or under any grant below it, that it doesn't honor.
A cut never drops the charter block that makes it. Running past `max-events` isn't a cut: such an event isn't
covered. Every event signed under a grant counts toward its `max-events`, by its `seq` on the grant's chain: its
proposals, its `ratchet.name` and `obligation` events, and the shares it makes (decisions P438).

**Honoring** an event on a chain honors those before it on that chain, and the share events on its path up to the
seat, so that honored work has something to stand on.

**Firm.** A cut is firm unless it is a revocation that a firm cut drops. **A revocation that isn't firm takes away
opening, and nothing else.** It settles no fork, ends no halt and erases nothing.

| Level in R | When |
| --- | --- |
| **Full** | Its grant covers it. The share it's under is full. No cut in R drops it. On its chain, no two events that no firm cut drops share its `seq` or an earlier one |
| **Closing** | Its grant covers it, it isn't full, and either it was full or closing in the reach of some charter block on the line, judged there; or, for each **firm** cut that drops it, it hadn't seen the cut and was cited |
| **None** | Otherwise |

- **Covered** means its grant was made properly, all the way up, and includes the act.
- **Seen a cut** means having in reach what makes it: the `unshare`, the charter block, or for `at-block`, any
  of the block events that make it.
- **Cited, for a cut:** another event in R reaches it, has seen nothing else that makes the cut, and is either the
  charter block that makes it, or all of these: dropped by no firm cut, not under the cut grant or below it, within
  its own grant's limits, and **done under a grant that could have done the same.** So citing lends no one power
  they lack. A citer that branched still counts.
- **Equivocation is closing,** not a cut, and needs no citation.

## 5. Other commons

A block on another commons says that the world moved. Its id is the digest of commons, height, previous id,
new root and outside id, so several observers can report one block.

A block event is **valid** when its signer holds `order` on that commons and is full in its own reach, and no
share on its path has an `at-block` ending; it builds on that commons' head there, which isn't halted, or reports
a block already on the chain there; and its change applies and gives its root. Any other block
event has no effect. A block's change is read from a valid event.

**Pins.** Every charter block names a block of every commons in the charter it makes, and of no other: a pin of a
commons that charter doesn't have is refused `charter` (P394). A new commons is pinned
at genesis. **A pinned block is final.** A pin must be
the last pin, or a block backed in the charter block's reach with the last pin below it. A block is **backed**
in R when some valid event for it, or for a block above it, is full in R.

**The chain** in R starts with the last pin and what's below it. Then, at each step, take the backed blocks
built on it. A block backed but for revocations that aren't firm is a rival, and doesn't extend the chain.

| Backed blocks, and rivals | Then |
| --- | --- |
| More than one, together | The commons is **halted** there, until a charter block pins one |
| One, backed | It's next |
| Otherwise | That's the head |

- **A block stands while someone who may order still stands behind it, or once it's pinned.** If an orderer's
  key turns out to be stolen, what only it reported comes undone, and another orderer can report it again
  under the same id.
- **Former orderers can't touch it,** all of them together included: what they sign after their end is never
  full.
- **One bad orderer can halt it,** until the charter pins and removes them. It can't change what's pinned.

**First reports** of a block are the valid, full events for it that hadn't seen another valid, full event for it.
Once a charter block on the line pins a block of its commons at its height or above, on any branch, they're the ones
in the first such block's reach, itself left out, judged there, and don't change again. Before, they're those in R. A
revocation that isn't firm doesn't remove one.

**Status.** A block is `matched` if it has first reports and all of them were matched, in their own reach and, where
its first pin judged them again, there too; `uncertified` if it has some and none named a proposal; and `unmatched`
otherwise. A report is matched when it names a proposal for exactly that change and that decision is open in its own
reach, itself left out, as of the block before.

**At its first pin, each report answers for what it didn't read.** A report's reach is its maker's choice, and an
orderer whose key hasn't signed since a charter change is judged in its own reach under the charter before it: an
easier rule, an obligation not yet added, a seat not yet ended. So:

> The block's **first pin**, the first charter block on the line whose pinned chain of the commons passes through the
> block, **judges again** each first report that names a proposal of that commons and **left out** a charter block
> that changed an entry: one on the line after the one in force in the report's reach, and before the pin, that doesn't
> reach the report. It is judged as if its maker had also cited the last such block: over the report's own reach and
> that block's, as of the block before, with chains as the pin settles them. It is matched only if it was matched in
> its own reach and its decision is open there too. This holds whatever the rule.

> **At its first pin, a report also answers for the blocks below as they end** (P265). Read **as final**, a block below
> it on the chain the pin settles has its status and first reports as fixed at its own first pin (which may be a
> checkpoint the report left out). Wherever one reads otherwise as final than in the report's own reach (its status,
> its first reports, or its bare status, on the bare line or with the line as it is), the pin judges the report again in
> its own reach, as of the block before, with every block below read as final. Its synced judgment reads them as final
> too. **A pin only closes:** a report is matched only if every judgment made of it is open, in its own reach as made,
> at the pin with the blocks below as final, and in its synced set.

In its own reach as made, a block below has its full status in that reach: where that reach's line already holds the
block's first pin, its status there. Each judgment reads the blocks below three ways: a matched one's standing
obligations bind it, a matched one that makes its change carries its proposal out, and a landing keeps the judgment of
the report that names it ([judging](judging.md) §7).

**Only the blocks below that the report's own line hasn't pinned are compared** (P271). A block below at or under the
last pin of its commons on the line in force in the report's reach is final there, at a first pin that the pin's line
holds too, and the report's own reach reads its status, first reports and bare statuses there; so it never reads
otherwise. Where the report's own line isn't on the pin's line, every block below is compared. So the test costs, at
each report's first pin, one comparison per block below it that its own line hadn't pinned, each reading a status the
report's own judgment reads or one a pin fixed and kept: none on a commons pinned after each landing, at most k - 1 per
report on one pinned every k landings, where comparing every block below cost H(H - 1)/2 over H landings (3,160 at
H = 80, round 4's C1). Where landings keep building on blocks they hold unpinned, the walk is as deep as they built:
judging A653's stack, with no pin in any landing's reach, compares n(n - 1)/2 while its judgments at pins stay 3n - 5.

- **A status is final at its block's first pin.** Everything it reads is fixed there: the report's own reach, the
  left-out block's, the chains the pin settles, the first reports, fixed at the first charter block that pins the
  commons at that height or above, and the blocks below, each final at its own first pin, at or before this one. Bare
  it is read the same way, on the bare line and with the line as it is (judging §4's two bare readings): the same
  sets, each judgment by its bare result.
- **Leaving out a pin escapes nothing.** A block below that is final and matched binds a landing above it with its
  standing obligations, and carries out its proposal, at the landing's first pin, whether or not the landing's reach
  held that block's pin or every report of it, and whoever made the landing, with whatever key (judging A690 to A692,
  verdicts A695).
- **Nothing at the pin frees.** A block below that ends unmatched doesn't free a landing its standing obligation closed
  in the landing's own reach (judging A651, A681, A682). One that ends matched can close a landing it didn't bind there,
  a revocation signed after an honest landing included (judging A680), and so can one that ends with another first
  report than the landing's reach held: a report of it added after the landing, from the reach before its first report,
  naming another proposal for the same change with a standing obligation, binds the landing with that obligation
  (judging A699). Both are liveness limits, as a race with a charter change is (section 8, P266, P270). A landing is
  provisional until its first pin; propose again.
- **What a key signs after a landing** changes its block's status, until the block's first pin fixes its first reports,
  only through those first reports: another first report of it, or a revocation of one (section 8, judging A697). At
  the pin, a left-out charter block that changed an entry and the blocks below as final can only close it, and the
  blocks below end as their own first reports do, so another first report of one, or a revocation of one, signed after
  the landing, can close the landing too (judging A680, A699).
- **Each report answers for itself.** Another report of the same block that read the change shields none that didn't.
- **Checkpoints add nothing to the synced set.** A checkpoint changes no entry, so it never triggers a synced
  judgment, and one after the last left-out change is not read there. It may still be a block below's first pin, where
  that block is final.
- **Before the pin, a status is provisional;** at it, it is fixed, and later blocks change nothing. A block off the
  chain its pin settles has no first pin and isn't judged again.
- **Unmatched at the pin** means what `unmatched` always means. The block stays on the chain and its change stands:
  authority decides outcomes, never facts, and the record says honestly that it wasn't matched. It carries nothing out.
  Propose again whatever depended on it.
- **What counts against it** is what the report's own reach and that left-out block held, and the blocks below as
  they end. A veto that came after the landing counts only if that block held it; a revocation, only if that block held
  it or it changes how a block below ends.

The details, which chains the pin settles and what the synced set holds, are in [verdicts](verdicts.md) §6, and hold
whatever the rule. Judging §7 says what the decision reads there: every rule on the proposal's span.

**A kernel keeps what a pin fixes** (P258). Each judgment at a pin is kept under its report and its pin; each status,
under its block and the first charter block on the line that pins its commons at its height or above. Both are the same
in every reach on the line that holds that block. A kernel and a proof's checker must keep them: a judgment at a pin
reads the statuses of the blocks below in its synced set, each of which may be judged at its own pin, and without keeping
them that nests, exponentially in the number of stale landings stacked (41,553 judgments for ten in round 1's world);
kept, each is made once. The promise is a constant number of judgments per report and pin. Counted as the judgments at
pins made, once per reading (with rulings and bare apart), judging A653's stack of n landings, whose world
[scenarios](scenarios.md) writes out, makes 3n - 5; any count that keeps each one once is constant per report and pin,
and linear in n (P269). Finding which reports to judge again with the blocks below as final takes comparisons too,
bounded above by the blocks below that each report's own line hadn't pinned (P271).

**A proposal is carried out once:** its decision is closed while some `matched` block on the chain makes exactly its
change and either the proposal hadn't seen that block reported, or a first report of that block names the proposal
(added by [judging](judging.md) §7; the blocks model has both clauses since draft 9, A694). A judgment reads "matched"
as it reads every block below: in its own reach as made, and at the pin as final. So a proposal that a final matched
block carried out is not carried out again by a later block, from a reach where that block looked unmatched (A696,
judging A692).

## 6. Endings by block

`at-block` names a commons and a height. It cuts in R as soon as any valid block event at that height or above,
that no firm cut drops, is in R, standing or not. So a halt brings no ended share back. Once a charter block on the
line pins that height, those in its reach that nothing firm dropped there cut for good.

It honors **what every first report at that height had reached**: of every block at that height, or once it's
pinned, of the pinned one. If there are none, it honors nothing. It fails closed, so a share with an end should
have its work cited before the tick by **every** orderer who ticks, or there should be one.

**It is settled once its tick is pinned.** Before that, revoking or ending, with an `ended/`, the only orderer that
reported a tick can undo it.

**Time is a commons.** Its orderers are whoever the charter trusts for it, and a block is a tick. The kernel has
no other notion of time, so `at-time` is gone.

## 7. Advice: when to pause

A kernel can't see what a charter block's maker left out. A member often can. Before building on a new charter
block, look at everything held on the line of the block before it, and **pause if any of these is so**:

- its maker is cut, or has branched;
- its decision isn't open, or was carried out before;
- it pins a block not on the chain, or whose status differs;
- another block has the same `prev`;
- it ends a seat without having reached that seat's revocations;
- it leaves too few seats able to act, counting out those whose chains have branched.

Pausing means asking, and if need be going on from the block before. It is never a kernel rule, so no judgment
depends on it. In the model it flags every attack by a lone orderer that the review found. It also paused on 2.3%
of charter blocks in the model's honest worlds, mostly over pins that lagged.

Also: don't cite what is worth nothing to you. Have **one** designated maker of checkpoints. Order the charter
with a share, keep the seat's own key offline, and use that key only to share and revoke. After an accidental
fork, redo lost work only from an event that cites the true line's charter block.

## 8. What's given up, and what's left

- **Which line is the group's is something you know,** not something computed. A newcomer learns it from
  whoever admits them. An outsider needs one block they trust, and can then check everything after it with proofs
  whose line holds it ([proofs](proofs.md) §5). Shown
  two lines, the kernel can say how many seats went on along each, as information.
- **Whoever may order the charter can fork it.** So give `order` there to few keys, best to one at a time, or
  use a transport that takes one winner. Two honest orderers who don't see each other also make a fork. In the
  model, one such fork put 22 of 33 events off the other line.
- **What a charter block reaches is its maker's choice.** One orderer can leave out a veto or a revocation. A
  rule that matters should ask for verdicts from several keys with a `certified` term ([verdicts](verdicts.md)),
  each judged in its own reach: leaving an event out then takes that many judges who signed without it. Under other
  rules, and against the late-veto window, section 7 is the defense.
- **One live orderer of another commons** can halt it, or make an unpinned status worse, and it shows who did.
- **Former orderers can always fork from where they were.** Nobody need follow.
- **A thief with `order` on the charter** can extend it until a checkpoint is made. The group can go on from the
  block before.
- **An ended or revoked key can revoke what was under it,** late, and take back its own openings that haven't
  landed. The other choice brought stolen shares back.
- **A checkpoint by someone who hadn't seen a revocation** makes permanent what the revoked key closed. Make them
  when synced.
- **What nobody with the same power cited,** and no charter block reached, can be erased by a revoker who leaves it
  out. Cite, and checkpoint.
- **One live orderer can drop a share's unpinned work** at its end, by a report that hadn't seen it.
- **A unanimous rule and one restored backup** can freeze the charter, unless that seat has an older share that can
  still approve.
- **A veto here is absolute.** Any seat with `rule` can stop any change, its own removal included. The rule language
  ([judging](judging.md) §6) replaces this: a veto counts only where the rule names it.
- **A charter change and a landing at the same moment** still have no common order. **The race goes to the charter:**
  the first pin judges the landing again under the change, though its maker couldn't have seen it, since without a
  clock "before" across two keys is only what one had seen. An honest landing that races a change it doesn't meet ends
  unmatched at its pin, its change standing. In the model's worlds where orderers lag behind a charter change,
  127 reports were judged again in their synced sets and 33 blocks ended unmatched at their pins (section 9; seed 1,
  `PYTHONHASHSEED=0`, Python 3.12).
- **A landing answers for the blocks below as they end, and only to close** (P265, P266). A block below that ends
  matched at its pin binds a landing above it with its standing obligations there, though the landing's reach saw it
  unmatched: an honest landing made while a throwaway report kept that block unmatched is sunk when the report is
  revoked, even after the landing (judging A680). That is a liveness limit, like a race with a charter change (O62):
  the record shows the throwaway report, its revocation and who signed them; propose again. **So does a first report
  added after the landing** (P270): until the block below is pinned, an orderer can report it again from the reach
  before its first report, naming another proposal for exactly its change, open there and carrying a standing
  obligation; that report is a first report and matched, the block ends matched with both, and the obligation binds
  the landing at its pin, though the landing's reach saw the block matched and the obligation nowhere, with nothing
  revoked or left out (judging A699). The record shows the late report, who signed it, and that it hadn't seen the
  report the landing read. A checkpoint ends the window, since the pin fixes the first reports. The other choice, a
  block matched only if all its first reports name one proposal, would sink the block below instead, which one
  orderer can already do with a report naming nothing; it would also sink that block where two honest orderers land
  two open proposals for one change, and F1 would stay. A landing that a stale
  block's obligation closed in its own reach stays unmatched when that block ends unmatched (judging A651): a pin never
  frees. The other choices: reading the blocks below only as each judgment's set has them (draft 8) let an orderer land
  past a final block's obligation by leaving out its pin, or past another orderer's block's with a throwaway report it
  later revoked, or with a revoked key, and carry a proposal out twice (round 3's R1 to R3); reading them as final both
  ways (draft 7) let a report signed after a landing free it (round 2's F2, F3). Give `order` to few keys where a
  standing obligation matters, pin soon after a landing, and pause on a block whose first report names nothing from a
  share made just before it, or whose first reports name different proposals.

**Decisions, for now.** Replaced by [judging](judging.md), now built. Before it, `rule/<commons>` was a number. A proposal's decision was open in R when it hadn't been
carried out, the proposal was full, at least that many seats **live where judged** (in the synced set, at a pin) had a full `approve` on it, and no full or
closing `veto` was on it. Seats that had ended didn't count toward it. Their vetoes stood. The model keeps this rule,
read across the proposal's span as judging §7 reads every rule: it asks for the most approvals any entry on the span
asks, and where an entry is absent anywhere on it, nothing opens (P251).

## 9. What broke

**Draft 1:** each is a script that ran.

| Rule | What happened |
| --- | --- |
| A lone candidate stands, whoever's revoked | A revoked stolen laptop backdated a block and replaced the owner's seat |
| Rivals are recounted | One former orderer, with an honest member's losing vote, undid their own removal |
| One vote per height | A single veto after a vote could stop the charter forever |
| Pins in the id, chosen by each voter | Two honest orderers who had seen different blocks could never agree |
| Disputes fall back to the last agreed charter | Removed seats came back, and so did removed orderers |
| k orderers "had seen" an event | One key could shrink that later, and erase a veto |
| Every pin but the first could be undone | One low-trust observer froze the charter |

Voting machinery this size is a consensus protocol, and a partial one.

**Draft 2:**

| Rule | What happened |
| --- | --- |
| A decision stays open | One orderer landed an old admission again, and a removed seat was back |
| A dropped revocation can't take back what was honored | A rotation that hadn't seen a real revocation undid it |
| A share with an end may order the charter | An expired session took the owner's seat by not citing the tick |
| Any full event cites | One honest member citing in passing let a long-ended seat veto |
| A citer must stay full | A citer that branched erased the veto it had cited |
| First among all reports | A revoked thief who reported first made honest work count for nothing |
| `ended/` only with the ending | A theft found after a plain rotation could never be cut |

**Draft 3:**

| Rule | What happened |
| --- | --- |
| A tick must stay undropped | Once pinned, a retired clock's old key still brought expired sessions back |
| Charter blocks cite if they hadn't seen the cut | One that had seen it, and its other citer gone, and a veto it had reached was erased |
| Carried out, by reports | Revoking the first reporter reopened a landed decision |
| Any undropped event cites | An ended key and an idle session with no powers could veto old proposals forever |
| Late revocations cut like others | An ended key settled its own fork, ended a halt and moved another seat's work |
| Seats with branched chains don't count | It refused harmless changes, and let one seat freeze the rest by branching |

**Draft 5,** from round 4 of the strength report:

| Rule | What happened |
| --- | --- |
| A report is judged in its own reach, and again at its pin only under a `certified` rule | An orderer whose key hadn't signed since `rule/main` went from count 1 to count 2 landed one approval: matched, and final once pinned. With count 9, the same. An obligation, a seat's end or a version the charter added was dodged the same way (H2, A600, A620, A621) |
| The rule in force where the proposal is judged | A proposal made under count 2 landed with one approval after a change to count 1, and one made under count 1 escaped a tightening and a loosening between (A601, A602) |

**Draft 6,** from round 1 of an attack on it, a blind build from the text and a comparison of the two:

| Rule | What happened |
| --- | --- |
| At the pin a report is judged again only where it left out a change of an entry, and "matched in its own reach" stands | A throwaway share's second report kept b1 unmatched in the lander's reach, so b1's standing obligation bound nothing there; revoked, b1 was matched at the pin, and the block above, which changed that region without the obligation, stayed matched for good. And an honest block above a stale one, sunk by the stale one's obligation while it looked matched, stayed unmatched though the stale one ended unmatched (round 1's A1, A2; judging A650, A651) |
| Nothing said a kernel keeps a judgment at a pin | Each judged every block below it again, at its own pin, nested: 41,553 judgments for ten stacked stale landings (A3; judging A653) |

**Draft 7,** from round 2 of the attack, on its P256 (read the blocks below as pinned), withdrawn by P262:

| Rule | What happened |
| --- | --- |
| At the pin a report is judged again with the blocks below as pinned, both ways | A revocation of a throwaway share's report of b1, signed after an honest landing above and held by no charter block, made b1 matched at the pin and sank the landing for good (F1). A backdated report of an honest b1, signed after a landing that b1's standing obligation had sunk, made b1 unmatched and freed the landing: carried out with the obligation unmet and no mark (F2). A stale b1 that ended unmatched freed b2, whose own standing obligation then sank a fully synced b3 that raced nothing (F3). The judgment the pin replaced stayed the landed one, and proofs accepted it (F4). All are judging A680 to A683 and A651 now |

**Draft 8,** from round 3 of the attack, on P262 ([judging](judging.md) §10 has the rest):

| Rule | What happened |
| --- | --- |
| Each judgment reads the blocks below as its own set has them | An orderer landed past a final block's standing obligation by leaving out the checkpoint that pinned it, past another orderer's block's with a throwaway report revoked after, and with a revoked key; and a proposal was carried out twice, which the models before P250 also allow (round 3's R1 to R3; judging A690 to A692, P265, P268) |
| Carried out once, only where the proposal hadn't seen its block reported | The blocks model lacked section 5's second clause, a first report naming the proposal (the blind build's B7; A694, P268) |

**Draft 9,** from round 4 of the attack, which broke no safety promise:

| Rule | What happened |
| --- | --- |
| Whether a block below reads otherwise, compared for every block below | H(H - 1)/2 comparisons over H pinned landings, 3,160 at H = 80, on a synced chain where the report's own line had pinned every block below already (round 4's C1): now only the blocks below its own line hasn't pinned (section 5, P271) |
| The limits named a block below that ends matched through a revocation | A first report of the block below, added after an honest synced landing and naming another proposal for the same change with a standing obligation, sank the landing at its pin, with nothing revoked or left out (round 4's L1): now a stated limit beside it (section 8, P270, judging A699) |

**Checked.** A second implementation, written from each draft's text by someone who never saw the model,
agreed with it on refusals, lines, chains, halts, levels and open decisions, except where the text was unclear;
each of those is now settled in the text. The Rust kernel agreed with the model on 3,000 worlds and 632,618
levels, under the decisions above; it is now checked against the judging model, whose worlds grow from this one's. The model's tests catch 85 of 87 deliberately broken rules, 15 of them only with hand-built scenarios, and the
other two change nothing, each argued in `research/blocks/mutants.py`. Draft 6 adds twelve, one for each new rule,
each caught by its scenario (A600 to A611); every status is read again off the text, the pin's re-judgment with it, in
the usual worlds and in a family of stale ones, where an orderer reports from the line as it stood, a charter change
lands without seeing the report, a second orderer perhaps reports the same block, and a checkpoint pins it.
`python research/blocks/sim.py 1000`: 30 scenarios hold and nothing fails. Its 1,000 usual worlds come out as draft
5's within a few events (40,658 against 40,649; 1,413 blocks matched against 1,414), with one report judged again; its
250 stale worlds judged 146 reports again, 108 of them under another rule, and 38 blocks ended unmatched at their pin.
`mutants.py 150`: 99 mutants, 66 break a promise, 31 only change answers, and the same two change nothing. The stale
worlds are `World.stale` in `research/blocks/sim.py`, a quarter as many as the usual ones, numbered from 100000, each
grown as a usual world and then 1 to 3 times: a proposal of main, most often fresh and approved by every grant that
may (`offer`); a report of it by one orderer from the line as it stands; most often a tightening of main's rule
(`tighten`), else a random charter change, proposed, approved by every seat but the reporter's and landed from a reach
without the report (`support`); perhaps a second report of the same block, from the same reach or synced. Draft 7
added, at random, a throwaway share of the reporter's that reports the block naming nothing and is revoked before the
pin, another proposal landed above from a synced reach, and, in judging's worlds, a standing obligation on the first
proposal; then a checkpoint pins it. Draft 8 makes the throwaway share before the report, and its report from the reach
before the report, so that both are first reports (round 2's F5), and fixes Python's hash order in `sim.py` as the other
models' sims do (F6), so these figures are seed 1's with `PYTHONHASHSEED=0`. Draft 8's runs: `sim.py 1000` holds its 30 scenarios and nothing fails; its 1,000 usual worlds come out as
draft 6's (40,658 events, 1,413 blocks matched, one report judged again); its stale worlds judged 126 reports again in
their synced sets, 92 of them under another rule, and 32 blocks ended unmatched at their pin; 41 reports had a block
below that ended otherwise at the pin than their own reach read it, which changes nothing (P262); every status is read
again off the text. `mutants.py 150`: 99 mutants, 67 break a promise, 30 only change answers, and the same two change
nothing. Draft 9's runs: `sim.py 1000` holds its 32 scenarios, and nothing fails. A scenario is an `ok` line, one per
row or per form of a row: the 30 before were twelve from before draft 6 and eighteen for A600 to A611, some rows having
several forms, not the "twelve, one for each new rule" written above; A694 and A696 are new. Every figure of its usual
and stale worlds comes out as draft 8's: section 5's second clause of carried out once changes none, and in no stale
world did the judgment with the blocks below as final alone close a report, since this model has no standing
obligations and no proposal a final matched block carried out was landed again there. `mutants.py 150`: 101 mutants,
70 break a promise, 29 only change answers, and the same two change nothing; the two new ones, the judgment as final
never made and carried out by the first clause alone, are caught. The stale figures are the official generator's,
`World.stale` in `research/blocks/sim.py`, seed 1 with `PYTHONHASHSEED=0`; in each round it makes a fresh proposal 7
times in 10, a throwaway share 3 in 10, a tightening 6 in 10, a second report 4 in 10, a landing above 5 in 10 and a
pin 85 in 100, but a build with another generator checks the shape, not the figures (P269). The model refuses an event that lists more than
64 events it has seen, as [formats](formats.md) §3 does ([decisions](decisions.md) P151). Draft 10's runs, on Python 3.12.10 with `PYTHONHASHSEED=0`: `sim.py 1000` holds its 32 scenarios, and nothing
fails. At every pinned report its text reading compares only the blocks below that the report's own line hadn't
pinned, as section 5 now says, and checks that against comparing every block below: the same at every one. Its usual
worlds come out as draft 9's (40,658 events, 1,413 blocks matched, one report judged again). Its stale worlds judged 127 reports again in their synced sets, 93 of them
under another rule, 33 blocks ended unmatched at their pin, and 42 reports had a block below that ended otherwise at
the pin, none closed by that judgment alone; drafts 8 and 9 gave each of these one less, which this interpreter doesn't
reproduce (round 4's D1, P272). `mutants.py 150`: 102 mutants, 71 break a promise, 29 only change answers, and the same
two change nothing; the new one, the trigger skipping the first block above the report's line's last pin, is caught. Four rounds of attack by a reviewer who wrote their own
scripts found the holes in the tables above, and each now runs as intended or is a stated limit.
