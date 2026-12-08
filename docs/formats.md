# Formats

Status: draft 23. Proposed as normative. Everything here, in [blocks](blocks.md), in [judging](judging.md), in
[verdicts](verdicts.md) and in [proofs](proofs.md) is implemented in `crates/kernel`, except retiring algorithms, wrapped
signatures, forks of a ledger and attestations. There is no certificate kind. Section 10 says how it's checked.
Draft 11 makes the edits [proofs](proofs.md) §13 asked for: a proof's type and the event's type number, 1 (section 1);
slices always inline, and which events a body names (section 3); and a charter verdict's `at` that is the ledger id,
which is no reference (section 6). Draft 12 changes no bytes and nothing about what is an event: it fixes the order
in which a kernel finds that bytes aren't one, and the reason it gives (section 3, Trying bytes); what a kernel keeps
while bytes wait for what they refer to, and its bounds (section 3, Waiting); and why a genesis isn't one (section 9).
Draft 13 is draft 12 after two rounds of attack, still with no change to what is an event: a drain tries only a copy
whose answer may have changed, at most four times while it waits; an account's bound is a share of the totals, and
an account is a member, not a key; a copy is charged for the kernel's memory of it; what waits moves to a rebuilt
ledger that holds what the old one did; a copy whose grant isn't held is not signed; and a batch is offered each
after what it names. Draft 14, after a third round, counts a seat a charter block in a batch makes as that block,
waits on each id of a batch once, so arranging costs about the batch, and drains after an offer that admits what a
copy waits for. It also says when a drain is due, and leaves how the daemon batches what peers send to its own
README (`crates/cli/README.md`, Daemon sync). Draft 15 changes no bytes and nothing about what is an event: a kernel
takes a check of a signature made apart from trying, or a keyed record of one kept from an earlier run, in place of
checking it (section 3, Kept checks). Draft 16, after a first round on kept checks, says what a check and a record
vouch for, and that a ledger gives no check of an event a record admitted; names what whoever writes or reads the
records can cost a caller beyond time, a stall and memory, and bounds both; and makes check 8 read a charter block's
own place, since an event reaches itself (decisions P325 to P330). Draft 17, after a second round on kept checks,
changes no bytes and nothing about what is an event. It says that a record the secret's holder made of a bad
signature is the one thing given that can change an answer, where it promised that nothing given could; what a
copy that waits holds of a check, lists and gives back; that an `unshare`'s `honor` keys are references and a
charter block's pins aren't; and that a record holds its secret's 32 bytes alone (decisions P340 to P347). Draft 18,
after a third round, changes no bytes and nothing about what is an event. It spells the purpose tag of every hash
(section 1), which no draft had; says in Kept checks' lead, as it said below it, that the holder's record of a bad
signature changes an answer; and says that check 4 refuses bytes under a grant that isn't held, that an offer of
bytes that wait updates `signed` and checks their signature again, and that `arrange` doesn't group the copies of
one id (decisions P384 to P386; P380 to P383 are the client's). Draft 19, after a fourth round, changes no bytes and
nothing about what is an event, and says what the kernel and the model did and the text left unsaid: map keys go in
the bytewise order of their encodings (section 1); a P-256 signature is `r` then `s` (section 2); a signature is 64
bytes, checked at check 1, `claimed-time` is any integer, every inline body is at most 64 KiB encoded, and a precheck
takes no check (section 3); and an `unshare` of what isn't a share is admitted and ends nothing (section 4)
(decisions P387 to P394; P397 and P398 are the client's).
Draft 20 is kernel version 3: a share may list obligations (section 4), read only on a ledger whose genesis lists
version 3 or more, and a kernel reads them for any grant it holds (section 9).
Draft 21 changes no bytes: it restates why a 4 reads where genesis lists any version of 3 or more, 3 itself or not,
since the rationale draft 20 gave, agreement on every ledger that can't name 3, is false for a list such as
`[1, 2, 4]` (section 4, P354).
Draft 22 changes no bytes. It says what section 1 already implied: true and false are simple values, never integers, so
a field this document calls an integer or a uint, as `apart` or a floor's view, doesn't read where they stand. The
Python checker read them as 1 and 0, as Python's booleans are; it now refuses them where the kernel does, and
`vectors/v3/events.json` holds two share bodies that write one, which aren't events (section 10).
Draft 23 changes no bytes and no answer: it says that check 1 reads a share's 4 against this ledger's genesis, before
check 2 reads its `ledger`, as the kernel did (section 4, P403).

Notation is CDDL-like. `ratchet` in each media type is the project's name, Ratchet, settled ([decisions](decisions.md)
O2). It is inside every signature, so changing it would be a new format.

## 1. Bytes

**Encoding: deterministic CBOR, strictly read.** Kernels must agree on what bytes mean, not only on
whether they were signed. A decoder rejects anything that isn't the one valid encoding of its value:
unsorted or repeated map keys, long integers, indefinite lengths, trailing bytes. A map's keys are sorted by
the bytewise order of their encodings, RFC 8949's core deterministic order, whatever their types (P391). Also rejected:
floating point, tags, simple values other than true, false and null, integers outside signed 64 bits,
nesting past 32, and unknown keys in a kind the kernel knows. True and false are never integers: where an integer or a
uint is read, either one doesn't read. Maps use small integer keys,
except where they map digests or names. A key is an integer, a byte string or text, and nothing else.
Text is UTF-8 and compared as bytes, never normalized. Names and actions are byte strings.

JSON was rejected for this. Parsers differ on repeated keys, large numbers and escapes, and JSON can't
carry names that aren't text. Tools print events as JSON. That form is never signed or hashed.

**Signing: DSSE's pre-authentication encoding.**

```
PAE(type, body) = "DSSEv1" SP len(type) SP type SP len(body) SP body
event type      = "application/vnd.ratchet.event.v1+cbor"
signature       = Sign(key, PAE(type, body))
```

On the wire an event is `[1, body, signature]`, 1 being the event's type number, with the body exactly as
signed. A reader verifies, then decodes **those same bytes**. DSSE allows encodings other than its JSON envelope.

**A proof** ([proofs](proofs.md) §7) travels as `application/vnd.ratchet.proof.v1+cbor`. It isn't signed: its
events are, each as on the wire, and its answer is computed.

**Ids:** `id = H(PAE(type, body))`. The signature is left out, since some schemes allow two valid
signatures on one message. A **digest** is a byte string: the algorithm's number, then the hash. SHA-256
is 1.

**Purpose tags.** Each id and digest that two kernels must compute alike is `H(PAE(type, bytes))`, with one of these
types, spelled exactly so (P385):

```
event type      = "application/vnd.ratchet.event.v1+cbor"        an event's id, its body hashed
genesis-type    = "application/vnd.ratchet.genesis.v1+cbor"      the ledger id, genesis's bytes hashed (section 9)
seat-type       = "application/vnd.ratchet.seat.v1+cbor"         a seat's id (section 9)
entry-type      = "application/vnd.ratchet.entry.v1+cbor"        a manifest entry's digest, of its content (section 5)
trie-type       = "application/vnd.ratchet.trie.v1+cbor"         a manifest trie node (section 5)
block-type      = "application/vnd.ratchet.block.v1+cbor"        a block's id, but a charter block's (section 6)
obligation-type = "application/vnd.ratchet.obligation.v1+cbor"   an obligation's id (section 8)
```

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
- **Every signature in force is 64 bytes.** Ed25519's is `R` then `S`, over the PAE bytes themselves. P-256's is `r`
  then `s`, each 32 bytes big-endian, over SHA-256 of the PAE bytes: never DER, which has more than one length and
  more than one encoding of a value (P392). A wrapped signature carries its device's form inside the wrapper.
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
| body | Kinds the kernel knows are inline. Every inline body, of any kind, known or not, is at most 64 KiB, measured as the inline value's encoding (P389). Only reasons, manifest entries and unknown kinds may be digests. Slices are inline: judging reads their roots |
| `claimed-time` | Never read by the kernel. Where present it is an integer, any in signed 64 bits, negative included, and nothing else (P388) |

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

Anything else isn't an event, and **neither is whatever cites it.** A kernel keeps bytes with a missing
reference until it arrives (Waiting, below), and answers held for a version for a charter block that fails only for want of a
judgment under a kernel version it doesn't implement ([verdicts](verdicts.md) §2), whose bytes the caller keeps. The other
failures are final. None of this depends on what else is held, so
kernels can't disagree about it.

**Trying bytes.** A kernel tries bytes against what it holds: the events it has admitted, and the seats of genesis and
of the charter blocks among them. A reference is **held** if it is one of those. The references are those of
[proofs](proofs.md) §8 step 6, except that here `under` is always one, seat or share: a kernel can't tell a seat a
charter block it lacks would make from anything else it lacks, so a seat is held once genesis or that block is. They are
`under`, `prev`, `seen`, every event the body names, and a charter verdict's `at`, which is one only once its proposal
is held and is a charter proposal, and never when it is the ledger id; and the ledger id where an evidence `at`'s
proposal names it is one, never held, since genesis is no proposal; the ledger id is none where an `at`, a base or a
charter block's `prev` names it, and anywhere else it is one that is never held. A map of grants to events, an
`unshare`'s `honor` and a charter proposal's `ended/` content, names both: each key, a grant, is a reference as
each value is. A charter block's pins (key 4) name blocks of other commons, not events, and are none: [blocks](blocks.md)
§5 pins a new commons at genesis, the ledger id, and a pin of a block no event is would otherwise never be held
(P346). Trying gives one of four answers:
**admitted**, **missing** with a list, **not an event** with one reason, or **held for a version** with the version.
The checks run in this order, and the first that fails gives the answer:

| # | Check | Needs held | Fails as |
| --- | --- | --- | --- |
| 1 | The bytes are `[1, body, signature]`, the signature 64 bytes (P387), and the body is the one encoding of an event: rule 1 but the ledger. A share's 4 reads only where genesis lists a version of 3 or more (section 4) | Nothing | `bytes` |
| 2 | Its `ledger` is this ledger's id | Nothing | `ledger` |
| 3 | `under` is a grant (rule 3). Checked only if `under` is held; a held id that is an event but not a share is no grant | `under` | `grant` |
| 4 | `prev` is null and `seq` is 0, or `prev` isn't null and `seq` isn't 0. If `prev` is held, it is an event under the same grant at `seq - 1` (rule 4); a held `prev` that is a seat fails | `prev`, for its second half | `chain` |
| 5 | The grant's key signed the bytes (rule 3). Checked only if `under` is held, and is a grant by 3 | `under` | `signature` |
| 6 | Every reference is held (rule 2) | | **missing**, listing every reference not held, rising, as byte strings, none twice |
| 7 | An event already held, the same id, is **admitted** again and nothing changes | All | |
| 8 | Its reach holds one line of charter blocks (rule 5) | All | `lines` |
| 9 | If it is under a seat a charter block made, that block is in its reach (rule 5) | All | `seat` |
| 10 | An `unshare` names, for each chain, an event on that chain (rule 6) | All | `honor` |
| 11 | What a ruling, obligation, vouch or verdict names is the kind section 6 says | All | `target` |
| 12 | Evidence's version can be made, and each slice's root is that version's (section 8) | All | `version` |
| 13 | A charter block is valid (rule 7, [blocks](blocks.md) §3): otherwise `charter`, or **held for a version** where it fails only for want of a judgment under a version the kernel doesn't implement | All | `charter` |

An event reaches itself, so check 8 reads a charter block's own place. Where the rest of its reach holds a charter
block, a block whose `prev` isn't the last block of that line is on two lines with it, `lines`. Where the rest holds
none, the line is genesis alone, and a `prev` that is neither genesis nor a charter block fails check 13's place
([blocks](blocks.md) §3, Place), `charter`: the only place check 13 fails a block's place (P325).

Then it is **admitted**. So:

- **The answer depends only on the bytes and on which of their references are held**, and what those are: never on the
  order anything came, or on anything else held, or on a check or record given, but a record the secret's holder
  made of a bad signature (Kept checks). Two kernels holding the same references give the same answer, the
  same reason or the same list.
- **Not an event is final.** Checks 1 to 5 read only the bytes and what can't change once held: a grant's key, an
  event's grant and place. Checks 8 to 13 run only once every reference is held. The reason can differ with what is
  held: bytes with a bad signature and a `prev` on another chain are `signature` to a kernel that holds their grant but
  not their `prev`, and `chain` to one that holds both. Never between not an event and another answer.
- **Missing only where nothing held already refuses them.** So bytes under a held grant whose key didn't sign them are
  `signature`, whatever they name: anyone can make bytes that name what nobody holds, and only a grant's key can make
  them wait. Bytes under a grant that isn't held can't be checked at 3 or 5, and wait, unless check 4 refuses them:
  `chain` where `prev` is null and `seq` isn't 0, or the reverse, or where a held `prev` is a seat, or an event under
  another grant or not at `seq - 1`, whether or not the grant is held.
- **With every reference held, the reason is draft 11's kernel's.** Draft 11 ran checks 1 and 2, then 6, then 3 to 5
  and 7 to 13: with nothing missing, that is this order. Only bytes with a missing reference may now be refused before
  they are missing.

**Waiting.** A kernel keeps bytes that are missing something, with bounds the caller sets, so a caller never retries
admission itself. What waits is a **copy**: exact bytes, since two copies of one id can differ in their signature. A
copy waits with its id; its **account**, bytes the caller names it by, as the member that sent it, which the kernel
only compares; its **stamp**, a number the caller gives, which the kernel never reads, for the caller's own expiry; its
**arrival**, a number the kernel gives each copy it keeps, 0 for the first a ledger keeps and then one more each time
(an answer that keeps nothing uses none), unique among the copies that wait; its **list**, what it waits for; its **triggers**, its `under`, its `prev`
if any and, for a verdict, its proposal: what can change its answer before its list is all held; whether it is
**signed**: its grant was held when it was last tried, so check 5 passed, by its signature or by a check or record
given for it, which a record the secret's holder made of a bad signature passes too (Kept checks); a grant held since
says so only after the next drain; and its **charge**, its length as offered, the account's length, 1,280 for the copy and 160 for each
reference in the list it was kept with, fixed while it waits. What waits changes no answer of trying,
and nothing about what is an event.

- **Offer** (bytes, account, stamp) tries the bytes. Admitted, not an event and held for a version are answered as
  trying answers them, and nothing waits: the same bytes, if they waited, are taken out, and a charter block held for a
  version is the caller's to keep, since nothing this kernel admits can change it. Missing is answered **waiting**,
  with the list, and the copy waits, unless:
  - the same bytes wait already: they keep waiting with the new list and with `signed` as this offer's try found
    it, and their account, stamp, arrival and charge stay; their check is the first given (Kept checks). Bytes are
    one copy whoever offers them: offered again by another account, they stay charged to the first, and a release
    by account releases them only with the first account's;
  - the list holds the ledger id, which no event is: **not kept**, `ledger`, with the list;
  - keeping it would pass a bound: **not kept**, with the list, naming the first of `copies`, `account`, `events`,
    `bytes` it would pass. A bound is passed when the total with the copy would be over it.

  Nothing that waits is put out to make room for it: the oldest are kept. Offering doesn't drain.
- **Drain** admits what can be, and refuses what now can be. First, each reference held since a list named it leaves
  every list. A copy whose list is now empty, or which lost a trigger from it, is **ready**: only those can answer
  otherwise, since checks 3 to 5 read only the triggers and, between tries, a list only shrinks. Then, again and again, it takes the
  ready copy of lowest arrival out and tries it. Admitted: its id joins the ids admitted, in order, unless the event was
  held already, when the copy is dropped. Missing: it waits again with its new list, keeping its account, stamp,
  arrival and charge, and no bound is checked (a list can grow: a charter verdict's `at` becomes a reference once its
  proposal is held and is a charter proposal). Not an event, or held for a version: it joins the copies refused, with
  its answer. Whatever an admission makes held leaves every list the same way, and may make more copies ready. Drain
  ends when none is ready, and answers with the ids admitted and the copies refused. After it, each copy that waits
  would be found missing exactly its list. A drain is **due** when some waiting copy's list names a reference that has
  been held since it named it; when none is, a drain does nothing, and a kernel says so (`drain_due`).
- **What a drain costs.** A copy is tried by a drain only when it is ready: once for each trigger that leaves its
  list, three at most, and once when its list empties without a trigger leaving it. A list gains a reference only when
  a verdict's proposal leaves it, a trigger, and then gains its `at`; so it empties for the last time after the last
  trigger has left. Each copy is tried at most four times while it waits, and each reference leaves each list once. A drain costs about
  the sum, over the copies it tries, of their bytes, and over the events it admits, of the lists that name them; never
  the number of copies times the number of events admitted.
- **Release** (a test) takes out every copy that waits for which the caller's test is false, and gives them back, by
  arrival, each as Waiting lists it: a check it held isn't given back, so offered again it is tried with what that
  offer gives (P347). How long a copy may wait is the caller's: a kernel has no clock.
- **Move** (another ledger of the same genesis; one of another genesis is refused, and nothing moves) takes every
  copy that waits there, in its arrival order, with its
  account, stamp, charge, list, triggers, whether it is signed, and its check if it holds one (Kept checks), and keeps it here without checking a bound, and the
  other ledger keeps none: for a caller that rebuilt its
  ledger. This ledger must hold every event the other holds, as one rebuilt from a store that holds them does;
  otherwise the move is refused and nothing moves, since a list would lack what is held there and missing here. A copy
  whose bytes wait here already isn't moved: the one here keeps waiting. Where nothing waits here, each keeps its
  arrival, and the next arrival is the larger of the two ledgers' next; otherwise they are numbered on from this
  ledger's, in their order. The other ledger keeps its own next arrival, so it never gives one twice. A reference held
  here that a list names leaves it at the next drain, as if it had just been held; nothing else the other ledger was
  about to do comes with the copies. The oldest stay the oldest.
- **Waiting** lists the copies that wait, by arrival, each with its id, bytes, account, stamp, arrival, list, whether
  it is signed, and its charge; not whether it holds a check, which changes no answer but where a record the
  secret's holder made stands (P347).
- **Bounds** are four numbers: `copies`, of one id; `events`, copies in all; `bytes`, charge in all; and `share`, how
  many accounts share those two: no account holds more than `events / share` copies or `bytes / share` of charge,
  rounded down. A `share` below 2 counts as 2, so no account fills a total alone; a caller keeps `events` at least
  `share`, or an account's share of copies is 0 and nothing is kept. The caller sets them when it makes the ledger,
  and may change them at any time; lowering one puts nothing out, and refuses a new copy when the total with it would
  be over the bound. `copies`, `events` and `bytes` may be none, for a caller that holds everything it offers already, as a
  reader of its own store. Without the caller's, a kernel's are 4 copies, 100,000 copies and 64 MiB in all, and a
  share of 4: 25,000 copies and 16 MiB an account. The charge counts the kernel's record and indexes of a copy, so the bounds
  bound its memory, not only its bytes: the reference kernel's memory for what waits stays under the charge, from a
  copy naming only its `under` to one naming 1,800 references, with an account of 2 KiB for each copy, and with a
  check or record for each, under one secret or a secret for each. Accounts are the caller's: one that holds many
  members' bytes names an account for each member, not each key, since a member makes keys as it likes (shares).
  Members who act together hold a share each; if they are `share` or more they can fill a total, and then no copy
  that would wait is kept, but bytes that are admitted at once, by an offer or a drain, never wait and are never
  refused for a bound.
- **Copies of one id.** A copy under a grant that isn't held may be forged, and isn't signed; up to `copies` copies of
  one id wait, whoever sent them, and once the grant is held drain tries each: the forged ones are `signature` then,
  whatever else they wait for, and the first honest one is admitted once all it names is held, whichever came first.
  A caller that offers copies again on its own schedule recovers the rest. Forged copies can fill
  `copies` until the grant arrives: they delay the honest copy, never keep it out.
- **Trying alone keeps nothing.** A kernel's admit tries, and neither keeps a copy nor drains. A **precheck** runs
  checks 1 to 6 and admits nothing: for a caller deciding whether bytes are worth keeping before it keeps them. It
  answers not an event or missing as trying would, or **complete**, with the id, when nothing so far refuses them and
  every reference is held: the rest of the checks would run, and the bytes may still be refused by them. A precheck
  takes no check or record: it checks the signature itself, so what a caller keeps never rests on a record (P390).
- **Offering a batch.** A caller with many bytes at once, as a peer's catch-up, offers them each after what it names
  among them, then by `under` and `seq`, then as they came (a kernel's `arrange` gives that order). The copies of one id
  aren't kept together: each item goes by its own `under`, `seq` and place in the batch (P386). What an item names
  is its references and a verdict's `at`; a seat counts as the charter block in the batch whose `seat/` row makes it;
  of several copies of one id, an item comes after all of them. The seat counts because an event under any seat may name,
  in `seen`, a seat that a block in the batch makes, and would otherwise be offered before the block and wait. Bytes that don't read go first, as they came, and
  nothing names them. Then no event in a batch that holds all it names, with what is held already, waits, whatever
  the bounds; bytes that are no event may. `arrange` costs about the batch's bytes and references: each id is waited
  on once, however many copies of it the batch has. A caller that also drains whenever a drain is due after an offer
  that admits lets an item find admitted what a drain would admit before it.

Given the same bounds and the same calls in the same order, two kernels give the same answers, keep the same copies
with the same arrivals, and admit the same events in the same order.

**Kept checks.** Check 5 is most of what admitting costs, and a caller that rebuilds its ledger in every run, as a
command-line client does, checks every signature again. A kernel takes a check made apart from trying in place of
check 5, so no run checks again what an earlier one checked, and no answer changes, but where a record the
secret's holder made of a bad signature is given (Trying with a check, P345) ([decisions](decisions.md) P290 to P298):

- **A check** is the kernel's finding that a key signed bytes, naming the key, the event's id and the signature. It
  vouches for that alone: not that the bytes are an event, of which ledger, or admitted anywhere, so trying takes it
  only at check 5. Only a kernel makes one: by checking the signature apart from trying (`Verified::check`, on
  another thread, or before the grant is held), of any bytes that read as `[1, body, signature]`, whose body may be
  no event, and then check 1 refuses them before check 5; or of an event a ledger admitted whose signature it checked
  or took a check of (`Ledger::verified`). Of an event a record admitted a ledger gives no check: that admission
  trusted the record's secret, and a check trusts nothing. So a caller learns which records stood (P326).
- **A record** is a check kept: the 32 bytes of HMAC-SHA256 under a **secret** of `"ratchet kept check v1\0"`, the
  key as `[alg, public]` in its one encoding, the id's 33 bytes and the signature's 64. It names nothing: what it is
  of is found by making the MAC again of the bytes tried and their grant's key. A kernel makes a record only of a
  check, never of a record, and never makes the secret: it has no randomness. The caller gives the secret and keeps
  the records. A record is local, between one caller's runs: nothing in the ledger holds one, and no other kernel
  reads it.
- **Trying with a check** (`admit_verified`, `offer_verified`) runs every check in order, as trying without one does,
  except that at check 5 a check or record that is of the grant's key, the bytes' id and their signature stands
  for the signature (a record: its MAC under the secret given is the record's). Anything else given is passed over,
  and the signature checked: a check under another key, of another copy of the id, or of other bytes; a record
  under another secret, or junk. So the answer, its reason or list, what waits and what is admitted are those
  trying gives without it, whatever is given, but one thing: a record of bytes whose signature is bad, made under
  the secret given, which only whoever holds the secret can make. That record stands, and the bytes pass check 5
  (What it trusts). With it, and only with it, the promises of Trying bytes and Waiting can fail: two kernels
  holding the same references answer the bytes `signature` and admitted; and since an offer tries with what that
  offer gives, while a copy keeps the first check it was given, an offer of bytes that wait, given the holder's
  record, can answer waiting where the next drain, trying the copy with its own check, refuses them `signature`
  (P345, A798).
- **What waits keeps its check.** A copy offered with one keeps it while it waits, and the drain that tries it takes
  it; the same bytes waiting already take a check offered with them where they have none, and keep the first; a move
  carries it, except that a copy not moved, since its bytes wait here already, takes nothing of the moved copy, its
  check neither. A copy holds no check but one given: the kernel keeps none of its own, so a copy given none, under
  a grant that is held, has its signature checked at each try: at most four tries by drains while it waits (What a
  drain costs), and one more at each offer of the same bytes, which tries them (P347, P384). A check changes no
  charge, no arrival and no list, and a copy that waits with one stays within its charge: a record holds its
  secret's 32 bytes and nothing else, whatever secret it is under (P327, P341).
- **What it trusts.** A check, nothing: it is the signature's own answer. A record, the secret alone. Whoever can read
  the secret can make a record of a bad signature, and a kernel takes it: bytes with a bad signature that then reach
  the caller, from a peer or a fetch, are admitted, and the ledger gives no check of them, so the record's trust
  goes no further than its secret. A caller keeps the secret as it keeps a key. A caller that keeps records where
  others can write them and the secret where they can't is safe, for every answer, from whoever writes the records:
  they can drop, reorder, cut short, copy or replace records, each of which costs a check and changes no answer,
  since a record that isn't of the bytes and their grant's key under the secret is passed over. What else they can
  cost is the caller's to bound, since the kernel reads no file: whoever can write, or only read, the records can
  hold them locked, make them long, or put a link in their place. A caller that reads them waits for its locks only so
  long in all, reads only so many, follows no link, writes only in the directory it opened and through no other name
  for a file, and empties no file but its own, so the most they cost is checking every signature (P328, P329, P340 to P344).
- **A kernel keeps no ledger.** A ledger written to bytes and read back would trust those bytes for every answer, not
  only check 5, so a kernel has none: a caller rebuilds its ledger from the events, giving their records, and what
  waits is offered again or moved (Move) from a ledger it held in the same run.

Rule 4 is what makes equivocation visible. With gaps allowed, one chain could have two branches and no two
events at one `seq`, and a share with a `max-events` ending could count backwards forever.

**Reach.** An event reaches itself, its `prev`, its `seen`, its grant, and every event its body names; a manifest
entry names events only in a charter proposal's `ended/` content, and a verdict's `at` counts only where it is a
reference (Trying bytes), so only a charter verdict's.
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
and a new id, so nothing is inherited by accident. For counting and voting it continues the old seat's
**voice** ([judging](judging.md) §5). Rotation and recovery are charter changes like any
other. The ended id stays as a tombstone.

**A committee** is a rule over several seats, not a grant.

### Capabilities

```
cap   = [ action-from, action-to / null, commons / null, name-from, name-to / null ]
share = { 0: [alg, public], 1: [+ cap], 2: may-share, ? 3: [+ ending], ? 4: [+ obligation] }
                                                     ending: under Revocation; obligation: section 8
```

Actions are names too. A capability is a rectangle: a range of actions over a range of names. A null end is open, and an empty range is
malformed. A null commons means every one, later ones included.

> A share is valid only if each of its capabilities lies inside a **single** capability of its parent,
> and its parent may share.

Two adjacent capabilities don't combine. One act whose scope spans both needs a grant that does. An act's
action and each of its regions must likewise lie inside a single capability.
Paths are at most 16 shares deep.

**A share's obligations** (4, kernel version 3). Definitions of section 8's form, none `standing`, at least
one if 4 is present. A share whose list breaks this doesn't read. Every proposal made under the share, or under a share
below it, carries each that touches its change ([judging](judging.md) §2): naming them needs no capability, and a share
below can't shed them, since its proposals carry the list of every share on their path. A 4 reads only on a ledger
whose genesis lists a version of 3 or more (section 9): elsewhere the share isn't one encoding of an event, `bytes`, at
check 1, read against this ledger's genesis before check 2 reads the share's `ledger`, so a share made for another
ledger that lists 3 is `bytes` here, not `ledger` (P403); so
a kernel that implements only versions 1 and 2 and one that implements 3 agree on every ledger whose genesis lists
nothing past 2. A genesis listing a version past 3 without 3, such as `[1, 2, 4]`, reads a 4 too: every version past 3
is to be 3 with more, as 3 is 2 with more, so a ledger that may name one may carry a share's list. On such a ledger, as
on one listing 3, a kernel of only 1 and 2 refuses the share where this one admits it, even while 2 is in force: a
genesis listing a version past 2 is made for a kernel that implements one (P354). The version in force decides
only whether they bind, where each judgment is made ([verdicts](verdicts.md) §2).

| Action | Lets a key | On names |
| --- | --- | --- |
| `order` | Report blocks of a commons | Every name of it |
| `propose` | Make a proposal | Each name it changes |
| `rule/<action>` | Rule with that action, such as `rule/approve`, `rule/veto`, `rule/waive`, `rule/set-aside` | Section 6 |
| `evidence/<kind>` | Give evidence of that kind | The obligation's region |
| `narrow/<kind>` | Have its evidence of that kind judged by the slices it names | The obligation's region |
| `oblige` | Add an obligation | Its region |
| `vouch` | Vouch for a seat | That seat's `seat/` name in the charter |
| `verdict` | Sign a verdict ([verdicts](verdicts.md)) | Each name the proposal changes |

### Revocation

```
unshare = { 0: share-id, 1: honor: { * grant-id => event-id } }
ending  = [0, commons, height] / [1, max-events]
```

`honor` names the last event that still stands on each chain, for the share and anything under it. An `unshare`
whose 0, once held, is no share, a seat or an event of another kind, is admitted and ends nothing, as one by a grant
not above the share is: there is nothing under it to end (P393). What an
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
| `rule/<commons>` | A rule (section 8) |
| `root/<name>` | `{}`. The live voice at that name is a root. There must be a seat at that name |
| `oblige/<name>` | An obligation (section 8). It binds every proposal in its region. Its reads name only `charter` or commons the charter has |
| `lifted/<obligation-id>` | `{}`, under a name of `lifted/` and the id's bytes, which must be a digest of a hash the kernel knows. Frees proposals from a standing obligation that came from an event or a proposal, where in force across their span |
| `ended/<name>` | `{ 0: seat-id, 1: { * grant-id => event-id } }` |
| `kernel` | A kernel version, as a uint, one in genesis's list. The version in force ([verdicts](verdicts.md) §2). Without it, the list's first. An entry that isn't a uint doesn't read; one outside the list reads, and no charter holding it can be adopted (for genesis, section 9's `kernel`) |

**Trie.** A node is `H(PAE(trie-type, [prefix, value / null, [* [byte, child-digest]]]))`. Its prefix is the
longest one its names share, its value is the digest of the name equal to the prefix, and its children are
ordered by the byte after it. The empty manifest is the node with an empty prefix, null and no children. The
`names` view is the same with `true` for each value. The shape depends only on the contents, so a prefix's
root is a node of the tree.

## 6. Kinds the kernel knows

| Kind | Body | Needs, as action on names |
| --- | --- | --- |
| `proposal` | `{ 0: commons, 1: base-root, 2: change, ? 3: [+ content], ? 4: [+ obligation] }`. The charter's carry the content of each entry they set, in order, and no others do. 4 binds it, and its standing obligations on its own commons, other than the charter, bind later proposals once a matched block's first report names it. Outside the charter, `base-root` names the highest block on the chain in the reach judged with that root; on the charter it is ignored | `propose` on each changed name |
| `ruling` | `{ 0: action, 1: target, 2: reason-digest }`. `waive` takes `[2, proposal-id, obligation-id]` only. `set-aside` takes `[3, event-id]` only, naming evidence or a ruling whose action is neither. Every other action takes `[0, proposal-id]`, or `[1, commons, name-from, name-to / null]`, which judging doesn't read. Any other pairing isn't an event | `rule/<action>`: on every name the proposal changes; for a waiver or a set-aside of evidence, on the obligation's region, checked when counted; for a set-aside of a ruling, on the names of the proposal that ruling targets |
| `obligation` | `{ 0: proposal-id / null, 1: obligation }`. Null if and only if 9 `standing` is set. Its commons isn't the charter | `oblige` on its region |
| `evidence` | `{ 0: obligation-id, 1: result, 2: kind, 3: at, 4: [* slice], ? 5: true, ? 6: detail-digest }`. 5 is `unpinned` | `evidence/<kind>` on the obligation's region, checked when counted. Its slices count only under `narrow/<kind>` on that region, and only if there are any |
| `vouch` | `{ 0: seat-id }`. The charter block that made the seat is in its reach | `vouch` on that seat's `seat/` name |
| `charter` | `{ 0: prev, 1: change, 2: root, 3: proposal-id / null, 4: { * commons => block-id } }`. `prev` is the charter block before, or the ledger id. 4's pins name blocks, not events, and are no references (section 3) | `order` on every name of the charter |
| `block` | `{ 0: commons, 1: height, 2: prev-block-id, 3: change, 4: root, 5: outside-id / null, 6: proposal-id / null }` | `order` on every name of that commons |
| `share`, `unshare` | Section 4 | Section 4 |
| `verdict` | `{ 0: proposal-id, 1: at, 2: rule-digest / null, 3: kernel-version, 4: result }`, no other key. 4 is 0 open or 1 closed. `at` is, for a charter proposal, the charter block that last changed an entry, or the ledger id, and is a reference unless it is the ledger id; otherwise a block id of the proposal's commons, or the ledger id, and not a reference. 2 is the digest of the `rule/<commons>` entry. 3 is a uint. It isn't an event if 0 isn't a proposal, or if any of this fails. A charter `at` that isn't a charter block that changed an entry, or another `at` not on the chain, makes it false, not a non-event ([verdicts](verdicts.md) §2) | `verdict` on each changed name |
| `certificate` | None: a certificate is computed from verdicts ([verdicts](verdicts.md) §5) | |
| `attest` | Not built yet. There is no `manifest` kind: every manifest judged is a block's, or a base plus a change ([judging](judging.md) §3) | |

**At admission,** evidence, a waiver and a set-aside of evidence need only a capability holding their action on some
names of one commons: the one the evidence's version is of, for evidence and a set-aside of it, and the proposal's for a
waiver. The obligation's region is checked when they are counted.

A **region** is a commons and a range of its names. A charter block's id is its event's id. Any other block's
id is `H(PAE(block-type, [commons, height, prev-block-id, root, outside-id / null]))`. An **outside id** is bytes the
kernel only hashes into that id, such as a git commit's hash: it isn't an id, needn't be a digest, and refers to nothing. Genesis is block 0 of
every commons, and its id is the ledger id.

## 7. Blocks

In [blocks](blocks.md). Approving is a ruling with action `approve` on a proposal, and vetoing one with
`veto`. Both are conventions: the rule says which actions count and which close ([judging](judging.md) §6).

## 8. Rules, obligations and evidence

The meaning is in [judging](judging.md). A rule is data, read by the kernel, with no scripting:

```
rule     = [0, [+ rule]]                                   all
         / [1, [+ rule]]                                   any
         / [2]                                             met
         / [3, action, seats, at-least, apart]             count, at-least >= 1
         / [4, action, seats, num, den, apart]             share-of, 1 <= num <= den
         / [5, seat-name, action]                          by
         / [6, action, seats, apart]                       none
         / [7, name-from, name-to / null, rule]            changes
         / [8, seats, at-least, rule, apart]               certified, at-least >= 1, apart always present (verdicts.md)
seats    = [ seat-name-from, seat-name-to / null ] / 0          0: the subjects
apart    = uint, bits: 1 author, 2 the author and its voice's sponsors at admission, 4 subjects
action, seat-name = bytes
```

At most 8 deep, the outer term being 1. `all` and `any` take at least one rule. Ranges are non-empty: `from < to`.
`action` is never `waive` or `set-aside`. An entry whose rule breaks any of this doesn't read. Many things can close what was open: a
fail, a veto, a new obligation, a revocation. So a verdict depends on its cut, and the cut rule matters
everywhere.

```
obligation = { 0: commons, 1: name-from, 2: name-to / null, 3: [+ kind], ? 4: [ seat-name-from, seat-name-to / null ],
               ? 5: at-least, ? 6: apart, ? 7: [+ commons], ? 8: [+ floor], ? 9: true, ? 10: question-digest }
kind = bytes
floor      = [ of, name-from, name-to / null, view ]
obligation-id = H(PAE(obligation-type, obligation))
```

1 to 2 is its region. 4 is `by`, a range only, never the subjects; it defaults to every seat. 5 defaults to 1, 6 to
none, with the bits of `apart` above. 7 is what it `reads`, 9 `standing`. A floor's `of` is null or a commons in 7.
Kinds and reads are in rising order, none twice. Absent fields are left out, never written as their default, so one
definition has one id. A definition that breaks this doesn't read, and an entry, proposal or event that carries one
isn't valid.

```
result = 0 pass / 1 fail / 2 unable
at     = { 0: proposal-id / null, 1: base, ? 2: { * commons => block-event-id / charter-block-id }, ? 3: commons }
base   = block-event-id / charter-block-id / ledger-id
slice  = [ of, name-from, name-to / null, view, root ]
of     = null / commons                    null: the proposed version
view   = 0 full / 1 names
```

A base is a valid block event of the proposal's commons, a charter block for the charter, or the ledger id for
genesis, and it is in the evidence's reach. 2 never names the base's own commons, and if present isn't empty. Without
a proposal, `at` names a version that is a block, and 3, then required, says of which commons. With a proposal, 3 is
left out. Evidence is an event only if the proposal's change applies to the base, every `of` names the proposed
version, the base's commons or one in 2, every range is non-empty, and every slice's root is that manifest's
restricted to its range in that view: the trie of section 5, of the entries with `from <= name < to`, with `true` for
each value in the `names` view. Those roots are checked here, once. Bare, judging compares only the entries in each
slice's range at the charter block `at` names, with rulings and bare, to say whether it read what a ruling changed; where
it didn't, and `at` names a version on the bare line, it reads the evidence on that version, where its slices' roots are
the same ([judging](judging.md) §4). There a block event in `at` stands for the block it reports, by its id: bare, that
block is one where, in the evidence's own reach, it is on the bare chain or some report of it is valid, whether or not
the event named is; a report made after the evidence doesn't count.

**Lowest id.** Where [judging](judging.md) picks "the first report with the lowest id", ids are compared as byte
strings, the digest's algorithm number first.

## 9. Genesis

```
genesis = { 0: protocol, 1: hash, 2: [+ kernel-version], 3: { * name => content }, ? 4: parent,
            ? 5: purpose-digest, 6: nonce }
```

- **The ledger id is genesis's digest,** `H(PAE(genesis-type, genesis))` of its one encoding, and it appears in
  every event.
- Its entries are the first charter's. Those the kernel reads must read, and none may be `ended/`. It must be one a
  charter block could adopt ([judging](judging.md) §7), or nothing is an event on it.
- A seat's id is `H(PAE(seat-type, [block-id, name]))`. For genesis's seats, the block id is the ledger id. On the wire a seat
  is that one digest, like a share's event id, so a reader resolves it only from genesis and the charter blocks in the
  event's own reach, never from others it happens to hold: what an event is can't depend on what else is held
  ([proofs](proofs.md) §8).
- The protocol is 1, and the nonce is at least 16 bytes.
- The kernel versions are every version the ledger may name: at least one, rising, none twice, each above 0. The version
  in force is the charter's `kernel` entry, genesis's included, or without one the first ([verdicts](verdicts.md) §2).
- **Genesis is unsigned.** A founder agrees by signing a first event. Founders who never do don't count
  in any total, and the strength report names them.
- **A fork's `parent`** is the old ledger id, a cut of it, and one block per commons. Old events are
  history. Evidence from them counts only as the new charter says. Equivocation is judged per ledger.
  Not built yet: a genesis with a parent is refused.

**Why a genesis isn't one.** Reading genesis bytes gives a genesis, or one reason. The checks run in this order, and
the first that fails gives it; an entry's name comes with the reasons that name one, and of several entries that would
fail one check, the one whose name is lowest as a byte string (section 8's lowest id compares the same way):

| # | Fails as | When |
| --- | --- | --- |
| 1 | `bytes` | Not one strict encoding of a map whose 0 and 1 are integers, 2 a list of uints, 3 a map of byte strings to byte strings, 5, if present, a digest, and 6 bytes; or with a key other than 0 to 6 |
| 2 | `parent` | It has a 4, of any value: a fork, not built yet |
| 3 | `protocol` | 0 isn't 1 |
| 4 | `hash` | 1 isn't 1 |
| 5 | `versions` | 2 is empty, not rising, has one twice, or starts at 0 |
| 6 | `nonce` | 6 is shorter than 16 bytes |
| 7 | `entry`, a name | An entry whose name the kernel reads doesn't read as that entry: its content's form, and `commons/charter` or a `lifted/` name that is no digest, as section 5 gives them. Section 5's other conditions are checks 9 to 11 |
| 8 | `ended`, a name | An `ended/` entry |
| 9 | `kernel` | The `kernel` entry names a version 2 doesn't list |
| 10 | `root`, a name | A `root/` entry with no seat at its name |
| 11 | `reads`, a name | An `oblige/` entry that reads a commons other than `charter` the entries don't have |
| 12 | `rule` | Unless `sealed` is an entry, whatever its content, which isn't read: there is no `rule/charter` |
| 13 | `order` | Unless sealed: no seat holds `order` on every name of the charter in one capability |
| 14 | `propose` | Unless sealed: no seat holds `propose` likewise |
| 15 | `waive`, a name | Unless sealed: an `oblige/` entry on the charter that fewer than two voices may waive ([judging](judging.md) §7) |
| 16 | `open` | Unless sealed: the charter's rule could open no change ([judging](judging.md) §7) |

Checks 7 and 8 run together, entry by entry, lowest name first, so the first entry that fails either names the reason;
within one entry, 7 comes first, so an `ended/` entry that doesn't read is `entry`. Checks 10 to 16
are what makes a text one a charter block could adopt ([judging](judging.md) §7) for a charter with nothing before
it, split so that each failure has its own reason. An entry's name is given whole, as `oblige/tests`. Which bytes are a
genesis is unchanged: the reasons only say why some aren't.

**Reading grants.** A kernel answers, for any grant it holds, a seat or a share: its key, its capabilities, whether it
may share, its `max-events` and block endings, its seat and that seat's name, its path, the seat and then each share
down to it, its obligations, those of every share on its path, rising by id, each once, and one answer for the whole path, `sound`: whether every share on it was made within the grant above it,
that is, each of its capabilities lies inside a single capability of that grant, that grant may share, that grant has
no `max-events` ending, and that grant is fewer than 16 shares from the seat, so the share is at most 16 deep (section 4). For genesis, without a ledger: each seat's name, id, key, capabilities and whether it may share,
and the rules, obligations, commons and manifest of the first charter. Reading changes nothing.

## 10. Checked, and not

| | Checks |
| --- | --- |
| `research/blocks/model.py` | The rules of [blocks](blocks.md) and sections 3 and 4, small enough to read. `sim.py` grows worlds and attacks them; `mutants.py` breaks it rule by rule |
| `research/judging/model.py` | The rules of [judging](judging.md), on top of the blocks model. The same three files, `oracle.py`, which checks bare against the worlds with every ruling inert, worlds with verdicts included, and `dump.py`, which writes its scenarios, random worlds and worlds for rulings on the charter, and its answers, as JSON. A bare value the record can't say is `"unknown"` there |
| `research/verdicts/model.py` | The rules of [verdicts](verdicts.md), on top of the judging model. The same four files; `dump.py` adds race worlds for what a pin sees, worlds for marks at a pin, worlds for rulings on the charter, and kernels that lack a version |
| `research/proofs/model.py` | The rules of [proofs](proofs.md), on top of the verdicts model: a proof's bytes as Python values, the checker step by step, and every answer. `sim.py` attacks it, `mutants.py` breaks it rule by rule, and `dump.py` writes `vectors/proofs.json` and its answers, the contract for a port: worlds as the verdicts model's dump gives them, forged events as recipes, and each proof's outcome. `crates/sim/tests/proofs.rs` reads them |
| `research/admission/model.py` | Section 3's trying and waiting, and section 9's reasons, small enough to read, beside draft 11's order (checks 1 and 2, then 6, then 3 to 5 and 7 to 13) and draft 1's drain (every copy whose list holds something held now is tried, lowest arrival first, until none is) for comparison. `sim.py` grows random sets of bytes (events, bad signatures, unknown grants, missing references and both, broken chains, the ledger id, verdicts on charter and other proposals and on what is no proposal, charter blocks that make seats, forged copies of shares' events), offers them in random orders under random bounds, and as arranged batches, drains, releases, prechecks and moves (into a rebuilt ledger, one that holds more or less, one with tighter bounds, one ahead in its arrivals, one where the same bytes wait), and checks 26 promises and the scenarios A700 to A736 it can express; `mutants.py` breaks it rule by rule |
| A second model | Written from the text alone by someone who never saw the first, four times over as the text changed |
| `crates/kernel` | Must give the models' answers on their worlds, with real keys, encodings, signatures, tries and ids. `crates/sim/tests/judging.rs`, `verdicts.rs` and `proofs.rs` compare them; `judging_cases.rs`, `verdicts_cases.rs` and `proofs_cases.rs` cover what the models can't express |
| `vectors/check.py` | Reads what the Rust writes with its own CBOR, hashing, curve arithmetic and tries: every kind, definitions and their ids, rules, and slice roots |

| Test | Result |
| --- | --- |
| Before judging, kernel against the blocks model: 3,000 worlds, 174,365 events, every refusal, line, chain, halt, status and open decision | 0 differences, in 632,618 levels. That comparison, on the decisions judging replaced, is retired; the judging worlds below are grown from the same model |
| Kernel against the judging model: the 89 hand-built scenarios as 97 worlds, and 3,000 random ones, 172,780 events, every refusal, line, chain, halt, status and level, and every judgment where we stand, at each landing and at each charter block: each obligation's state, bare state and mark, and the decision both ways | 0 differences, in 70,063 judgments, 47,948 obligation states and 367,889 levels. 104 geneses refused by both. 49 proposals landed by several first reports naming them, each judged by the lowest real id |
| Kernel against the verdicts model: 6,047 worlds, 241 of them from scenarios, then random, race and mark worlds, 1,314 on a kernel lacking a version: everything judging compares, and which bytes are events or held, every verdict's truth, statuses with `held`, judged decisions, the verdicts each `certified` term counts, every re-judgment at a first pin, block marks and acts | 0 differences, in 165,655 judgments, 35,354 verdicts, 31,896 of them counted, 3,016 re-judgments at a pin, 1,011 block marks and 156,366 acts |
| Kernel against judging draft 19's and verdicts draft 24's models: their vectors, the worlds the model builds for the kernel's tests, and the larger sets of [judging](judging.md) §11 and [verdicts](verdicts.md) §12 regenerated with these models, 19,526 worlds, each query's view first asked every proposal at other heights | 0 differences, in 527,561 events, 410,964 judgments, 1,171,704 levels, 16,170 verdicts, 15,947 of them counted, and 241,233 acts; 58,970 bare values unknown. A first report naming another commons' proposal is judged nowhere (verdicts §6, P158), where the draft 23 kernel differed on 9 values of A314's worlds. Against judging draft 18's and verdicts draft 23's models, 19,497 worlds, the draft 23 kernel gave 0 differences in 527,174 events, 410,724 judgments and 240,770 acts, and the same on round 13's nesting worlds, the attacker's 3,768 and draft 23's 600 |
| Kernel version 2 (rules carried forward, P250 to P279) against judging draft 24's, verdicts draft 29's and proofs draft 20's models: `vectors/v2`, 446, 1,011 and 175 worlds, the last with 12,158 proofs; larger sets, judging `dump.py 1000 2` (2,226 worlds), verdicts `dump.py 300` with seeds 2 and 3 (4,530 worlds) and proofs `dump.py 30 7` (174 worlds, 11,923 proofs); the stale family, 250 worlds; and round 4's generator of worlds where the judgment with the blocks below as final closes, 400 worlds, 395 such judgments at pins, 145 of them closed. Version 1's vectors under version 1, as before | 0 differences, certificates included: a status answer's judgments at the pin each carry theirs, the report's maker apart, as proofs §3 says, once the proofs model gave them one (P280) |
| Kernel version 3 (a share's obligations, P281 to P289 and P323) against judging draft 25's, verdicts draft 30's and proofs draft 20's models: `vectors/v3`, 455, 1,029 and 175 worlds (106, 71 and 8 with a share listing obligations), the last with 12,036 proofs; fresh sets, judging `dump.py 300 2` (835 worlds, 271 with such a share), verdicts `dump.py 150 3` (1,498, 147) and proofs `dump.py 20 7` (144 worlds, 8,037 proofs); `vectors/v3/events.json`, real share bytes listing obligations and three share bodies that aren't one; the case tests of A753, A750, A751, A756, A757 and A769; and the kernel's own world generator, which now lists 4, a version it holds. Versions 1's and 2's vectors under their versions, as before | 0 differences, and `vectors/check.py` reads the new bytes from this text alone |
| Kernel version 3 after round 2 (P363): `vectors/v3` with verdicts regenerated by verdicts draft 32's model (1,035 worlds, 86 lacking a version), judging and proofs unchanged; fresh dumps of seed 517, 836, 1,509 and 147 worlds, the last with 8,589 cases; `vectors/v3/events.json` with six share bodies that aren't one, two of them writing an integer as CBOR true or false | 0 differences; `vectors/check.py` refuses true and false wherever it reads an integer, as the kernel does |
| What the judging model can't express: regional `rule/waive` and the two who may waive each charter obligation, regional capabilities in citing, slices on real tries in both views and over prefixes, lowest id as bytes, and the bytes and refusals of every new kind | Each a case in `judging_cases.rs` |
| What the verdicts model can't express: the bytes of a verdict, the `certified` term, the `kernel` entry and genesis's list of versions, `verdict` on each changed name, a charter `at` as a reference, rule digests of real content, and a kernel that holds what it can't judge | Each a case in `verdicts_cases.rs` |
| Mutated kernel: `judge.rs`, `adopt.rs`, `flow.rs` and `rule.rs`, 389 mutants (`cargo mutants`) | 4 survive, each changing nothing we could find: an exclusive bound made inclusive where the loop then stops the same, a pre-filter whose test is made again, two bits that never overlap, and a flow mutant that agrees with the fewest cutting voices on 400 random graphs. Eight others survived the first run and now have cases |
| Mutated kernel, the port to judging draft 14 and verdicts draft 19: 28 mutants of the changed code, applied by hand, since `cargo mutants` runs only the kernel package's own tests | 18 caught, 10 survive: three equivalent, two the larger sets catch, three worlds built by hand catch, one no world reaches, and one that is the rule, the port's fault, now fixed; listed in [judging](judging.md) §11 |
| Mutated kernel, the port to judging draft 15 and verdicts draft 20: 40 mutants of the changed code, applied by hand, round 10's six survivors among them | 31 caught by the vectors, round 10's six among them; the larger sets catch one more; 8 survive, none equivalent, each with the world that would catch it; listed in [judging](judging.md) §11 and [verdicts](verdicts.md) §12 |
| Mutated kernel, the port to judging draft 16 and verdicts draft 21: 25 mutants of the changed code, applied by hand, the verdicts model's surviving mutant's counterpart among them | 18 caught by the vectors; the larger sets catch one more; 6 survive, none argued equivalent, each with the world that would catch it; listed in [judging](judging.md) §11 and [verdicts](verdicts.md) §12 |
| Mutated kernel, the port to judging draft 17 and verdicts draft 22: 40 mutants of the changed code, applied by hand, the last port's three survivors the attacker argued equivalent among them | 23 caught by the vectors, draft 21's survivor among them; the larger sets and the attack's worlds catch three more; 14 survive, five equivalent, the last port's three among them, and nine no world reaches, each named in [judging](judging.md) §11 and [verdicts](verdicts.md) §12 |
| Mutated kernel, judging draft 18 and verdicts draft 23: the nine of the last port's survivors no world reached, re-run | 5 caught, four by the vectors' new worlds and one by the test's asking other heights first; 4 equivalent, as the attacker argued; listed in [judging](judging.md) §11 |
| Mutated kernel, the port to judging draft 19 and verdicts draft 24: 9 mutants of the change, applied by hand | 6 caught by the vectors; 3 survive the larger sets too: one equivalent and two no world reaches, each with the world that would catch it; listed in [judging](judging.md) §11 |
| Kernel against the proofs model: `vectors/proofs.json`, 170 worlds and 12,142 proofs, each built again as bytes and checked by `kernel::proof::Checker`, each honest one made again by `proof::prove`; and `dump.py 150` with seeds 2 to 5, 2,113 worlds and 240,919 proofs | 0 differences: every outcome the model's, accepted with its answer byte for byte, refused with its code and the event it names, or held for its version; 2,006 honest proofs made again byte for byte. What the model can't express is in `proofs_cases.rs`; listed in [proofs](proofs.md) §15 |
| Mutated kernel, the port of [proofs](proofs.md): 83 mutants, applied by hand | 78 caught by the vectors, one by the larger sets, two by cases written for them; 2 survive, one equivalent and one no world reaches; listed in [proofs](proofs.md) §15 |
| Second model against model, draft 4 text: 2,000 worlds, 14,390 queries | Differences only where the text was unclear, and fixed |
| Model's promises under attack by every ended and revoked key on a line, colluding, on any line | 0 failures in 15,000 worlds |
| Deliberately broken models caught | 84 of 86, 14 of them only by hand-built scenarios. The other two change nothing, each argued in `research/blocks/mutants.py` |
| Values damaged at random, 160,000 | Nothing accepted had a second encoding |
| Ed25519 with every torsion component on key and `R`, 64 pairs | All accepted, as ZIP-215 says |
| Manifest roots against their definition, built in any order | Equal |
| The admission model's promises, `sim.py 2000` with seeds 1 and 2 | 0 failures: with no bounds, offering in any order and draining admits exactly the events, as draft 11's kernel retried to a fixpoint does; every reason, with every reference held, draft 11's; nothing refused that is an event; missing only where nothing held refuses; every bound and every account's share kept, and nothing kept lost; a drain admits and refuses what draft 1's did, in its order, trying no copy more than four times; a move keeps every copy as it was, the bytes here kept once, refuses a ledger that holds less, and gives no arrival twice; a precheck answers as trying would to check 6; no event of a closed batch offered as arranged waits; a drain is due exactly when it would take a reference out of a list. The 26 scenarios the model expresses hold |
| Deliberately broken admission models caught | 56 of 56 at 150 worlds, among them draft 11's order, the signature before the chain, draft 1's wake rule (caught by A717 alone), a drain missing a trigger, held references left in lists, an account bound by the totals, a charge of bytes alone or without the account, a move that checks bounds, numbers anew, keeps the same bytes twice, moves into a ledger that holds less, takes the other's next arrival or starts the other's again, a precheck that runs the deep checks, a batch arranged by chain alone, ignoring the seats a block in it makes, or with unreadable bytes last, and the genesis entry in the map's order. Draft 1's run caught 23 of 27 first, draft 2's 43 of 45, draft 3's 50 of 52; draft 5 adds a drain due whenever something waits, or only when a list empties, both caught by P26; each survivor now has a scenario or promise that catches it |
| Kernel against admission in order: `crates/sim/tests/waiting.rs`, 64 generated worlds of about 240 bytes each, offered shuffled with a drain every 7, then with tight bounds and offered again with none; `waiting_attacks.rs`, `waiting_round3.rs`, `waiting_round4.rs` and `waiting_memory.rs`, rounds 1 to 4's points on the kernel. What the daemon does is checked in `crates/cli/tests/serve.rs` and `serve_batches.rs` (its README, Daemon sync) | The same events as admitting each after what it refers to, each admitted once; nothing refused that is an event there; after every drain each copy waits for exactly what trying it finds missing; the same calls, the same admissions and copies; a charter block held for a version never waits. 200 copies under unheld grants naming 800 events drain in 0.12 s (draft 1: 90 s); one account stops at its share; a batch of two chains of 1,500 under the daemon's bounds is admitted in at most two comparisons, nothing waiting; `arrange` costs about the batch, and puts a block before what is under the seat it makes; a move keeps the oldest, the same bytes once and arrivals unique, refuses a ledger that holds less, and brings no wake-ups; 100 random worlds, in arranged batches and with moves, end with the events admitted in order; the kernel's memory for what waits is 0.74 to 0.94 of the charge; a drain is due only while a list names what is held. Scenarios A700 to A736 as cases, but A727 (accounts by seat) and A731 (held blocks per maker's seat), which only the daemon's code shows |
| Kernel against the admission model and a build from the docs alone: round 2's comparison, 1,800 random worlds with real signatures, 1,596 moves and 1,971 prechecks, about 21,000 model worlds, and 8,000 bad geneses; round 3, round 2's ten hand cases on draft 13 | Round 2: everything outside move agreed three ways; four move disagreements, now P317. Round 3: kernel and model agree on all ten cases |
| Kept checks in the admission model: `sim.py 2000` with seeds 1 and 60613, the same calls to two kernels, one given checks and records, right and wrong, a quarter of them lost, with rebuilds and releases. The wrong ones are never a record the secret's holder made of a bad signature, the one thing given that changes an answer (P345): A772 and A798 test those apart | 0 failures: every answer, what waits and what is admitted are what giving none gives (P27); a copy given a check that holds is checked neither by that call nor by a drain or rebuild (P28); a ledger gives a check only of an event it admitted, of the copy admitted, and none where a record stood for it (P29); A760 to A768 and A771 to A774 hold; draft 17's `sim.py 2000` with seed 90210, a check made of bytes whose body is no event among them, holds every promise and all 38 scenarios. Draft 18's `sim.py 2000` with seed 271828 holds every promise and all 38 scenarios; draft 19's, with seeds 1 and 20261207, every promise and all 41, A827 to A829 among them. Broken models caught: 70 of 70 at 150 worlds with seeds 1 and 4242 on draft 19, the three of `arrange` round 4 found alive in the kernel among them, each caught by its scenario; 67 of 67 with seeds 1 and 4242, and with seeds 8675309 and 1618 on draft 18, the eleven of kept checks among them, draft 16's model, which made no check of bytes whose body is no event, one of them (a check taken under any key, a record under any secret or for any signature of its id, a check in place of the chain checks, one dropped by a drain or a move, not taken by bytes that wait already, or replacing one, a ledger that gives a check of an event a record admitted, and a move that gives bytes waiting already the moved copy's check). Draft 15 counted 64 of 64 with seed 1 alone: with seed 4242 no precheck met bytes that fail a later check, and a precheck that runs the deep checks lived; A771 catches it on every seed |
| Kernel kept checks against plain admission: `crates/sim/tests/kept.rs`, six generated worlds of about 260 bytes, each in three orders with a forged copy of every fourth event beside it, offered and drained, and admitted and retried | The same answers, in order, and the same ledger, compared whole but for what waits, which is compared copy by copy, and the same dump, given records a first ledger made, checks made apart with each grant's key, or a wrong check or record of six kinds; and A760 to A766, A772, A775 and A798. A kernel that takes a check under any key, or any record, or gives a check of an event a record admitted, fails it. `kept_round2.rs`: P325 in every order of offering, P326's flag through waiting, a move, a clone and a second copy, and P29's check beside a twin; each of round 2's three surviving kernel mutants fails it. `kept_round3.rs`: a copy keeps the holder's record through a drain that leaves it waiting, and a check stands for one signature; round 3's two surviving kernel mutants, a drain that drops a copy's check and a check of any signature of its key and id, each fail it. `waiting_memory.rs`: a copy that waits with a check or record is 0.74 to 0.91 of the charge, and 0.906 with a secret of its own for each (draft 16: 1.050; draft 15: 1.04 for the smallest copies, each holding a copy of the secret) |
| The client's records file as whoever writes the cache uses it: `crates/cli/tests/kept.rs`, a link in its place or the checks directory's, a lock held on it, a file made long, a secret that doesn't read, records that don't stand, and a link in the content cache's place; and round 2's: the content cache's directory swapped for a link while a load reads git, the checks directory swapped back and forth while loads keep records (200 loads; draft 16 landed records within 1 to 32), a link for the local directory, locks held on both files, on Windows a hard link for the records file and a rename refused, and a small load after a large one | Nothing is written outside the cache, and no other name for a file written through; no load waits past a second in all; a long file is read no further and written anew; a secret is made anew; a record that doesn't stand is replaced; a refused rename leaves nothing beside the records; a small load keeps a large ledger's records. Each is said on standard error where it costs a check of every signature, and every `status` is the one checking every signature gives (A790 to A796) |

The first round of this, on draft 3 of this document, found that a gap in a chain hid a second branch, that
counting `seq` backwards escaped a cap, and that a P-256 key was accepted in two encodings. The rounds on
[blocks](blocks.md) are listed there.

**Not tested:** cost at size beyond the measurements below, wrapped signatures, forks of a ledger.

**Measured** on sections 1 to 4 before blocks, for 112,112 events on one laptop core: 28 MB, 2.9 seconds to
admit them all with Ed25519 or 18.8 with P-256, then under half a second to judge every one.

**Measured with judging,** by `cargo run --release -p sim --bin cost`, on one laptop core with Ed25519: eight seats
working through sessions, each round a proposal, two narrowed passes, two approvals and a landing, and a charter
change every fortieth round. 20,000 events, 3,291 landings, all matched: 3.6 seconds to admit, 0.02 to judge every
proposal again, 255 MB at most; 80,000 events took 15.4 seconds to admit and 0.08 to judge, 1.1 GB at most.
Both grow about in proportion to the events. Each report is still judged in its own reach, but the ledger keeps indexes as events arrive,
so that judgment reads the blocks above the pin, not every valid report, and the passes whose roots match the version
judged, not every pass on the obligation. What still grows with the ledger is small: a word per 64 events for each
reach, and a step per charter block on the line. Most of the memory is the evidence current at each landing, which a
landed proposal keeps: here two passes for each of the last 400 names changed.

**Costs, estimated** for 16 weeks of a busy repository (1,165 landings, 10 checks a version, 100 sessions
a day): about 123,000 events, 60 MB plus up to 540 MB of slices before deduplication. Contradiction is the
expensive part: passes times fails, per obligation. It needs an index before it needs an optimization.
