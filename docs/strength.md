# The strength report

Status: draft 3. Proposed as normative. Modeled, not built: `research/strength/model.py` is the report and question 7, on
top of the proofs model, which it doesn't change, and `research/strength/sim.py` checks it against an oracle that
replays, in the verdicts model, every coalition of live voices on small worlds with every move of its own the coalition
has (section 13). What a constitution's strength is, exactly: for each decision the charter in force allows, the fewest
voices that can carry it out alone, with everything they can do on their own; the voices it can't do without; who can
stop or stall it; who holds the powers that aren't counts; what a few can capture through admissions, rotations and
confirmations in turn; its bytes, as a proof's question 7; and what it costs. It settles the constitution's "Strength is
stated, not enforced", P11 and P90, the "strength report" items of [judging](judging.md) §8 and [verdicts](verdicts.md)
§9, what [formats](formats.md) §9 says of founders who never sign, and O16. [Proofs](proofs.md) §11 collected what the
other documents asked of it; each request is answered in the section the table in section 14 names.

Drafts 1 and 2 each went to an attacker, a blind implementer and a comparison of the two. Draft 3 answers round 2
(section 16): a confirmation is a move the coalition may skip, and `might` counts an electorate in the reach as it was,
so it is a relaxation of every strategy; a vouch, once made, stays; the closure confirms any seat, the coalition's or a
silent one; a block's maker may leave others' vouches out of its reach; the `kernel` cell reads genesis's version list;
a stall reads `met`, and is none where someone else can clear it; and what the comparison found the code settled and the
text didn't is now written down.

Out of this draft, and left open: capture through charter changes other than admissions, rotations and confirmations
(section 12, O32), what a coalition can do against voices who act against it (O33), the report of a charter that is only
proposed (O31), the bounds a proof's checker may want on its cost (O34), the coalition choices the two readings leave
apart (O37), and `ended/` cuts as a capture route (O38).

## 1. Promises

1. **The report is a function of a reach.** It reads the charter in force there, genesis's seats and version list, the
   counting graph there, and which live keys have signed there, and nothing else. Every checker holding the reach, and
   the kernel version in force there, computes the same report. It is never a refusal and changes no judgment.
2. **A known value is never wrong.** A value the report states is the true one: what the coalitions it speaks of can do,
   each with every move section 2 lists, by replay. `can` implies the truth, and the truth implies `might` (section 4).
   Three kinds of value say less, and say so: a fewest can be a range `[lo, hi]` that holds the true fewest, with no
   upper end where no coalition the report reads is shown to work; a voice whose place in a decision's needs, alone,
   vetoes or stall, or in growth's lists, the report's two readings part on is listed as unsure instead (section 5); and
   `signed` is null where they part. The model checks this against an oracle that replays every coalition, with every
   move, on small worlds.
3. **Unknown is exact.** Which values are ranges, unsure or null, and what they are, is fixed by this text, so two
   conforming checkers give the same bytes.
4. **Its cost is bounded.** It is polynomial in the charter and the graph, times a fixed limit on the sets of voices
   tried for each fewest (section 10). What would take more is a range, not a longer search.
5. **The constitution's four sentences can be read off it** (section 8), with two more: a sealed charter, and a kernel
   version that fewer can change than can take the charter.

## 2. What it reads, and the world it speaks of

**It reads** the reach's line:

- the **charter in force**, with rulings. The report has no bare reading. It is the strength of the charter the line
  has. A charter in force only through a ruling shows in the answer's envelope, as every answer's does (section 9);
- **the graph** ([judging](judging.md) §5): every voice on the line, the sponsors of each at admission, the full vouches
  in the reach, and as roots the live voices with `root/` entries in the charter in force; and of each vouch, whether
  it is in the reach of the charter line's last block, or of a commons' last block;
- **who has signed**: whether some event in the reach, at any level, is under the voice's **live** seat or a share made
  under it. A key a rotation replaced counts for nothing here: the voice has signed only if its live key has;
- **the kernel version in force** at the reach (verdicts §2), whose rules for counting, `apart` and rulings the report
  applies, and **genesis's version list**, the versions a `kernel` entry may name.

**It reads no** evidence, ruling, `obligation` event, proposal, verdict, branch, revocation of a share or pin. It says
what the charter lets voices do, starting from a record with none of those in it. Standing obligations already on the
record, from events or from proposals carried out, are part of what happened, not of the charter. The report says
instead who can add them (section 5, stall).

**Its world.** A **coalition** K is a set of live voices. K **carries out** a change when, with nobody outside it making
any event:

1. a voice of K holding `propose` on the names proposes it. On the charter it may add to the change rotations of seats
   of K's own voices, each to a key K holds with the capabilities it had: a **bundle**. A bundled seat's voice is a
   subject of the change (judging §6), and its name is one more name the change changes. A bundle changes nothing of
   who has signed;
2. its voices make every ruling they may of each action a `count`, `share-of` or `by` term of the rule as it reads for
   the change counts. A ruling a binding `none` would count from them (section 4, forbidden rulings) is made only where a
   voice of K holds `rule/set-aside` on every name of the change, and then that voice sets it aside: a ruling set aside
   counts for nothing in a `none` and still counts in `count`, `share-of` and `by` (judging §4);
3. its voices give a pass toward each obligation that binds the change, and a waiver of it, wherever they may;
4. its voices that may vouch vouch for whichever voices they choose, before the change is judged. A vouch adds a path
   (judging §5). It is an event, so it stays in every later reach;
5. under a rule with a `certified` term, its voices sign verdicts after the rest, each as the kernel computes, in a
   reach that holds everything;
6. a voice of K holding `order` on the commons makes the block, and chooses what it cites beyond what it must (below).
   The **maker** is taken out of every `certified` term's count and graph, as [verdicts](verdicts.md) §5 takes a block's
   maker out;

and then the decision is open for that block ([judging](judging.md) §7, verdicts §6). Every other live voice is
**silent**: it lends its paths, sits in electorates, and makes no event.

- **Why nobody else acts.** The report measures what a coalition can do without anyone's consent, which is what "the
  fewest who can capture it" means. What others can do against it is in lists (section 5): who can veto, refute, stall or
  set aside.
- **The maker is one of K.** A block always has a maker, and making it is an event. A coalition with no orderer can
  carry out nothing alone; an orderer the decision can't do without is in its `needs`. Verdicts §9's "t judges, besides
  the maker" is the `certified` term's own value, and the coalition holds the maker too.
- **What a block must cite.** A block's reach holds what its maker cites. It must cite the charter line's last block,
  and on a commons other than the charter that commons' last block, and each event it judges with, which reaches back
  along the chain of each voice that made one. Others' vouches outside those it may leave out. So where the rule as it
  reads for the change has no `certified` term, a `share-of` electorate is counted on what K's block cites (section 4):
  a vouch by a silent voice raises it only where a block must cite it. Under `certified`, K's judges sign in a reach that
  holds everything (item 5), and a block's reach holds every counted verdict's (verdicts §5), so the electorate is read
  on the whole graph.
- **Others' rulings bind only an honest orderer.** A block's maker chooses its reach. Where the rule has no `certified`
  term, nothing judges a block again with what its maker left out, so a veto, a fail or an `obligation` event in the
  reach binds only a maker that includes it. The lists of section 5 say who can veto, refute and stall against an honest
  orderer; against a dishonest one only a `certified` term binds, by verdicts §5's bound.
- **Decisions, not contents.** The report reads which names a change touches, never what it sets. That the content can
  be adopted ([blocks](blocks.md) §3, judging §7) is the coalition's to choose. The exceptions are the cells where
  adoption refuses every content by the name alone (section 3).
- **One name, and its own seats.** Each decision is a change of one name, with the bundles K may add. Any other name added
  only adds conditions: a `changes` that binds more, more obligations, and a ruling needs its action on every name. Its
  own seats can make it easier, since `subjects` grows with each `seat/` name a change touches: under
  `count(approve, subjects, 1)` a seat's rotation is easy to anyone who bundles its own (A355). A bundle is read only
  where the charter's rule names `subjects` somewhere, as some term's `by` or in some term's `apart`, since only then
  can it help. Seats of voices outside K bundled in, and names other than seats, are not read (section 12, O36).
