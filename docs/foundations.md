# Foundations

Status: draft 3. Normative. Everything else is built on this. Draft 3 says what a proof is (section 6), as
[proofs](proofs.md) settles it.

## 1. What belongs in the kernel

> If two conforming kernels could reach different decisions without it, it is in. Otherwise it is
> out, and belongs to whatever is built on top.

The kernel does not know what a key belongs to, what a project is about, how members talk, or what
any content means. It knows eleven things:

| Noun | Is |
| --- | --- |
| **Key** | Something that can sign |
| **Grant** | Authority one key gives another, within its own |
| **Event** | A signed entry in a key's chain |
| **Commons** | A thing the group shares and changes only by decision |
| **Proposal** | A new version of a commons, or an act |
| **Obligation** | Something that must be met before a decision |
| **Evidence** | A signed result offered toward an obligation |
| **Decision** | A rule over obligations and rulings that opens or stays closed |
| **Ruling** | A key using a granted power |
| **Block** | A decision that took effect |
| **Constitution** | The commons that holds the rules |

The kernel is a pure function: `fold(genesis, events) -> state`. No files, network, clock or
randomness. The protocol is a written specification with test vectors, and the Rust code is its
reference implementation.

## 2. Guarantees

No constitution, grant or ruling can remove these.

1. **History only grows.** Removing an event anyone else has seen is detectable.
2. **A key has exactly the authority granted to it.** Not what it claims to be, and not what any text
   says. Events without a grant to cover them are quarantined.
3. **Nobody grants more than they hold.**
4. **State is computed.** No event sets whether an obligation is met or a decision is open.
5. **Verdicts are reproducible.** Same events, rules and kernel version, same result, everywhere.
6. **A proposal is judged by the rules before it.** Including a proposal to change the rules. Nothing
   is retroactive.
7. **Rulings are visible.** An outcome that authority changed says so in every proof, with what it would
   have been, or that the record can't say.
8. **Missing information fails closed.**
9. **Correctness never depends on a claim, a lock or a machine's clock.** Order comes only from a
   commons' declared orderer.
10. **Anyone may leave with the history,** and continue from any block under a new constitution.

Not guaranteed: that anyone is running (liveness), that the world obeys (enforcement), that evidence
is true, that its inputs were recorded completely, that a check is deterministic, one consistent view
across two commons, that a proof's validators were shown everything, or who holds a key.

## 3. Keys and grants

Authority belongs to the key. **Whoever holds it has what the constitution granted it.** Whether that
is a person, an agent, a company, a build server or a committee is not the kernel's business.

A **grant** says: this key, these powers, this scope, whether it may be passed on, and what ends it.
Everything about membership is a grant:

| Case | Grant |
| --- | --- |
| A founder | From genesis |
| A new member | A **seat**, from whoever the constitution lets admit |
| Your phone or laptop | A **share** of your seat, for some or all of its powers |
| An agent session | A share, narrow, with an end |
| A final decider | A grant of every power over everything |
| A committee | Not a grant: a rule over several seats |
| Removal | The grant ends at a block, and so do its shares. Seats it sponsored remain |

- **Grants lead back to genesis.** They show how every key came by its authority.
- **A seat is one voice,** however many keys share it, and however often its key rotates. [Counting](counting.md) several seats means
  counting sponsorship paths from roots that share no seat, so a count of t can't be manufactured by
  fewer than t seats.
- **Attributes are opaque.** A key may attest something about another ("holds this in hardware",
  "is in finance", "is human"). A constitution can require attributes attested by keys it names. The
  kernel matches the words and never interprets them.
- **Revocation names what still stands.** Nothing else under that grant can open anything, whatever it
  claims to have seen ([formats](formats.md)). Earlier blocks keep their status.
- **Losing authority takes away an event's power to open, never its power to close.** Only a set-aside
  ruling undoes a fail or a veto, and it leaves a mark.

Separate powers belong on separate keys: work on the laptop, rulings on the phone. Custody is the
holder's responsibility, and the only line between a holder and whoever borrows the key.

## 4. Events

| Field | Meaning |
| --- | --- |
| `ledger` | Genesis hash |
| `kind` | Event type |
| `under` | The grant this is done under, which names the key |
| `seq`, `prev` | That grant's chain |
| `seen` | Latest events known from others. Causal order, and mutual witness |
| `body` | Typed content. Large or private content by digest |

An event's **reach** is everything it refers to, directly or through others. All state is computed inside
some reach, so nothing depends on what had "already" happened. The exact bytes are in
[formats](formats.md).

An id is the hash of the bytes signed. **Unknown types are kept, ordered and ignored by the kernel.**
That is how anything is built on top: new event types, same chains, same proofs.

A chain has no gaps, and bytes that break that aren't an event. Two events under one grant at one `seq`
are equivocation. The pair proves it, and from there
that chain can only close things until the branch is settled.
Concurrent events fold to the same state in any order.

## 5. Versions and evidence

A version of a commons is a **manifest**: a map from names to content digests. The kernel doesn't
know what the names mean. A manifest may list files, functions, chapters or budget lines. How fine
it is, is up to the domain.

