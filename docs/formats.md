# Formats

Status: draft 3. Proposed as normative. Sections 1 to 4 are implemented in `crates/kernel`, along with as
much of 6 and 9 as they need. Section 10 says what was found on the way and what is still untested.

Notation is CDDL-like. `x` is a placeholder for the project's name, which **must be settled before any
real ledger exists**, because it is inside every signature.

## 1. Bytes

**Encoding: deterministic CBOR, strictly read.** Kernels must agree on what bytes mean, not only on
whether they were signed. A decoder rejects anything that isn't the one valid encoding of its value:
unsorted or repeated map keys, long integers, indefinite lengths, trailing bytes. Also rejected:
floating point, tags, simple values other than true, false and null, integers outside signed 64 bits,
nesting past 32, and unknown keys in a kind the kernel knows. Maps use small integer keys,
except where they map digests or names. A key is an integer, a byte string or text, and nothing else.
Text is UTF-8 and compared as bytes, never normalized. Names and actions are byte strings.

JSON was rejected for this. Parsers differ on repeated keys, large numbers and escapes, and JSON can't
carry names that aren't text. Tools print events as JSON. That form is never signed or hashed.

**Signing: DSSE's pre-authentication encoding.**

```
PAE(type, body) = "DSSEv1" SP len(type) SP type SP len(body) SP body
event type      = "application/vnd.x.event.v1+cbor"
signature       = Sign(key, PAE(type, body))
```

On the wire an event is `[type-number, body, signature]`, with the body exactly as signed. A reader
verifies, then decodes **those same bytes**. DSSE allows encodings other than its JSON envelope.

**Ids:** `id = H(PAE(type, body))`. The signature is left out, since some schemes allow two valid
signatures on one message. A **digest** is a byte string: the algorithm's number, then the hash. SHA-256
is 1.

**One signer per event.** Thresholds are rules over several events. An exported proof may use DSSE's
multiple signatures.

## 2. Algorithms

| Use | First set | Notes |
| --- | --- | --- |
| Hash | SHA-256 | Every digest carries its algorithm number |
| Signature | Ed25519, ECDSA P-256 | P-256 for phones and security keys |
| Wrapped signatures | OpenSSH security key; WebAuthn | The device signs its own bytes, which contain our digest |
| Reserved | ML-DSA | Post-quantum |

- **The algorithm belongs to the key,** never to the signature. A grant carries `[alg, public]`, in one
  fixed encoding: Ed25519 is 1, canonical and not of small order; P-256 is 2, compressed, and must encode
  back to the same bytes. SEC1 has a second 33-byte form, and libraries read it. A security key's record
  includes its application, and a WebAuthn key's its site and origin. Otherwise one key could pass as
  several.