- **Several changes in turn** are growth and capture (section 7): admissions, rotations and confirmations, until nothing
  more opens. Other changes in turn, a new rule for a commons or an `oblige/` entry, are the reader's to compose from the
  cells.

## 3. Cells

A commons' names are cut into **cells**: the ranges between consecutive **breakpoints**, the last ending at null. Every
name in a cell gives the same decision, so the report reads each cell at its **first name**, the breakpoint that starts
it. For a commons X, the breakpoints are:

- the empty name;
- every end of every `changes` range in `rule/X`, those inside `certified` terms included;
- every end of the region of every `oblige/` entry whose commons is X;
- every end of the name range of every capability of a live seat whose commons is X or null;
- on the charter, also: each of the prefixes `commons/`, `ended/`, `lifted/`, `oblige/`, `root/`, `rule/` and `seat/`,
  and the end of its range, the prefix with its last byte raised by one (`seat0` for `seat/`); each of the names
  `kernel`, `rule/charter` and `sealed`, and the same name followed by the byte 0; for each name s that is a live seat's
  or that a `by` term of any rule of the charter names, `seat/`s and `root/`s, each also followed by the byte 0; and for
  `charter` and each commons Y of the charter, `commons/`Y and `rule/`Y, each also followed by the byte 0.

Ends that are null add nothing. Neighboring cells whose decisions are equal, byte for byte, are one cell in the report:
a run is merged from the lowest name up, so a breakpoint between two equal decisions doesn't show (A327). A seat's name
may be empty, as formats allows: the cell from `seat/` holds it.

**A cell is null** where adoption refuses every change of its first name, whatever the content, or where no change it
adopts changes what the cell decides:

| Cell | Why |
| --- | --- |
| On a charter that sets `sealed`, every cell of the charter but those under `ended/`. The other commons' cells are read as ever | Only `ended/` entries can be set ([blocks](blocks.md) §3) |
| `commons/`Y, for `charter` or a commons Y the charter has | A commons is never removed, and `{}` is its only content |
| `root/`s, where no seat is live at s | A `root/` entry names a live seat |
| `kernel`, where genesis's version list holds one version | An entry may name only a version in the list (verdicts §2), so no change of it changes the version |

What each charter cell decides:

| First name | Decision |
| --- | --- |
| `seat/`s, s free | **Admit** a seat at s. It has no subjects |
| `seat/`s, s live | **Rotate** or remove the seat at s. Its voice is the subject. Removing a root's seat takes its `root/` entry out too, a second name, since a `root/` entry names a live seat |
| `root/`s, s live | **Confirm** s as a root, or remove its entry |
| `rule/`Y | Change the rule of Y. `rule/charter` changes the charter's own |
| `commons/`Y, Y new | Add a commons |
| `oblige/`, `lifted/`, `ended/` | Add or change an obligation, a lifting, an ending |
| `kernel` | Change the kernel version: a capture route of its own (section 8) |
| Any other | A note: a name the kernel doesn't read |

A `lifted/` entry lifts standing obligations from events and proposals, which the report doesn't read; it changes no
cell's decision but its own.

## 4. Carrying out a decision

For a cell of commons X with first name n, a coalition K, a bundle B of K's seats, a proposer a in K and a maker m in K,
the change's names are n and `seat/`b for each b in B, and its **subjects** are the voice live at s where n is `seat/`s
on the charter, and B's voices. A voice **holds** an action on a name when some capability of its live seat lies around
it: its actions include the action, its commons is X or null, and its names include the name; on several names, each of
them. On a region it must lie inside a single capability ([formats](formats.md) §4); `order` on a commons is a
capability covering every name of it. The rule `rule/X` holds when its terms hold as follows, counted on the graph of
section 2 with the vouches K has made added:

| Term | Holds when |
| --- | --- |
| `all`, `any` | Every term holds, some term holds |
| `changes(from, to, r)` | r holds, where some name of the change is in the range. Otherwise it holds |
| `count(action, by, t, apart)` | The voices of K in `by`, holding `rule/<action>` on the names and not forbidden it, count for at least t, with `apart`'s voices out of the graph |
| `share-of(action, by, num, den, apart)` | With `apart`'s voices out: y, the count of the voices of K in `by` holding `rule/<action>` and not forbidden it, and e, the count of every live voice in `by` holding `rule/<action>`, have y at least 1 and y × den at least num × e. Both are counted on what the block cites (section 2) |
| `by(seat, action)` | The voice live at that seat's name is in K, holds `rule/<action>`, and isn't forbidden it |
| `none(action, by, apart)` | Always: nobody makes a ruling it counts that isn't set aside |
| `met` | Each obligation that binds the change: some voice of K holds `rule/waive` on its whole region, or the voices of K whose seat names are in its `by`, holding `evidence/<kind>` on its region for one of its kinds, count for its at-least with its `apart` voices out |
| `certified(by, t, r, apart)` | r holds, and the voices of K in `by` holding `verdict` count for at least t, with `apart`'s voices and the maker m out of the graph |

- **Counting** is [counting](counting.md)'s rule: the largest number of paths from roots to the voices that share no
  voice.
- **Apart**, for proposer a: `author` takes out a's voice; `sponsors` takes out a's voice and its sponsors at admission;
  `subjects` takes out the change's subjects. A change of a commons other than the charter has none. A term's `by` of
  `subjects` is those voices. A term whose `by` is `subjects` and which sets subjects apart counts nothing, under both
  readings: the voices it counts are the voices it sets apart.
- **An obligation binds** the change when it is an `oblige/` entry of the charter in force whose commons is X and whose
  region holds one of its names. A proposal adds none of its own, since the coalition chooses none to bind itself, but
  where it stalls (section 5): there its own obligation binds it as this section reads any.
- **A `none` binds** unless it sits inside a `changes` whose range misses every name of the change (judging §7).
- **Forbidden rulings.** A voice of K is forbidden an action, for proposer a, when a `none` of that action that binds has
  the voice in its `by` and not set apart by its `apart` for a, and no voice of K holds `rule/set-aside` on the change's
  names. Its ruling would close the decision, so it makes none, and it counts toward nothing of that action. It still
  sits in a `share-of` electorate, as in adoption's best case (judging §7), which this generalizes. Where a voice of K
  can set rulings aside, no ruling of K is forbidden.
- **A term's action is never `waive` or `set-aside`** ([formats](formats.md) §7). Genesis refuses such a rule, so no
  report reads one (A375).

**Two readings.** Most of K's choices only help it: another ruling, pass, waiver or verdict never closes anything, and
a vouch only adds paths, so every count of K's own rulings is largest with every vouch K may make for its own voices.
Some choices are not monotone. A vouch, or a citation of a silent voice's vouch, can raise a `share-of` electorate more
than K's side, and once made a vouch stays. A bundle can set K's own voices apart. After growth, a root K admitted,
proposing, sets apart the voices whose rulings admitted it (section 7), and a root K confirms can free another's path
into an electorate. For each change the report reads K twice:

- **can**: a strategy it exhibits.
  - **Vouches**: no new vouch, or every voice of K that may vouch vouches for every other voice of K; both are tried
    where the rule as it reads for the change has a `share-of` term, and the second alone elsewhere. The vouches K has
    already made (section 7) stay.
  - **Citations**: the block cites everything; or, where the rule as it reads for the change has a `share-of` and no
    `certified` term and some vouch in the reach is one a block may leave out, only what it must and the chains of K's
    voices whole. Both are tried there.
  - **Bundles**: none; each one seat of K's; every seat of one cell K admitted (section 7); and all of them, each tried,
    never n's own seat, which the change already names. One seat of an admitted cell is its first, which stands for the
    rest.
  - **Proposers and makers**: each proposer of K is tried where the rule as it reads for the change, or an obligation
    it reads, sets an author or sponsors apart, and each maker of K where it has a `certified` term; otherwise the
    first by id. The proposer and the maker are each one seat: of an admitted cell, its first.

  What `can` finds, K can do.
