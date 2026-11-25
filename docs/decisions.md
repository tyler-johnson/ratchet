# Decisions

## Decided

| # | Decision |
| --- | --- |
| 1 | Built for any team and toolchain. No repository, forge, tracker or agent is special |
| 2 | The ledger is distributed and needs no infrastructure of its own |
| 3 | It is a chain of accepted changes over signed writer chains, with no global consensus and no currency |
| 4 | Central authority is supported. A project may give one person final say |
| 5 | Members are admitted by existing members |
| 6 | Trusted companies and distributed, anonymous teams both use the same protocol |
| 7 | Rulings can be held to a hardware-backed key, by phone if possible. A signer's concern, above the kernel |
| 8 | The reference implementation is in Rust |
| 9 | A constitution can be amended, by rules written in it |
| 10 | It works for any project where people and agents work together, not only software or engineering |
| 11 | Authority belongs to the key. The kernel never knows or asks what holds it |
| 12 | It is software that connects agents and people. How they connect is decided by what's built on the kernel |
| 13 | Plain kernel words: commons, proposal, decision |
| 14 | Any governance model is allowed, even one not recommended. Only what keeps the record honest is fixed |
| 15 | By default only founders and confirmed seats are roots. A group may make every seat one |
| 16 | Evidence can be set aside under a grant. Any state it changes is marked and shows what it would have been |
| 17 | The kernel doesn't judge authority. It applies a ruling and shows it, tyrannical or benevolent |
| 18 | Open source under the MIT license, private until it is ready |

## Proposed

| # | Proposal | Why |
| --- | --- | --- |
| P1 | Authority decides outcomes, never facts | Keeps decision 4 compatible with evidence |
| P2 | Adapters and domains run out of process | Any team can write one in any language |
| P3 | Domain results are manifests and events | The kernel stays pure and results can be disputed |
| P4 | A signed, unordered certificate, then a landing block ordered by the commons | A forge merges on its own schedule |
| P5 | Verdicts name an exact cut of events | Stops an author from leaving out a refutation |
| P6 | DSSE's signing for events; in-toto statements only for exported proofs | Signs exact bytes, and existing tools can read what we export |
| P7 | Event ids independent of git | Transports can change without changing history |
| P8 | Minimum review size is an obligation from the rules | A smaller review can't hide a finding |
| P9 | Kernel universal, domains specific. Software first, then a domain as far from it as possible | Ambitious without nouns that constrain nothing. Terraform was too close to test this |
| P10 | An amendment's evidence is a replay of past blocks under the new text | People ratify a known effect, not just wording |
| P11 | The kernel reports a constitution's strength, and proofs carry it | Groups choose freely, and outsiders can judge what acceptance is worth |
| P12 | The constitution names the kernel version | An upgrade can change verdicts, so it is governance |
| P13 | Evidence kinds are opaque to the kernel and shown in proofs | Policy says which kinds count |
| P14 | Each commons declares its orderer | Only some shared things order themselves |
| P15 | Devices, sessions, members and committees are all grants. A seat is a voice; a share of it isn't | One mechanism, and sharing can't inflate a count |
| P16 | Names stay outside the ledger; deliberation stays off the record by default | A permanent record of people can do harm |
| P17 | Attributes are opaque claims that constitutions may require | Anything can matter without the kernel knowing why |
| P18 | A version is a manifest; inputs are slices of it; evidence carries while its slices are unchanged and uncontradicted | One rule gives carry, staleness and landing, and covers what isn't there |
| P19 | Unknown event types are kept and ignored | Everything else can be built on top |
| P20 | The kernel's test: in only if two kernels could otherwise decide differently | Keeps it small |
| P21 | Events are strict deterministic CBOR, signed with DSSE's encoding | JSON parsers disagree, and kernels can't |
| P22 | Seats are ordered by the charter; shares are not | Admission can't loop, and agents start offline |
| P23 | Capabilities are rectangles of action and name ranges | Attenuation is four comparisons |
| P24 | Revocation names what still stands; one dropped by a firm cut only takes away opening | Stops backdating without a clock, and nothing un-revokes |
| P25 | Constitution, roster and policy are one commons, the charter | They must agree |
| P26 | Genesis is unsigned; founders agree by signing after it | Consent is explicit, and the id is just a digest |
| P27 | Losing authority ends opening, never closing | Otherwise revoking a session erases its fails |
| P28 | Validity is computed in an event's own reach, once; levels in the set being judged | Otherwise "already" has two answers or none |
| P29 | One chain per grant, not per key | Revoking one grant can't disturb another |
| P30 | The charter in force is the last charter block in reach | Old rules can't be cited |
| P31 | A broken chain link isn't an event, and neither is what cites it | A gap hid a second branch |
| P32 | The kernel is checked by a model, a second model from the text alone, and a reader that share no code with it, and by breaking it | Each caught what the others missed |
| P33 | The kernel never chooses between rival charters. A fork is two lines, and an event can't stand on both | Every way of choosing broke: it was consensus, and partial |
| P34 | Closing survives where a charter block reached it, or where someone who could have done the same cited it | The revoker alone deciding let seats erase their sessions' fails |
| P35 | Pins in charter blocks are final | One observer could otherwise freeze or rewrite another commons |
| P36 | Time is a commons; `at-time` is gone | The kernel needs no other clock |

## Open

| # | Question | Leaning |
| --- | --- | --- |
| O2 | Name | Undecided. Needed before the first real ledger, since it is inside every signature |
| O3 | How should the software domain name manifest entries? | Files first. Finer is riskier: in one study method-level selection was unsafe in 10.6% of revisions, class-level in 0.2% |
| O4 | What shows that declared inputs are complete? | Answered in [evidence-inputs](evidence-inputs.md): nothing in the kernel can. A granted key vouches, floors bound it, full passes audit it |
| O5 | Is the landing rule enough for a busy commons? | Partly measured. Workable only if base and proposal evidence combine; after ten or more moves 14% of landings needed nothing re-run |
| O6 | How do validators find each other's latest events without all being online? | The remote; a verdict states its cut |
| O7 | How expressive is the constitution's form? Too little forces forks, too much can't be analyzed | Declarative clauses the kernel can check; no scripting |
| O8 | How far does checkpointing let old events be dropped locally? | Digests stay, bodies may go |
| O9 | How does a team with an existing history start? | Genesis at a commons version; earlier history as observations |
| O10 | Who publishes the phone app? | Follows from decision 18 |
| O11 | Validation windows and some waits are about real time. What stands in for a trusted clock? | A commons whose blocks are ticks (P36) |
| O12 | Which second domain? | The community fund: scarcity, votes and irreversible acts together |
| O13 | Can a grant's end be anything but a block? | Block or `max-events`; a budget running out is evidence |
| O14 | Secret ballots | Out of the first version |
| O15 | Does the process document change, or become the engineering domain's description? | Keep it, as that domain's |
| O16 | How is a constitution's strength computed for every clause, not only counts? | Fewest seats that can open each decision, by the counting rule; hard cases say "unknown" |
| O17 | Does one key's fail refute an obligation, or must it be among those that count? | Must count; others raise a new obligation |
| O18 | How do members find each other with no server? | Genesis and roster list remotes; members add their own |
| O19 | How should a flaky check count at all? No carry rule helps: the damage is a lucky first pass | Above the kernel: require several runs, and grant set-aside to whoever judges flakes |
| O20 | Standing obligations, or obligations over a range of names? | Standing |
| O21 | Who attests merges? Matching by file bounces about 3 in 10 landings where the base moved | A granted merge component, from the start |
| O22 | Keep the `names` view? It only adds precision | Keep until it costs something |
