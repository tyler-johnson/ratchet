# The strength report

Status: draft 2. Proposed as normative. Modeled, not built: `research/strength/model.py` is the report and question 7, on
top of the proofs model, which it doesn't change, and `research/strength/sim.py` checks it against an oracle that
replays, in the verdicts model, every coalition of live voices on small worlds with every move of its own the coalition
has (section 13). What a constitution's strength is, exactly: for each decision the charter in force allows, the fewest
voices that can carry it out alone, with everything they can do on their own; the voices it can't do without; who can
stop or stall it; who holds the powers that aren't counts; what a few can capture through admissions, rotations and
confirmations in turn; its bytes, as a proof's question 7; and what it costs. It settles the constitution's "Strength is
stated, not enforced", P11 and P90, the "strength report" items of [judging](judging.md) §8 and [verdicts](verdicts.md)
§9, what [formats](formats.md) §9 says of founders who never sign, and O16. [Proofs](proofs.md) §11 collected what the
other documents asked of it; each request is answered in the section the table in section 14 names.

Draft 1 went to an attacker, a blind implementer and a comparison of the two. Draft 2 answers them (section 16): the
coalition's world now holds every move it can make on its own, its vouches, its set-asides, rotations of its own seats in
the same change, its own standing obligations and its own maker; growth is a closure over admissions, rotations and
confirmations; and where a coalition's choices aren't monotone, the report reads them two ways and says which values the
two readings settle.

Out of this draft, and left open: capture through charter changes other than admissions, rotations and confirmations
(section 12, O32), what a coalition can do against voices who act against it (O33), the report of a charter that is only
proposed (O31), the bounds a proof's checker may want on its cost (O34), the coalition choices the two readings leave
apart (O37), and `ended/` cuts as a capture route (O38).

## 1. Promises

1. **The report is a function of a reach.** It reads the charter in force there, genesis's seats, the counting graph
   there, and which live keys have signed there, and nothing else. Every checker holding the reach, and the kernel
   version in force there, computes the same report. It is never a refusal and changes no judgment.
2. **A known value is never wrong.** A value the report states is the true one: what the coalitions it speaks of can do,
   each with every move section 2 lists, by replay. Three kinds of value say less, and say so: a fewest can be a range
   `[lo, hi]` that holds the true fewest, with no upper end where no coalition the report reads is shown to work; a voice
   whose place in a decision's needs or vetoes, or in growth's lists, the report's two readings part on is listed as
   unsure instead (section 4); and `signed` is null where they part. The model checks this against an oracle that replays
   every coalition, with every move, on small worlds.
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
  in the reach, and as roots the live voices with `root/` entries in the charter in force;
- **who has signed**: whether some event in the reach, at any level, is under the voice's **live** seat or a share made
  under it. A key a rotation replaced counts for nothing here: the voice has signed only if its live key has;
- **the kernel version in force** at the reach (verdicts §2), whose rules for counting, `apart` and rulings the report
  applies.

**It reads no** evidence, ruling, `obligation` event, proposal, verdict, branch, revocation of a share or pin. It says
what the charter lets voices do, starting from a record with none of those in it. Standing obligations already on the
record, from events or from proposals carried out, are part of what happened, not of the charter. The report says
instead who can add them (section 5, stall).

**Its world.** A **coalition** K is a set of live voices. K **carries out** a change when, with nobody outside it making
any event:

1. a voice of K holding `propose` on the names proposes it. On the charter it may add to the change rotations of seats
   of K's own voices, each to a key K holds with the capabilities it had: a **bundle**. A bundled seat's voice is a
   subject of the change (judging §6), and its name is one more name the change changes;
2. its voices make every ruling they may of each action a `count`, `share-of` or `by` term of the rule as it reads for
   the change counts. A ruling a binding `none` would count from them (section 4, forbidden rulings) is made only where a
   voice of K holds `rule/set-aside` on every name of the change, and then that voice sets it aside: a ruling set aside
   counts for nothing in a `none` and still counts in `count`, `share-of` and `by` (judging §4);
3. its voices give a pass toward each obligation that binds the change, and a waiver of it, wherever they may;
4. its voices that may vouch vouch for whichever voices they choose, before the change is judged. A vouch adds a path
   (judging §5);
5. under a rule with a `certified` term, its voices sign verdicts after the rest, each as the kernel computes;
6. a voice of K holding `order` on the commons makes the block. The **maker** is taken out of every `certified` term's
   count and graph, as [verdicts](verdicts.md) §5 takes a block's maker out;

and then the decision is open for that block ([judging](judging.md) §7, verdicts §6). Every other live voice is
**silent**: it lends its paths, sits in electorates, and makes no event.