- **might**: a relaxation every strategy fits. The rule is read for n alone, which drops only conditions, and for each
  proposer of K where the rule sets an author or sponsors apart, and each maker of K under `certified`. K's side of every
  term is counted with every vouch K may make for its own voices, with every root it might have confirmed, with every
  seat of K as a subject where a term's `by` is `subjects`, and with only n's own subject where a term sets subjects
  apart. For forbidding only, a `none` that sets subjects apart forbids none of K's seats, since each could be bundled
  and so spared. A `share-of` electorate is counted **in the reach as it was**: its voices the reach's live voices with
  the capabilities the reach gives them, no seat K admitted among them, and n's own subject alone where its `by` is
  `subjects`; counted from the reach's roots, none K confirmed; on what every block must cite, the line's sponsorships
  and the vouches in the reach of the charter line's last block and of the commons' last block, and no other vouch,
  K's or anyone's; or on the reach's whole graph, without K's new vouches, where the rule as it reads has a `certified`
  term; and with the most voices set apart some strategy could set apart: every seat of K where it sets subjects apart,
  and every voice that could have sponsored a seat K admitted where it sets sponsors apart. Beside that, let i be the
  electorate's **silent roots**: the voices of it outside K that are roots of the reach, have no edge out of them in the
  reach's graph, and aren't set apart. The term holds when y is at least 1, y × den at least num × e, and
  y × (den − num) at least num × i. What `might` rules out, K can't do.

**Why `might` is a relaxation.** Take any strategy S of K, and the world it makes: its vouches, citations, bundles,
admissions, confirmations and rotations. K's side in S counts voices of K, on roots, edges and seats that are within
`might`'s, set apart by at least what `might` sets apart for it, so it counts at most `might`'s y. S's electorate holds
the reach's voices with at least the capabilities the reach gave them (a rotation only adds), from at least the reach's
roots, on at least what every block must cite, set apart by at most `might`'s, so it counts at least `might`'s e. A
silent root with no edge out of it stays so in S, since it makes no event, and is a path of its own that no path to K's
side uses: S's electorate counts at least its K side plus i. So where S's `share-of` holds, y_S × den ≥ num × e_S
≥ num × max(e, y_S + i), and so does `might`'s, with y at least y_S. Every other term is monotone in what K holds, and
reading n alone only drops conditions. So the truth implies `might`, for every coalition; `can` implies the truth since
the strategies it tries are strategies. Where the two agree, the value is exact. They part under a `share-of` with
voices of K that may vouch or a vouch a block may leave out, under a charter rule that names `subjects`, and after
growth where a term sets sponsors apart or a confirmation frees a path (section 7).

These are judging §6 and §7's and verdicts §4's tests, read where only K acts: every voice of K is live where the change
is proposed and where it is judged, and nobody is admitted between. **The truth and `might` are monotone in K**: another
voice only adds rulings, passes, waivers, verdicts, vouches and seats to bundle, the rest staying silent where that is
better, and `might` reads no vouch of K's in an electorate. `can` cites K's own chains whole, so it may fail for a
coalition where it holds for a part of it; every value read from it is still a coalition shown to work. So the fewest is
well defined, and a voice the decision needs is one whose absence alone stops it.

## 5. What the report says of each decision

A decision is eleven values, in this order. Each list names voices by id, rising.

1. **fewest**: the fewest voices that carry it out, exactly or as a range (section 6); null where all the live voices
   together can't.
2. **terms**: each term of the rule as it reads for n, in the rule's order, with its **floor**: the fewest voices of the
   kind it counts that it takes, read under `might` with every live voice as K, or null where all of them together can't
   make it hold. A `changes` that misses n is left out and one that holds n is read through; `met` is read as each
   obligation that binds n, in rising order of id; a `certified` term comes before the terms of its own rule. The values:

   | Term | Floor |
   | --- | --- |
   | `count` | t, where for some proposer the live voices section 4 would count count for t. Otherwise null |
   | `share-of` | For each proposer where y and e, as `might` reads them with every live voice as K, have y at least 1 and y × den at least num × e: the larger of 1 and num × e / den rounded up. The least of those; null where there are none |
   | `by` | 1, where its voice is live, holds the action and isn't forbidden it for some proposer. Otherwise null |
   | `none` | 0 |
   | An obligation | 1 where some live voice holds `rule/waive` on its whole region; otherwise its at-least, where for some proposer the live voices that may give its passes count for it; otherwise null |
   | `certified` | t, where for some proposer and some orderer apart the live voices in its `by` holding `verdict` count for t. Otherwise null. That is verdicts §9's "t judges, besides the maker" |

   A proposer is a live voice holding `propose` on n, and an orderer a live voice holding `order` on X. With no proposer,
   `author` and `sponsors` set nobody apart, and `subjects` still sets n's subject apart. With no orderer, nobody is apart
   as the maker. A floor is a lower bound: a coalition may need more, the voices that vouch for those it counts or the
   maker.
3. **needs**: the voices without which it can't be carried out: v, where `might` fails for the live voices but v. Empty
   where fewest is null. A voice lost, branched or refusing **freezes** each decision that needs it.
4. **alone**: the voices that alone carry it out: v, where `can` holds for v alone.
5. **signed**: true where `can` holds for the voices that have signed, false where `might` fails for them, and null where
   neither. False means it rests on a key that has never been used.
6. **vetoes**: v, where for some proposer a `can` holds with every live voice as K, a proposing it, and `might` fails for
   them once v also makes a ruling of each action of the `none` terms binding the change K proposes, its bundle's names
   included, none set aside: a `none` then fails where it has v in its `by`, v isn't set apart by its `apart` for a, and
   v holds the action on the change's names; and v's ruling counts wherever a `count`, `share-of` or `by` term counts
   that action, so a veto that also carries it out isn't one. Only a voice that **may veto** is tried: one in the `by` of
   a `none` that binds n alone, or n with one live seat bundled where bundling is read, that holds its action and isn't
   set apart by it for some proposer. Any other voice's rulings close nothing, and it is neither a veto nor unsure. A
   veto another way through survives isn't one, nor one in a decision nobody can carry out. It binds an honest orderer
   (section 2); the voices in set aside can set it aside.
7. **set aside**: the voices holding `rule/set-aside` on n. They can set aside any ruling on the proposal, a veto among
   them, and any evidence on its region (judging §4).
8. **stall**: on a commons other than the charter, where the rule as it reads for n reads `met`, the voices v that alone
   can bind every later proposal changing n to an obligation no voice but v can clear. No other live voice may hold
   `rule/waive` on n, since a waiver clears any obligation; and v holds `oblige` on n, and makes an `obligation` event
   of a kind nobody holds, which binds until the charter lifts it (judging §9); or v alone carries out some change of the
   commons whose proposal lists a standing obligation of v's own, on every name of the commons, which binds every
   proposal in its region once carried out (judging §2). That obligation binds v's own proposal too, as section 4 reads
   any obligation: where `met` is read so that it must be met, v clears it, by holding `rule/waive`, or, under `can`, by
   a pass that counts for 1 of a kind no other voice holds, under `might` of any kind v holds. Empty on the charter,
   which nothing a key adds binds, and where the rule doesn't read `met`. The event route binds an honest orderer; a
   proposal's own obligation binds every maker, once its block is on the chain.
