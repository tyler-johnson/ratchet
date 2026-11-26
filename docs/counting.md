# Counting

Status: draft 1. Proposed as normative. Answers O16.

## The rule

> The **count** of a set of seats is the largest number of sponsorship paths from roots to those
> seats that share no seat.

It means one thing: **a count of t can't be manufactured by fewer than t seats.** To fake it, at least
t existing seats must be dishonest or have been fooled. How many keys they create doesn't matter.

A constitution asks for a count ("3 verdicts") and chooses which seats are **roots**. By default those
are the founders and any seat confirmed since. Making every seat a root turns the rule into plain
counting of seats. Any choice is allowed, and its [strength is stated](constitution.md).

## Parts

| Term | Is |
| --- | --- |
| **Seat** | One voice. Created by admission |
| **Share** | A grant under a seat: a phone, a laptop, a session. Never a new voice |
| **Sponsor** | A seat whose counted ruling admitted another. Fixed at admission ([judging](judging.md) §5) |
| **Vouch** | A later endorsement. Another path, never a sponsor |
| **Root** | A seat counted as itself. Genesis names the first ones, and the constitution says how a seat becomes one |

- **Sharing conserves voice.** Ten thousand keys under a seat are one voice, so only admission can
  inflate a count.
- **If keys under one seat disagree,** a fail or a veto stands, and its pass or approval still counts where nothing
  closes. The kernel can't tell opaque actions apart.
- **A later vouch is another path.** Members gain independence by being vouched for by others.
- **Seats are voices.** A rotated key continues its seat's voice, so counting is on voices.

## What it gives

Let C be any set of dishonest or fooled seats, and a seat **captured** when every path to it from a
root passes through C.

1. **Exact.** The count equals the fewest seats that could capture the whole set. (Vertex form of
   [Menger's theorem](https://en.wikipedia.org/wiki/Menger%27s_theorem).)
2. **Bounded.** Captured seats alone never count for more than the size of C.
3. **At least t − |C| honest.** If a set counts t, at least t − |C| of its seats aren't captured. Ask
   for 2c + 1 to have c + 1 honest seats despite c bad ones.
4. **Tight.** No rule can do better: t dishonest seats are t voices under any rule.
5. **Ordinary order doesn't matter.** Cycles and mutual vouching change nothing.

**Apart.** "Independent of the author" is the count with the author's seat taken out of the graph.
Anyone reachable only through the author disappears with it. A constitution may also take out the
author's sponsors.

**Cheap to check.** A certificate carries t disjoint paths. A checker verifies those paths and nothing
else. Finding them is one maximum-flow computation.

**Explains itself.** When a count falls short, the same computation names the bottleneck: "these two
seats stand behind all five votes". A vouch from outside it raises the count.

## Choosing roots

| Constitution | Roots | Effect |
| --- | --- | --- |
| Company | Every seat, by opting in | Counting people it already trusts. Sponsorship doesn't matter |
| Open door | Every seat, and any member admits anyone | Allowed. One seat can become any number of votes |
| Maintainer | The owner | Rulings decide. Counts above one need other roots |
| Council | Council seats | Others count through whoever sponsored them |
| Open | Founders, then seats **confirmed** by decision | Newcomers take part at once and can't be multiplied |

**Becoming a root is a decision,** stricter than admission. Two doors, then: admission can be easy,
because unconfirmed seats can't outnumber who let them in. Confirmation is where care goes.

A group with one root can never count above one. A solo project becomes a group by confirming others.

## Fractions and votes

"Two thirds" compares counts: `count(yes) >= 2/3 of count(electorate)`. Who may vote is fixed when the
proposal is made, so nobody admitted afterwards votes. The graph is the one where the proposal is judged, so a later
vouch can change a count ([judging](judging.md) §6). A coalition can inflate
the electorate by at most its own size.

Vetoes, single-key powers and waivers aren't counts and don't use this rule.

Weights, where a group wants them, are whole-number capacities on seats. Sharing splits a weight and
never adds to it.

## Changes over time

- **Leaving** ends a seat's powers. Its past vouches still carry through it, but it is no root, so those who reach
  roots only through it are stranded until others vouch ([judging](judging.md) §5).
- **Rotation** is not a new seat for counting. The new key continues the voice, with its sponsors and its votes.
- **Compromise** ends the seat with an `honor` that names its last good events ([formats](formats.md)).
  Vouches after those are removed, and it leaves every later count. Earlier blocks keep their status.
- **Withheld events.** Missing vouches only lower a count, which fails closed. A missing
  **revocation** raises one, so revocations are what the cut rule most needs to catch.

## What was rejected

| Idea | Why not |
| --- | --- |
| Distance in the grant tree | An attacker lengthens it by admitting intermediaries. One bad seat made 20 fakes of which 7 were mutually "distant"; their count is 1 |
| Counting seats everywhere | One loose sponsor is unlimited votes |
| Grouping by shared sponsor | Honest groups collapse into one voice as people vouch for each other |
| Limiting path length | Makes the problem [NP-complete](https://levien.com/thesis/compact.pdf), for no gain here |
| Requiring k sponsors, alone | Fewer than k bad seats can create nothing, and k can create anything. Useful as a door, not as a count |

## What it can't do

- **A holder with two roots counts twice.** Nothing can see it.
- **Fooled seats count as bad ones.** Each honest member taken in by a fake adds at most one.
- **Collusion among t real seats** is a legitimate t.
- **An honest group can undercount** when everyone came in through one popular sponsor. More vouches
  fix it, and the bottleneck says whose.

Douceur's result still holds: without a central authority, such attacks are
[always possible](https://www.microsoft.com/en-us/research/publication/the-sybil-attack/) under
realistic assumptions. Genesis and confirmation are our authority, and this rule limits the damage
beneath it.

## Checked

`research/counting/sim.py` compares the rule with brute force.

| Test | Result |
| --- | --- |
| Count equals fewest capturing seats, 4,000 random graphs, half allowing cycles | 0 mismatches |
| At least t − \|C\| seats uncaptured, same graphs | 0 violations |
| Nothing captured by the author counts when apart, same graphs | 0 violations |
| Fakes counted beyond corrupt plus fooled seats, 1,500 attacks with free cross-vouching | 0 violations |
| Time for one count at 5,000 seats, unoptimized Python | 0.02 s |

Chance that randomly chosen validators count as that many, in a simulated honest 60-seat group whose
only roots are the founders:

| Founders | Sponsors per newcomer | 2 count as 2 | 3 as 3 | 5 as 5 |
| --- | --- | --- | --- | --- |
| 1 | any | 0% | 0% | 0% |
| 3 | 1 | 42% | 3% | 0% |
| 3 | 2 | 100% | 93% | 0% |
| 7 | 1 | 82% | 30% | 5% |
| 7 | 2 | 100% | 100% | 97% |

So: **at least two sponsors each, and confirm roots as the group grows.** Each figure is 40 runs of one
random model, so it is a guide and not a measurement of real groups.

## Prior art

- **Reiter and Stubblebine** counted node-independent paths of bounded length, as described in
  [Levien's thesis](https://levien.com/thesis/compact.pdf), which says evaluating theirs is
  NP-complete. The original was not read.
- **Levien** shows that flow metrics meet the upper bound for trusting one node, and that judging a
  group at once does much better. Counting a set is of the second kind.
- **[SybilGuard](https://www.comp.nus.edu.sg/~yuhf/sybilguard-sigcomm06.pdf)** bounds the number of
  fake groups by the number of attack edges, probabilistically. Ours is exact, on an explicit graph.
- **Not read:** Cheng and Friedman on sybilproof mechanisms.