- **Why nobody else acts.** The report measures what a coalition can do without anyone's consent, which is what "the
  fewest who can capture it" means. What others can do against it is in lists (section 5): who can veto, refute, stall or
  set aside.
- **The maker is one of K.** A block always has a maker, and making it is an event. A coalition with no orderer can
  carry out nothing alone; an orderer the decision can't do without is in its `needs`. Verdicts §9's "t judges, besides
  the maker" is the `certified` term's own value, and the coalition holds the maker too.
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
  where the charter's rule names `subjects` somewhere, since only then can it help. Seats of voices outside K bundled
  in, and names other than seats, are not read (section 12, O36).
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
a run is merged from the lowest name up. A seat's name may be empty, as formats allows: the cell from `seat/` holds it.

**A cell is null** where adoption refuses every change of its first name, whatever the content:

| Cell | Why |
| --- | --- |
| On a charter that sets `sealed`, every cell of the charter but those under `ended/`. The other commons' cells are read as ever | Only `ended/` entries can be set ([blocks](blocks.md) §3) |
| `commons/`Y, for `charter` or a commons Y the charter has | A commons is never removed, and `{}` is its only content |
| `root/`s, where no seat is live at s | A `root/` entry names a live seat |

What each charter cell decides:

| First name | Decision |
| --- | --- |
| `seat/`s, s free | **Admit** a seat at s. It has no subjects |
| `seat/`s, s live | **Rotate** or remove the seat at s. Its voice is the subject |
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
capability covering every name of it. The rule `rule/X` holds when its terms hold as follows, with K's vouches added to
the graph:

| Term | Holds when |
| --- | --- |
| `all`, `any` | Every term holds, some term holds |
| `changes(from, to, r)` | r holds, where some name of the change is in the range. Otherwise it holds |
| `count(action, by, t, apart)` | The voices of K in `by`, holding `rule/<action>` on the names and not forbidden it, count for at least t, with `apart`'s voices out of the graph |
| `share-of(action, by, num, den, apart)` | With `apart`'s voices out: y, the count of the voices of K in `by` holding `rule/<action>` and not forbidden it, and e, the count of every live voice in `by` holding `rule/<action>`, have y at least 1 and y × den at least num × e |
| `by(seat, action)` | The voice live at that seat's name is in K, holds `rule/<action>`, and isn't forbidden it |
| `none(action, by, apart)` | Always: nobody makes a ruling it counts that isn't set aside |
| `met` | Each obligation that binds the change: some voice of K holds `rule/waive` on its whole region, or the voices of K whose seat names are in its `by`, holding `evidence/<kind>` on its region for one of its kinds, count for its at-least with its `apart` voices out |
| `certified(by, t, r, apart)` | r holds, and the voices of K in `by` holding `verdict` count for at least t, with `apart`'s voices and the maker m out of the graph |

- **Counting** is [counting](counting.md)'s rule on the graph of section 2: the largest number of paths from roots to the
  voices that share no voice.
- **Apart**, for proposer a: `author` takes out a's voice; `sponsors` takes out a's voice and its sponsors at admission;
  `subjects` takes out the change's subjects. A change of a commons other than the charter has none. A term's `by` of
  `subjects` is those voices.
- **An obligation binds** the change when it is an `oblige/` entry of the charter in force whose commons is X and whose
  region holds one of its names. A proposal adds none of its own, since the coalition chooses none to bind itself.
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
Three choices are not monotone: a vouch can raise a `share-of` electorate's count more than K's side; a bundle can set
K's own voices apart; and after growth, a root K admitted, proposing, sets apart the voices whose rulings admitted it
(section 7). For each change the report reads K twice:

- **can**: a strategy it exhibits. Every voice of K that may vouch vouches for every other voice of K, or, where the rule
  as it reads for the change has a `share-of` term, none does: both are tried. The bundle is none, each one seat of K's,
  or all of them, each tried. Each proposer of K is tried where the rule sets an author or sponsors apart, and each maker
  of K where it has a `certified` term; otherwise the first by id. What `can` finds, K can do.
- **might**: a relaxation every strategy fits. The rule is read for n alone; K's side of every term is counted with
  every vouch K may make for its own voices, with every seat of K as a subject where a term's `by` is `subjects`, and
  with only n's own subject where a term sets subjects apart or a `none`'s `by` is `subjects`, a term whose `by` is
  `subjects` and which sets subjects apart counting nothing; a `none` that sets subjects apart forbids none of K's
  seats, since each could be bundled and so spared; a `share-of` electorate is counted
  without K's vouches and, where it sets subjects apart, with every seat of K apart; after growth, its electorate holds
  no seat K admitted but has not confirmed, and counts from the roots but those K confirmed of voices already there.
  What `might` rules out, K can't do.

