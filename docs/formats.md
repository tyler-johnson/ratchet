# Formats

Status: draft 4. Proposed as normative. Everything here and in [blocks](blocks.md) is implemented in
`crates/kernel`, except retiring algorithms, wrapped signatures, forks of a ledger, and the rule language.
Section 10 says how it's checked.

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
5. Their reach holds one line of charter blocks ([blocks](blocks.md) §2), including the one that made
   their seat.
6. An `unshare` names, for each chain, an event on that chain.
7. A charter block is valid ([blocks](blocks.md) §3).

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

### Revocation

```
unshare = { 0: share-id, 1: honor: { * grant-id => event-id } }
ending  = [0, commons, height] / [1, max-events]
```

`honor` names the last event that still stands on each chain, for the share and anything under it. What an
event is worth after revocations, endings and equivocation is in [blocks](blocks.md) §4: **losing authority
takes away an event's power to open, never its power to close.** A share with a `max-events` ending may not
share further. Budgets in tokens or money are evidence, not endings.

## 5. Commons and manifests

**The charter is one commons,** called `charter`, holding the constitution, roster and policy under
different names: `seat/`, `commons/`, `rule/`, `ended/`, `sealed`, and whatever else a group writes down.
Things that must agree belong in one commons, and these must.

```
manifest = map of name => digest            (root: ordered Patricia trie)
change   = [+ [ name, from-digest / null, to-digest / null ]]     names rising, at most 1 KiB each
```

A change that sets a name to the digest it already had doesn't read. An entry's digest is
`H(PAE(entry-type, content))`.

| Entry | Content |
| --- | --- |
| `seat/<name>` | `{ 0: [alg, public], 1: [+ cap], 2: may-share }` |
| `commons/<name>` | `{}`. Any name but `charter` |
| `rule/<commons>` | A count, at least 1. For now, how many live seats must approve |
| `ended/<name>` | `{ 0: seat-id, 1: { * grant-id => event-id } }` |

**Trie.** A node is `H(PAE(trie-type, [prefix, value / null, [* [byte, child-digest]]]))`. Its prefix is the
longest one its names share, its value is the digest of the name equal to the prefix, and its children are
ordered by the byte after it. The empty manifest is the node with an empty prefix, null and no children. The
`names` view is the same with `true` for each value. The shape depends only on the contents, so a prefix's
root is a node of the tree.

## 6. Kinds the kernel knows

| Kind | Body | Needs, as action on names |
| --- | --- | --- |
| `proposal` | `{ 0: commons, 1: base-root, 2: change, ? 3: [+ content] }`. The charter's carry the content of each entry they set, in order, and no others do | `propose` on each changed name |
| `ruling` | `{ 0: action, 1: target, 2: reason-digest }`. A target is `[0, proposal-id]` or `[1, commons, name-from, name-to / null]` | `rule/<action>` on the target's names |
| `charter` | `{ 0: prev, 1: change, 2: root, 3: proposal-id / null, 4: { * commons => block-id } }`. `prev` is the charter block before, or the ledger id | `order` on every name of the charter |
| `block` | `{ 0: commons, 1: height, 2: prev-block-id, 3: change, 4: root, 5: outside-id / null, 6: proposal-id / null }` | `order` on every name of that commons |
| `share`, `unshare` | Section 4 | Section 4 |
| `manifest`, `obligation`, `evidence`, `verdict`, `certificate`, `vouch`, `attest` | Not built yet | |

A **region** is a commons and a range of its names. A charter block's id is its event's id. Any other block's
id is `H(PAE(block-type, [commons, height, prev-block-id, root, outside-id / null]))`. Genesis is block 0 of
every commons, and its id is the ledger id.

## 7. Blocks

In [blocks](blocks.md). Approving is a ruling with action `approve` on a proposal, and vetoing one with
`veto`.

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
genesis = { 0: protocol, 1: hash, 2: [+ kernel-version], 3: { * name => content }, ? 4: parent,
            ? 5: purpose-digest, 6: nonce }
```

- **The ledger id is genesis's digest,** and it appears in every event.
- Its entries are the first charter's. Those the kernel reads must read, and none may be `ended/`.
- A seat's id is `H(PAE(seat-type, [block-id, name]))`. For genesis's seats, the block id is the ledger id.
- The protocol is 1, and the nonce is at least 16 bytes.
- **Genesis is unsigned.** A founder agrees by signing a first event. Founders who never do don't count
  in any total, and the strength report names them.
- **A fork's `parent`** is the old ledger id, a cut of it, and one block per commons. Old events are
  history. Evidence from them counts only as the new charter says. Equivocation is judged per ledger.
  Not built yet: a genesis with a parent is refused.

## 10. Checked, and not

| | Checks |
| --- | --- |
| `research/blocks/model.py` | The rules of [blocks](blocks.md) and sections 3 and 4, small enough to read. `sim.py` grows worlds and attacks them; `mutants.py` breaks it rule by rule |
| A second model | Written from the text alone by someone who never saw the first, four times over as the text changed |
| `crates/kernel` | Must give the model's answers on its worlds, with real keys, encodings and signatures |
| `vectors/check.py` | Reads what the Rust writes with its own CBOR, hashing and curve arithmetic |

| Test | Result |
| --- | --- |
| Kernel against model: 3,000 worlds, 174,365 events, every refusal, line, chain, halt, status and open decision | 0 differences, in 632,618 levels |
| Second model against model, draft 4 text: 2,000 worlds, 14,390 queries | Differences only where the text was unclear, and fixed |
| Model's promises under attack by every ended and revoked key on a line, colluding, on any line | 0 failures in 15,000 worlds |
| Deliberately broken models caught | 85 of 86. The other changed nothing, so its rule was removed |
| Values damaged at random, 160,000 | Nothing accepted had a second encoding |
| Ed25519 with every torsion component on key and `R`, 64 pairs | All accepted, as ZIP-215 says |
| Manifest roots against their definition, built in any order | Equal |

The first round of this, on draft 3 of this document, found that a gap in a chain hid a second branch, that
counting `seq` backwards escaped a cap, and that a P-256 key was accepted in two encodings. The rounds on
[blocks](blocks.md) are listed there.

**Not tested:** cost at size beyond the first measurement, wrapped signatures, forks of a ledger.

**Measured** on sections 1 to 4 before blocks, for 112,112 events on one laptop core: 28 MB, 2.9 seconds to
admit them all with Ed25519 or 18.8 with P-256, then under half a second to judge every one.

**Costs, estimated** for 16 weeks of a busy repository (1,165 landings, 10 checks a version, 100 sessions
a day): about 123,000 events, 60 MB plus up to 540 MB of slices before deduplication. Contradiction is the
expensive part: passes times fails, per obligation. It needs an index before it needs an optimization.