9. **duties**: on a commons with a rule, for each obligation that binds n, in rising order of id: its id, the voices
   that can **waive** it (`rule/waive` on its whole region), the voices whose fail **refutes** it (holding
   `evidence/<kind>` on its region for one of its kinds, a seat name in its `by`, and counting at least 1 alone with its
   `apart` voices out, on the reach's graph, for some proposer, or with no proposer with nobody apart for an author:
   judging §3's "could count"), and the voices that can **set aside its evidence** (`rule/set-aside` on its region). A
   fail binds an honest orderer.
10. **judges**: for each `certified` term, in the rule's order: its t, and the live voices in its `by` holding `verdict`
    on n, n's own subject where the `by` is `subjects`. A block counts t of them besides its maker. Each signs in its own
    reach, and the maker of each block still chooses which verdicts and which reach it judges, so leaving out a veto
    takes t judges who signed without it (verdicts §5's bound).
11. **unsure**: the voices whose place in needs, alone, vetoes or stall the two readings part on: for needs, where `can`
    fails for the live voices but v and `might` holds; for alone and stall, where `can` fails for v alone and `might`
    holds; for vetoes, where v may veto, no proposer makes v a veto, and for some proposer a `might` holds without v's
    rulings, `can` fails with them, and either `might` still holds with them or `can` fails without them. A voice unsure
    of one list may be in another: needed and unsure as a veto, or the reverse.

**A commons with no rule** decides nothing (judging §6: no entry, nothing opens): every decision of it is never, with no
terms, needs, alone, vetoes, stall or duties.

Per commons, the report names its **orderers**, the live voices holding `order` on it, and its **stall**: the fewest
voices that can stall it, a fewest as in section 6, null on the charter, where no cell of the commons reads `met`, and
where `might` fails on every cell that reads `met` for all the live voices together, since then nobody carries one out
and a stall would stop nothing.
A coalition stalls a commons where it can bind every later proposal of every cell that reads `met`, as item 8 reads for
one voice: no voice outside it holds `rule/waive`, and one of it holds `oblige`, or it carries out some change of the
commons with a standing obligation of its own, clearing it as item 8 says. Its candidates are every cell's candidates,
and every live voice holding `rule/waive`, `oblige` or some `evidence/<kind>`. Its floor is 1 where a live voice holds
`oblige`, and otherwise the least floor of the commons' cells, any cell's, since the change that lists the obligation
need not read `met` (A359); in either case at least the number of live voices holding `rule/waive`, every one of which
must be in it. For the whole ledger it names:

- **voices**: every live voice;
- **never signed**: every live voice whose live key has no event in the reach. Founders who never signed are among them
  (formats §9). They are still voices: they lend paths, sit in electorates and may sign tomorrow. What they make the
  report say is in `signed` and `needs`;
- **powers anywhere**: for `rule/set-aside`, `rule/waive` and `oblige`, in that order, the voices holding that action on
  every name of every commons in a single capability, commons null and names from the empty name to null;
- **growth** (section 7).

Who can **admit**, **rotate** and **confirm** is in the charter cells of section 3. Who can **waive** and **set aside**
is in each decision's duties and set aside, and anywhere in powers.

## 6. Fewest, exact or a range

For a decision:

- **Candidates** are the live voices that hold `propose` on n or `order` on X; that hold `rule/<action>` on n and are in
  the `by` of a `count` or `share-of` term of the rule as it reads for n of that action, or hold it where the `by` is
  `subjects`; the voice of a `by` term, where it holds the action; that hold `verdict` and are in a `certified` term's
  `by`, or hold it where the `by` is `subjects`; that hold `rule/waive` on, or may give a pass toward, an obligation the
  rule as it reads for n reads through `met`; that hold `rule/set-aside`, where a `none` binds n; that may vouch, where a
  `count`, `share-of`, `certified` term or an obligation is read; and every live voice, on the charter, where a
  `share-of` sets subjects apart. No other voice in a coalition changes what it carries out.
- **The floor** is the rule's terms' floors combined: `all` by the largest, `any` by the smallest of those not null,
  `met` by the largest of its obligations' (0 where none binds), `certified` by the larger of its own and its rule's,
  a `changes` that misses n 0, a null value never met; and then at least 1, since someone proposes. No coalition smaller
  than the floor carries it out. Where the floor is null, `might` fails for all the candidates too, and fewest is null.
- **Never.** If `might` fails for all the candidates together, fewest is null.
- **The upper end.** If `can` holds for all the candidates, take each out in turn, in rising order of id as bytes
  ([formats](formats.md) §8), wherever `can` still holds for those left. hi is the number left. If `can` fails for all
  of them, there is no upper end: hi is null.
- **The lower end.** Try sizes k from the floor up, while k < hi, or k is at most the number of candidates where hi is
  null. Before size k, add the number of sets of k candidates, C(c, k), to the sets tried so far; if that is more than
  **4,096**, stop: fewest is `[k, hi]`. Otherwise read every set of k candidates: if `can` holds for some set, fewest is
  `[k, k]`; otherwise, if `might` holds for some set, stop: fewest is `[k, hi]`; if `might` fails for every one, go on to
  k + 1. The order the sets are read in changes nothing. If every size below hi fails, fewest is `[hi, hi]`; with hi
  null, past every size, `[c, null]`.

Fewest is **exact** where its two ends are equal, and is then written as both. Otherwise it is a range, and the true
fewest is in it: the floor and every size passed are lower bounds, and the upper end is a coalition that works.

- **Unknown is only this, unsure and a null signed.** Every other value of the report is exact. Which values are ranges
  depends only on the candidates, the floor, the order of ids, the limit and the two readings, so every checker gives the
  same.
- **Why a range and not a search.** The exact fewest is hard in general: `all` of `count` terms of 1 over different seat
  ranges is a hitting set. Most rules are one count, or counts over the same seats, where the floor is the fewest and
  removal finds it; there the answer is exact at once.
- **The search reads its ranges low first.** For security the lower end is the one that matters: no fewer voices can.

## 7. Growth and capture

A coalition can change the charter one entry at a time. The report follows the changes that add voices, take them over
or give them paths, to a fixed point: the **closure** of K.

- **Growth cells** cut the names of seats. Their breakpoints are the empty name; every charter breakpoint that begins
  with `seat/` or `root/`, with the prefix taken off, by-names among them; and every end of every seat range of every
  `count`, `share-of`, `none` and `certified` term of `rule/charter`, wherever it sits. Cells whose first name is a live
  seat's are left out. A cell `[s, t)` holds **k names** where t is s followed by k bytes 0, and **unlimited** names
  otherwise: formats caps a name at 1 KiB, so their number is finite, but far past what any term reads (M, below). A
  by-name s has the cell `[s, s` followed by 0`)` of its own: one name, so admitting there admits the seat the `by`
  names.
- **The steps.** Starting from K's voices and the world of the reach:
  - **admit**: in a growth cell whose first name is free, admit a seat at every one of its names: as many as it holds,
    or where they are unlimited, M of them (below). Each holds every capability, under a key K holds, is live and no
    root. They join K. Under `can`, they are sponsored by the voices of K whose rulings the admission's rule counts as it
    reads for that cell, less each, in rising order of id, without whose ruling `can` still holds. Under `might`, they
    have edges from every voice of K that may make a ruling of an action a `count`, `share-of` or `by` term anywhere in
    the charter's rule names (judging §5), whether or not this cell's rule counts it; they set apart as their sponsors,
    for K's side, only those without whose ruling `might` fails, the seats being admitted in that cell ruling too, since
    a strategy may admit them one at a time, each sponsored by those before it; and, for an electorate, every one of
    those voices;
  - **confirm**: confirm any live seat that isn't a root, K's or a silent one's, every seat K admitted in one cell at
    once. A silent seat confirmed stays silent;
  - **rotate**: rotate a live seat that was there before, K's own or another's, into a key K holds with every
    capability. Its voice joins K, with its paths, sponsors and root as they were.

  Each step is a decision of section 4 read in the world the steps so far made, with K's voices so far as the coalition,
  at its cell's first name: the `seat/` or `root/` name the cell begins with, since every name of a growth cell gives the
  same charter decision. So a root K admitted sets apart, proposing, itself (one seat) and its sponsors where a term sets
  sponsors apart; an admitted seat holds `rule/set-aside`, so after an admission no ruling of K is forbidden; and a
  unanimous `share-of` holds after growth only where K's side counts for its whole electorate (A350, A374).
- **Under `can`**, the closure is a strategy, run in a few fixed orders. Each **pass** takes every admission it can, in
  rising order of first name, then every confirmation it can, then every rotation it can, each in rising order of id;
  passes repeat until one takes no step. The orders confirm every seat they can, only the seats K admitted, or none,
  each citing everything and, where `rule/charter` has a `share-of` term and some vouch in the reach is one a block may
  leave out, each citing only what it must. A vouch K makes for a step stays in every later step; a step vouches only where it can't be taken
  without, and then every voice of K that may vouch vouches for every other. Under citations of what it must, a step
  whose rule has a `certified` term cites everything, and every later step with it. The change of `rule/charter` is
  tried at the start and after every step, since a step can make a later one harder under `share-of`.
- **Under `might`**, the closure takes every step `might` allows, confirmations included, to a fixed point, and tries
  the change of `rule/charter` there. Here a step only makes later ones easier: K's side only grows, and every
  electorate is counted in the reach as it was (section 4). By induction on any strategy's steps, each step it takes
  `might` takes too, in a world that holds that strategy's on K's side, so whatever the strategy reaches, `might` does.
- **What it gives.** K **grows** when it admits seats in a cell of unlimited names and confirms them as roots: each is
  one more root, so it counts for one more than K's own, without end. K **takes the charter** when `rule/charter` can
  then be changed: a coalition that changes `rule/charter` sets a rule it alone meets, and then any entry, every
  commons' rule among them: it **decides anything**.
- **M**, the number of roots a cell of unlimited names is read as holding, is T + S + v + 3: T the largest at-least of
  any `count` or `certified` term of `rule/charter` and of any charter obligation, at least 1; S the largest, over the
  `share-of` terms of `rule/charter` with num below den, of num × (v + f) / (den − num) rounded up, 0 if none; v the
  live voices; f the number of names in the growth cells of k names, all together. No term reads more: any larger number
  gives the same report. In the counts, the seats K admitted in one cell stand for that many voices.
- **One seat stands for its cell.** The seats K admitted in one cell hold the same capabilities, keys, sponsors and
  roots, and every name of the cell is in the same seat ranges, so they are alike: as proposer, as maker, and as a
  bundle of one seat, the cell's first stands for the rest, and a bundle of the cell is every seat of it. In every order
  of ids, the seats K admitted come after every voice of the reach, in rising order of their cell's first name, the
  cell's first seat before the rest.
- **The values** are five: the fewest that can grow, the voices that alone can, the fewest that can take the charter, the
  voices that alone can, and the voices whose place in either list the two readings part on, which may be in the other
  list. Each fewest is found as in section 6 with the closure's `can` and `might`, from a floor of 1, over the
  candidates of every admission cell (each growth cell's `seat/` first name), every confirmation cell (each growth cell's
  `root/` first name, read with no seat there, and each live seat's), every rotation cell (each live seat's `seat/`
  name), and the cell holding `rule/charter`; null where nobody can. On a charter that sets `sealed`, nobody grows or
  takes it.
- **Zero steps.** Taking the charter includes changing `rule/charter` at once, so the fewest that can take it is never
  above the cell holding `rule/charter`'s, and is often below it: one approval that rotates any seat lets one seat take
  them all (A360).

## 8. The sentences

Each is a value of the report, read as follows. The model's `sentences` reads them off. A count k of two or more is
written in digits.

| Sentence | Said when |
| --- | --- |
| "Any one seat can admit unlimited voices and then decide anything." | Some voice is in both growth's alone lists. Where every live voice is, it is said so; otherwise "One seat can admit unlimited voices and then decide anything." The voices are those in both. Where none is, but some voice alone can grow, "Any one seat can admit unlimited voices." or "One seat can admit unlimited voices.", read the same way, naming those that alone can grow. "Admit" here is growth's: admit and confirm as roots |
| "2 seats acting together can amend every clause." | The fewest that can take the charter (section 7) is exactly k: "k seats acting together can amend every clause.", k in digits, naming nobody; with 1, "One seat alone can amend every clause.", naming the voices that alone can |
| "If this voice's key is lost, nothing can change." | A voice is in the needs of every decision of every commons whose fewest isn't null, and there is at least one such decision; said once for each such voice, naming it. And "If the keys that never signed are lost, nothing can change." where some voice never signed and every such decision's signed is false, naming them. Both may be said |
| "One seat can set aside any evidence or veto." | Exactly one voice is in powers anywhere for `rule/set-aside`. With k of them, "k seats can each set aside any evidence or veto.", naming them |
| "The charter is sealed: of its entries, only endings of keys can change." | Every charter cell but those under `ended/` is null. Other commons' cells change as their rules allow |
| "One seat alone can change the kernel version." | The cell holding `kernel` isn't null, and has an exact fewest k below the lower end of the fewest that can take the charter, or nobody can take it: "k seats acting together can change the kernel version."; with 1, naming the voices that alone can. Where genesis lists one version the cell is null (section 3), and this is never said |

The `kernel` cell is a capture route the charter's rule may guard less than itself: a version is a set of the kernel's
rules, so whoever can change it can change what every count, `apart` and ruling means. The report computes everything
under the version in force (section 9) and can't say what another would allow; the sentence says who can move it.

## 9. The bytes, and question 7

In the notation of [proofs](proofs.md) §7. Names are bytes; ids, voice ids and obligation ids rise as byte strings,
none twice.

```
question   = ... / [7]                                                         the strength report
strength   = [ [+ commons-strength], [+ voice-id], [* voice-id], [3*3 power], growth ]   voices; never signed; powers anywhere
commons-strength = [ commons, [* voice-id], fewest / null, [+ cell] ]          each commons of the charter and `charter`, rising; orderers, stall
cell       = [ name, name / null, decision / null ]                            from, to; rising from the empty name, the last to null
decision   = [ fewest / null, [* term], [* voice-id], [* voice-id], bool / null,
               [* voice-id], [* voice-id], [* voice-id], [* duty], [* bench], [* voice-id] ]
             fewest, terms, needs, alone, signed, vetoes, set aside, stall, duties, judges, unsure
fewest     = [ uint, uint / null ]                                             lo, hi; equal where exact; hi null where no coalition read is shown to work
term       = [ term-code, uint / null ]
term-code  = 0 count / 1 share-of / 2 by / 3 none / 4 obligation / 5 certified
duty       = [ obligation-id, [* voice-id], [* voice-id], [* voice-id] ]        waive, refute, set aside its evidence
bench      = [ uint, [* voice-id] ]                                            t, and who may sign verdicts
power      = [ action, [* voice-id] ]                                          rule/set-aside, rule/waive, oblige, in that order
growth     = [ fewest / null, [* voice-id], fewest / null, [* voice-id], [* voice-id] ]   grow; alone; take the charter; alone; unsure
voice-id   = seat-id                                                           of the seat that began the voice
```

A decision null is a null cell (section 3); a fewest null is a decision nobody can carry out. A genesis that can't be
adopted makes no ledger, so there is no reach and no report (A372, A375).

**Question 7.** A proof asks `[7]`. Its answer is the envelope every answer has, `[line, kernel-version, strength,
kernel-version / null, [* ruling-id]]`: the charter in force and its version, the report, and the version in force bare
and the line's marks ([proofs](proofs.md) §3). A checker computes the report in the reach and compares it byte for byte,
like any answer (proofs §8 step 12).

- **It needs the version in force.** The report applies the kernel's rules for counting, `apart`, rulings and set-asides
  under the version in force at the reach, with rulings. A checker that lacks it holds, naming it, as for any answer
  whose judgment needs a version (proofs §6). It needs no other version: it judges no event.
- **It has no subject.** Every reach has a charter in force, genesis's at least, so it is never `no-subject`.
- **Anything after the 7 is `malformed`** at step 1, as any question of a form section 7 doesn't list.
- **A proof is no lighter for it.** The reach is still whole: every voice on the line and every vouch must be there, and
  absence of a vouch is what keeps a count low.

## 10. Cost

Let v be the live voices, o the orderers, c the candidates, b the cells, g the growth cells, t the terms of a rule as it
reads for one name, and f one count, a maximum flow over the voices and the graph's edges, O(v × (v + e)) augmentations
each costing O(v + e), the seats admitted in one cell one node of that capacity.

- One reading of a rule is O(t × f). `can` reads it for each bundle, at most v + 2, each vouch choice, at most 2, each
  citation, at most 2, each proposer where an author is apart, and each maker under `certified`: at most
  4(v + 2) × c × o readings; `might` at most c × o.
- Each decision takes the terms, O(t × v × o × f); the upper end, c + 1 carryings; the search, at most 4,096 sets, two
  readings each; needs and alone, v each; vetoes, v × v readings with each proposer; stall, a carrying of each cell of
  the commons for each voice alone.
- Growth runs a closure for each coalition its two searches try, and `can` runs up to six orders. A closure takes at
  most g admissions, v + g confirmations and v rotations, and passes repeat only after a step, so there are O(v + 2g)
  passes; each tries every admission, confirmation and rotation cell, O(v + 2g) carryings, and each step adds the take
  and an admission its sponsors, O(v + 2g) more: at most O((v + 2g)³) carryings, as measured (section 15). Each
  carrying in the grown coalition reads its rule for the grown coalition's bundles, proposers and makers, one seat
  standing for each admitted cell, so v + g of each, not v + 2g.

So the report is polynomial, with the limit a constant: O(b × 4,096 × v × c² × o × t × f) for the decisions and
O(4,096 × (v + 2g)³ × (v + g)³ × t × f) for growth. Nothing is exponential: what the limit doesn't reach is a range. In
the model, in Python, the measured costs are in section 15; the kernel's would be far less, and isn't measured.

## 11. What was weighed

| | Says | Exact | Cost | Two checkers agree |
| --- | --- | --- | --- | --- |
| **Carried in the proof** (constitution, before P90) | What the prover says | Checked as an answer anyway | The same | Only if they compute it |
| **The exact fewest always** | The fewest | Yes | Exponential in the worst case: `all` of counts is a hitting set | Yes |
| **A range, exact where cheap** (drafts 1 to 3) | Floor, search, removal | Always holds the fewest | Bounded by the limit | Yes |
| **The coalition's moves left out** (draft 1) | What a coalition's rulings alone do | Wrong where it vouches, sets aside, bundles or makes its own obligations: six ways in round 1 | Lower | Yes, and wrong together |
| **Every choice of every move** | The true fewest with vouches, citations and bundles | Yes | Exponential: which vouches help a `share-of` is a choice over every subset | Yes |
| **Two readings** (drafts 2 and 3) | What a strategy shows and what a relaxation rules out | Exact where they agree, unsure where they part | Polynomial | Yes |
| **Confirm everything** (draft 2) | The closure with every seat it admitted rooted | Wrong where a root frees a path into an electorate: round 2 | The same | Yes, and wrong together |
| **Others' vouches fixed** (draft 2) | The graph as the reach has it | Wrong where a maker leaves a silent voice's vouch out: round 2 | The same | Yes, and wrong together |
| **Against everyone** | What K can force while others veto, refute, oblige and vouch | No: others' vouches move the graph, and fails and obligations are anyone's to add | A game | No fixed answer |
| **The closure of every charter change** | Capture through any change in any order | Yes | Unbounded: a new rule makes a new charter | Only with a bound written down |
| **The closure of admissions, rotations and confirmations** (drafts 2 and 3) | Capture by adding, taking over and rooting voices | Yes where the two readings agree | Polynomial: under `might` each step only makes later ones easier, and `can` follows fixed orders | Yes |
| **Bare too** | The report of the bare charter | Unknown wherever the line is | Twice | Yes |

- **The range wins.** The lower end is what security needs, and it is never wrong. The upper end is a real coalition.
- **Two readings win.** A reader takes "the fewest who can capture it" to mean everything that coalition can do on its
  own, and most of it is monotone. Where it isn't, the report says what it can show and what it can rule out, and the
  oracle measures how often they part (section 15).
- **The closure stops at what only adds.** An admission, a rotation and a confirmation each add voices, keys or paths, so
  under `might`, which counts electorates in the reach as it was, each makes later steps easier, and the closure reaches
  a fixed point in polynomially many steps. A change of a rule doesn't only add, and has no bound.

## 12. What's given up

- **Decisions, not contents.** A change the report says K can carry out may still be refused for its content, such as
  removing a root or a seat the charter's rule needs. Adoption is that check (judging §7).
- **Other changes in turn.** The closure reads admissions, rotations and confirmations. A coalition that changes the rule
  of a commons, adds an `oblige/` entry, removes silent voices to lower a `share-of` bar, or writes an `ended/` cut that
  drops another voice's old vouches, does it by a charter cell the report lists, and the reader composes the rest (O32,
  O38). The least fewest of every charter cell bounds every such route from below: fewer can change nothing.
- **Seats of others in one change, and pairs of names.** A bundle is of K's own seats. Rotating another's seat in the same
  change sets it apart under `apart subjects`; under regional capabilities a `share-of` over two names can be easier than
  over either (O36). The report reads neither in one change; the closure reads rotating another's seat as a step.
- **The two readings part.** Under a `share-of`, which vouches K makes, and which of a silent voice's vouches its block
  cites, are choices no polynomial rule settles: a vouch for a voice already counted can free another path to a silent
  member of the electorate and raise it. `can` tries none or all of each, and every order of the closure but a few;
  bundles that set K's own voices apart, an admitted root's sponsors, and a confirmation that frees a path are the same
  kind of choice. Where they matter the report says a range, unsure or null (A378, A385, A389, O37).
- **Nobody else acting.** The report doesn't say what K can do while others act against it, beyond who can veto, refute,
  stall and set aside, and those bind only an honest orderer where the rule has no `certified` term. A vouch by anyone
  changes counts, and in a `share-of` can raise the bar where a block must cite it (O33).
- **The charter's, not the record's.** Standing obligations on the record aren't read, nor branches, nor revocations of
  shares: a seat whose chain has branched opens nothing from there (judging §9), and the report still counts it able.
- **Founders who never signed are voices.** The report names them, and says what rests on them, but can't tell a lost
  key from an idle one.
- **A holder with two roots counts twice** ([counting](counting.md)). The report can't see it either.
- **A range for large groups.** Past 4,096 sets a fewest is a range, whose lower end may be far below the truth.
- **At the reach, under its version.** The report is as of its reach and the version in force there. A later vouch,
  admission or ruling changes it, and so does a new version, whose rules it can't read ahead of time.
- **The model's capabilities cover every name of every commons,** as the judging model's do. Regional capabilities
  change only which voices hold what on a name; the kernel's cases must cover them (section 14).

## 13. Checked

`research/strength/model.py` computes the report on the proofs model, and teaches question 7 to its private copy of
it. `research/strength/sim.py` runs:

- **Scenarios** A316 to A407 ([scenarios](scenarios.md)). A316 to A353 are draft 1's, A354 to A386 draft 2's, some with
  their worlds or values changed where a later round showed the truth differs (section 16); A387 to A399 are each world
  round 2's attacker and comparison built, and A400 to A407 the comparison's settlements and the worlds the mutants needed, each with the true value by
  replay, most also replayed by hand block by block. Each is also run through the oracle.
- **The oracle.** For each random world of 2 to 4 live voices, with admissions, rotations and vouches made under a random
  charter that genesis can adopt: for every cell and a few names inside each, and for every coalition, it replays in the
  verdicts model every proposer; every bundle of the coalition's own seats, where the charter's rule names `subjects`;
  its forbidden rulings made and set aside where it holds `rule/set-aside`; its vouches, every voice that may vouch for
  every live voice where no `share-of` is read, and otherwise each for one live voice or none, every such choice up to 64
  and past that none, each one alone, and every one for every voice of the coalition; its citations, everything, and
  where a `share-of` is read and some vouch may be left out, only what a block must and the coalition's own chains;
  passes, waivers and verdicts; and one of its orderers as the maker. From those it finds the fewest, the needs, the
  alone and the signed; each term's floor recomputed on the judging model's graph; the vetoes, by adding each voice's
  veto to what every live voice opened, in every cell where a `none` can bind a change of it, bundled names included;
  the stall, by replaying an `obligation` event, and each proposal with a standing obligation of the coalition's own of
  a kind nobody holds or one it holds, then a later proposal on which every voice outside the coalition gives every
  waiver and pass it may; and growth and capture, by a replay block by block of admissions at the growth cells' names,
  up to 3 in a cell of unlimited names and 8 where the report says more can, confirmations of any live seat, of only the
  seats the coalition admitted, or of none, and rotations into keys the coalition holds, each without new vouches and
  else with every voice of the coalition vouching for every other, citing everything or only what it must, bundling up
  to three of its seats and every seat of one cell it admitted where the charter's rule names `subjects`, with the seats
  it admitted ruling alone first, trying to change the charter's rule after every step, until the rule is changed and
  two roots are confirmed in a cell of unlimited names, or nothing more lands. A coalition that holds one that grows or
  takes the charter does too, its other voices silent. Every coalition's growth and stall are replayed in worlds of up
  to 4 live voices. A quarter of the worlds use a limit of 2 sets, and a quarter of 1, so that ranges are checked too.
- **What the oracle can't see.** It replays one voucher's vouch for one voice at most, which is enough (a strategy needs
  no more), but past 64 choices only some; it cites all of others' vouches or none, not some; its growth replay follows
  a few orders, so a "can't" it finds is not proof, and it reads 3 or 8 roots for unlimited; and it judges no world of
  more than 4 live voices.
- `research/strength/mutants.py` breaks the model rule by rule.

The results are in section 15.

## 14. What this settles, and edits other documents need

What [proofs](proofs.md) §11 collected, and where it is answered:

| Asked | Here |
| --- | --- |
| Constitution: what it would take to capture it, a report and never a refusal | Sections 1, 5, 7 and 8 |
| P11 and P90: every proof lets its checker compute it; proofs don't carry it | Section 9, question 7 |
| Judging §8: the fewest voices that make each term hold, by the count rule, and who can waive, set aside, rotate or confirm what; adoption's best case first | Sections 4 to 6. The forbidden rulings and the floor generalize the best case |
| Judging §9: a key granted `oblige` can stall its region | Section 5, stall, with a proposal's own standing obligations, and none where another can waive |
| Verdicts §9: for each `certified` term, t judges besides the maker, and the maker still chooses the reach | Section 5, terms and judges; section 2, the maker, its citations and honest orderers |
| Formats §9: founders who never signed | Section 5, never signed and signed |
| O16: hard cases say unknown | Sections 4 and 6 |
| O30: pruned history, which the report would have to state | Left with O30 |

Edits the other documents need, not made in this draft:

1. **Proofs**, the status line and "Out of this draft": the strength report is settled in [strength](strength.md).
   §3, the table of questions gains a row: "**Strength** of the charter in force | The strength report | strength §5 and
   §9"; "What a proof can't claim" loses "The strength of the constitution. Not in this draft". §6, "What needs a
   version" gains: "the strength report needs the version in force, with rulings"; and a level, a grant's standing and
   whether an event is in the reach still need none. §7, `question` gains `/ [7]  strength`, the results gain `strength`
   by reference to strength §9, and "Question 7 is reserved for the strength report (section 11). Until it is defined, it
   is `malformed`" becomes "Question 7 is the strength report ([strength](strength.md) §9). Anything after the 7 is
   `malformed`". §8, step 11: "`In` and the strength report have no subject to find". §11 becomes a pointer: "Settled in
   [strength](strength.md). A proof asks question 7; the checker computes the report in the reach under the version in
   force, and holds where it lacks it. Nothing else in proofs changes." §12 gains: "The strength report is the charter's
   at the reach, under its version. It needs the whole reach, since a vouch left out would lower a count."
2. **Constitution**, "Strength is stated, not enforced": "When a constitution is proposed, the kernel works out what it
   would take to capture it" becomes "Once a charter is in force, the kernel works out what it would take to capture it,
   with everything a few can do on their own ([strength](strength.md))"; the four sentences become "Any one seat can admit
   unlimited voices and then decide anything.", "2 seats acting together can amend every clause.", "If this voice's key
   is lost, nothing can change." and "One seat can set aside any evidence or veto."; and they gain "Each is read off the
   report (strength §8), which names the seats". A proposed charter's report is O31's.
3. **Judging** §8, "The strength report" item: "Settled in [strength](strength.md): the fewest voices that carry out each
   decision, with the coalition's own vouches, set-asides and seats, each term's floor, and who can waive, set aside,
   rotate, confirm, veto and stall. The best case of section 7 is its first part: its forbidden rulings are strength
   §4's, lifted where the coalition can set rulings aside." The status line's "Out of this draft" drops it. §9, "the
   strength report says so" links strength §5, and the stall item gains: "So can whoever can carry out a change of that
   commons, by a standing obligation on its own proposal, where nobody else can waive it." (§7's "each `oblige/` entry"
   now reads "each `oblige/` entry whose region is in the charter commons", made, as P192 records: a wording, which the
   judging model and the kernel already read so.)
