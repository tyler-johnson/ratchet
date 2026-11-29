# The strength report

Status: draft 1. Proposed as normative. Modeled, not built: `research/strength/model.py` is the report and question 7, on
top of the proofs model, which it doesn't change, and `research/strength/sim.py` checks it against an oracle that judges,
in the verdicts model, every coalition of live voices on small worlds (section 13). What a constitution's strength is,
exactly: for each decision the charter in force allows, the fewest voices that can carry it out alone, the voices it
can't do without, who can stop it, and who holds the powers that aren't counts; whether a few can admit unlimited
voices that count; its bytes, as a proof's question 7; and what it costs. It settles the constitution's "Strength is
stated, not enforced", P11 and P90, the "strength report" items of [judging](judging.md) §8 and [verdicts](verdicts.md)
§9, what [formats](formats.md) §9 says of founders who never sign, and O16. [Proofs](proofs.md) §11 collected what the
other documents asked of it; each request is answered in the section the table in section 14 names.

Out of this draft, and left open: capture through several charter changes in turn other than growth (section 7, O32),
what a coalition can do against voices who act against it (O33), the report of a charter that is only proposed (O31),
and the bounds a proof's checker may want on its cost (O34).

## 1. Promises

1. **The report is a function of a reach.** It reads the charter in force there, genesis's seats and the counting graph
   there, and nothing else. Every checker holding the reach computes the same report. It is never a refusal and changes
   no judgment.
2. **A known value is never wrong.** Every value is exact, with one exception: a fewest (section 6) can be a range
   `[lo, hi]`, and the range always holds the true fewest. The model checks this against an oracle that judges every
   coalition, on small worlds.
3. **Unknown is exact.** When a fewest is a range, and which range, is fixed by this text, so two conforming checkers
   give the same bytes.
4. **Its cost is bounded.** It is polynomial in the charter and the graph, times a fixed limit on the sets of voices
   tried for each decision (section 10). What would take more is a range, not a longer search.
5. **The constitution's four sentences can be read off it** (section 8).

## 2. What it reads, and the world it speaks of

**It reads** the reach's line:

- the **charter in force**, with rulings. The report has no bare reading. It is the strength of the charter the line
  has. A charter in force only through a ruling shows in the answer's envelope, as every answer's does (section 9);
- **the graph** ([judging](judging.md) §5): every voice on the line, the sponsors of each at admission, the full vouches
  in the reach, and as roots the live voices with `root/` entries in the charter in force;
- **who has signed**: whether some event in the reach is under a grant whose path starts at one of a voice's seats.

**It reads no** evidence, ruling, `obligation` event, proposal, verdict, branch, revocation of a share or pin. It says
what the charter lets voices do, starting from a record with none of those in it. Standing obligations already on the
record, from events or from proposals carried out, are part of what happened, not of the charter. The report says
instead who can add them (section 5, stall).

**Its world.** A **coalition** is a set of live voices. A coalition **carries out** a change when, with nobody outside
it making any event:

1. one of its voices proposes the change;
2. its voices make every ruling they may of each action a `count`, `share-of` or `by` term of the rule counts, except
   a ruling a binding `none` term would count from them (section 4, forbidden rulings), and no other ruling;
3. its voices give a pass toward each obligation that binds the change, and a waiver of it, wherever they may;
4. under a rule with a `certified` term, its voices sign verdicts after the rest, each as the kernel computes;
5. some **live orderer** of the commons, a voice of the coalition or not, makes the block. The **maker** is taken out of
   every `certified` term's count and graph, as [verdicts](verdicts.md) §5 takes a block's maker out;

and then the decision is open for that block ([judging](judging.md) §7, verdicts §6). Every other live voice is
**silent**: it lends its paths, sits in electorates, and makes no event.

- **Why nobody else acts.** The report measures what a coalition can do without anyone's consent. What others can do
  against it is in lists (section 5): who can veto, refute, stall or set aside.
- **The maker isn't counted unless it acts.** Verdicts §9 asks for "t judges, besides the maker". A block always has a
  maker. Counting it in every coalition would make every fewest one more wherever an orderer only orders. The orderers
  are listed per commons, and an orderer the decision can't do without is in its `needs` (section 5).