`can` implies the truth and the truth implies `might`, for every coalition, since each of K's strategies reads at most
what `might` reads and the strategies `can` tries are strategies. Where the two agree, the value is exact. They part only
under a `share-of` with voices of K that may vouch, under a charter rule that names `subjects`, and after growth where a
term sets sponsors apart (section 7).

These are judging §6 and §7's and verdicts §4's tests, read where only K acts: every voice of K is live where the change
is proposed and where it is judged, and nobody is admitted between. **Both readings are monotone in K**: another voice
only adds rulings, passes, waivers, verdicts, vouches and seats to bundle, and the rest stay silent where that is better.
So the fewest is well defined, and a voice the decision needs is one whose absence alone stops it.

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
4. **alone**: the voices that alone carry it out: v, where `can` holds for v alone. With one voice the two readings try
   every bundle it has and no vouch can help it, so alone is exact.
5. **signed**: true where `can` holds for the voices that have signed, false where `might` fails for them, and null where
   neither. False means it rests on a key that has never been used.
6. **vetoes**: v, where for some proposer a `can` holds with every live voice as K, a proposing it, and `might` fails for
   them once v also makes a ruling of each action of the `none` terms binding n, none set aside: a `none` then fails
   where it has v in its `by`, v isn't set apart by its `apart` for a, and v holds the action on n; and v's ruling counts
   wherever a `count`, `share-of` or `by` term counts that action, so a veto that also carries it out isn't one. A veto another way
   through survives isn't one, nor one in a decision nobody can carry out. It binds an honest orderer (section 2); the
   voices in set aside can set it aside.
7. **set aside**: the voices holding `rule/set-aside` on n. They can set aside any ruling on the proposal, a veto among
   them, and any evidence on its region (judging §4).
8. **stall**: on a commons other than the charter, where the rule as it reads for n reads `met`, the voices that alone
   can bind every later proposal changing n to an obligation others can't meet: those holding `oblige` on n, whose
   `obligation` event binds until the charter lifts it (judging §9), and those that alone carry out some change of the
   commons with a standing obligation of their own on its list, which binds every proposal in its region once carried
   out (judging §2). Such a proposal is bound by its own obligation too, so where the rule as it reads for that change
   reads `met`, the voice must clear it: hold `rule/waive`, or give a pass that counts for 1, of a kind it chooses. Empty
   on the charter, which nothing a key adds binds, and where the rule doesn't read `met`. The event route binds an honest
   orderer; a proposal's own obligation binds every maker, once its block is on the chain.