4. **Verdicts** §9, "The strength report" item: "Settled in [strength](strength.md) §5: each `certified` term's t and its
   judges, the maker one of the coalition and apart." The status line's "Out of this draft" drops it.
5. **Formats** §9: "the strength report names them" links strength §5, "with every live voice whose live key never
   signed". §10's table gains a row for `research/strength/model.py`: "The report of [strength](strength.md) and
   question 7, on top of the proofs model. `sim.py` checks it against an oracle that replays every coalition with its
   own moves; `mutants.py` breaks it rule by rule".
6. **Counting**, "its strength is stated" links strength.md.
7. **Scenarios** A49: "Strength reported before" becomes "Strength reported once in force" (made, as scenarios is this
   draft's to edit). **README**, the status line (made).
8. **For the kernel's step,** not a document: `crates/kernel/src/proof/bytes.rs` reads question 7 as `malformed` today,
   and the kernel's cases must cover what the model can't express: regional capabilities (`rule/<action>`, `rule/waive`,
   `rule/set-aside`, `evidence/<kind>`, `verdict` and `oblige` on ranges, single-capability regions, capabilities on
   every name of a bundle, and capability ends as breakpoints), a genesis nobody could order or propose under that isn't
   sealed (A372, A373), voice ids as real seat ids, and the bytes of section 9.

## 15. Results

| Run | Result |
| --- | --- |
| Scenarios A316 to A407 | 218 of 218 checks hold, each scenario's world also agreeing with the oracle |
| `sim.py 300`, seeds 1 to 4: 300 random worlds each of 2 to 4 live voices | Not finished. Seed 1's worlds 0 to 47 ran, each in a child process with a limit of 20 minutes a world, before the machine, shared with another project, ran short of memory and the run was stopped: 0 mismatches. 1,095 decisions checked against every coalition replayed with its moves: 926 fewests exact and equal to the oracle's, 97 ranges each holding it, 72 never, as the oracle found, and no decision with an unsure voice. 1,297 term floors recomputed on the judging model's graph, 374 veto lists, 64 stall lists and 48 commons' stall fewests replayed. Growth and capture replayed in 48 worlds: 48 fewests that can grow and 48 that can take the charter compared, 42 and 44 of them exact. Of the 48 worlds, 25 had a limit of 1 or 2 sets, 18 a `share-of`, 8 a `certified` rule, 10 an admitted seat, 9 a vouch and 14 an obligation in the charter. Run whole, seed 1 passed world 221 with no limit a world, world 204 taking 13 minutes, and then ran for hours on a later world, reaching 2.5 GB, so the worlds want that limit. Seeds 2 to 4 and the rest of seed 1 are to be run |
| What the oracle broke while draft 3 was written | Faults of the oracle: its floor for a `certified` term whose `by` is `subjects` didn't count a bundled seat as a subject, though the floor reads `might` (A399), and its stall replay, with nobody able to propose, called an obligation binding that another voice could waive; and on a commons whose every decision is never, it found a stall that the model's null, as the comparison's C6 ruling has it, says isn't one: both now read the stall null where no cell that reads `met` can be carried out (A394). A325's world was changed, since under L1 its s1 could waive s0's obligation. A350 read as a range under the first draft of the new electorate rule, until the silent-roots bound made unanimity exact again where a silent root stands outside. And round 2's f_vouch_persists gave the true fewest as 4, but that was of one triple: {a, cy, k0} takes the charter, k0 a founder nobody sponsored, so the report's 3 is right, as replayed (A390). A mutant's search found one gap of `can`: confirming every seat it can, the silent ones first by id, spoiled a take that confirming only the seats it admitted keeps, so that order was added (A406) |
| `mutants.py 20 5`: 113 mutants, each a rule of sections 3 to 9 broken | 107 caught, all by the scenarios, their own values first and then the oracle on their worlds. Two are equivalent: `might`'s electorate holding the seats K admitted, where they have no root and no edge in, and a commons stalling where no cell reads `met`, which the rule that a stall must stop something already nulls. Four are not caught, and each makes `might` stricter: its electorate counted from the roots K confirmed, with the capabilities K's rotations give, setting apart only the sponsors it must, or none of an admitted seat's. A stricter `might` changes a value only where `can` fails and the truth holds, and no scenario, random world, or 150 further worlds of seed 7 is such a place. Mutants that first survived are caught by worlds written for them: A321's second, A342's third, A374's second, A378's second, A392's third, A394's second, A401's third, and A405 to A407 |
| Cost, in Python | Not measured for draft 3, for want of memory on the machine. Draft 2's model: a council of 3 of 6 voices, 34 cells, decisions 0.1 s and growth 0.7 s; of 14 voices, 66 cells, 1.2 s and 49 s; `certified` over three counts of 2 with the author apart, 9 voices 5.8 s and 11 s, 12 voices 49 s and 68 s; 40 voices, every one a root, `main` in 4.1 s and 87 charter cells in 8.9 s, its growth unfinished in 80 minutes. Draft 3's closure runs up to six orders and tries the take after every step, so its growth costs more than these by up to that factor, and is to be measured (O34) |
| `PYTHONHASHSEED=0 python research/proofs/sim.py 100 1` and `python vectors/check.py` | `vectors/check.py` unchanged, byte for byte. `research/proofs` is untouched and imports nothing of this model, so its run can't change; it wasn't run again for want of memory |

Not checked: regional capabilities, which the model can't express (section 14, item 8); worlds of more than 4 live voices
against the oracle; and the kernel, which doesn't build this yet.

## 16. What broke

Round 2 gave draft 2 to an attacker, to a blind implementer writing from the text and the lower models alone, and to a
comparison of the two on 122,791 values. Each finding, how draft 3 settles it, and the scenario that holds it:

| Finding | What broke | Draft 3 | Scenario |
| --- | --- | --- | --- |
| Attack H1 | `might` confirmed every seat it admitted and took the charter only at the fixed point, "since every step only adds"; under a `share-of` a confirmed seat freed a silent root's path into the electorate, so `might` ruled out a take that skipping the confirmation wins, and `can` confirmed before it could take | Confirmations are optional: `might` counts every electorate in the reach as it was, with a bound for its silent roots, and is argued a relaxation; `can` runs orders that confirm every seat it can, only those it admitted, or none, and tries the take after every step (sections 4, 7) | A387, A388, A406 |
| H2 | `can` chose vouches anew at each step, but a vouch is an event that stays | The closure keeps every vouch K made; a step vouches only where it must (section 7) | A389, A390 |
| H3 | The closure confirmed only K's own seats, though K can confirm a silent voice whose vouch lends a path | It confirms any live seat that isn't a root (section 7) | A391 |
| H4 | The maker chooses its reach and can leave out a silent voice's vouch that raises a `share-of` electorate; sentence 3 named a voice nobody needs | Without `certified`, the electorate counts on what K's block cites: what it must, and K's own chains; under `certified`, on everything (sections 2, 4) | A392, A407 |
| M1 | The kernel sentence ignored genesis's version list | With one version listed, the `kernel` cell is null (sections 3, 8) | A393 |
| M2 | A commons' stall was 1 wherever someone held `oblige`, even where nothing reads `met` | Only over cells that read `met` (section 5) | A394 |
| L1 | A stall another voice could waive was listed | Excluded: no voice outside the coalition may hold `rule/waive` (section 5) | A395, A325 |
| M3 | The oracle confirmed first, confirmed only K's seats, shortcut stalls, checked growth fewests only at 3 live voices, skipped vetoes where no `none` binds n alone, and never bundled a cell's seats | Each closed (section 13) | Section 13 |
| M4 | Section 10's growth bound | Restated: about O((v + 2g)³) carryings, one seat standing for each admitted cell (section 10) | |
| L2, L3 | Wording: the lower end's scan, removing a root, sentence 5, "grows" and "admit", "first by id", the check counts, unlimited cells and the 1 KiB limit | Each worded exactly (sections 3, 6, 7, 8, 15) | |
| Comparison C1 | Whether `might`'s sparing of bundled seats applies to a veto | For forbidding only (section 4) | |
| C2 | Candidates from an obligation the rule doesn't read | Only obligations read through `met` (section 6) | A401 |
| C3 | Vetoes read only the `none` terms binding n alone | Those binding the change K proposes, its bundle's names included (section 5) | A396 |
| C4 | "A voice in unsure is in neither its needs nor its vetoes" against the rule that made it so | Deleted: unsure may overlap the other lists (sections 5, 7, 9) | |
| C5 | A proposal's own obligation had to be cleared wherever its rule read `met` | It binds as section 4 reads any obligation (section 5) | A397 |
| C6 | The commons' stall fewest had no candidates or floor | Defined (section 5) | A401 |
| C7, C9 | Which sponsors `might` sets apart and draws edges from | The seats being admitted in a cell rule too; edges from every voice of K that may rule an action the charter's rule names (section 7) | A403, A404, A405 |
| C8 | A372 and A373 were built on a genesis that can't be adopted | Rebuilt sealed; such a genesis has no report (section 9) | A372, A373 |
| C10 | A bundle of several seats of one admitted cell | Read (sections 4, 7) | A398 |
| C11 | Veto-unsure for voices whose rulings close nothing | Only a voice that may veto is tried (section 5) | A402 |
| C12 | The model crashed on a `certified` term whose `by` is `subjects` | Fixed; candidates and judges read it (sections 5, 6) | A399 |
| C13 | Duties on a commons with no rule | It decides nothing and lists none (section 5) | A400 |
| Blind B1, B22 | How voice ids order, admitted seats among them | Seat ids as bytes; admitted seats after, by cell (section 7) | A336, A385 |
| B2 | A327's breakpoint at `seat/gone` merged away | The scenario says merged (section 3) | A327 |
| B4, B15 | An admitted cell's proposer, maker and bundle | One seat, its first, stands for the cell (section 7) | |
| B5, B23 | Sponsors of an admission | As C7 and C9 | |
| B7, B16, B17 | The lower end's sets, a null floor, "passes 4,096" | Any set; null floor is never; more than (section 6) | |
| B8, B9, B28 | As C6, C4, C13 | As those | |
| B10 to B14, B18 to B21, B24 to B27, B29 to B31 | Candidates where `by` is `subjects`; what sets an author apart; `might`'s proposers and makers; an electorate whose `by` is `subjects`; a veto under a `none` that sets subjects apart (as C1); refuters' graph; judges by `subjects`; "names subjects"; the closure's order; M's f; sentence wording at k of 2 or more; sentence 3's two wordings; bundles and signing; a bundle of n's own seat; a term counting and setting apart subjects | Each written in (sections 2, 4 to 8) | |
| B32, B33, B35 | A372, A373, A357's second world and A376 as built | Scenarios say what is built | A357, A372, A373, A376 |

Round 1, on draft 1, found: taking the charter searched too few candidates (H1, A354, A365); bundles of a coalition's own
seats (H2, A355); its own set-asides (H3, A356, A349) and vouches (H4, A357, A330); growth in one stage (H5, A358); a
proposal's own standing obligation as a stall (H6, A359, A325); sentence 2 read off one cell (M1, A360, A329, A319); a
veto binding only an honest orderer (M2, A361); the maker one of the coalition (M3, A362, A331, A323, A341); the kernel
version (M4, A335, A363); an oracle too weak (M5); `signed` and rotations (L1, A364); and a list of wordings (L2, L3,
A318, A332), with the blind implementer's S1 to S25 and the comparison's C1 to C5 (A365 to A374). Draft 2 settled each.
Draft 1's values that change with the coalition's own moves, and the scenarios that say so: A319, A323, A325, A329,
A330, A331, A335, A341, A343, A349. A320 and A348 keep their values with seats that can't set rulings aside, and A332
and A350 with live seats that rotate only with every voice.
