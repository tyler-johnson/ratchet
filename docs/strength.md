# The strength report

Status: draft 4. Proposed as normative. Modeled, not built: `research/strength/model.py` is the report and question 7, on
top of the proofs model, which it doesn't change, and `research/strength/sim.py` checks it against an oracle that
replays, in the verdicts model, every coalition of live voices on small worlds with every move of its own the coalition
has (section 13). What a constitution's strength is, exactly: for each decision the charter in force allows, the fewest
voices that can carry it out alone, with everything they can do on their own; the voices it can't do without; who can
stop or stall it; who holds the powers that aren't counts; what a few can capture through admissions, rotations and
confirmations in turn; its bytes, as a proof's question 7; and what it costs. It settles the constitution's "Strength is
stated, not enforced", P11 and P90, the "strength report" items of [judging](judging.md) §8 and [verdicts](verdicts.md)
§9, what [formats](formats.md) §9 says of founders who never sign, and O16 and O34. [Proofs](proofs.md) §11 collected
what the other documents asked of it; each request is answered in the section the table in section 14 names.

Drafts 1 to 3 each went to an attacker, a blind implementer and a comparison of the two. Three rounds running, promise 2,
"a known value is never wrong", broke in new ways in the same places: growth, sponsors, and what a maker or judge may
leave out of a reach; and each round patched the two readings. Draft 4 changes their structure instead (section 16):

- **`can` is a certificate.** Every value the report gives from `can` comes with a witness, the events of the strategy
  in order, which the report's record carries. The model replays each witness as events on the verdicts model and keeps
  it only where it carries the decision out; one that fails is dropped, and the value falls back to a range. So `can`
  implies the truth by construction, and its search may grow without a new argument (sections 4, 7, 9).
- **`might` is a relaxation by construction,** argued as two lemmas a reader can test (sections 4 and 7): no sponsor of
  a seat K admitted is set apart on K's side but those every strategy's admission needs, an electorate is read on what
  every block must cite for every rule, every move that only helps K is taken at once, and subjects and bundle sparing
  are read only where bundles are.
- **A veto** is one only where `might`, sparing what K could bundle, fails with its rulings (section 5).
- **Growth has a limit of its own,** past which its values are ranges, and the report says where it stopped (section 7).

Out of this draft, and left open: capture through charter changes other than admissions, rotations and confirmations
(section 12, O32), what a coalition can do against voices who act against it (O33), the report of a charter that is only
proposed (O31), the coalition choices the two readings still leave apart (O37), and `ended/` cuts as a capture route
(O38).

## 1. Promises

1. **The report is a function of a reach.** It reads the charter in force there, genesis's seats and version list, the
   counting graph there, and which live keys have signed there, and nothing else. Every checker holding the reach, and
   the kernel version in force there, computes the same report. It is never a refusal and changes no judgment.
2. **A known value is never wrong.** A value the report states is the true one: what the coalitions it speaks of can do,
   each with every move section 2 lists, by replay. `can` implies the truth, by construction: every value it gives
   names a witness that has been replayed (section 4). The truth implies `might`, by the lemmas of sections 4 and 7.
   Three kinds of value say less, and say so: a fewest can be a range `[lo, hi]` that holds the true fewest, with no
   upper end where no coalition the report reads is shown to work; a voice whose place in a decision's needs, alone,
   vetoes or stall, or in growth's lists, the report's two readings part on is listed as unsure instead (section 5); and
   `signed` is null where they part. The model checks this against an oracle that replays every coalition, with every
   move, on small worlds, and against a bounded search of every order of growth's steps.
3. **Unknown is exact.** Which values are ranges, unsure or null, and what they are, is fixed by this text, so two
   conforming checkers give the same bytes, witnesses included.
4. **Its cost is bounded.** It is polynomial in the charter and the graph, times two fixed limits: on the sets of voices
   tried for each fewest, and on the carryings growth's closures read (sections 6, 7 and 10). What would take more is a
   range, not a longer search.
5. **The constitution's four sentences can be read off it** (section 8), with two more: a sealed charter, and a kernel
   version that fewer can change than can take the charter.

## 2. What it reads, and the world it speaks of

**It reads** the reach's line:

- the **charter in force**, with rulings. The report has no bare reading. It is the strength of the charter the line
  has. A charter in force only through a ruling shows in the answer's envelope, as every answer's does (section 9);
- **the graph** ([judging](judging.md) §5): every voice on the line, the sponsors of each at admission, the full vouches
  in the reach, and as roots the live voices with `root/` entries in the charter in force; and of each vouch, whether
  it is in the reach of the charter line's last block, of a commons' last block, or of the last event of a live key;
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
5. under a rule with a `certified` term, its voices sign verdicts after the rest, each as the kernel computes in the
   reach it cites, which the judge chooses (verdicts §2: its cut is its own reach);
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
- **What a block must cite.** A block's reach holds what its maker cites. It must cite the charter line's last block;
  on a commons other than the charter, that commons' last block, which is the lowest valid block event reporting the
  commons' head block; and each event it judges with. Every event K makes chains after the last event of its key, so
  the block reaches the **whole reach of K's live keys' chains**: the last event of each, with everything that event
  saw. Others' vouches outside those it may leave out. So a `share-of` electorate is counted on what K's block cites
  (section 4): a vouch by a silent voice raises it only where a block must cite it, or where a chain of K's saw it.
- **Judges choose their reach too.** Under a `certified` term K's judges are K's: each signs in the reach it cites, and
  needn't cite what the block needn't. A block's reach holds every counted verdict's (verdicts §5), so a judge citing
  only what the block must adds nothing to it. A `certified` rule's electorate is read on what the block cites, as any
  other's (A407, A410).
- **Others' rulings bind only an honest orderer.** A block's maker chooses its reach. Where the rule has no `certified`
  term, nothing judges a block again with what its maker left out, so a veto, a fail or an `obligation` event in the
  reach binds only a maker that includes it. The lists of section 5 say who can veto, refute and stall against an honest
  orderer; against a dishonest one only a `certified` term binds, by verdicts §5's bound, and only through judges who
  aren't K's.
- **Decisions, not contents.** The report reads which names a change touches, never what it sets. That the content can
  be adopted ([blocks](blocks.md) §3, judging §7) is the coalition's to choose. The exceptions are the cells where
  adoption refuses every content by the name alone (section 3).
- **One name, and its own seats.** Each decision is a change of one name, with the bundles K may add. Any other name added
  only adds conditions: a `changes` that binds more, more obligations, and a ruling needs its action on every name. Its
  own seats can make it easier, since `subjects` grows with each `seat/` name a change touches: under
  `count(approve, subjects, 1)` a seat's rotation is easy to anyone who bundles its own (A355). **Bundles are read** only
  on the charter, where the charter's rule names `subjects` somewhere, as some term's `by` or in some term's `apart`,
  since only then can one help. Seats of voices outside K bundled in, and names other than seats, are not read
  (section 12, O36).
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
section 2 with the vouches K has made added, on what the block cites:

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

- **Counting** is [counting](counting.md)'s rule: the largest number of paths from roots to the voices that share no
  voice.
- **Apart**, for proposer a: `author` takes out a's voice; `sponsors` takes out a's voice and its sponsors at admission;
  `subjects` takes out the change's subjects. A change of a commons other than the charter has none. A term's `by` of
  `subjects` is those voices, a `none`'s included. A term whose `by` is `subjects` and which sets subjects apart counts
  nothing, under both readings: the voices it counts are the voices it sets apart.
- **An obligation binds** the change when it is an `oblige/` entry of the charter in force whose commons is X and whose
  region holds one of its names. A proposal adds none of its own, since the coalition chooses none to bind itself, but
  where it stalls (section 5): there its own obligation binds it as this section reads any. Where `met` is read more than
  once, each reading lists every obligation that binds again, in rising order of id.