9. **duties**: for each obligation that binds n, in rising order of id: its id, the voices that can **waive** it
   (`rule/waive` on its whole region), the voices whose fail **refutes** it (holding `evidence/<kind>` on its region for
   one of its kinds, a seat name in its `by`, and counting at least 1 alone with its `apart` voices out, for some
   proposer, or with no proposer with nobody apart for an author: judging §3's "could count"), and the voices that can
   **set aside its evidence** (`rule/set-aside` on its region). A fail binds an honest orderer.
10. **judges**: for each `certified` term, in the rule's order: its t, and the live voices in its `by` holding `verdict`
    on n. A block counts t of them besides its maker. Each signs in its own reach, and the maker of each block still
    chooses which verdicts and which reach it judges, so leaving out a veto takes t judges who signed without it
    (verdicts §5's bound).
11. **unsure**: the voices whose place in needs or vetoes the two readings part on: for needs, where `can` fails for the
    live voices but v and `might` holds; for vetoes, where no proposer makes v a veto, and for some proposer a `might`
    holds without v's rulings, `can` fails with them, and either `might` still holds with them or `can` fails without
    them.

Per commons, the report names its **orderers**, the live voices holding `order` on it, and its **stall**: the fewest
voices that can stall it, a fewest as in section 6: 1 where a live voice holds `oblige` on some name of it; otherwise the
fewest that carry out some change of it with a standing obligation of their own on its list, clearing it where that
change's rule reads `met`; null on the charter and where nobody can. For the whole ledger it names:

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
  the `by` of a `count` or `share-of` term of the rule as it reads for n of that action, any live voice where the `by`
  is `subjects`; the voice of a `by` term, where it holds the action; that hold `verdict` and are in a `certified`
  term's `by`; that hold `rule/waive` on, or may give a pass toward, an obligation that binds n; that hold
  `rule/set-aside`, where a `none` binds n; that may vouch, where a `count`, `share-of`, `certified` term or an obligation
  is read; and every live voice, on the charter, where a `share-of` sets subjects apart. No other voice in a coalition
  changes what it carries out.
- **The floor** is the rule's terms' floors combined: `all` by the largest, `any` by the smallest of those not null,
  `met` by the largest of its obligations' (0 where none binds), `certified` by the larger of its own and its rule's,
  a `changes` that misses n 0, a null value never met; and then at least 1, since someone proposes. No coalition smaller
  than the floor carries it out.
- **Never.** If `might` fails for all the candidates together, fewest is null.
- **The upper end.** If `can` holds for all the candidates, take each out in turn, in rising order of id as bytes
  ([formats](formats.md) §8), wherever `can` still holds for those left. hi is the number left. If `can` fails for all
  of them, there is no upper end: hi is null.
- **The lower end.** Try sizes k from the floor up, while k < hi, or k is at most the number of candidates where hi is
  null. Before size k, add the number of sets of k candidates, C(c, k), to the sets tried so far; if that passes
  **4,096**, stop: fewest is `[k, hi]`. Otherwise try every set of k candidates: if `can` holds for one, fewest is
  `[k, k]`; if `might` holds for one, stop: fewest is `[k, hi]`; if `might` fails for every one, go on to k + 1. If
  every size below hi fails, fewest is `[hi, hi]`; with hi null, past every size, `[c, null]`.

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
  otherwise. A by-name s has the cell `[s, s` followed by 0`)` of its own: one name, so admitting there admits the seat
  the `by` names.
- **The closure** starts from K's voices and the world of the reach, and repeats, until nothing changes, each of these
  steps where K's voices so far carry out its change (section 4), each in rising order of first name or id:
  - **admit**: in a growth cell whose first name is free, admit a seat at every one of its names: as many as it holds,
    or where they are unlimited, M of them (below). Each holds every capability, under a key K holds, is live and no
    root, and is sponsored by the voices of K whose rulings admitted it: under `can`, those whose rulings the admission's
    rule counts as it reads for that cell, less each, in rising order of id, without whose ruling `can` still holds;
    under `might`, edges from all of those, but as sponsors to set apart only those without whose ruling `might` fails,
    the seats admitted ruling too. They join K;
  - **confirm**: confirm a seat of K that isn't a root, every seat K admitted in one cell at once;
  - **rotate**: rotate a live seat that was there before, K's own or another's, into a key K holds with every
    capability. Its voice joins K, with its paths, sponsors and root as they were.
- **What it gives.** K **grows** when it confirms seats in a cell of unlimited names: each is one more root, so it counts
  for one more than K's own, without end. K **takes the charter** when `rule/charter` can then be changed: a coalition
  that changes `rule/charter` sets a rule it alone meets, and then any entry, every commons' rule among them: it
  **decides anything**. Under `can`, the steps are taken in the order above and taking the charter is tried after each,
  since a step can make a later one harder under `share-of`; under `might`, every step only adds, and it is tried at the
  fixed point.
- **M**, the number of roots a cell of unlimited names is read as holding, is T + S + v + 3: T the largest at-least of
  any `count` or `certified` term of `rule/charter` and of any charter obligation, at least 1; S the largest, over the
  `share-of` terms of `rule/charter` with num below den, of num × (v + f) / (den − num) rounded up, 0 if none; v the
  live voices; f the names of the growth cells of k names. No term reads more: any larger number gives the same report.
  In the counts, the seats K admitted in one cell stand for that many voices.
- **Read as in section 4.** Every step and the change of `rule/charter` is a decision of section 4 read in the world the
  steps so far made, with K's voices so far as the coalition. So a root K admitted sets apart, proposing, itself and its
  sponsors where a term sets sponsors apart; an admitted seat holds `rule/set-aside`, so after an admission no ruling of
  K is forbidden; and a unanimous `share-of` holds after growth where K's side counts for its whole electorate, the
  roots it admitted being on both sides (A350, A374).
- **The values** are five: the fewest that can grow, the voices that alone can, the fewest that can take the charter, the
  voices that alone can, and the voices whose place in either list the two readings part on. Each fewest is found as in
  section 6 with the closure's `can` and `might`, from a floor of 1, over the candidates of every admission cell (each
  growth cell's `seat/` first name), every confirmation cell (each growth cell's `root/` first name, read with no seat
  there, and each live seat's), every rotation cell (each live seat's `seat/` name), and the cell holding
  `rule/charter`; null where nobody can. On a charter that sets `sealed`, nobody grows or takes it.
- **Zero steps.** Taking the charter includes changing `rule/charter` at once, so the fewest that can take it is never
  above the cell holding `rule/charter`'s, and is often below it: one approval that rotates any seat lets one seat take
  them all (A360).

## 8. The sentences

Each is a value of the report, read as follows. The model's `sentences` reads them off. A count k of two or more is
written in digits.

| Sentence | Said when |
| --- | --- |
| "Any one seat can admit unlimited voices and then decide anything." | Some voice is in both growth's alone lists. Where every live voice is, it is said so; otherwise "One seat can admit unlimited voices and then decide anything." The voices are those in both. Where none is, but some voice alone can grow, "Any one seat can admit unlimited voices." or "One seat can admit unlimited voices.", read the same way, naming those that alone can grow |
| "2 seats acting together can amend every clause." | The fewest that can take the charter (section 7) is exactly k: "k seats acting together can amend every clause.", k in digits; with 1, "One seat alone can amend every clause.", naming the voices that alone can |
| "If this voice's key is lost, nothing can change." | A voice is in the needs of every decision of every commons whose fewest isn't null, and there is at least one such decision; said once for each such voice, naming it. And "If the keys that never signed are lost, nothing can change." where some voice never signed and every such decision's signed is false |
| "One seat can set aside any evidence or veto." | Exactly one voice is in powers anywhere for `rule/set-aside`. With k of them, "k seats can each set aside any evidence or veto." |
| "The charter is sealed: only endings of keys can change." | Every charter cell but those under `ended/` is null |
| "One seat alone can change the kernel version." | The cell holding `kernel` has an exact fewest k below the lower end of the fewest that can take the charter, or nobody can take it: "k seats acting together can change the kernel version."; with 1, naming the voices that alone can |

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

A decision null is a null cell (section 3); a fewest null is a decision nobody can carry out. A voice in a decision's
unsure is in neither its needs nor its vetoes; one in growth's unsure is in neither alone list.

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

Let v be the live voices, o the orderers, c the candidates, b the cells, t the terms of a rule as it reads for one
name, and f one count, a maximum flow over the voices and the graph's edges, O(v × (v + e)) augmentations each costing
O(v + e), the seats admitted in one cell one node of that capacity.

- One reading of a rule is O(t × f). `can` reads it for each bundle, at most v + 2, each vouch choice, at most 2, each
  proposer where an author is apart, and each maker under `certified`: at most 2(v + 2) × c × o readings; `might` at
  most c × o.
- Each decision takes the terms, O(t × v × o × f); the upper end, c + 1 carryings; the search, at most 4,096 sets, two
  readings each; needs and alone, v each; vetoes, v × v readings with each proposer; stall, a carrying of each cell of
  the commons for each voice alone.
- Growth runs a closure for each coalition its two searches try: at most g + 2v + g steps to a fixed point, g the growth
  cells, each step trying every admission, confirmation and rotation cell, so O((g + v)²) carryings per coalition, and
  sponsors each admission v carryings more.

So the report is polynomial, with the limit a constant: O(b × 4,096 × v × c² × o × t × f) for the decisions and
O(4,096 × (g + v)² × v × c × o × t × f) for growth. Nothing is exponential: what the limit doesn't reach is a range. In
the model, in Python, the measured costs are in section 15; the kernel's would be far less, and isn't measured.

## 11. What was weighed

| | Says | Exact | Cost | Two checkers agree |
| --- | --- | --- | --- | --- |
| **Carried in the proof** (constitution, before P90) | What the prover says | Checked as an answer anyway | The same | Only if they compute it |
| **The exact fewest always** | The fewest | Yes | Exponential in the worst case: `all` of counts is a hitting set | Yes |
| **A range, exact where cheap** (drafts 1 and 2) | Floor, search, removal | Always holds the fewest | Bounded by the limit | Yes |
| **The coalition's moves left out** (draft 1) | What a coalition's rulings alone do | Wrong where it vouches, sets aside, bundles or makes its own obligations: six ways in round 1 | Lower | Yes, and wrong together |
| **Every choice of every move** | The true fewest with vouches and bundles | Yes | Exponential: which vouches help a `share-of` is a choice over every subset | Yes |
| **Two readings** (this draft) | What a strategy shows and what a relaxation rules out | Exact where they agree, unsure where they part | Polynomial | Yes |
| **Against everyone** | What K can force while others veto, refute, oblige and vouch | No: others' vouches move the graph, and fails and obligations are anyone's to add | A game | No fixed answer |
| **The closure of every charter change** | Capture through any change in any order | Yes | Unbounded: a new rule makes a new charter | Only with a bound written down |
| **The closure of admissions, rotations and confirmations** (this draft) | Capture by adding, taking over and rooting voices | Yes where the two readings agree | Polynomial: each step only adds | Yes |
| **Bare too** | The report of the bare charter | Unknown wherever the line is | Twice | Yes |

- **The range wins.** The lower end is what security needs, and it is never wrong. The upper end is a real coalition.
- **Two readings win.** A reader takes "the fewest who can capture it" to mean everything that coalition can do on its
  own, and most of it is monotone. Where it isn't, the report says what it can show and what it can rule out, and the
  oracle measures how often they part (section 15).
- **The closure stops at what only adds.** An admission, a rotation and a confirmation each add voices, keys or paths, so
  the closure reaches a fixed point in polynomially many steps. A change of a rule doesn't only add, and has no bound.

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
- **The two readings part.** Under a `share-of`, which vouches K makes is a choice no polynomial rule settles: a vouch for
  a voice already counted can free another path to a silent member of the electorate and raise it. Bundles that set
  K's own voices apart, and an admitted root's sponsors, are the same kind of choice. Where they matter the report says
  a range, unsure or null (A378, A385, O37).
- **Nobody else acting.** The report doesn't say what K can do while others act against it, beyond who can veto, refute,
  stall and set aside, and those bind only an honest orderer where the rule has no `certified` term. A vouch by anyone
  changes counts, and in a `share-of` can raise the bar (O33).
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

- **Scenarios** A316 to A386 ([scenarios](scenarios.md)). A316 to A353 are draft 1's, some with their worlds or values
  changed where a coalition's own moves change the truth (section 16); A354 to A375 are each world round 1's attacker,
  blind implementer and comparison built, with the true value by replay, most also replayed by hand block by block; A376
  to A386 are the worlds the mutants and random runs needed: a vouch that hurts, a maker chosen to keep a judge, a bundle of one seat
  where the readings part, an obligation a proposal can't clear, a voice that only sets aside, a root that confirms
  itself, a cell of one name, three roots, a second generation of sponsors, a closure `can` can't show, and a veto that also carries the change. Each is also
  run through the oracle.
- **The oracle.** For each random world of 2 to 4 live voices, with admissions, rotations and vouches made under a random
  charter that genesis can adopt: for every cell and a few names inside each, and for every coalition, it replays in the
  verdicts model every proposer; every bundle of the coalition's own seats, where the charter's rule names `subjects`;
  its forbidden rulings made and set aside where it holds `rule/set-aside`; its vouches, every voice that may vouch for
  every live voice where no `share-of` is read, and otherwise each for one live voice or none, every such choice up to 64
  and past that none, each one alone, and every one for every voice of the coalition; passes, waivers and verdicts;
  and one of its orderers as the maker. From those it finds the
  fewest, the needs, the alone and the signed; each term's floor recomputed on the judging model's graph; the vetoes, by
  adding each voice's veto to what every live voice opened; the stall, by replaying each voice's proposal with a standing
  obligation of its own; and growth and capture, by a greedy replay block by block of admissions at the growth cells'
  names, up to 5 in a cell of unlimited names, confirmations and rotations into keys the coalition holds, each without
  new vouches and else with every voice of the coalition vouching for every other, bundling up to three of its seats
  where the charter's rule names `subjects`, and with the seats it admitted ruling alone first, in two orders, with and without confirming voices that were there before, until
  the charter's rule is changed and two roots are confirmed in a cell of unlimited names, or nothing more lands. A
  coalition that holds one that grows or takes the charter does too, its other voices silent. A quarter
  of the worlds use a limit of 2 sets, and a quarter of 1, so that ranges are checked too.
- **What the oracle can't see.** It replays one voucher's vouch for one voice at most, which is enough (a strategy needs
  no more), but past 64 choices only some; its growth replay is greedy, so a "can't" it finds is not proof, and it reads
  5 roots for unlimited; and it judges no world of more than 4 live voices.
- `research/strength/mutants.py` breaks the model rule by rule.

The results are in section 15.

## 14. What this settles, and edits other documents need

What [proofs](proofs.md) §11 collected, and where it is answered:

| Asked | Here |
| --- | --- |
| Constitution: what it would take to capture it, a report and never a refusal | Sections 1, 5, 7 and 8 |
| P11 and P90: every proof lets its checker compute it; proofs don't carry it | Section 9, question 7 |
| Judging §8: the fewest voices that make each term hold, by the count rule, and who can waive, set aside, rotate or confirm what; adoption's best case first | Sections 4 to 6. The forbidden rulings and the floor generalize the best case |
| Judging §9: a key granted `oblige` can stall its region | Section 5, stall, with a proposal's own standing obligations |
| Verdicts §9: for each `certified` term, t judges besides the maker, and the maker still chooses the reach | Section 5, terms and judges; section 2, the maker and honest orderers |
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
   commons, by a standing obligation on its own proposal."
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
   every name of a bundle, and capability ends as breakpoints), voice ids as real seat ids, and the bytes of section 9.

