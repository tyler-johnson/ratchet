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
| P37 | An obligation on a proposal is any that applied from where it was made to where it is judged. Nothing removes one | A charter change otherwise freed a refuted proposal in flight, unmarked. Backdating only adds |
| P38 | No `manifest` event. Every manifest judged is a block's, or a base plus a proposal's change. Whether one is true of the world is an obligation | The kernel already holds them all |
| P39 | Opening needs full: a pass, an approval, a waiver, a vouch, a set-aside of a fail or veto. Closing needs closing: a fail, a veto, an obligation, a set-aside of a pass | P27, applied to judging. A closing pass that contradicted opened a decision |
| P40 | The kernel interprets two rulings, `waive` and `set-aside`. Every other action is a name the rule counts or vetoes with | Groups name their own. A set-aside of an opaque ruling only removes it from `none` |
| P41 | Every obligation and decision is judged with its rulings and bare. A difference is a mark naming the rulings | Guarantee 7, made exact |
| P42 | A voice's sponsors are the voices whose counted rulings began it, fixed then. A rotation sponsors nothing. A vouch adds a path, never a sponsor to set apart | A vouch for the author set the voucher apart and locked a charter |
| P43 | A live voice is a root while `root/<name>` is set, and that entry must name a live seat. A voice that ends is no root | A removed root kept its fakes' paths, and a stale entry made a root by plain admission |
| P44 | The rule language is `all`, `any`, `met`, `count`, `share-of`, `by`, `none` and `changes`, at most 8 deep | Declarative, and its best case is computable (O7) |
| P45 | A veto is a `none` term: it counts only where the rule names it, from the seats it names, with subjects set apart if the rule says | Replaces the absolute veto of blocks §8 |
| P46 | A ruling counts toward opening only from a voice live where the proposal was made and still. The electorate is both, counted from the roots of both | A proposal from an old reach chose a small electorate. Removing roots could otherwise lower the bar |
| P47 | A charter is adopted only if its rule could open some single-name change, with every live seat doing all it may, waivers included, on sponsorship at admission and roots, never vouches | Replaces counting `rule` holders. Term-by-term judging passed lockouts. Without vouches, only a charter block can lock the charter (O26) |
| P48 | Standing obligations come from the charter, from proposals a matched block names, and from granted keys. `lifted/<id>` frees a proposal only if in force across its span | Answers O20. Lifting where made let a backdated proposal escape |
| P49 | A rotation continues a voice. Counting, voting, `apart` and the electorate work on voices | One seat that could admit rotated between admissions and counted 4; a rotation lost votes in flight (O25) |
| P50 | A pass counts only from a voice live where it is judged. A fail counts from any | A removed reviewer's pass met later proposals |
| P51 | Contradiction silences only a pass. A fail carries wherever its slices hold, and a wrong one is cleared by a marked set-aside | One liar's two passes, one on the fail's own version, silenced an honest fail. Measured cost: good work refused until a set-aside |
| P52 | Nothing a key adds binds the charter: no `obligation` event on it, and a proposal's standing obligation there binds only itself | Either could freeze the charter past adoption |
| P53 | Subjects exist only for charter proposals | A name `seat/x` on main set x's veto apart |
| P54 | A floor names only the proposed version or what the obligation reads; `oblige/` entries read only commons that exist | Both froze a charter that adoption passed |
| P55 | "Could open" tries only free names, whose change alone adoption can't refuse, and a `none` forbids its seats the action | A rule allowing only `root/zz`, and one with `none` on its own counted action, were adopted |
| P56 | `subjects` is a seat set as well as an `apart` flag | The only way to let a seat alone veto changes to its own entry |
| P57 | A proposal carried out by its own block keeps the judgment that block was made with | Its states drifted after landing |
| P58 | Promise 7 holds except for a branch in a chain the rule can't do without; a share made before still serves | A restored backup froze `by(owner)` |
| P59 | Narrowing must name what it read. Narrowed evidence with no slices is judged by everything | One slice-less fail froze a charter for good |
| P60 | A fail refutes only from a voice that could count, alone and with `apart` out, where it is judged or under the charter before the first charter block that reached it. Others raise nothing | Answers O17. A voice that counted for nothing refuted everything; one backdated its fail to be heard; a block that stranded a reviewer silenced its fail |
| P61 | For each `oblige/` entry on the charter, the live seats that may waive on its whole region count for at least 2. A sealed charter skips it | One holder could be the attacker, or branch, and freeze the charter. Three would ask too much of small groups; one hostile and one silent is a stated limit |
| P62 | Genesis is judged as a charter block with nothing before it: `ended/` makes it invalid, and if it couldn't be adopted, nothing is an event | A genesis with a rule that can land nothing was accepted |
| P63 | In the best case, a `none` forbids only the seats it would count, and only where it binds the name tried | A `none` inside one region refused a workable rule |
| P64 | A proposal is also carried out when a first report of the matching block names it, though it had seen another report of that block | A proposal that landed by its own report stayed open |
| P65 | A citer of evidence or a waiver must hold a definition of its obligation in its reach | A citer that never saw the obligation kept a revoked fail closing |
| P66 | Settled as both implementations chose: a landed proposal keeps the judgment of its lowest-id first report, as a byte string, list of obligations included; a charter block's own judgment leaves the block out | Two implementations agreed; the text now says so |
| P67 | A verdict is an event whose cut is its own reach. It signs the proposal, the block it puts the change onto, the rule, the kernel version and the result (P78). One that misstates them is false: an event that counts for nothing | The cut rule becomes something the kernel checks, and whether bytes are an event never depends on judging or on the kernel version ([verdicts](verdicts.md)) |
| P68 | A certificate is computed: the current verdicts that make each `certified` term hold. There is no certificate event | Refines P4. No new trusted object |
| P69 | `certified(by, at-least, rule, apart)`: the rule holds, and the voices with a current verdict count for at least that many, by the count rule. Verdicts sign the decision with each `certified` term replaced by its rule | Answers [blocks](blocks.md) §8: a block reaches every counted judge's reach, so leaving an event out takes t judges who signed without it |
| P70 | The voice that makes a block is apart from its certificate | Otherwise a key that orders and judges is the lone orderer again |
| P71 | A closed verdict closes nothing, and no verdict can be withdrawn | Its reasons are in its reach. As a veto, one judge's stale verdict froze a decision, and the orderer could leave it out anyway |
| P72 | A verdict counts only where the block judged is the one it signed, it signed `open` and the decision is open, and its rule and kernel version were in force at every charter block between. Bare, it counts where the decision was open bare in its own reach, computed, and is open bare | After the commons moved, an orderer reused old verdicts with its own new evidence; a set-aside that closed a decision went unmarked; a rule that came back reopened the late-veto window |
| P73 | The kernel version in force is the charter's `kernel` entry, genesis's included, or else the first in genesis's list. The list is every version the ledger may name; another takes a fork | Makes P12 exact, and A31. Two sources split kernels; an unlisted version stopped all judging |
| P74 | An act is a proposal on a commons that records acts, ordered by whoever carries them out. A certificate permits it when the actor's own report onto the head would be matched, the actor apart. `uncertified` is unchanged | Acts need nothing new in the kernel. Permitting on another judgment let a permitted act's block be `unmatched` |
| P75 | A charter verdict names the charter's last change: the last charter block on the line that changed an entry | With the charter in force, any orderer staled every charter verdict with a checkpoint, for good |
| P76 | A kernel implements a set of versions. Each reach is judged under the version in force there, so the block naming a new version is judged under the old. Genesis's first version is in force at genesis | No kernel of one version could follow an upgrade |
| P77 | A rule or kernel version must be in force across the whole span, as for lifting: one that changes and comes back doesn't bring old verdicts back | By value, a rule changed and changed back reopened the late-veto window |
| P78 | A verdict signs only the outcome: proposal, block, rule, kernel version and result. Marks and bare results are the block's | Signed ruling ids, then signed states, let a redundant waiver and then a key that may only give evidence stale every verdict, without bound |
| P79 | A kernel that lacks the version in force holds: a charter block with a proposal, a report's status (`held`), a verdict's truth. It brands nobody | A kernel without the version showed a report another kernel matched as `unmatched`, and an honest verdict as false |
| P80 | A block's first pin, the first charter block whose pinned chain passes through it, judges again each first report that left out a charter block changing an entry, where a `certified` term is in the rule at the report or at any block it left out: as if its maker had synced with the charter line up to the pin, over its own reach and the last left-out block that changed an entry, as of the block before, its maker apart, with chains as the pin settles them where that set's own don't hold them. Left out is decided for each report alone. Unmatched comes before held. A status is provisional until that pin | Comparing only rule and version missed left-out certification, endings and obligations; judging over all the pin knew let later events sink it; trailing checkpoints did too; a shield by another report was broken three times; an honest rival below, or on a commons the evidence read, sank a landing |
| P81 | A proof is genesis, its anchors, every event their reach holds, a question and its answer. The checker is the kernel, and refuses what is missing instead of holding it | Absence can't be shown from part of a hash DAG without trusting whoever committed to the rest. A reach is closed under references, so absence in it is free ([proofs](proofs.md)) |
| P82 | A proof asks one of seven questions: a block's status, a decision, a verdict's truth, an act permitted, a level, a grant's standing, or whether an event is in the reach. Its answer names the line and kernel version, and any difference refuses it | One answer, recomputed, so nothing in a proof is anyone's word |
| P83 | Every judgment in an answer carries its mark, its bare result and states, and its certificate from every `certified` term. A status carries its bare status and each first report's judgments, its own and at its pin | Guarantee 7 for every outcome a proof shows. A certificate from the terms evaluation reaches depended on their order |
| P84 | A status is final once a charter block on the line pins its commons at its height or above, and provisional before. The checker computes which | First reports and the re-judgment settle there. A proof from before can't know what the pin will hold |
| P85 | A proof holds exactly its reach, less a base the checker holds, in rising id order. Anything extra, missing or out of order refuses it | One proof per question, and a withheld event can't pass for an absent one |
| P86 | A checker that lacks a version an answer needs holds the proof, and never accepts part of it | Guarantee 8, and verdicts' holding |
| P87 | A delta carries the reach less one the checker holds. A checker keeps events, never conclusions | Following a commons costs what is new, and nothing is trusted that the checker didn't check |
| P88 | A checker may hold its line, and refuses proofs off it. Without one it learns a proof's line from the answer | Which line is the group's is known, not computed (blocks §8) |
| P89 | No proof lighter than its reach, for now. Reach indexes in blocks, a state trie, verdicts as proofs, witnessed answers and a group's checkpoints were weighed | Each rests absence on some key's word, and verdicts alone can't show marks or cuts complete. Whether to add one is O29 |
| P90 | The strength report isn't part of proofs. Once defined, it is another question a proof answers. Refines P11: proofs don't carry it, they let the checker compute it | The charter and graph are in every reach, and a carried summary would be one more answer to check |
| P91 | The name is Ratchet, and `ratchet` in every media type: `application/vnd.ratchet.<purpose>.v1+cbor` | Answers O2. It is inside every signature, so it had to be settled before any real ledger |