- **A `none` binds** unless it sits inside a `changes` whose range misses every name of the change (judging §7).
- **Forbidden rulings.** A voice of K is forbidden an action, for proposer a, when a `none` of that action that binds has
  the voice in its `by` and not set apart by its `apart` for a, and no voice of K holds `rule/set-aside` on the change's
  names. Its ruling would close the decision, so it makes none, and it counts toward nothing of that action. It still
  sits in a `share-of` electorate, as in adoption's best case (judging §7), which this generalizes. Where a voice of K
  can set rulings aside, no ruling of K is forbidden.
- **A term's action is never `waive` or `set-aside`** ([formats](formats.md) §7). Genesis refuses such a rule, so no
  report reads one (A375).

**Two readings.** Most of K's choices only help it: another ruling, pass, waiver or verdict never closes anything, and
a vouch for its own voices only adds paths to them. Some choices can hurt. A vouch, or a citation of a silent voice's
vouch, can raise a `share-of` electorate more than K's side, and once made a vouch stays. A bundle can set K's own
voices apart. After growth, a root K admitted, proposing, sets apart the voices whose rulings admitted it (section 7),
and a root K confirms can free another's path into an electorate. Which of these to make is a choice over subsets that
no polynomial rule settles, so for each change the report reads K twice: `can` exhibits a strategy and replays it, and
`might` is a relaxation every strategy fits.

**can**: a strategy it exhibits, which is then replayed.

- **Vouches**: no new vouch first; then every voice of K that may vouch vouches for every other voice of K. Both are
  tried everywhere, in that order. The vouches K has already made (section 7) stay.
- **Citations**: the block cites everything; or, where the rule as it reads for the change has a `share-of` term and
  some vouch in the reach is one a block may leave out, only what it must (section 2): the charter line's last block, X's
  last block, and the whole reach of K's live keys' chains. K's judges cite what the block cites. Both are tried there,
  and the narrower graph is read for every term of the rule.
- **Bundles**, where bundles are read: none; each one seat of K's; every seat of one cell K admitted (section 7); and all
  of them, each tried, never n's own seat, which the change already names. One seat of an admitted cell is its first,
  which stands for the rest.
- **Proposers and makers**: each proposer of K is tried where the rule as it reads for the change, or an obligation it
  reads, sets an author or sponsors apart, and each maker of K where it has a `certified` term; otherwise the first by
  id. The proposer and the maker are each one seat: of an admitted cell, its first.
- **Its witness.** A strategy whose reading holds is **replayed**: its events are made in order on the reach, on the
  kernel's rules, and judged. They are K's new vouches; the proposal, with any content, its bundled seats rotated to new
  keys with the capabilities they had; each ruling of an action the rule counts by each voice of K that may make it
  (those a binding `none` would count made and then set aside by the first of K by id that holds `rule/set-aside`, and
  otherwise not made); each waiver and pass toward each obligation that binds the proposal, by each voice of K that may
  give it, a pass of the first kind it holds; each verdict, where the rule has a `certified` term; and the maker's
  block, citing as the strategy says. Each event cites what the block cites. The strategy holds only where every one of
  its events is admitted and the decision is open for the maker's block (judging §7). A strategy whose replay fails is
  dropped and the next one tried, in the order above; where none is left, `can` fails. The events are the strategy's
  **witness**, and the report carries it (section 9), with its coalition: the voices that make its events and those
  whose seats it bundles.
- **A witness serves larger coalitions.** The truth is monotone in K, since another voice may stay silent, so `can`
  holds for K where a witness already found for the same decision (and the same proposer, or veto, where one is fixed)
  has its coalition within K, before any strategy of K's own is tried. "Already" is in the order sections 5 and 6 read
  coalitions, so every checker finds the same.

  What `can` finds, K can do: not by an argument about the reading, but because its witness, replayed, did it.

**might**: a relaxation every strategy fits. The rule is read for n alone, which drops only conditions, for each proposer
of K where the rule sets an author or sponsors apart or reads a `share-of`, and for each maker of K under `certified` or a
`share-of`; it holds where it holds for some pair. For proposer a and maker m:

- **K's side** of every term is counted on the reach's whole graph, with every vouch K has made and every vouch K may
  make for its own voices, from every root it has confirmed (section 7); with every seat of K as a subject where a term's
  `by` is `subjects` and bundles are read, and otherwise n's own subject alone; and set apart **least**: a, and where
  sponsors are apart a's sponsors at admission if a is a voice of the reach, since the reach fixes those, and of a seat
  K admitted only the sponsors every strategy's admission of its cell needs (section 7); and n's own subject where a
  term sets subjects apart.
- **Forbidding** sets apart **most**: where bundles are read, a `none` that sets subjects apart forbids none of K's seats,
  since each could be bundled and so spared; for a seat K admitted, every voice of K that may have sponsored it (section
  7). A `none` whose `by` is `subjects` holds n's own subject alone, since a bundle only adds voices it forbids.
- **A `share-of` electorate** is counted **in the reach as it was**: its voices the reach's live voices with the
  capabilities the reach gives them, no seat K admitted among them, and n's own subject alone where its `by` is
  `subjects`; counted from the reach's roots, none K confirmed; on what every block with that proposer and maker must
  cite: the line's sponsorships, the vouches in the reach of the charter line's last block, of X's last block, and of the
  last events of a's and m's live keys, unless a key K holds has replaced them (section 7), and no other vouch, K's or
  anyone's. That holds for every rule, `certified` included. It is set apart **most**: where bundles are read, every seat
  of K where it sets subjects apart, and for a seat K admitted proposing, every voice of K that may have sponsored it.
  Beside that, let i be the electorate's **silent roots**: the voices of it outside K that are roots of the reach, have
  no edge out of them in the reach's graph, and aren't set apart. The term holds when y is at least 1, y × den at least
  num × e, and y × (den − num) at least num × i.

What `might` rules out, K can't do, by the lemma below.

**Lemma 1 (`might` is a relaxation).** Let S be any strategy of K for a change of n, in any world the closure of section 7
can reach: its proposer a, maker m, bundle, vouches, citations and judges' citations. If S carries the change out, the
`might` reading holds for a and m.

*Proof.* Take each term of the rule as it reads for S's change; reading n alone drops terms (a `changes` that binds only a
bundled name, an obligation only a bundled name binds), and dropping a term of an `all` or an obligation of a `met` only
helps, while S's `any` holds by a term n alone also has. (1) *K's side.* S counts voices of K that rule; `might` counts
every voice of K holding the action and not forbidden by its most-apart forbidding, a superset, since S's forbidden
rulings are forbidden by S's own apart, which sets apart at most what `might`'s forbidding does, and a subject of S's
bundle is a seat of K. S's graph is the reach's, with S's sponsorships, S's vouches and those of others its block cites,
all within the reach's whole graph with every vouch K may make for its own voices: a vouch of S's for a silent voice
adds no path to a voice of K that a vouch for that voice of K wouldn't. S's roots are the reach's and those K confirmed,
within `might`'s. S sets apart at least a, a's sponsors if a is of the reach or the sponsors its admission needed
(section 7) if not, and n's subject: `might`'s least. Flow is monotone in targets, edges and roots and antitone in what
is set apart, so y_S ≤ y, and each `count`, `by`, `met` and `certified` term S meets, `might` meets. (2) *The
electorate.* S's electorate holds every live voice in its `by` holding the action, so the reach's live voices with the
reach's capabilities among them (a rotation only adds); S's block cites at least the line's last block, X's last block
and, through S's proposal and block, a's and m's live keys' chains, and S's judges cite what they like but add nothing
to the block's reach that the block hasn't; S's roots include the reach's; S sets apart at most `might`'s most. So e_S ≥
e. (3) *Silent roots.* A silent root with no edge out makes no event in S, so it has none in S either; each is a path of
its own that no path to K's side uses, so e_S ≥ y_S + i. So where S's `share-of` holds, y_S × den ≥ num × e_S ≥ num ×
max(e, y_S + i), and since y ≥ y_S, y × den ≥ num × e and y × (den − num) ≥ y_S × (den − num) ≥ num × i. Every term
holds. ∎

The lemma is the claim the oracle and the bounded search test (section 13): a strategy they find that `might` ruled out
breaks it.

