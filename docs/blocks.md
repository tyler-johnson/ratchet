# Blocks and the charter

Status: draft 5. Proposed as normative. Draft 1 chose between rival charters by counting votes, and a review
broke all its promises. Draft 2 stopped choosing, and two more rounds closed smaller holes. Section 9 lists them.
Draft 5 makes two edits [proofs](proofs.md) §13 asked for: first reports are fixed by the first charter block that pins
a block of their commons at their height or above, as the models and the kernel read it (section 5), and an outsider
checks what follows a trusted block with proofs (section 8).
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
| Change | Empty, naming no proposal, or exactly that of a proposal whose decision is open there |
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
covered.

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

**Pins.** Every charter block names a block of every commons in the charter it makes. A new commons is pinned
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

**Status.** A block is `matched` if it has first reports and all of them were matched; `uncertified` if it has
some and none named a proposal; and `unmatched` otherwise. A report is matched when it names a proposal for
exactly that change and that decision is open in its own reach, itself left out, as of the block before. **A
proposal is carried out once:** its decision is closed while some `matched` block on the chain makes exactly its
change and either the proposal hadn't seen that block reported, or a first report of that block names the proposal
(added by [judging](judging.md) §7).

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
- **A charter change and a landing at the same moment** still have no common order.

**Decisions, for now.** Replaced by [judging](judging.md), now built. Before it, `rule/<commons>` was a number. A proposal's decision was open in R when it hadn't been
carried out, the proposal was full, at least that many **live** seats had a full `approve` on it, and no full or
closing `veto` was on it. Seats that had ended didn't count toward it. Their vetoes stood.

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

**Checked.** A second implementation, written from each draft's text by someone who never saw the model,
agreed with it on refusals, lines, chains, halts, levels and open decisions, except where the text was unclear;
each of those is now settled in the text. The Rust kernel agreed with the model on 3,000 worlds and 632,618
levels, under the decisions above; it is now checked against the judging model, whose worlds grow from this one's. The model's tests catch 85 of 87 deliberately broken rules, 15 of them only with hand-built scenarios, and the
other two change nothing, each argued in `research/blocks/mutants.py`. The model refuses an event that lists more than
64 events it has seen, as [formats](formats.md) §3 does ([decisions](decisions.md) P151). Three rounds of attack by a reviewer who wrote their own scripts found the holes in the tables above,
and each now runs as intended or is a stated limit.