- **Verification is specified to the edge cases.** Ed25519 libraries disagree on some signatures, and a
  signature that one kernel accepts and another rejects splits the group. The rule is
  [ZIP-215](https://zips.z.cash/zip-0215)'s cofactored equation. ECDSA accepts both forms of `s`.
- **Nothing outside the signed bytes matters to the kernel:** not flags, counters or a WebAuthn wrapper's
  JSON. Presence is an attribute that someone attests. A bad signature seen for an id never blocks a
  good one.
- **Every hash and signature has a purpose tag** through PAE, so bytes from one use mean nothing in
  another.

**Retiring an algorithm.** The charter lists those in force. To retire a hash, a block commits to a
root over every event in its reach under the new one. Events it hadn't reached don't survive. Later proofs go through that block. A signature
algorithm is retired the same way: events before the block stand because the block vouches for them.

## 3. Events

```
event = { 0: ledger-id, 1: kind, 2: under, 3: seq, 4: prev / null,
          5: [* seen-id], 6: [0, inline] / [1, digest], ? 7: claimed-time }
```

| Field | Rule |
| --- | --- |
| `under` | The grant this acts under: a seat or a share. **The grant names the key,** so the event doesn't |
| `seq`, `prev` | One chain **per grant**, from 0, with no gaps |
| `seen` | Latest events known from others. At most 64, in rising order, none twice. Leaving out what is implied is advice |
| body | Kinds the kernel knows are inline, at most 64 KiB. Only reasons, slices, manifest entries and unknown kinds may be digests |
| `claimed-time` | Never read by the kernel |

A key with two grants has two chains, and revoking one leaves the other. Kinds are text. Unknown ones are
kept and have no effect.

**What is an event.** Bytes are an event only if all of these hold:

1. They are the one encoding of one, in this ledger, and a known kind's body reads exactly.
2. Everything they refer to is an event. A seat may be named too, and adds nothing.
3. `under` is a seat or a share, and its key signed them.
4. `prev` is null and `seq` is 0, or `prev` is the event at `seq - 1` **of the same grant**.

Anything else isn't an event, and **neither is whatever cites it.** A kernel holds bytes with a missing
reference until it arrives. The other failures are final. None of this depends on what else is held, so
kernels can't disagree about it.

Rule 4 is what makes equivocation visible. With gaps allowed, one chain could have two branches and no two
events at one `seq`, and a share with a `max-events` ending could count backwards forever.

**Reach.** An event reaches itself, its `prev`, its `seen`, its grant, and every event its body names.
Reach is fixed forever, because ids are hashes. **Everything below is computed inside some event's
reach,** so there is never a question of what had happened "already".

## 4. Authority

| | Seat | Share |
| --- | --- | --- |
| Is | A voice | A grant under a seat |
| Made by | A decision on the charter | Any grant above it, from what it holds |
| Ordered | Yes, by the charter's orderer | No. Works offline |
| Ended by | A decision on the charter | Any grant **above** it, on its own path to the seat |

Sessions, phones and laptops are shares, so starting an agent never waits for anyone. A seat's own key
can stay offline.

**A seat's id** is the charter block that set its entry, plus its name. Changing the key is a new entry
and a new id, so nothing is inherited by accident. Rotation and recovery are charter changes like any
other. The ended id stays as a tombstone.

**A committee** is a rule over several seats, not a grant.

### Capabilities

```
cap   = [ action-from, action-to / null, commons / null, name-from, name-to / null ]
share = { 0: [alg, public], 1: [+ cap], 2: may-share, ? 3: [+ ending] }
ending = [0, commons, height] / [1, time] / [2, max-events]
```

Actions are names too, such as `evidence/test` or `rule/waive`. A capability is a rectangle: a range of
actions over a range of names. A null end is open, and an empty range is
malformed. A null commons means every one, later ones included.

> A share is valid only if each of its capabilities lies inside a **single** capability of its parent,
> and its parent may share.

Two adjacent capabilities don't combine. One act whose scope spans both needs a grant that does. An act's
action and each of its regions must likewise lie inside a single capability.
Paths are at most 16 shares deep.

### What an event is worth

> **Losing authority takes away an event's power to open, never its power to close.**

| Level | Can | Examples |
| --- | --- | --- |
| Full | Open and close | |
| Closing | Close only | Its fails, vetoes, obligations and halts stand. Its passes, approvals, shares and verdicts don't |
| None | Nothing | |

Only a set-aside ruling removes what a closing event closed, and that leaves a mark. So no one erases a
fail by revoking the session that recorded it.

### Revocation

```
unshare = { 0: share-id, 1: honor: { * grant-id => event-id } }
```

`honor` names the last event that still stands on each chain, for the share and anything under it.

| Event on the share's path or below | Level |
| --- | --- |
| Up to the honored event on its chain | Full |
| Otherwise, in the revocation's reach | Closing |
| Otherwise | None |

- **A revocation always stands,** even if its author is later revoked or equivocates. It is judged on the
  grant tree with revocations ignored. So nothing un-revokes, and there are no loops.
- **Nothing else under that share counts, whatever it claims to have seen.** The obvious rule, "revoked
  unless it hadn't seen the revocation", lets a key backdate forever.
- **Several revocations:** the lowest level wins. A revocation can't be softened. Grant again instead.
- Late honest work looks exactly like backdated work, and is lost unless redone.
- A stolen key can still revoke what was granted under it, and so deny that work. It can open nothing.

### Equivocation

Two events at one `seq` of one chain. From there on, that chain's events are **closing** in any reach
holding both. Revocations in it stand. A revocation that honors one branch settles it.

So a thief can neither erase a victim's fails nor bring back a revoked key. A restored backup does cost a
key its opening power until something above it settles the branch. A seat's own chain is settled by a
charter change.

### Endings

An ending acts as a revocation that honors everything in the ending's reach.

| Ending | Reach |
| --- | --- |
| `at-block` | The block that reaches a height on a named commons |
| `at-time` | The attestations that meet the charter's rule for time |
| `max-events` | The chain's length. Such a share may not share further |

A kernel that can't judge an ending treats the share as worth nothing. Endings bind everything below. Budgets in tokens or money are evidence, not endings.

## 5. Commons and manifests

**The charter is one commons,** holding the constitution, roster and policy under different names:
`rule/`, `seat/`, `policy/`, `commons/`, `kernel`. Things that must agree belong in one commons, and
these must. Genesis is every commons' block 0.

```
manifest = map of name => digest            (root: ordered Patricia trie)
change   = [* [ name, from-digest / null, to-digest / null ]]
```

Trie leaves, trie nodes and event roots each have their own purpose tag.

**The charter in force** in a reach is the highest charter block in it. It isn't a field that someone
fills in, so an old one can't be cited.

## 6. Kinds the kernel knows

| Kind | Body | Needs, as action on name |
| --- | --- | --- |
| `proposal` | Commons, base root, change, or an act's digest | `propose` on each changed name |
| `manifest` | A root and where its entries are | `manifest` on the commons |
| `obligation` | Subject, evidence kinds, capabilities, count, floor, standing or not | `obligate` on the subject |
| `evidence` | Obligation, result, kind, `at`, slices, `unpinned` | `evidence/<kind>` on the subject, and `narrow/<kind>` to narrow |
| `ruling` | Action, target, reason digest | `rule/<action>` on the target |
| `verdict` | Proposal, kernel version, cut, result, state root | `verdict` on the commons |
| `certificate` | Verdicts | None. It only gathers |
| `block` | Commons, height, previous block events, new root, outside id, certificate or none | `order` on the commons |
| `share`, `unshare` | Section 4 | Section 4 |
| `vouch` | A seat, for [counting](counting.md) | `vouch` |
| `attest` | A grant or seat, an attribute, a value digest | `attest/<attribute>` |

A **region** is a commons and a range of its names. A ruling's target is a region, or a proposal, whose
regions are the names it changes.

```
proposal = { 0: commons, 1: base-root, 2: [+ [name, from-digest / null, to-digest / null]] }  names rising
ruling   = { 0: action, 1: [0, proposal-id] / [1, commons, name-from, name-to / null], 2: reason-digest }
```

A **cut** is a list of event ids standing for their reach. A cut usually names one recent block and a few
heads.

## 7. Blocks

**Publishing a block is the power to order,** and the charter says who holds it.

| Orderer | Who publishes |
| --- | --- |
| Outside system, such as git's main | Observers of it, as many as must agree |
| The transport's compare-and-swap | Whoever won, confirmed by observers |
| A key, or several | Those keys |

- **Block id** = digest of commons, height, previous id, new root and outside id. Observers who cite
  different certificates agree on the block.
- **Status is computed, never stated.** A block event is judged in its own reach, once, and never again.
  A block is `matched` if any of its events is. Later revocations change later decisions and no earlier
  status.
- **Reach never shrinks along a commons.** A block event names the previous block's events, so what was
  revoked before one block is revoked for the next.
- **A decision takes effect after its block.** A seat can vote on its own ending.
- **Two blocks at one height** halt that commons until a charter decision picks one.

The landing rule and cut rule are in [foundations](foundations.md).

**A charter change and a landing at the same moment** have no common order. Charter blocks list the other
commons' heads, which bounds the gap and makes it visible. It isn't prevented.

**State root.** A verdict commits to live grants, obligation states with their marks, and set-asides. A
proof shows the state **as its validators saw it at their cut.** It can't show that nothing was withheld
from them, and checking one from genesis costs a certificate per charter block.

## 8. Rules

A rule is data, read by the kernel, with no scripting:

```
rule = all[rules] / any[rules]
     / met(selector) / count(action, scope, at-least, ? apart) / share-of(action, scope, fraction)
     / by(seat, action) / none(action)
```

`apart` names the author, and optionally the author's sponsors. Many things can close what was open: a
fail, a veto, a new obligation, a revocation. So a verdict depends on its cut, and the cut rule matters
everywhere.

## 9. Genesis

```
genesis = { 0: protocol, 1: hash, 2: [+ kernel-version], 3: charter entries, 4: [+ commons],
            ? 5: parent, ? 6: purpose-digest, 7: nonce }
```

- **The ledger id is genesis's digest,** and it appears in every event.
- **Charter entries** map a name to its content, as bytes. A seat's content is a share's without endings.
  A seat's id is `H(PAE(seat-type, [block-id, name]))`, and genesis's block id is the ledger id.
- The protocol is 1, commons are in rising order, and the nonce is at least 16 bytes.
- **Genesis is unsigned.** A founder agrees by signing a first event. Founders who never do don't count
  in any total, and the strength report names them.
- **A fork's `parent`** is the old ledger id, a cut of it, and one block per commons. Old events are
  history. Evidence from them counts only as the new charter says. Equivocation is judged per ledger.

## 10. Checked, and not

Three things check sections 1 to 4, and none shares code with another:

| | |
| --- | --- |
| `research/authority/authority2.py` | A model of the rules and an oracle written from the prose. They must agree, withstand attack, and catch every deliberately broken version |
| `crates/kernel` | Must give every event in the model's worlds the level the model gives it, with real keys, encodings and signatures, in any arrival order and inside smaller reaches |
| `vectors/check.py` | Reads what the Rust wrote with its own CBOR, hashing and curve arithmetic |

| Test | Result |
| --- | --- |
| Model against oracle, 3,000 worlds, 44,423 events | 0 differences |
| Model: raising a level by adding events, acting after revocation, erasing what closed, two full branches on one chain, escaping a cap | 0 |
| Directed cases | 13 of 13 |
| Deliberately broken models caught | 29 of 29 |
| Kernel against model, 5,000 worlds, 113,411 levels | 0 differences |
| Deliberately broken kernels caught | 51 of 51 rules, and 283 of 289 operators and bodies. The other 6 are `|` against `^` on bits that can't overlap |
| Values damaged at random, 160,000 | Nothing accepted had a second encoding |
| Ed25519 with every torsion component on key and `R`, 64 pairs | All accepted, as ZIP-215 says |

The model and its oracle have one author. **A mistake in both is what the port found:** each of these
passed the model, the oracle and every mutant before it.

| Found by writing the code | Now |
| --- | --- |
| A gap in a chain hid a second branch, at full power | Broken links aren't events |
| Counting `seq` backwards escaped `max-events` | Same |
| The document's reach includes what bodies name, and the model's didn't | The model follows the document |
| A P-256 key was accepted in two encodings | It must encode back to the same bytes |
| Digests, seat ids, targets, endings and genesis content had no bytes | Specified |

| Found in draft 1, by review | Now |
| --- | --- |
| Revoking your own session erased its fails and vetoes, unmarked | Levels: closing survives |
| "Already landed" had no meaning; some texts had two answers or none | Reach, judged once |
| Honest observers made different block ids | The id covers only what was ordered |
| Cuts could go backwards, and old charters be cited | Reach grows; the charter in force is computed |
| A capped share escaped by sub-sharing | Such shares can't share |
| Equivocating, or retiring a revoker, brought back a revoked key | Revocations always stand |
| A key's other grants weren't considered | One chain per grant |

**Not tested:** blocks and status, endings by block and time, seats and rotation, the charter in force,
state roots and wrapped signatures.

**Costs, estimated by the reviewer** for 16 weeks of a busy repository (1,165 landings, 10 checks a
version, 100 sessions a day): about 123,000 events, 60 MB plus up to 540 MB of slices before
deduplication. **Measured** on sections 1 to 4, for 112,112 events on one laptop core: 28 MB, 2.9 seconds
to admit all of them with Ed25519 or 18.8 with P-256, then under half a second to judge every one. That
ledger had 112 revocations, and cost grows with them. Contradiction is the expensive part: passes times
fails, per obligation. It needs an index before it needs an optimization.

**What still worries its author:** the charter race; late honest work being lost; wrapped signatures; and
how much a flaky check costs in contradictions.