**Monotone in K.** The truth is monotone in K: another voice may stay silent. So is `might`: another voice adds to K's
side, to what it may vouch and bundle and to its proposers and makers, and only takes silent roots out of i. A
strategy of `can`'s own is not, since its readings cite K's chains whole, and may fail for a coalition where it holds for
a part of it; but a witness found for the part serves the whole (above), so the values read from `can` are too, in the
order they are read. So the fewest is well defined, and a voice the decision needs is one whose absence alone stops it.

**Where they part.** Where the two agree, the value is exact. They part under a `share-of` with voices of K that may
vouch, or a vouch a block may leave out, or a chain of K's that saw a vouch; under a charter rule that names `subjects`;
and after growth where a term sets sponsors apart or a confirmation frees a path (section 7). Where `can`'s replay of a
strategy fails though its reading held, which no scenario or random world has shown, they part there too.

These are judging §6 and §7's and verdicts §4's tests, read where only K acts: every voice of K is live where the change
is proposed and where it is judged, and nobody is admitted between.

## 5. What the report says of each decision

A decision is twelve values, in this order. Each list names voices by id, rising.

1. **fewest**: the fewest voices that carry it out, exactly or as a range (section 6); null where all the live voices
   together can't.
2. **terms**: each term of the rule as it reads for n, in the rule's order, with its **floor**: the fewest voices of the
   kind it counts that it takes, read under `might` with every live voice as K, or null where all of them together can't
   make it hold. A `changes` that misses n is left out and one that holds n is read through; `met` is read as each
   obligation that binds n, in rising order of id, at each place it is read; a `certified` term comes before the terms of
   its own rule. The values:

   | Term | Floor |
   | --- | --- |
   | `count` | t, where for some proposer the live voices section 4 would count count for t. Otherwise null |
   | `share-of` | For each proposer where y and e, as `might` reads them with every live voice as K (e on what every block must cite, no key's chain added), have y at least 1 and y × den at least num × e: the larger of 1 and num × e / den rounded up. The least of those; null where there are none |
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
   included, none set aside. `might` here is section 4's relaxation, sparing included: a `none` then fails where it has v
   in its `by`, v isn't set apart by its `apart` for a as `might` sets apart most (so, where bundles are read, never
   where it sets subjects apart, since K could bundle v's seat), and v holds the action on the change's names; and v's
   ruling counts wherever a `count`, `share-of` or `by` term counts that action, so a veto that also carries it out isn't
   one. Only the proposer is fixed; bundles, vouches, citations and makers range as section 4 says. So "v can stop it"
   rests on `might`, and holds of every strategy. Only a voice that **may veto** is tried: one in the `by` of a `none`
   that binds n alone, or n with one live seat bundled where bundling is read, that holds its action and isn't set apart
   by it for some proposer. Any other voice's rulings close nothing, and it is neither a veto nor unsure. A veto another
   way through survives isn't one, nor one in a decision nobody can carry out. It binds an honest orderer (section 2);
   the voices in set aside can set it aside.
7. **set aside**: the voices holding `rule/set-aside` on n. They can set aside any ruling on the proposal, a veto among
   them, and any evidence on its region (judging §4).
8. **stall**: on a commons other than the charter, where the rule as it reads for n reads `met`, the voices v that alone
   can bind every later proposal changing n to an obligation no voice but v can clear. No other live voice may hold
   `rule/waive` on n, since a waiver clears any obligation; and v holds `oblige` on n, and makes an `obligation` event
   of a kind nobody holds, which binds until the charter lifts it (judging §9); or v alone carries out some change of the
   commons whose proposal lists a standing obligation of v's own, on every name of the commons, which binds every
   proposal in its region once carried out (judging §2). The changes tried are every cell of the commons, each at its
   first name, before merging, in rising order. That obligation binds v's own proposal too, as section 4 reads any
   obligation: where `met` is read so that it must be met, v clears it, by holding `rule/waive`, or, under `can`, by a
   pass that counts for 1 of a kind no other voice holds, under `might` of any kind v holds; counted, under both, on the
   reach's graph with v's vouches and nobody set apart, so v needs a path. Under `can`, the obligation event or the
   change is v's witness, replayed. Empty on the charter, which nothing a key adds binds, and where the rule doesn't read
   `met`. The event route binds an honest orderer; a proposal's own obligation binds every maker, once its block is on
   the chain.
9. **duties**: on a commons with a rule, for each obligation that binds n, in rising order of id: its id, the voices
   that can **waive** it (`rule/waive` on its whole region), the voices whose fail **refutes** it (holding
   `evidence/<kind>` on its region for one of its kinds, a seat name in its `by`, and counting at least 1 alone with its
   `apart` voices out, `subjects` taking out n's own subject on the charter and nobody elsewhere, on the reach's graph
   with no vouch added, for some proposer, or with no proposer with nobody apart for an author: judging §3's "could
   count"), and the voices that can **set aside its evidence** (`rule/set-aside` on its region). A fail binds an honest
   orderer.
10. **judges**: for each `certified` term, in the rule's order: its t, and the live voices in its `by` holding `verdict`
    on n, n's own subject where the `by` is `subjects`. A block counts t of them besides its maker. Each signs in its own
    reach, and the maker of each block still chooses which verdicts and which reach it judges, so leaving out a veto
    takes t judges who signed without it (verdicts §5's bound).
11. **unsure**: the voices whose place in needs, alone, vetoes or stall the two readings part on: for needs, where `can`
    fails for the live voices but v and `might` holds; for alone and stall, where `can` fails for v alone and `might`
    holds; for vetoes, where v may veto, no proposer makes v a veto, and for some proposer a `might` holds without v's
    rulings, `can` fails with them, and either `might` still holds with them or `can` fails without them. A voice unsure
    of one list may be in another: needed and unsure as a veto, or the reverse.
12. **witnesses**: the witnesses of the values `can` gives (section 9): the fewest's coalition shown to work, where
    fewest has an upper end; each voice alone; each voice not needed and not unsure, the live voices but it; the voices
    that signed, where `signed` is true; for each veto, every live voice with the proposer that makes it one; for each
    voice that may veto and is neither a veto nor unsure, every live voice with its rulings made, for each proposer whose
    proposal opens; and each stall. Each value rests on a witness whose voices that act are among the coalition it speaks
    of, with its proposer where it names one. The same witness serves every value it fits, and each is listed once.

**A commons with no rule** decides nothing (judging §6: no entry, nothing opens): every decision of it is never, with no
terms, needs, alone, vetoes, stall, duties or witnesses; its set aside still lists the holders of `rule/set-aside`, its
judges and unsure are empty, and its signed is false, since `might` fails for every coalition.

Per commons, the report names its **orderers**, the live voices holding `order` on it; its **stall**: the fewest
voices that can stall it, a fewest as in section 6, null on the charter, where no cell of the commons reads `met`, and
where `might` fails on every cell that reads `met` for all the live voices together, since then nobody carries one out
and a stall would stop nothing; and the stall's witness, where it has an upper end.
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
  k + 1. The sets of a size are read in lexicographic order of their voices' ids, rising: that fixes which coalition's
  witness is kept, and changes no value. If every size below hi fails, fewest is `[hi, hi]`; with hi null, past every
  size, `[c, null]`, even where that puts lo below the floor.
- **Its witness** is that of the coalition shown to work: the set the lower end found, or else the one the upper end
  left. Reading order matters to witnesses in one more way: a witness already found serves a larger coalition (section
  4), so the readings are in the order this section gives, before needs, alone, signed, vetoes and stall, in that order.

Fewest is **exact** where its two ends are equal, and is then written as both. Otherwise it is a range, and the true
fewest is in it: the floor and every size passed are lower bounds, and the upper end is a coalition that works.

- **Unknown is only this, unsure and a null signed.** Every other value of the report is exact. Which values are ranges
  depends only on the candidates, the floor, the order of ids, the limits, the two readings and the replays, so every
  checker gives the same.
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
  - **admit**: in a growth cell whose first name is free, admit a seat at every one of its names in one change: as many
    as it holds, or where they are unlimited, M of them, the first at the cell's first name and the rest at that name
    followed by one byte 0, two, and so on. Each holds every capability (every action of the kernel, every action a seat
    of the reach holds, and a pass of every kind a charter obligation names), under a key K holds, is live and no root.
    They join K;
  - **confirm**: confirm a live seat that isn't a root, K's or a silent one's, every seat K admitted in one cell at once.
    A silent seat confirmed stays silent;
  - **rotate**: rotate a live seat of the reach, K's own or another's, into a key K holds with every capability. Its voice
    joins K, with its paths, sponsors and root as they were. Each seat of the reach rotates at most once.

  Each step is a decision of section 4 read in the world the steps so far made, with K's voices so far as the coalition,
  at its cell's first name: the `seat/` or `root/` name the cell begins with, since every name of a growth cell gives the
  same charter decision. So a root K admitted sets apart, proposing, itself (one seat) and its sponsors where a term sets
  sponsors apart; an admitted seat holds `rule/set-aside`, so after an admission no ruling of K is forbidden; and a
  unanimous `share-of` holds after growth only where K's side counts for its whole electorate (A350, A374).
- **Under `can`**, the closure is a strategy, each step replayed as it is taken (section 4): a step is taken only where
  its witness lands its block, with contents: the admitted seats, `root` entries, the rotated seat with every capability.
  A seat K admitted has as sponsors the voices whose rulings the replay counted (judging §5). The closure runs in
  **orders**. Each **pass** takes every admission it can, in rising order of first name, then every confirmation it can,
  then every rotation it can, each in rising order of id; or rotations first, then admissions, then confirmations.
  Passes repeat until one takes no step. An order fixes four choices:
  - **citations**: everything; or, where `rule/charter` has a `share-of` term and some vouch in the reach is one a block
    may leave out, only what each block must;
  - **sponsors**: an admission's rulers are the voices of K holding an action its cell's rule counts, less each, in rising
    order of id, without whose ruling `can`'s reading still holds; or the same in falling order; or all of them; or those
    of them K took over by rotation, where `can`'s reading holds with them alone, and otherwise as in rising order, so
    that K's own voices stay free to count where a term sets sponsors apart;
  - **which first**: admissions, or rotations;
  - **confirmations**: of every seat it can; only of K's own (the reach's voices of K, the seats it admitted and those it
    rotated); only of the seats K admitted; or none.

  The **first order** makes the first of each. The others change it, in turn: citing only what each block must; sponsors
  in falling order; all of them; rotations first; rotations first with the voices K took over as sponsors; confirming
  K's own; only the seats K admitted; none. So there are at most nine. An order is skipped where the runs before it show
  it can't differ: falling order and all rulers where no admission had two rulers, the voices K took over where no
  admission had such a ruler, rotations first where no rotation could be read, K's own seats where no silent seat was
  confirmed, the seats K admitted where no seat of the reach of K's was; and once a run has taken the charter, only
  orders that confirm are run, and none once both are shown. A vouch K makes for a step stays in every later step. The
  change of `rule/charter` is tried, replayed, at the start and after every step, since a step can make a later one
  harder.
- **Under `might`**, the closure takes every step `might` allows, to a fixed point, and tries the change of
  `rule/charter` there. A seat K admitted has edges into it from every voice of K that may make a ruling of an action a
  `count`, `share-of` or `by` term anywhere in the charter's rule counts (judging §5), whether or not its cell's rule
  counts it, the seats K admitted later included: these are **refreshed** after every step, so they are always every
  such voice of K so far. For forbidding and for an electorate, all of them are set apart as its sponsors. For K's side
  the closure runs **twice**. The first run sets none of them apart, and reaches a world W0. In W0, for each cell K
  admitted, its **needed sponsors** are the voices of K without whose ruling `might` fails for the cell's admission,
  read at its first name with no subject, the cell's own seats ruling too. The second run, from the reach again, sets
  apart for K's side, for a seat of that cell, its needed sponsors, and gives the closure's values. A voice K rotated has
  no chain of a live key in the reach.

**Lemma 2 (the closure's `might` is a relaxation).** If some strategy of K, by any steps in any order, grows or takes the
charter, so does `might`'s closure.

*Proof.* Order worlds by inclusion: K, the seats admitted in each cell, the roots confirmed, the seats rotated, the
vouches made, and the edges into admitted seats. Each reading of section 4 under `might` is monotone in that order, in
either run: K's side counts more voices on more edges from more roots, with what it sets apart for K fixed (a seat K
admitted sets apart only itself, as proposer, and in the second run its cell's needed sponsors) and what it sets apart
for forbidding and electorates only growing; the electorate itself is the reach's, on what every block must cite, less
the chains of keys K replaced, which only shrink it; i only shrinks as K grows; proposers, makers, bundles and the seats
a `by` names only grow; and a cell is refused (section 3) only where nothing is live at its name. So the closure's steps
can't unmake one another, and it reaches the least world W* closed under every step whose reading holds. Now take a
strategy S, and its world after j of its steps, S_j. Suppose S_j is within W*: S's seats, roots, rotations and vouches
are W*'s (W* admits each cell whole, with every capability), and S's edges into a seat it admitted come from voices of K
that ruled an action the charter's rule counts, so are W*'s. S's step j + 1 carries out a decision in S_j; by lemma 1,
read in S_j, `might` holds there; by monotonicity it holds in W*, which, being closed, has taken that step's effect. By
induction W* holds every S_j. The take, or a confirmation of a seat of a cell of unlimited names, that S makes holds by
lemma 1 in S's world and so in W*. That proves the first run, whose fixed point is W0. For the second, take u a needed
sponsor of a cell, and S's admission of a seat of it in S_j, which W0 holds. Without u's ruling `might` fails for that
admission in W0, so by monotonicity in S_j, so by lemma 1 the admission fails there without u's ruling: S's admission
counted u's ruling, and u is the seat's sponsor in S (judging §5). So setting needed sponsors apart sets apart only what
every strategy does, lemma 1 holds as before, and the second run's fixed point holds every S_j by the same induction. ∎

The lemma covers more than `can` tries: every order, every sponsor set, every subset of confirmations. It is why `might`
may rule growth out though `can` follows a few orders. The bounded search of section 13 tests it.

- **What it gives.** K **grows** when it admits seats in a cell of unlimited names and confirms them as roots: each is
  one more root, so it counts for one more than K's own, without end. Under `can`, the witness is the admission and the
  confirmation of the cell's M seats, replayed. K **takes the charter** when `rule/charter` can then be changed: a
  coalition that changes `rule/charter` sets a rule it alone meets, and then any entry, every commons' rule among them:
  it **decides anything**. Under `can`, the witness is every step taken and the change, replayed; its contents are a
  rule that holds where the old one held, which is enough to show the change lands.
- **M**, the number of roots a cell of unlimited names is read as holding, is T + S + v + 3: T the largest at-least of
  any `count` or `certified` term of `rule/charter` and of any charter obligation, at least 1; S the largest, over the
  `share-of` terms of `rule/charter` with num below den, of num × (v + f) / (den − num) rounded up, 0 if none; v the
  live voices; f the number of names in the growth cells of k names, all together, those left after the live seats'
  cells are taken out. No term reads more: any larger number gives the same report. In the counts, the seats K admitted
  in one cell stand for that many voices.
- **One seat stands for its cell.** The seats K admitted in one cell hold the same capabilities, keys, sponsors and
  roots, and every name of the cell is in the same seat ranges, so they are alike: as proposer, as maker, and as a
  bundle of one seat, the cell's first stands for the rest, and a bundle of the cell is every seat of it. In every order
  of ids, the seats K admitted come after every voice of the reach, in rising order of their cell's first name, the
  cell's first seat before the rest. In a witness every seat of the cell acts.
- **The limit.** Growth reads its closures in a fixed order: for the fewest that can grow, then for the fewest that can
  take the charter, each as section 6 reads coalitions, then for each live voice alone, in rising order of id; each
  coalition's closures, `can`'s and `might`'s, are run once and kept. A coalition holding one already read whose witness
  grows or takes the charter does too, with that witness, since its other voices may stay silent; its own `can` closure
  is run only where its `might` grows or takes and its parts haven't shown both. A **carrying** is one reading of one
  step's decision for one coalition in one world, under either reading, replayed or not. Before a coalition's closures
  are run, if more than **5,000** carryings have been read by the closures before them, they are not run: that
  coalition's `can` shows nothing and its `might` rules nothing out. Its values then come out as section 6 makes them,
  ranges and unsure voices. The report says where it stopped: growth's sixth value is null, or the number of coalitions
  whose closures were run.
- **The values** are seven: the fewest that can grow, the voices that alone can, the fewest that can take the charter,
  the voices that alone can, the voices whose place in either list the two readings part on, which may be in the other
  list; where the limit stopped it; and the witnesses of what `can` gives: the fewest's coalition shown to work, for each
  fewest with an upper end, and each voice alone. Each fewest is found as in section 6 with the closure's `can` and
  `might`, from a floor of 1, over the candidates of every admission cell (each growth cell's `seat/` first name), every
  confirmation cell (each growth cell's `root/` first name, read with no seat there and no subject, and each live
  seat's), every rotation cell (each live seat's `seat/` name), and the cell holding `rule/charter`; null where nobody
  can. On a charter that sets `sealed`, nobody grows or takes it.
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
commons-strength = [ commons, [* voice-id], fewest / null, [+ cell], [* witness] ]
                                                                               each commons of the charter and `charter`, rising; orderers, stall, its witness
cell       = [ name, name / null, decision / null ]                            from, to; rising from the empty name, the last to null
decision   = [ fewest / null, [* term], [* voice-id], [* voice-id], bool / null,
               [* voice-id], [* voice-id], [* voice-id], [* duty], [* bench], [* voice-id], [* witness] ]
             fewest, terms, needs, alone, signed, vetoes, set aside, stall, duties, judges, unsure, witnesses
fewest     = [ uint, uint / null ]                                             lo, hi; equal where exact; hi null where no coalition read is shown to work
term       = [ term-code, uint / null ]
term-code  = 0 count / 1 share-of / 2 by / 3 none / 4 obligation / 5 certified
duty       = [ obligation-id, [* voice-id], [* voice-id], [* voice-id] ]        waive, refute, set aside its evidence
bench      = [ uint, [* voice-id] ]                                            t, and who may sign verdicts
power      = [ action, [* voice-id] ]                                          rule/set-aside, rule/waive, oblige, in that order
growth     = [ fewest / null, [* voice-id], fewest / null, [* voice-id], [* voice-id], uint / null, [* witness] ]
             grow; alone; take the charter; alone; unsure; where the limit stopped it; witnesses
witness    = [ [+ voice-id], [+ step] ]                                        its coalition, and the steps
step       = [ name / null, [+ move] ]                                         the change's name; null: the decision's own
move       = [0, actor, actor]                                                 a vouch: by, for
           / [1, actor, [* name], [* kind]]                                    the proposal: by, its other names, the kinds of its own standing obligations
           / [2, actor, action]                                                a ruling on the proposal
           / [3, actor, actor, action]                                         a set-aside of that voice's ruling of that action
           / [4, actor, obligation-id]                                         a waiver
           / [5, actor, obligation-id, kind]                                   a pass
           / [6, actor]                                                        a verdict on the proposal
           / [7, actor, 0 / [* actor]]                                         the block: its maker; citing everything, or what it must and these voices' chains
           / [8, actor, kind]                                                  an obligation event, standing, on every name of the commons
actor      = voice-id / [name]                                                 a voice of the reach, or a seat the witness admitted, by its name
voice-id   = seat-id                                                           of the seat that began the voice
```

A decision null is a null cell (section 3); a fewest null is a decision nobody can carry out. A genesis that can't be
adopted makes no ledger, so there is no reach and no report (A372, A375).

**Witnesses.** A witness is what section 4 replays, written down. A **checker** replays it on the reach, trusting nothing
of the report but the moves: each step is a change of its name, or for a decision's own step of the cell's first name,
with any content adoption allows for a decision and, in growth, with the contents of section 7 (an admitted seat with
every capability under a new key, a `root` entry, a rotated seat with every capability, a rule that holds where the old
one held), and with every seat the proposal names besides rotated to a new key with the capabilities it had. Each event
cites what its step's block move cites; each must be admitted, and the decision must be open for the maker's block, or
in growth the block must land. Every actor must be of the witness's coalition, a seat it admitted, or a voice whose
seat it rotated into its keys in an earlier step; a decision's witness's coalition is the voices that act in it and
those whose seats it bundles, a growth witness's the coalition its closure started from. Every value `can` gives rests
on a witness of its decision whose coalition is within the coalition the value speaks of: a cell's for its own values,
replayed at the first name of every cell of section 3 it merges, the commons' for its stall, growth's for growth's.
Neighboring cells merge only where their decisions, witnesses included, are equal byte for byte. Within a witness, the
order of its moves is the order of its events; witnesses in a list rise as byte strings.

**Question 7.** A proof asks `[7]`. Its answer is the envelope every answer has, `[line, kernel-version, strength,
kernel-version / null, [* ruling-id]]`: the charter in force and its version, the report, and the version in force bare
and the line's marks ([proofs](proofs.md) §3). A checker computes the report in the reach and compares it byte for byte,
like any answer (proofs §8 step 12), and may replay its witnesses instead of trusting its own `can`.

- **It needs the version in force.** The report applies the kernel's rules for counting, `apart`, rulings and set-asides
  under the version in force at the reach, with rulings, and replays its witnesses under it. A checker that lacks it
  holds, naming it, as for any answer whose judgment needs a version (proofs §6). It needs no other version: it judges
  no event of the record.
- **It has no subject.** Every reach has a charter in force, genesis's at least, so it is never `no-subject`.
- **Anything after the 7 is `malformed`** at step 1, as any question of a form section 7 doesn't list.
- **A proof is no lighter for it.** The reach is still whole: every voice on the line and every vouch must be there, and
  absence of a vouch is what keeps a count low.

## 10. Cost

Let v be the live voices, o the orderers, c the candidates, b the cells, g the growth cells, t the terms of a rule as it
reads for one name, and f one count, a maximum flow over the voices and the graph's edges, O(v × (v + e)) augmentations
each costing O(v + e), the seats admitted in one cell one node of that capacity. Let r be the cost of one replay: the
events of a strategy, at most O(v² + v × t) of them (vouches, rulings, set-asides, passes, verdicts), each judged by the
kernel against the reach, which is polynomial in the reach.

- One reading of a rule is O(t × f). `can` reads it for each bundle, at most v + 2, each vouch choice, 2, each citation,
  at most 2, each proposer where an author is apart, and each maker under `certified`: at most 4(v + 2) × c × o
  readings, and replays only a reading that holds, until one lands; `might` reads it for each proposer and maker, at most
  c × o.
- Each decision takes the terms, O(t × v × o × f); the upper end, c + 1 carryings; the search, at most 4,096 sets, two
  readings each; needs and alone, v each; vetoes, v × v readings with each proposer; stall, a carrying of each cell of
  the commons for each voice alone. Each `can` that holds adds its replays.
- Growth runs a closure for each coalition its two searches try, and `can` runs up to nine orders, some skipped. A
  closure takes at most g admissions, v + g confirmations and v rotations, and passes repeat only after a step, so there
  are O(v + 2g) passes; each tries every admission, confirmation and rotation cell, O(v + 2g) carryings, and each step
  adds the take and an admission its sponsors, O(v + 2g) more: O((v + 2g)²) carryings a closure, each with its replay,
  whose events count every seat K admitted, M of them a cell. The limit is read before each coalition's closures, so
  growth reads at most 5,000 carryings, and their replays, and then the closures of one coalition more.

So the report is polynomial, with the limits constants: O(b × 4,096 × v × c² × o × t × (f + r)) for the decisions and
O((5,000 + (v + 2g)²) × (v + g)³ × t × (f + r)) for growth. Nothing is exponential: what the limits don't reach is a
range. But the constants are large where a world is: one coalition's closures aren't bounded by the limit but by that
polynomial, and in the model, in Python, the growth of a council of 14, or of a `certified` charter of 9, didn't finish
in 40 minutes (section 15, O34). The kernel's would be far less, and isn't measured.

## 11. What was weighed

| | Says | Exact | Cost | Two checkers agree |
| --- | --- | --- | --- | --- |
| **Carried in the proof** (constitution, before P90) | What the prover says | Checked as an answer anyway | The same | Only if they compute it |
| **The exact fewest always** | The fewest | Yes | Exponential in the worst case: `all` of counts is a hitting set | Yes |
| **A range, exact where cheap** (drafts 1 to 4) | Floor, search, removal | Always holds the fewest | Bounded by the limit | Yes |
| **The coalition's moves left out** (draft 1) | What a coalition's rulings alone do | Wrong where it vouches, sets aside, bundles or makes its own obligations: six ways in round 1 | Lower | Yes, and wrong together |
| **Every choice of every move** | The true fewest with vouches, citations and bundles | Yes | Exponential: which vouches help a `share-of` is a choice over every subset | Yes |
| **Two readings, each argued** (drafts 2 and 3) | What a strategy shows and what a relaxation rules out | Meant to be: broken in each round, both readings, in growth, sponsors and reaches | Polynomial | Yes, and wrong together |
| **A certificate and a construction** (draft 4) | `can`'s claims each with a witness the model replays; `might` built so that two short lemmas hold | Yes where they agree; unsure where they part | Polynomial, more by the replays, with growth's own limit | Yes, and a checker can replay the witnesses |
| **Confirm everything** (draft 2) | The closure with every seat it admitted rooted | Wrong where a root frees a path into an electorate: round 2 | The same | Yes, and wrong together |
| **Others' vouches fixed** (draft 2) | The graph as the reach has it | Wrong where a maker leaves a silent voice's vouch out: round 2 | The same | Yes, and wrong together |
| **Against everyone** | What K can force while others veto, refute, oblige and vouch | No: others' vouches move the graph, and fails and obligations are anyone's to add | A game | No fixed answer |
| **The closure of every charter change** | Capture through any change in any order | Yes | Unbounded: a new rule makes a new charter | Only with a bound written down |
| **The closure of admissions, rotations and confirmations** (drafts 2 to 4) | Capture by adding, taking over and rooting voices | Yes where the two readings agree | Polynomial: under `might` each step only makes later ones easier, by construction, and `can` follows a few orders | Yes |
| **Bare too** | The report of the bare charter | Unknown wherever the line is | Twice | Yes |

- **The range wins.** The lower end is what security needs, and it is never wrong. The upper end is a real coalition,
  and its witness shows it.
- **A certificate wins over an argument.** Three rounds found `can` claiming what no strategy did, each time by a choice
  the reading didn't model: a reach, a chain, an order. A replayed witness can't make that mistake, whatever the search
  tries; the search can grow without a new proof, and a checker need trust only the kernel.
- **A construction wins over a patch.** `might`'s gaps were the same kind each round: a choice fixed too early (sponsors
  before a rotation, a reach for judges). Building it so that every term is monotone in the world, and arguing that once
  as a lemma, closes the class; the price is looseness, measured in section 15.
- **The closure stops at what only adds.** An admission, a rotation and a confirmation each add voices, keys or paths, so
  under `might`, which counts electorates in the reach as it was, each makes later steps easier, and the closure reaches
  a fixed point in polynomially many steps. A change of a rule doesn't only add, and has no bound.

## 12. What's given up

- **Decisions, not contents.** A change the report says K can carry out may still be refused for its content, such as
  removing a root or a seat the charter's rule needs. Adoption is that check (judging §7). A decision's witness opens the
  decision with some content; growth's land theirs.
- **Other changes in turn.** The closure reads admissions, rotations and confirmations. A coalition that changes the rule
  of a commons, adds an `oblige/` entry, removes silent voices to lower a `share-of` bar, or writes an `ended/` cut that
  drops another voice's old vouches, does it by a charter cell the report lists, and the reader composes the rest (O32,
  O38). The least fewest of every charter cell bounds every such route from below: fewer can change nothing.
- **Seats of others in one change, and pairs of names.** A bundle is of K's own seats. Rotating another's seat in the same
  change sets it apart under `apart subjects`; under regional capabilities a `share-of` over two names can be easier than
  over either (O36). The report reads neither in one change; the closure reads rotating another's seat as a step.
- **The two readings part.** Under a `share-of`, which vouches K makes, and which of a silent voice's vouches its block
  cites, are choices no polynomial rule settles: a vouch for a voice already counted can free another path to a silent
  member of the electorate and raise it. `can` tries none or all of each, and a few orders of the closure; bundles that
  set K's own voices apart, an admitted root's sponsors, and a confirmation that frees a path are the same kind of
  choice. `might` is built to be sound, not tight: it reads every sponsor of a seat K admitted as none for K and all for
  an electorate, and a chain of K's that saw a vouch only for the proposer and maker. Where they matter the report says a
  range, unsure or null (A378, A385, A389, O37), and section 15 counts how often.
- **Nobody else acting.** The report doesn't say what K can do while others act against it, beyond who can veto, refute,
  stall and set aside, and those bind only an honest orderer where the rule has no `certified` term, and under one only
  through judges outside K. A vouch by anyone changes counts, and in a `share-of` can raise the bar where a block must
  cite it (O33).
- **The charter's, not the record's.** Standing obligations on the record aren't read, nor branches, nor revocations of
  shares: a seat whose chain has branched opens nothing from there (judging §9), and the report still counts it able.
- **Founders who never signed are voices.** The report names them, and says what rests on them, but can't tell a lost
  key from an idle one.
- **A holder with two roots counts twice** ([counting](counting.md)). The report can't see it either.
- **A range for large groups.** Past 4,096 sets a fewest is a range, whose lower end may be far below the truth; past
  5,000 carryings growth's values are ranges and unsure voices.
- **At the reach, under its version.** The report is as of its reach and the version in force there. A later vouch,
  admission or ruling changes it, and so does a new version, whose rules it can't read ahead of time.
- **The model's capabilities cover every name of every commons,** as the judging model's do. Regional capabilities
  change only which voices hold what on a name; the kernel's cases must cover them (section 14).

## 13. Checked

`research/strength/model.py` computes the report on the proofs model, replays its witnesses on the verdicts model, and
teaches question 7 to its private copy of the proofs model. `research/strength/sim.py` runs:

- **Scenarios** A316 to A417 ([scenarios](scenarios.md)). A316 to A353 are draft 1's, A354 to A386 draft 2's, A387 to
  A407 draft 3's, some with their worlds or values changed where a later round showed the truth differs (section 16);
  A408 to A416 are each world round 3's attacker and comparison built, and A417 the world a mutant needed, each with the
  true value by replay. Each is also run through the oracle, and through the witness checker.
- **The witness checker.** Every witness of every report the sim computes is replayed by its moves alone on a fresh
  verdicts model, as section 9's checker would, sharing nothing with the model's replay but the seat each voice id
  names; and every value `can` gives must rest on one whose actors are in its coalition.
- **The oracle.** For each random world of 2 to 4 live voices, with admissions, rotations and vouches made under a random
  charter that genesis can adopt: for every cell and a few names inside each, and for every coalition, it replays in the
  verdicts model every proposer; every bundle of the coalition's own seats, where the charter's rule names `subjects`;
  its forbidden rulings made and set aside where it holds `rule/set-aside`; its vouches, every voice that may vouch for
  every live voice where no `share-of` is read, and otherwise each for one live voice or none, every such choice up to 64
  and past that none, each one alone, and every one for every voice of the coalition; its citations, everything, and
  where a `share-of` is read and some vouch lies outside the charter line's last block's reach, only what a block must
  and the coalition's live keys' chains, its verdicts citing the same; its passes, waivers and verdicts; and one of its
  orderers as the maker. From those it finds the fewest, the needs, the alone and the signed; each term's floor
  recomputed on the judging model's graph; the vetoes, by adding each voice's veto to what every live voice opened, in
  every cell where a `none` can bind a change of it, bundled names included; the stall, by replaying an `obligation`
  event, and each proposal with a standing obligation of the coalition's own of a kind nobody holds or one it holds, then
  a later proposal on which every voice outside the coalition gives every waiver and pass it may; and growth and capture,
  by a replay block by block of admissions at the growth cells' names, up to 3 in a cell of unlimited names and 8 where
  the report says more can, sponsored by every voice of the coalition, by the voices it took over or admitted first, or
  by each voice of the reach in it alone, confirmations one seat at a time of any live seat, of the coalition's own, of
  only the seats it admitted, or of none, and rotations into keys the coalition holds, taken after admissions or before
  them; each without new vouches and else with every voice of the coalition vouching for every other, citing everything
  or only what it must, bundling up to three of its seats and every seat of one cell it admitted where the charter's
  rule names `subjects`; trying to change the charter's rule after every step, until the rule is changed and two roots
  are confirmed in a cell of unlimited names, or nothing more lands. A coalition that holds one that grows or takes the
  charter does too, its other voices silent. Every coalition's growth and stall are replayed in worlds of up to 4 live
  voices. A quarter of the worlds use a limit of 2 sets, and a quarter of 1, so that ranges are checked too.
- **The bounded search.** `research/strength/search.py` tests lemma 2 where the oracle follows orders: for each live
  voice alone, and each pair in worlds of three live voices or fewer, that the report rules out of growing or taking the
  charter, it tries every sequence of up to D steps in any order (an admission sponsored by the fewest rulers in either
  order, by all, or by any one; a confirmation of any one seat or admitted cell; a rotation of any seat), each replayed,
  with the take after each. A sequence it finds is a strategy `might` ruled out, and a fault.
- **The oracle reads coalitions upward.** A coalition that holds one that carries a decision out, grows or takes the
  charter does too, its other voices silent and uncited, as the truth is monotone in K.
- **What the oracle can't see.** It replays one voucher's vouch for one voice at most, which is enough (a strategy needs
  no more), but past 64 choices only some; it cites all of others' vouches or none, not some; its growth replay follows
  orders and the search is bounded, so a "can't" they find is not proof, and they read 3 or 8 roots for unlimited; and
  they judge no world of more than 4 live voices. Under draft 4 `can` is replayed, so they chiefly test `might`.
- `research/strength/drive.py` runs the random worlds one at a time, each in a child process (`one.py`) with a cap on its
  time, logging each and resuming from the log; a world past its cap is counted and named.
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
| O34: the search's limit and growth's cost | Sections 7 and 10: 4,096 sets for a fewest, 5,000 carryings for growth (P196) |
| O30: pruned history, which the report would have to state | Left with O30 |

Edits the other documents need, not made in this draft (as in draft 3, with the report now carrying witnesses):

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
   sealed (A372, A373), voice ids as real seat ids, the bytes of section 9, and replaying witnesses: a kernel replays
   them on its own judgment, without keys, as a checker does (section 9).

## 15. Results

| Run | Result |
| --- | --- |
| Scenarios A316 to A417 | 240 of 240 checks hold: 126 of the scenarios' own values, each scenario's replays among them, and 114 in which a scenario's world agrees with the oracle and its every witness replays through the checker. 3,172 s in all, A403's oracle alone 1,710 s |
| Witnesses | Every witness of every report the sims computed, in the scenarios and in the random worlds (19,426 of them there, 1,995 growth's), replays by its moves alone through the checker, and every value `can` gave rests on one whose coalition is within its own. In the model, no reading that held in any of those worlds had a replay that failed: a mutant that breaks the reading makes some (section 4) |
| Random worlds, `drive.py` seeds 1 to 4, 150 worlds each of 2 to 4 live voices, a cap of 900 s a world, seed 1 alone and seeds 2 to 4 side by side | 600 worlds: 598 run and 2 capped at 900 s (seed 2, worlds 8 and 123), none died, 12,104 s in all; 0 mismatches. Run again alone with a cap of 1,800 s, world 123 finished in 1,677 s with no mismatch, and world 8 didn't. With no limit, growth read at most 2,042 carryings in any of the 598 worlds, so the limit of 5,000 stopped none. 14,102 decisions checked against every coalition replayed with its moves: 12,042 fewests exact and equal to the oracle's, 1,236 ranges each holding it, 824 never, as the oracle found, and 97 decisions with an unsure voice. 15,252 term floors recomputed on the judging model's graph, 3,605 veto lists, 924 stall lists and 598 commons' stall fewests replayed. Growth and capture replayed in 598 worlds: 598 fewests that can grow and 598 that can take the charter compared, 508 and 530 of them exact. 19,426 witnesses replayed by the checker, 1,995 of them growth's, every one landing, and every value `can` gave resting on one; and in the model no reading that held had a replay that failed. Of the 598 worlds, 304 had a limit of 1 or 2 sets, 241 a `share-of`, 103 a `certified` rule, 149 an admitted seat, 77 a rotated seat, 107 a vouch, 134 a charter rule reading `subjects` and 186 an obligation in the charter |
| The bounded search, `search.py 20 1 3` and `search.py 30 2 3` | 20 worlds of seed 1 and 30 of seed 2, every sequence of up to 3 steps for each coalition some report rules out, 92 searches in 2,085 s: of the 173 coalitions draft 4 rules out of growing or taking the charter, none is shown to; lemma 2 holds there. The same strategies against thirteen mutants that make `might` stricter, or seem to: one (`might`'s electorate counted from the roots K confirmed) rules out 2 the search shows, and is caught; the twelve others rule out nothing it shows in these worlds (see the mutants' row) |
| Repros of round 3 | Each of the attacker's and the comparison's, run again on draft 4, prints the truth it replays, and the report states it: f_sponsor_order, take 1 and grow 1, s0 alone; f_nonmono, take 1, s0 alone and every voice too; f_cert_reach, fewest 2, a and j; f_chain_reach, fewest 2, a and c; f_mut80, take 1; f_mut84b, take 1, s0 alone; f_mut84, `[2, 3]`, the truth 3; c_chains_whole, 2; c_might_forbid_off_charter, s0 needed and alone; c_might_subjects_off_charter, never; c_veto_spared_by_bundle, no veto. Round 3's mutants 80 and 84, still in the list, and draft 4's that sets every possible sponsor apart, give wrong values there and are caught (A392, A413, A385) |
| `mutants.py 20 5`: 120 mutants, each a rule of sections 3 to 9 broken, 29 of them new for draft 4's rulings, in shards side by side | 108 caught: 106 by the scenarios' own values (8 of them by the model refusing to go on) and 1 by the random worlds alone, in that run; and one more (a block that must cite no vouch, not even the line's) by A417, written for it. Of the other 12, six break `can`'s reading or its closure's abstract world (a `share-of` held where the electorate counts nothing, the electorate only those who act, a pass of a kind another holds clearing a stall, the narrow citation leaving out K's chains, a vouch forgotten from step to step) or remove the replay's own check that the decision opens: the replay refuses the strategies they let through, no value moves, and the model's count of failed replays shows it, as section 4 means. Two are equivalent: an electorate holding the seats K admitted, which have no root or edge in the reach, and a commons stalling where no cell reads `met`, which the stall's own rule nulls. Four are not equivalent in principle and no scenario, world or search parts them from the model: admitted seats ordered before the reach's voices, and three that make `might` stricter (an electorate with the capabilities rotations give, reaching every chain of K's, or read for the first proposer and maker alone). Section 13's search ran thirteen mutants that make `might` stricter, or seem to: the scenarios catch nine of them, the search one of those nine too, and the other four are the equivalent electorate and the three stricter ones above |
| How often the readings part, and where draft 4 says less than draft 3 | Seed 1's 150 worlds, each report with the limit of 4,096, draft 4 against draft 3 on the same worlds: of 4,620 values (each cell's fewest, signed and unsure, growth's two fewests and unsure), draft 4 leaves 3 unknown (a range, unsure voices or a null signed), each where draft 3 stated it; it states none draft 3 left unknown, and no value both state differs. Where `might` is looser by construction, that is what it costs here. Over the 600 worlds of the random run, with small limits too, 97 of 14,102 decisions have an unsure voice (O37) |
| Cost, in Python, `cost.py`, `f_cost.py` and `f_cost6.py`, with up to three other jobs running beside them | Council of 3 of 6 with a veto on each seat's change, 34 cells: decisions 1.1 to 1.9 s, growth 20.8 to 33.6 s, 1,368 carryings. Of 14, 66 cells: decisions 26.3 s; growth unfinished in 40 minutes, with the limit at 5,000 or at 50,000. `certified` over three counts of 2 with the author apart, 9 voices, 26 cells: decisions 21.5 s; growth unfinished in 40 minutes, so 12 voices weren't tried. f_cost.py, two voices and g growth cells: 7 cells, 9.8 s and 231 carryings; 11 cells, 91.9 s and 487; 21 cells unfinished in 38 minutes. f_cost6.py, every order run and the take never landing: two voices with 9 cells, 48.1 s, 2,471 carryings; 13 cells, 202.3 s, 4,615; three voices with 10 cells, 250.9 s, 5,186, the last coalition's closures past the limit; two voices with 21 cells, 1,043.8 s, 7,247 carryings, stopped after 2 coalitions, so its values are ranges, as section 7 says three voices with 14 cells, 564.4 s, 5,484, stopped after 3; four voices with 11 cells, 530.7 s, 5,133, stopped after 4; two voices with 37 cells, unfinished in 20 minutes. Growth costs far more than draft 2's measured 0.7 s and 49 s for councils of 6 and 14: each step is replayed, every seat K admitted acting in it, and the limit, read between coalitions, doesn't bound one coalition's closures (O34) |
| `PYTHONHASHSEED=0 python research/proofs/sim.py 100 1` and `python vectors/check.py` | Both unchanged, byte for byte against their runs before this draft: proofs' 105 scenarios hold and its 100 worlds agree; the vectors agree. `research/proofs` is untouched and imports nothing of this model |

Not checked: regional capabilities, which the model can't express (section 14, item 8); worlds of more than 4 live voices
against the oracle; and the kernel, which doesn't build this yet.

## 16. What broke

Round 3 gave draft 3 to an attacker, to a blind implementer writing from the text and the lower models alone, and to a
comparison of the two on 96,414 values. Each finding, how draft 4 settles it, and the scenario that holds it:

| Finding | What broke | Draft 4 | Scenario |
| --- | --- | --- | --- |
| Attack H1 | `might` fixed an admitted seat's sponsors to set apart when it admitted it, before any rotation; a strategy that rotates x first has x alone sponsor h, and takes the charter, and grows, where the report said nobody could | No sponsor of a seat K admitted is set apart on K's side, and its edges are refreshed from every voice of K as K grows (P194, lemma 2); `can` takes rotations first, and sponsors in rising or falling order or all, each replayed (sections 4, 7) | A408 |
| H2 | The same cause made `might` fail for every live voice while holding for s0 alone: "never" beside "alone" | `might` is monotone in K by construction (section 4) | A409 |
| H3 | Under `certified`, K's own judges sign in the reach they cite, so the maker can still leave out a silent voice's vouch; A407 asserted 3, the truth 2 | Judges choose their reach (section 2); the electorate is read on what every block must cite for every rule, and `can` cites only what it must under `certified` too (P194, P197) | A407, A410 |
| H4 | `can`'s narrow citation counted K's own vouches, though every event K makes reaches what its key's chain saw | The whole reach of K's live keys' chains; `might` reads the proposer's and maker's (P197) | A411 |
| M1 | `can` tried takes only on prefixes of fixed confirmation orders; mutant 80 then gave a false exact value | Confirmations of K's own seats as an order; each claim replayed (section 7) | A412 |
| M2 | One sponsor set per cell, in rising order of id; mutants 84 and 97 gave a range missing the truth | Sponsors in rising or falling order, or every ruler (section 7) | A413 |
| M3 | The oracle's verdicts cited everything, its growth admitted before rotating, and it followed prefix orders | Verdicts cite what the block cites; rotations first, single sponsors and K's own confirmations are orders it runs; a bounded search of every order tests `might` (section 13) | Section 13 |
| M4 | Section 10 cited measurements that didn't exist; growth was 125 s for two voices and 16 growth cells | Measured (section 15); growth has a limit of its own, 5,000 carryings (P196) | Section 15 |
| L1 | "A step only makes later ones easier", "every other term is monotone", "vouch only where needed", might's forbidding sparing sponsors | Each true now only of `might`, by construction, and said so (sections 4, 7) | |
| Comparison C1 | As H4 | As H4 | A411 |
| C2 | `might` read every seat of K as a subject off the charter, where nothing is bundled | Only where bundles are read (P194) | A414 |
| C3 | Forbidding's sparing of bundled seats off the charter | Only where bundles are read (P194) | A415 |
| C4 | A veto was "where `might` fails with v ruling", with no sparing, so a voice K escapes by bundling its seat was one | `might` with bundle sparing; unsure where `can` fails and `might` holds (P195) | A416 |
| Blind B1, A385 | Which ruling is removed first | X is the voice of higher id; `can` now tries falling order too, so A385 is exact | A385 |
| B2 | As H4 | As H4 | A411 |
| B3, B4 | Sparing and a `none`'s `subjects` by under `might` | Only where bundles are read; a `none`'s `subjects` by holds n's own subject under `might` (section 4) | A415 |
| B8 | §4's vouches against §7's | No new vouch first, then every vouch, everywhere (section 4) | |
| B9, B10, B18 | The stall's pass and the changes it tries; refuters' apart | Written in (section 5) | |
| B15 | How often a seat rotates | At most once, K's own included (section 7) | |
| B16, B17 | Which terms read the narrow graph; the commons' last block | Every term; the lowest valid block event reporting the head (sections 2, 4) | |
| B22 to B24 | `met` read twice; M's f; a veto's free choices | Written in (sections 4, 5, 7) | |

Round 2, on draft 2, found: `might` confirming every seat it admitted (H1, A387, A388, A406); a vouch chosen anew at
each step (H2, A389, A390); confirming only K's seats (H3, A391); the maker leaving out a silent voice's vouch (H4, A392,
A407); the kernel's version list (M1, A393); a stall with nothing reading `met` (M2, A394), or another voice able to
waive (L1, A395, A325); a weak oracle (M3); and the comparison's C1 to C13 and the blind implementer's B1 to B35 (A396
to A405). Draft 3 settled each, and draft 4 keeps those settlements, rebuilt where they rested on the two readings.

Round 1, on draft 1, found: taking the charter searched too few candidates (H1, A354, A365); bundles of a coalition's own
seats (H2, A355); its own set-asides (H3, A356, A349) and vouches (H4, A357, A330); growth in one stage (H5, A358); a
proposal's own standing obligation as a stall (H6, A359, A325); sentence 2 read off one cell (M1, A360, A329, A319); a
veto binding only an honest orderer (M2, A361); the maker one of the coalition (M3, A362, A331, A323, A341); the kernel
version (M4, A335, A363); an oracle too weak (M5); `signed` and rotations (L1, A364); and a list of wordings (L2, L3,
A318, A332), with the blind implementer's S1 to S25 and the comparison's C1 to C5 (A365 to A374). Draft 2 settled each.
Draft 1's values that change with the coalition's own moves, and the scenarios that say so: A319, A323, A325, A329,
A330, A331, A335, A341, A343, A349. A320 and A348 keep their values with seats that can't set rulings aside, and A332
and A350 with live seats that rotate only with every voice.