## 15. Results

| Run | Result |
| --- | --- |
| Scenarios A316 to A386 | 159 of 159 checks hold, each scenario's world also agreeing with the oracle |
| `sim.py 300`, seed 2: 300 random worlds of 2 to 4 live voices, 155 of them with a limit of 1 or 2 sets | 0 mismatches. 7,117 decisions checked against every coalition replayed with its moves: 6,173 fewests exact and equal to the oracle's, 486 ranges each holding it, 458 never, as the oracle found. 52 decisions with an unsure voice, each one's settled values right. 7,882 term floors recomputed on the judging model's graph, 1,726 veto lists, 521 stall lists and 241 commons' stall fewests replayed. Growth and capture replayed block by block in 300 worlds: 241 fewests that can grow and 241 that can take the charter compared, 209 and 216 of them exact, and the alone lists of every voice. Seeds 1, 3 and 4 ran with the same code past worlds 204, 137 and 227 without a mismatch reported before they were stopped for want of memory; they are to be run again |
| What the oracle broke while draft 2 was written | One fault of the model: a voice tried as a veto had its own ruling count for nothing, so a veto that also carries the change was listed (A386). A reading the text left loose: a term's floor where a `none` spares subjects and bundling is read, now stated in section 4. The rest were faults of the oracle or of a scenario's expectation: the replay of growth first didn't bundle, then bundled one seat only, then didn't let seats a coalition admitted rule alone, so the sponsors of what they admitted were all of it (A384); and draft 1's expectations for A319, A329, A348, A349, A354, A365 and A366 were wrong once rotations and set-asides are moves, as replay showed |
| `mutants.py 20`, in eight runs of an eighth each: 79 mutants, each a rule of sections 3 to 9 broken | 79 caught: 77 by the scenarios, 9 of those because the model's own check that the floor is never above the upper end fired, and 2 by the random worlds alone. Thirteen survived earlier runs, each now caught by a scenario written for it (A340's second world, A342's, A337's sentence, A376 to A385). Argued equivalent, and so not listed: trying every author where no term sets one apart, every maker where no term is certified, and both vouch choices where no `share-of` is read |
| The worlds, seed 2 | 80 with an admitted seat, 45 a rotated seat, 60 a vouch, 100 an obligation in the charter, 49 a certified rule, 128 a `share-of`, 80 a charter rule that reads `subjects`, 273 a voice that never signed; one seat could grow in 230, and take the charter in 239 |
| Cost, in Python | A council of 3 of 6 voices, 34 cells: decisions 0.1 s, growth 0.7 s; of 14 voices, 66 cells: 1.2 s and 49 s. `certified` over three counts of 2 with the author apart, a hitting set: 9 voices 5.8 s and 11 s, 12 voices 49 s and 68 s. 40 voices, every one a root, three counts of 3 over disjoint seats: main `[3, 9]` in 4.1 s, 87 charter cells in 8.9 s; its growth, a closure for each of thousands of coalitions the search tries over 40 candidates, did not finish in 80 minutes, so at that size the model's growth is out of reach in Python and the kernel's must be measured (O34) |
| `PYTHONHASHSEED=0 python research/proofs/sim.py 100 1` and `python vectors/check.py` | Unchanged, byte for byte |