- **Decisions, not contents.** The report reads which names a change touches, never what it sets. That the content can
  be adopted ([blocks](blocks.md) §3, judging §7) is the coalition's to choose. The exceptions are the cells where
  adoption refuses every content by the name alone (section 3).
- **One name at a time.** Each decision is a change of a single name, the easiest proposal (judging §7): `changes`
  only adds conditions, more names bind more obligations, and a ruling needs its action on every name. The one
  exception is a `share-of` under capabilities that cover some of the names and not others: its electorate holds only
  the voices holding the action on every name, so it can shrink faster than the yes side (section 12). Capture by
  several changes in turn is growth (section 7), or the reader's composing of cells: who can rotate a seat, and what
  that seat's voice can then do (section 12).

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
  `kernel`, `rule/charter` and `sealed`, and the same name followed by the byte 0; for each live seat's name s,
  `seat/`s and `root/`s, each also followed by the byte 0; and for `charter` and each commons Y of the charter,
  `commons/`Y and `rule/`Y, each also followed by the byte 0.

Ends that are null add nothing. Neighboring cells whose decisions are equal, byte for byte, are one cell in the report:
a run is merged from the lowest name up.

**A cell is null** where adoption refuses every change of its first name, whatever the content:

| Cell | Why |
| --- | --- |
| On a charter that sets `sealed`, every cell but those under `ended/` | Only `ended/` entries can be set ([blocks](blocks.md) §3) |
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
| `oblige/`, `lifted/`, `ended/`, `kernel` | Add or change an obligation, a lifting, an ending, the kernel version |
| Any other | A note: a name the kernel doesn't read |

## 4. Carrying out a decision

For a cell of commons X with first name n, a coalition K, a proposer a in K and a maker m, the rule `rule/X` holds when
its terms hold as follows. A voice **holds** an action on a name when some capability of its live seat lies around it:
its actions include the action, its commons is X or null, and its names include the name. On a region it must lie
inside a single capability ([formats](formats.md) §4).

| Term | Holds when |
| --- | --- |
| `all`, `any` | Every term holds, some term holds |
| `changes(from, to, r)` | r holds, where n is in the range. Otherwise it holds |
| `count(action, by, t, apart)` | The voices of K in `by`, holding `rule/<action>` on n and not forbidden it, count for at least t, with `apart`'s voices out of the graph |
| `share-of(action, by, num, den, apart)` | With `apart`'s voices out: y, the count of the voices of K in `by` holding `rule/<action>` on n and not forbidden it, and e, the count of every live voice in `by` holding `rule/<action>` on n, have y at least 1 and y × den at least num × e |
| `by(seat, action)` | The voice live at that seat's name is in K, holds `rule/<action>` on n, and isn't forbidden it |
| `none(action, by, apart)` | Always: nobody makes a ruling it counts |
| `met` | Each obligation that binds n: some voice of K holds `rule/waive` on its whole region, or the voices of K whose seat names are in its `by`, holding `evidence/<kind>` on its region for one of its kinds, count for its at-least with its `apart` voices out |
| `certified(by, t, r, apart)` | r holds, and the voices of K in `by` holding `verdict` on n count for at least t, with `apart`'s voices and the maker m out of the graph |

- **Counting** is [counting](counting.md)'s rule on the graph of section 2: the largest number of paths from roots to the
  voices that share no voice.
- **Apart**, for proposer a: `author` takes out a's voice; `sponsors` takes out a's voice and its sponsors at admission;
  `subjects` takes out the subject, the voice live at s where n is `seat/`s on the charter. A change of any other name
  has no subject. A term's `by` of `subjects` is that voice alone.
- **An obligation binds n** when it is an `oblige/` entry of the charter in force whose commons is X and whose region
  holds n. A proposal adds none of its own, since the coalition chooses none.
- **A `none` binds n** unless it sits inside a `changes` whose range misses n (judging §7).
- **Forbidden rulings.** A voice is forbidden an action, for proposer a, when a `none` of that action binding n has the
  voice in its `by` and not set apart by its `apart` for a. Its ruling would close the decision, so it makes none, and it
  counts toward nothing of that action. It still sits in a `share-of` electorate, as in adoption's best case
  (judging §7), which this generalizes.