## Open

| # | Question | Leaning |
| --- | --- | --- |
| O2 | Name | Answered (P91): Ratchet. Settled before the first real ledger, since it is inside every signature |
| O3 | How should the software domain name manifest entries? | Files first. Finer is riskier: in one study method-level selection was unsafe in 10.6% of revisions, class-level in 0.2% |
| O4 | What shows that declared inputs are complete? | Answered in [evidence-inputs](evidence-inputs.md): nothing in the kernel can. A granted key vouches, floors bound it, full passes audit it |
| O5 | Is the landing rule enough for a busy commons? | Partly measured. Workable only if base and proposal evidence combine; after ten or more moves 14% of landings needed nothing re-run |
| O6 | How do validators find each other's latest events without all being online? | Partly answered (P67): a verdict's cut is its own reach, so no judge needs another's latest events to sign. Finding them is the remote's |
| O7 | How expressive is the constitution's form? Too little forces forks, too much can't be analyzed | Decisions: the rule language of [judging](judging.md), whose best case is computed. Other clauses still open |
| O8 | How far does checkpointing let old events be dropped locally? | Digests stay, bodies may go |
| O9 | How does a team with an existing history start? | Genesis at a commons version; earlier history as observations |
| O10 | Who publishes the phone app? | Follows from decision 18 |
| O11 | Validation windows and some waits are about real time. What stands in for a trusted clock? | A commons whose blocks are ticks (P36) |
| O12 | Which second domain? | The community fund: scarcity, votes and irreversible acts together |
| O13 | Can a grant's end be anything but a block? | Block or `max-events`; a budget running out is evidence |
| O14 | Secret ballots | Out of the first version |
| O15 | Does the process document change, or become the engineering domain's description? | Keep it, as that domain's |
| O16 | How is a constitution's strength computed for every clause, not only counts? | Fewest seats that can open each decision, by the counting rule; hard cases say "unknown". Adoption's best case ([judging](judging.md) §7) is its first part |
| O17 | Does one key's fail refute an obligation, or must it be among those that count? | Answered (P60): its voice must be one that could count. Others raise nothing |
| O18 | How do members find each other with no server? | Genesis and roster list remotes; members add their own |
| O19 | How should a flaky check count at all? No carry rule helps: the damage is a lucky first pass | Above the kernel: require several runs, and grant set-aside to whoever judges flakes |
| O20 | Standing obligations, or obligations over a range of names? | Answered: both. An obligation has a region, and may stand (P48) |
| O21 | Who attests merges? Matching by file bounces about 3 in 10 landings where the base moved | A granted merge component, from the start |
| O22 | Keep the `names` view? It only adds precision | Keep until it costs something |
| O23 | Should `met` select some obligations? | Not until a group needs it. Waivers cover it |
| O24 | Should a group be able to let whoever belongs at the end vote, as [constitution](constitution.md) allows? | A flag on `count` and `share-of`, later. Not in draft 1 |
| O25 | A rotated seat loses its votes on proposals in flight. Should rotation carry them? | Answered (P49): a rotation continues the voice, and keeps them |
| O26 | A vouch revoked after adoption can lower a count below the charter's rule. Should the kernel catch it? | Answered (P47): adoption counts no vouch, so it can't |
| O27 | A veto that comes after t judges signed can be left out by the orderer for as long as nothing they signed changes, on a quiet commons indefinitely (A117). Can anything bound it? | Not after signing: the orderer can leave out a later tick as easily as a veto. Before signing, perhaps a notice: verdicts count only from a reach holding a tick w after the first tick that reached the proposal, which no author can backdate. But a tick is whatever the time commons' orderer makes, and it can make w back to back, so a notice needs ticks the landing's maker and the author don't control: ticks themselves certified by others, or a count of distinct tick makers. Not drafted. Until then, judges sign last and members pause |
| O28 | Should a verdict also name the heads of the commons its evidence read? | Answered (P78): no. A ticking time commons would make every verdict stale at each tick. Those heads are judged where it lands (A56), and its first pin settles them (P80, A143) |
| O29 | Should the kernel define a proof lighter than a reach, and on whose word: each block's maker (reach indexes, a lie provable by two paths), witnesses who sign answers, or the group's own checkpoints? | Not yet ([proofs](proofs.md) §10). If so, reach indexes in every block and verdict: they fail closed wherever citation matters. Three format changes and a second checker |
| O30 | May a group prune history behind a checkpoint it decided, so later proofs start there and trust the charter's rule for what came before? | As retiring a hash does (formats §2). It trades what an outsider can check for size, and the strength report would have to say so. Not drafted |