**Evidence** names an obligation, a result (`pass`, `fail` or `unable`), a `kind` the kernel treats as
opaque, the versions it was made `at`, and its **inputs**. Each input is a **slice**: which manifest
(the proposed version, or the current version of a named commons), a range of names in byte order, a
view (`full`, or `names` only), and the root of the manifest restricted to that range. An entry, an
absence, a listing and the whole manifest are all slices. Widening one is always sound.

> Evidence counts on the version it was made on. It **carries** to another only if every slice has the
> same root there, its key's grant allows narrowing for that kind, its slices cover the obligation's
> floor, and, for a pass, no fail contradicts it.

- Without a grant to narrow, or with no slices named, inputs are the whole proposed version and every
  commons the obligation names.
- Evidence marked `unpinned` read something no commons holds, and never carries.
- A pass and a fail that could count on one obligation **contradict** when either would carry to the
  version the other was made on. Then the pass carries nowhere. The fail still carries: no pass silences
  a fail ([judging](judging.md) §3).
- Evidence can be **set aside** by a ruling, under a grant for it, with a reason. It stays in the
  record and in proofs. Without this, one bad fail would stop its check from carrying until its slices
  change.

A manifest's root is a Patricia trie over its ordered names, so one path proves that a prefix is
unchanged or empty. A root whose manifest is missing fails closed. Every manifest the kernel judges is a
block's, or a base plus a proposal's change, so none is issued separately. Whether one is true of the world
is an obligation like any other. The reasons and measurements are in [evidence-inputs](evidence-inputs.md),
and the exact rules in [judging](judging.md).

**Obligations** come from the rules, from a proposal, or from any key granted the power to add them.
Each says what kinds of evidence count, under which grants, and how many independent seats. Nothing
removes one: an obligation on a proposal is any that applied from where it was made to where it is judged.
An obligation's id is the digest of its definition. It may set a floor on the slices evidence must cover. A
**standing** obligation binds every later proposal in its region until the charter lifts it.

| State | When |
| --- | --- |
| `unmet` | Not enough current evidence |
| `met` | Required evidence, current and unopposed |
| `refuted` | Current failing evidence |
| `disputed` | Passing and failing evidence that both count on this version |
| `waived` | By a full waiver for this proposal, and always marked |

**Marked states.** The kernel computes each obligation twice: with its waivers and set-asides, and without. When
they differ, the state is marked and shows both, as in `met (refuted before set-aside)`. The mark names
the ruling. It stays on every block and proof that relies on it, and on later versions for as long as
the set-aside makes the difference.

A ruling can waive an obligation, set evidence aside or settle a decision. It can't make an obligation
`met` without a mark. **Authority decides outcomes, never facts.** The kernel applies a ruling the same
way whether it is wise, foolish or cruel, and shows it the same way too.

## 6. Decisions and blocks

A decision rule combines obligation states and rulings: thresholds, fractions, vetoes, a single key's
word. Anything richer, such as ranked voting, is a tally that arrives as evidence. The rule language, and
who counts, are in [judging](judging.md). A veto counts only where the rule names it.

1. **Verdict.** A key runs the kernel and signs the proposal, decision, rules, kernel version, **cut**
   (the last event considered from each key) and result.
2. **Certificate.** Enough matching verdicts under the constitution. Unordered.
3. **Block.** Made when the commons moves. On the charter a block is an event, judged once, and two on
   one block are a fork. On other commons observers report blocks, and the charter pins them. The rules
   are in [blocks](blocks.md).

- **The cut rule.** A key that knows an event outside the cut that would change the result must not
  sign, and says which event.
- **The landing rule.** A block is matched when both hold:
  1. It makes exactly the proposal's change. Every name the proposal changes had, in the previous
     block, the digest the proposal started from, and now has the proposal's. Every other name is
     unchanged.
  2. The decision is still open for the landed version, re-evaluated over the cut, what earlier blocks
     relied on, and every standing obligation.

  Merging one entry is a new proposal, or needs evidence from a key granted to attest merges. A block
  names the head of every other commons its evidence read. Otherwise it is `unmatched` and the affected
  obligations reopen.
- **Orderer.** Whoever holds `order` on a commons reports its blocks. Order matters only within one commons.
- **Acts.** A certificate permits the act, and its block is the record that it happened.
- **No certificate.** A commons that moves without one gets a block marked `uncertified`.

[Verdicts](verdicts.md) makes these exact: a verdict's cut is its own reach, a certificate is computed from verdicts,
and a block whose report names a proposal it has no certificate for is `unmatched`; one that names none is `uncertified`.

A **proof** is the reach of an event, whole: the block, its certificate, the grants behind each signature and
every event the judgment relied on, each named by hash by another back to that event. Anyone holding the genesis hash
can check it without the ledger ([proofs](proofs.md)).

## 7. Transport

Append, read-since and, where possible, compare-and-swap. Git refs and a plain shared folder are built
together. Each machine keeps an index it can rebuild.