- **K carries out the change** when the cell isn't null, X has a rule, there is a live voice holding `order` on X, and
  for some a in K holding `propose` on n and some live voice m holding `order` on X, the rule holds. Read with a set of
  makers M, m must be in M.

These are judging §6 and §7's and verdicts §4's tests, read where only K acts: every voice of K is live where the change
is proposed and where it is judged, and nobody is admitted between. **Carrying out is monotone in K**: another voice
only adds rulings, passes, waivers and verdicts the rule counts, and never a forbidden ruling. So the fewest is well
defined, and a voice the decision needs is one whose absence alone stops it.

## 5. What the report says of each decision

A decision is ten values, in this order:

1. **fewest**: the fewest voices that carry it out, exactly or as a range (section 6); null where all the live voices
   together can't.
2. **terms**: each term of the rule as it reads for n, in the rule's order, with the fewest voices that make it hold
   alone, over every live proposer and orderer, or null where none can. A `changes` that misses n is left out and one
   that holds n is read through; `met` is read as each obligation that binds n, in rising order of id; a `certified` term
   comes before the terms of its own rule. The values:

   | Term | Fewest alone |
   | --- | --- |
   | `count` | t, where for some proposer the live voices section 4 would count, K being every live voice, count for t. Otherwise null |
   | `share-of` | For each proposer where y, read with K every live voice, has y at least 1 and y × den at least num × e: the larger of 1 and num × e / den rounded up. The least of those; null where there are none |
   | `by` | 1, where its voice is live, holds the action on n and isn't forbidden it for some proposer. Otherwise null |
   | `none` | 0 |
   | An obligation | 1 where some live voice holds `rule/waive` on its whole region; otherwise its at-least, where for some proposer the live voices that may give its passes count for it; otherwise null |
   | `certified` | t, where for some proposer and some orderer apart the live voices in its `by` holding `verdict` on n count for t. Otherwise null. That is verdicts §9's "t judges, besides the maker" |

   A proposer is a live voice holding `propose` on n, and an orderer a live voice holding `order` on X. With no proposer,
   the terms are read with nobody set apart for an author.

3. **needs**: the voices without which it can't be carried out: v, where the live voices but v, with the orderers but v,
   can't. Empty where fewest is null. A voice lost, branched or refusing **freezes** each decision that needs it.
4. **alone**: the voices that alone carry it out, with any orderer as the maker. A voice in some decision's alone is a
   **point of capture** for it.
5. **signed**: whether the voices that have signed carry it out, with the orderers among them as makers. False means it
   rests on a key that has never been used.
6. **vetoes**: v, where for some proposer the rule holds with every live voice as K and some orderer as the maker, and
   no longer holds with any orderer once v also makes a ruling of each action of the `none` terms binding n: a `none`
   then fails where it has v in its `by`, v isn't set apart by its `apart` for that proposer, and v holds the action on
   n, and v's rulings count wherever a term counts them. A veto another way through survives isn't one.
7. **set aside**: the voices holding `rule/set-aside` on n. They can set aside any ruling on the proposal, a veto among
   them (judging §4).
8. **stall**: on a commons other than the charter, the voices holding `oblige` on n. Each can add an obligation nobody
   can meet, and it binds until the charter lifts it (judging §9). Empty on the charter, which nothing a key adds binds.
9. **duties**: for each obligation that binds n, in rising order of id: its id, the voices that can **waive** it
   (`rule/waive` on its whole region), the voices whose fail **refutes** it (holding `evidence/<kind>` on its region for
   one of its kinds, a seat name in its `by`, and counting at least 1 alone with its `apart` voices out, for some
   proposer: judging §3's "could count"), and the voices that can **set aside its evidence** (`rule/set-aside` on its
   region).