Not checked: regional capabilities, which the model can't express (section 14, item 8); worlds of more than 4 live voices
against the oracle; and the kernel, which doesn't build this yet.

## 16. What broke

Round 1 gave draft 1 to an attacker, to a blind implementer writing from the text and the lower models alone, and to a
comparison of the two on 1,720 worlds. Each finding, how draft 2 settles it, and the scenario that holds it:

| Finding | What broke | Draft 2 | Scenario |
| --- | --- | --- | --- |
| Attack H1 | Taking the charter searched only admission and confirmation cells' candidates, so a judge only `rule/charter` counts was never tried | Growth's candidates include `rule/charter`'s and every rotation cell's (section 7) | A354, A365 |
| H2 | `subjects` grows with each `seat/` name a change touches, so bundling one's own seat rotates another under `count(approve, subjects, 1)` | Bundles of the coalition's own seats are read; P162's claim holds only for other names (sections 2, 4) | A355 |
| H3 | A coalition's own set-asides lift a `none`'s count | No ruling is forbidden where the coalition holds `rule/set-aside`; set-aside holders are candidates | A356, A349 |
| H4 | A coalition's own vouches add paths, so "needs b" and sentence 3 were false | Its vouches are its moves; those who may vouch are candidates | A357, A330 |
| H5 | Growth was one stage: a `by` naming a vacant seat, growth in turn | Growth is a closure over admissions, rotations and confirmations; by-names are breakpoints | A358 |
| H6 | A proposal's own standing obligation stalls with only `propose` | Stall reads it, and only where the rule reads `met`; each commons names who can stall it | A359, A325 |
| M1 | Sentence 2 was read off one cell, while rotations take the charter with fewer | Sentence 2 reads the closure's fewest that can take the charter | A360, A329, A319 |
| M2 | The maker chooses the reach, so without a `certified` term a veto binds only an honest orderer | Said in section 2 and in each list it touches | A361 |
| M3 | A coalition with no orderer was "alone" | The maker is one of the coalition | A362, A331, A323, A341 |
| M4 | "Needs no kernel version", though the report applies one version's rules; the `kernel` cell a capture route | Computed under the version in force, held where a checker lacks it; a sentence for the `kernel` cell | A335, A363 |
| M5 | The oracle shared every restriction of the report and never checked taking the charter | The oracle replays every move above, and growth block by block, and checks both growth fewests | Section 13 |
| L1 | `signed` survived a rotation to an unused key | Signed reads the live key | A364 |
| L2 | Cost understated growth | Restated, with measured numbers (sections 10, 15) | |
| L3 | "Any one seat" read as every; sentence 4 understated set-aside; promise 1's "nothing else" left out who signed; vetoes "for some proposer" | Each worded exactly (sections 1, 5, 8) | A318, A332 |
| Blind S1 | As H1 | As H1 | A365 |
| S2 | A root the coalition admitted was read as setting nobody apart | It sets apart itself and its sponsors (section 7) | A366 |
| S3 | A cell of one name was read as unlimited | A cell holds as many seats as it has names | A367 |
| S4 | Candidates read two ways | An exact list (section 6) | A369 |
| S5 | A `certified` term after growth without its own rule | Every term is read as in section 4 after growth | A368 |
| S6, S7 | "A term whose cell is outside them", "covers that cell" | Gone: the closure reads every term in the world its steps made | |
| S8 | Whether sealing nulls other commons' cells | Only the charter's (section 3) | A328 |
| S9 | A `certified` term's value with no orderer | Nobody apart as the maker | A372 |
| S10 | With no proposer, whether `sponsors` is dropped | `author` and `sponsors` set nobody apart, `subjects` still applies | A373 |
| S11 | Sentence 3's wording, and its vacuous case | One wording; said only where some decision can be carried out | A370 |
| S12 | Sentence 4's "anywhere" | Powers anywhere | A316 |
| S13 | Sentence 1's list when only growth is 1 | The voices that alone can grow | A332 |
| S14 | Confirmation cells' candidates for a seat not yet admitted | The `root/` cell read with no seat there, and each live seat's | |
| S15 | Which actions a coalition rules with | The rule as it reads for the change; an admitted seat's sponsors are those whose such rulings admitted it | A348 |
| S16 | The growth floor | 1 | |
| S17 | The confirmation's maker | Any voice of the coalition, a seat it admitted included | A347 |
| S18 | Empty seat names | A name like any other (section 3) | A316 |
| S19 | Regions inside one capability; `order` on a commons | Said in section 4 | |
| S20 | `lifted/` entries | They lift what the report doesn't read (section 3) | |
| S21 | Signed at any level | Any level, the live key only | A364 |
| S22 | Question 7's form | As section 9 | A334 |
| S23 to S25 | Settled by draft 1 | Unchanged | A326, A340 |
| Comparison C1 | Sentence 3 in two wordings | One wording, and the constitution's edit (section 14) | A370 |
| C2 | "Two" against "2" | Digits | A371 |
| C3, C4 | No orderer, no proposer | Stated for every value (section 5) | A372, A373 |
| C5 | Unanimity over an empty electorate after growth | The closure reads it as section 4 does, as the replay does | A374 |
| Harness | A rule counting `waive` | Genesis refuses it | A375 |

Draft 1's values that change with the coalition's own moves, and the scenarios that now say so: A319 (one seat grows,
rotating a root first), A323 (the maker counts: three), A325 (stall reads `met`), A329 (one seat takes the charter by
rotation), A330 (a root's own vouch counts: two), A331 (only the orderer alone), A335 (held), A341 (the maker counts:
two), A343 (a `certified` floor with the maker apart: `[3, 4]`), A349 (roots it admitted set their own approvals aside:
one takes the charter). A320 and A348 keep their values with seats that can't set rulings aside, and A332 and A350 with
live seats that rotate only with every voice, so they still show what they were written for.