10. **judges**: for each `certified` term, in the rule's order: its t, and the live voices in its `by` holding `verdict`
    on n. A block counts t of them besides its maker. Each signs in its own reach, and the maker of each block still
    chooses which verdicts and which reach it judges, so leaving out a veto takes t judges who signed without it
    (verdicts §5's bound).

Per commons, the report names its **orderers**: the live voices holding `order` on it. For the whole ledger it names:

- **never signed**: every live voice none of whose seats and shares has an event in the reach. Founders who never signed
  are among them (formats §9). They are still voices: they lend paths, sit in electorates and may sign tomorrow. What
  they make the report say is in `signed` and `needs`;
- **powers anywhere**: for `rule/set-aside`, `rule/waive` and `oblige`, in that order, the voices holding that action on
  every name of every commons in a single capability, commons null and names from the empty name to null;
- **growth** (section 7).

Who can **admit**, **rotate** and **confirm** is in the charter cells of section 3. Who can **waive** and **set aside**
is in each decision's duties and set aside, and anywhere in powers.

## 6. Fewest, exact or a range

For a decision:

- **Candidates** are the live voices that can do anything it counts: hold `propose` on n, `rule/<action>` on n for an
  action a `count`, `share-of` or `by` term of the rule as it reads for n counts, `verdict` on n where it has a
  `certified` term, or, for an obligation that binds n, `rule/waive` on its region or a pass toward it. No other voice
  in a coalition changes what it carries out.
- **The floor** is the rule's terms' values combined: `all` by the largest, `any` by the smallest of those not null,
  `met` by the largest of its obligations' (0 where none binds), `certified` by the larger of its own and its rule's,
  a `changes` that misses n 0, a null value never met; and then at least 1, since someone proposes. No coalition smaller
  than the floor carries it out.
- **Never.** If all the candidates together don't carry it out, fewest is null.
- **The upper end.** Start from all the candidates, and take each out in turn, in rising order of id as bytes
  ([formats](formats.md) §8), wherever those left still carry it out. hi is the number left.
- **The lower end.** Try sizes k from the floor up, while k < hi. Before size k, add the number of sets of k candidates,
  C(c, k), to the sets tried so far; if that passes **4,096**, stop: fewest is `[k, hi]`. Otherwise try every set of k
  candidates: if one carries it out, fewest is `[k, k]`. If every size below hi fails, fewest is `[hi, hi]`.

Fewest is **exact** where its two ends are equal, and is then written as both. Otherwise it is a range, and the true
fewest is in it: the floor and every size searched are lower bounds, and the upper end is a coalition that works.

- **Unknown is only this.** Every other value of the report is exact. Which values are ranges depends only on the
  candidates, the floor, the order of ids and the limit, so every checker gives the same.
- **Why a range and not a search.** The exact fewest is hard in general: `all` of `count` terms of 1 over different seat
  ranges is a hitting set. Most rules are one count, or counts over the same seats, where the floor is the fewest and
  removal finds it; there the answer is exact at once. In the model's 40-voice world, three counts of 3 over disjoint
  seats are `[3, 9]`: the floor 3, the upper end 9, and the sets of 3 and more too many to try.
- **The search reads its ranges low first.** For security the lower end is the one that matters: no fewer voices can.

## 7. Growth: unlimited voices

A coalition **can admit unlimited voices** when it can, alone, admit a seat and then confirm it as a root. Each root it
makes that way is one more independent voice, sponsored by the coalition but a root, so it counts for one more than
the coalition's own.

- **Growth cells** cut the names of seats. Their breakpoints are the empty name; every charter breakpoint that begins
  with `seat/` or `root/`, with the prefix taken off; and every end of every seat range of every `count`, `share-of`,
  `none` and `certified` term of `rule/charter`, wherever it sits. Cells whose first name is a live seat's are left out.
- **K grows in a cell**, first name s, when for some proposer a in K and maker m the rule holds for the change
  `seat/`s (section 4), and then, in the graph with that seat added, K and that seat carry out `root/`s. The seat added
  holds every capability, one covering every action, commons and name. It is live, no root, and sponsored by the voices
  of K that rule on its admission: those holding, on `seat/`s, `rule/<action>` for some action a `count`, `share-of` or
  `by` term anywhere in `rule/charter` names, and not forbidden that action for a (judging §5's sponsors). On a charter
  that sets `sealed`, nobody grows.
- **After growth, the charter.** K **takes the charter by growth** when it grows in some cell and the change of
  `rule/charter` holds for K with unlimited roots in every cell it grows in:
  - a `count`, `certified` or `share-of` term whose seats meet such a cell, where no binding `none` of its action covers
    that cell, holds; but a `share-of` with num equal to den only where it holds for K as written, since unanimity
    can't be outgrown;
  - `met` holds, since a root it admitted can waive;
  - every other term, and a term whose cell is outside them, is read as in section 4 with K, its proposer one of K or a
    root K admitted, read as setting nobody apart, and its maker a root K admitted, apart from nothing K counts.
    Roots a `none` forbids are forbidden whoever proposes: a proposer's exemption is one voice and its sponsors.

  A coalition that changes `rule/charter` sets a rule it alone meets, and then any entry, every commons' rule among
  them: it **decides anything**.
- **The values** are four: the fewest that can grow, the voices that alone can, the fewest that can take the charter by
  growth, and the voices that alone can. Each fewest is found as in section 6, over the candidates of every admission and
  confirmation cell, from a floor that is the least of the admission cells' floors, and is null where nobody can.

## 8. The four sentences

Each is a value of the report, read as follows. The model's `sentences` reads them off.

| Sentence | Said when |
| --- | --- |
| "Any one seat can admit unlimited voices and then decide anything." | The fewest that can take the charter by growth is exactly 1. The voices are that value's list. Where only the fewest that can grow is 1, the report says "Any one seat can admit unlimited voices." |
| "Two seats acting together can amend every clause." | The cell holding `rule/charter` has a fewest of exactly 2: two voices can replace the charter's rule, and then any entry. With k, "k seats acting together can"; with 1, "One seat alone can" |
| "If the owner's key is lost, nothing can change." | A voice is in the needs of every decision of every commons whose fewest isn't null. And "If the keys that never signed are lost, nothing can change" where some voice never signed and no such decision is signed |
| "One seat can set aside any evidence." | Exactly one voice holds `rule/set-aside` anywhere. With several, "k seats can each" |

"Any one seat" is read as some one seat, which the report names.

## 9. The bytes, and question 7

In the notation of [proofs](proofs.md) §7. Names are bytes; ids, voice ids and obligation ids rise as byte strings,
none twice.

```
question   = ... / [7]                                            the strength report
strength   = [ [+ commons-strength], [* voice-id], [3*3 power], growth ]   never signed; powers anywhere
commons-strength = [ commons, [* voice-id], [+ cell] ]            each commons of the charter and `charter`, rising; its orderers
cell       = [ name, name / null, decision / null ]               from, to; rising from the empty name, the last to null
decision   = [ fewest / null, [* term], [* voice-id], [* voice-id], bool,
               [* voice-id], [* voice-id], [* voice-id], [* duty], [* bench] ]
             fewest, terms, needs, alone, signed, vetoes, set aside, stall, duties, judges
fewest     = [ uint, uint ]                                       lo, hi; equal where exact
term       = [ term-code, uint / null ]
term-code  = 0 count / 1 share-of / 2 by / 3 none / 4 obligation / 5 certified
duty       = [ obligation-id, [* voice-id], [* voice-id], [* voice-id] ]   waive, refute, set aside its evidence
bench      = [ uint, [* voice-id] ]                               t, and who may sign verdicts
power      = [ action, [* voice-id] ]                             rule/set-aside, rule/waive, oblige, in that order
growth     = [ fewest / null, [* voice-id], fewest / null, [* voice-id] ]   grow; alone; take the charter; alone
voice-id   = seat-id                                              of the seat that began the voice
```

A decision null is a null cell (section 3); a fewest null is a decision nobody can carry out.

**Question 7.** A proof asks `[7]`. Its answer is the envelope every answer has, `[line, kernel-version, strength,
kernel-version / null, [* ruling-id]]`: the charter in force and its version, the report, and the version in force bare
and the line's marks ([proofs](proofs.md) §3). A checker computes the report in the reach and compares it byte for byte,
like any answer (proofs §8 step 12).

- **It needs no kernel version.** It judges nothing: it reads the charter and the graph, whose vouches need only levels.
  So it is never held, like a level, a standing and `in`.
- **It has no subject.** Every reach has a charter in force, genesis's at least, so it is never `no-subject`.
- **Anything after the 7 is `malformed`** at step 1, as any question of a form section 7 doesn't list.
- **A proof is no lighter for it.** The reach is still whole: every voice on the line and every vouch must be there, and
  absence of a vouch is what keeps a count low.

## 10. Cost

Let v be the live voices, o the orderers, c the candidates, b the cells, t the terms of a rule as it reads for one
name, and f one count, a maximum flow with unit capacities over the voices and the graph's edges, O(v × (v + e)).

- One reading of a rule is O(t × f). Carrying out reads it for each proposer of K and each maker, though only where a
  term sets the author apart does the proposer matter, and only under `certified` the maker: so at most c × o readings.
- Each decision takes the terms, O(t × v × o × f); the upper end, c + 1 carryings; the search, at most 4,096; needs and
  alone, v each; vetoes, v × v × o readings.
- Growth takes at most b cells for each coalition tried, two carryings each, in the same search.

So the report is O(b × (4,096 + 3v) × c × o × t × f): polynomial, with the limit a constant. Nothing is exponential:
what the limit doesn't reach is a range. In the model, in Python, the report of a 14-voice charter took 0.4 seconds, and
of a 40-voice one with 87 charter cells 20 seconds; the kernel's would be far less, and isn't measured.

## 11. What was weighed

| | Says | Exact | Cost | Two checkers agree |
| --- | --- | --- | --- | --- |
| **Carried in the proof** (constitution, before P90) | What the prover says | Checked as an answer anyway | The same | Only if they compute it |
| **The exact fewest always** | The fewest | Yes | Exponential in the worst case: `all` of counts is a hitting set | Yes |
| **A heuristic upper bound** | A coalition that works | An upper bound only | Low | Only if the heuristic is written down, and then it is this text's upper end |
| **A range, exact where cheap** (this draft) | Floor, search, removal | Always holds the fewest | Bounded by the limit | Yes |
| **Against everyone** | What K can force while others veto, refute, oblige and vouch | No: others' vouches move the graph, and fails and obligations are anyone's to add | A game | No fixed answer |
| **The closure of every charter change** | Capture through rotations, removals and confirmations in any order | Yes | Unbounded: each change makes a new charter | Only with a bound written down |
| **Bare too** | The report of the bare charter | Unknown wherever the line is | Twice | Yes |

- **The range wins.** The lower end is what security needs, and it is never wrong. The upper end is a real coalition.
- **Nobody else acting** gives each decision one number. What others can do against it is in lists, which need no game.
- **Growth is the one closure computed,** since the constitution names it, and it repeats: once a coalition can admit
  and confirm alone, it can do so without end.

## 12. What's given up

- **Decisions, not contents.** A change the report says K can carry out may still be refused for its content, such as
  removing a root or a seat the charter's rule needs. Adoption is that check (judging §7).
- **One change at a time.** Capture through several changes other than growth is not one number: two voices that can
  rotate a third seat, and with its voice decide what they couldn't, show as two facts, the rotation cell and the cell
  the third voice opens. The least fewest of every charter cell bounds every such route from below: fewer can change
  nothing (O32).
- **Changes of several names aren't read.** Where capabilities are regional, a `share-of` over a change of two names
  can be easier than over either name alone: three voices hold `rule/approve` on `a`, one of them on `b` too, and two
  thirds of the first takes two approvals while two thirds of the second takes one. The report reads each name alone,
  so it can overstate such a decision's fewest (O36).
- **Nobody else acting.** The report doesn't say what K can do while others act against it, beyond who can veto,
  refute, stall and set aside. A vouch by anyone changes counts, and in a `share-of` can raise the bar (O33).
- **The charter's, not the record's.** Standing obligations on the record aren't read, nor branches, nor revocations of
  shares: a seat whose chain has branched opens nothing from there (judging §9), and the report still counts it able.
- **Founders who never signed are voices.** The report names them, and says what rests on them, but can't tell a lost
  key from an idle one.
- **A holder with two roots counts twice** ([counting](counting.md)). The report can't see it either.
- **A range for large groups.** Past 4,096 sets a fewest is a range, whose lower end may be far below the truth.
- **At the reach.** The report is as of its reach. A later vouch, admission or ruling changes it.
- **The model's capabilities cover every name of every commons,** as the judging model's do. Regional capabilities
  change only which voices hold what on a name; the kernel's cases must cover them (section 14).

## 13. Checked

`research/strength/model.py` computes the report on the proofs model, and teaches question 7 to its private copy of
it. `research/strength/sim.py` runs:

- **Scenarios** A316 to A353 ([scenarios](scenarios.md)): solo, council, open door, roots, forbidden rulings, unanimous
  `share-of` with a silent founder, sponsors apart, `certified` with the maker apart and over a rule that can't hold, an
  obligation only a waiver clears, at-least 2 with no waiver, stall, a `none` with its author apart, the maker that
  matters, vetoes of the only proposer, a range under the limit at two sizes, the floor, the upper end's order, voices
  that can only waive or only pass, never, sealed, entrenchment by `changes`, vouches, the only orderer as a point of
  failure, an obligation's region cutting cells, growth without control, growth that needs the owner to admit, a seat
  admitted counting through its sponsors and only those whose rulings counted, unlimited roots a `none` forbids,
  unanimity that can't be outgrown, a root admitted that waives, a rotated voice, and question 7 proofs accepted, refused
  `differs`, `malformed`, never held, and with the line's marks of a charter in force through a waiver. Each is also run
  through the oracle.
- **The oracle.** For each random world of 2 to 4 live voices, with admissions, rotations and vouches made under a random
  charter that genesis can adopt: for every cell and a few names inside each, and for every coalition, a world where that
  coalition alone acts as section 2 says, judged by the verdicts model with each orderer as the maker. From those it
  finds the fewest, the needs, the alone and the signed; each term's value by brute force over the graph, counted by the
  judging model; the vetoes, by adding each voice's veto to what everyone opened; and growth, replayed block by block,
  with roots admitted and confirmed until the charter's rule is changed. A quarter of the worlds use a limit of 2 sets,
  and a quarter of 1, so that ranges are checked too.
- `research/strength/mutants.py` breaks the model rule by rule.

The results are in section 15.

## 14. What this settles, and edits other documents need

What [proofs](proofs.md) §11 collected, and where it is answered:

| Asked | Here |
| --- | --- |
| Constitution: what it would take to capture it, a report and never a refusal | Sections 1, 5, 7 and 8 |
| P11 and P90: every proof lets its checker compute it; proofs don't carry it | Section 9, question 7 |
| Judging §8: the fewest voices that make each term hold, by the count rule, and who can waive, set aside, rotate or confirm what; adoption's best case first | Sections 4 to 6. The forbidden rulings and the floor generalize the best case |
| Judging §9: a key granted `oblige` can stall its region | Section 5, stall |
| Verdicts §9: for each `certified` term, t judges besides the maker, and the maker still chooses the reach | Section 5, terms and judges; section 2, the maker |
| Formats §9: founders who never signed | Section 5, never signed and signed |
| O16: hard cases say unknown | Section 6 |
| O30: pruned history, which the report would have to state | Left with O30 |

Edits the other documents need, not made in this draft:

1. **Proofs**, the status line and "Out of this draft": the strength report is settled in [strength](strength.md).
   §3, the table of questions gains a row: "**Strength** of the charter in force | The strength report | strength §5 and
   §9"; "What a proof can't claim" loses "The strength of the constitution. Not in this draft". §6, "What needs a
   version": "a level, a grant's standing, whether an event is in the reach and the strength report need none". §7,
   `question` gains `/ [7]  strength`, the results gain `strength` by reference to strength §9, and "Question 7 is
   reserved for the strength report (section 11). Until it is defined, it is `malformed`" becomes "Question 7 is the
   strength report ([strength](strength.md) §9). Anything after the 7 is `malformed`". §8, step 11: "`In` and the
   strength report have no subject to find". §11 becomes a pointer: "Settled in [strength](strength.md). A proof asks
   question 7; the checker computes the report in the reach. Nothing else in proofs changes." §12 gains: "The strength
   report is the charter's at the reach. It needs the whole reach, since a vouch left out would lower a count."
2. **Constitution**, "Strength is stated, not enforced": "When a constitution is proposed, the kernel works out what it
   would take to capture it" becomes "Once a charter is in force, the kernel works out what it would take to capture it
   ([strength](strength.md))", and the four sentences gain "Each is read off the report (strength §8)". A proposed charter's
   report is O31's.
3. **Judging** §8, "The strength report" item: "Settled in [strength](strength.md): the fewest voices that carry out each
   decision, each term's fewest alone, and who can waive, set aside, rotate, confirm, veto and stall. The best case of
   section 7 is its first part: its forbidden rulings are strength §4's." The status line's "Out of this draft" drops it.
   §9, "the strength report says so" links strength §5.
4. **Verdicts** §9, "The strength report" item: "Settled in [strength](strength.md) §5: each `certified` term's t and its
   judges, the maker any orderer and apart." The status line's "Out of this draft" drops it.
5. **Formats** §9: "the strength report names them" links strength §5, "with every live voice that never signed". §10's
   table gains a row for `research/strength/model.py`: "The report of [strength](strength.md) and question 7, on top of
   the proofs model. `sim.py` checks it against an oracle that judges every coalition; `mutants.py` breaks it rule by
   rule".
6. **Counting**, "its strength is stated" links strength.md.
7. **Scenarios** A49: "Strength reported before" becomes "Strength reported once in force". **README**, the status
   line: "The strength report and forks of a ledger are designed to fit later" becomes "The strength report is designed
   and modeled, and forks of a ledger are designed to fit later".
8. **For the kernel's step,** not a document: `crates/kernel/src/proof/bytes.rs` reads question 7 as `malformed` today,
   and the kernel's cases must cover what the model can't express: regional capabilities (`rule/<action>`, `rule/waive`,
   `rule/set-aside`, `evidence/<kind>`, `verdict` and `oblige` on ranges, single-capability regions, and capability ends
   as breakpoints), voice ids as real seat ids, and the bytes of section 9.

## 15. Results

| Run | Result |
| --- | --- |
| Scenarios A316 to A353 | 88 of 88 checks hold, each scenario's world also agreeing with the oracle |
| `sim.py 300` with seeds 1 to 4: 1,200 random worlds of 2 to 4 live voices, 603 of them with a limit of 1 or 2 sets | 0 mismatches. 28,334 decisions checked against every coalition: 25,146 fewests exact and equal to the oracle's, 1,059 ranges each holding it, 2,129 never, as the oracle found. 31,087 term values against brute force over the graph, 26,205 veto lists by judging, growth replayed in 791 worlds (705 of its fewests exact), and 1,192 voices' taking of the charter by growth replayed block by block |
| What the oracle broke | Draft 1's first run of seed 3 found one known value wrong: a voice that alone takes the charter by growth was left out, since after growth the model let only a root it admitted propose, and the charter's `none` spared only the author. One of the coalition may propose too (section 7, A353). Before that, the model listed as vetoes the voices in a `none`'s seats where another way through survived; a veto is now a ruling that closes (P165) |
| `mutants.py 20`: 61 mutants, each a rule of sections 3 to 9 broken | 61 caught: 56 by the scenarios, 8 of those because the model's own check that the floor is never above the upper end fired or a scenario couldn't run, and 5 by the random worlds alone, one of them by that check. None argued equivalent |
| The worlds | 312 had an admitted seat, 146 a rotated seat, 226 a vouch, 395 an obligation in the charter, 209 a certified rule, 1,029 a voice that never signed; one seat could grow in 917, and take the charter by growth in 896 |
| Cost, in Python | 6 voices 0.02 s; 14 voices 0.4 s; 40 voices, every one a root, 87 charter cells, 20 s. Three counts of 3 over disjoint seats among 40 voices: `[3, 9]` |

Not checked: regional capabilities, which the model can't express (section 14, item 8); worlds of more than 4 live voices
against the oracle; and the kernel, which doesn't build this yet.
