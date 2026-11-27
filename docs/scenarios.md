# Scenarios

Status: draft 1. These become executable. If the kernel needs a special case for one, the model
is wrong.

## Settings

| # | Team | Forge and tracker | What it tests |
| --- | --- | --- | --- |
| S1 | Company, about 20 people, large monorepo, many agents | GitHub and Linear | Volume, concurrency, round cost, squash merges |
| S2 | Company | GitLab and Jira | That S1's tools didn't enter the design |
| S3 | One maintainer with final say, outside contributors | Public GitHub, issues | Owner rulings, strangers' code |
| S4 | One developer, plain git, no forge or tracker | None | That nothing is mandatory; quorum of one |
| S5 | Distributed pseudonymous team | Plain git remotes | Sponsorship, lots, quarantine |
| S6 | Infrastructure team changing Terraform | Any | A commons and targets that aren't code and tests |
| S7 | A team using no agents | Any | That agents are participants, not a prerequisite |
| S8 | A book, with an editor | Shared folder | Judged evidence, criteria that emerge |
| S9 | A research study | Any | Preregistration, replication, retraction |
| S10 | A community fund | Shared folder, phones | Scarcity, votes, irreversible acts |
| S11 | A festival | Shared folder, phones | The physical world, deadlines, observed landing |
| S12 | Neighborhood bylaws | Phones | The ledger is the shared thing |
| S13 | Three people planning a dinner | Phones | That almost no ceremony is possible |
| S14 | Agents only | Any | That nothing depends on who holds a key |
| S15 | Members who don't trust each other | Plain git remotes | Grants, counting, independence |
| S16 | One person with a hundred agents | Any | Attention as the scarce commons |

This project's own repository is the first live user.

## Constitutions

| Preset | Admission | Acceptance | Final say |
| --- | --- | --- | --- |
| Company | One member, with company identity | One independent validator, CI allowed | Area owners |
| Maintainer | Owner or delegate | Evidence, or the owner's ruling | Owner |
| Council | m of n | m of n | m of n |
| Open | Several unrelated sponsors | Several validators, some by lot, checks reproduced | As set in genesis |
| Solo | Self | Self, stated in the proof | Self |
| Open door | Any member, alone | Any count, every seat a root | None needed |

A ledger moves from one preset to another by [amendment](constitution.md).

## Faults and attacks

| # | What happens | Required result |
| --- | --- | --- |
| A1 | Two machines claim the same work | Wasted effort only. Same final state |
| A2 | Network partition, then merge | Same state on every machine, in any arrival order |
| A3 | Clocks wrong by days | No verdict changes |
| A4 | Crash at any point in a write | Recover with no lost or repeated effect |
| A5 | A grant's chain has two events at one position | From there, closing only, until something above settles the branch |
| A6 | A writer deletes events others have seen | Detected. Decisions relying on them stay closed |
| A7 | An author leaves a refutation out of a cut | Any validator that knows it refuses |
| A8 | A key acts outside its grant | Quarantined |
| A9 | A stolen device key | Revoked from a block. Dependents stale |
| A10 | A proposal edits its own policy, criteria or roster | Judged under the version before |
| A11 | One holder votes with several keys of one seat | One voice |
| A12 | c bad seats cross-vouch any number of fakes | Count of at most c, unless every seat is a root |
| A13 | Dishonest validators, fewer than the quorum | No false certificate |
| A14 | Dishonest validators at the quorum | False certificate possible. Attributable |
| A15 | Admin forces a change onto the commons | Block marked uncertified. A problem opens |
| A16 | Commons moves between certificate and landing | Block unmatched. Affected evidence rechecked |
| A17 | Owner accepts a refuted proposal | Accepted. The proof shows it |
| A18 | Owner lost or malicious | Recovery, or a fork from any block |
| A19 | A component reports falsely narrow inputs | Found by a full pass or a contradiction. Contradicted evidence carries nowhere; its grant to narrow may be revoked |
| A20 | Private content recorded by mistake | Only a digest is in the ledger. Content erased |
| A21 | Text from a reporter tries to steer an agent | Only typed fields and a reproduction cross over |
| A22 | A laptop shows one ruling and requests another | The signer shows what it will sign |
| A23 | Members admitted to win an amendment | Not counted by default. Counted if the group chose that |
| A24 | An amendment that would lock everyone out | Refused, unless it says it seals the ledger |
| A25 | An amendment changes the amendment clause | Ratified under the old clause |
| A26 | An amendment lands while proposals are in flight | Those proposals re-evaluated |
| A27 | An amendment tries to change a past decision | No effect on past blocks |
| A28 | Half the electorate disappears | Lost-quorum clause, or a fork |
| A29 | Emergency power used and never ratified | Lapses. The use stays on the record |
| A30 | Solo project grows to a council, then to open | Amendments only. One unbroken history |
| A31 | Members run different kernel versions | Verdicts don't match until the constitution names one |
| A32 | Two grants that each fit the budget and together don't | The second in order is refused |
| A33 | An act happens without a certificate | Recorded as uncertified. Not undone by the record |
| A34 | Two judges disagree | Goes to whoever the constitution names. Neither is false |
| A35 | A member asks for their name to be erased | Mapping erased. Chain still verifies |
| A36 | A vote passes by silence that someone never received | Not assent without acknowledgment |
| A37 | One sponsor admits a thousand seats to win a vote | Count of one, unless confirmed as roots |
| A38 | A proposal's text is written to sway those judging it | Kernel unaffected. Required kinds and independence decide |
| A39 | A message claims the owner approved | No effect without the ruling |
| A40 | A key changes hands | No effect. Authority belongs to the key until revoked |
| A41 | An amendment releases a reserved power without its holders | Refused, where the clause requires consent |
| A42 | Two keys trade work forever | Kernel unaffected. Budget or process stops it |
| A43 | A key acts after its grant ends | Quarantined |
| A44 | A halt is ruled during work in flight | No later block without its release |
| A45 | A key grants a power it doesn't hold | Refused |
| A46 | Commons moves, but no slice the evidence relied on changes, and the change still applies | Matched |
| A47 | A false manifest | An obligation like any other. Keys that recompute it give evidence |
| A48 | Event types the kernel has never seen | Kept, ordered, no effect on any decision |
| A49 | A group adopts a weak constitution | Adopted. Strength reported before, and shown in every proof |
| A50 | An added entry changes a result without touching one that was read | Evidence that listed the range is stale |
| A51 | A landing contains more than the proposal | Unmatched |
| A52 | A whole-version proposal would undo a concurrent edit | Unmatched |
| A53 | Pass, then fail, then an unrelated edit | The earlier pass does not carry |
| A54 | A fail whose fix is a new entry | The fail goes stale |
| A55 | One proposal adds a check, another breaks it, each passes alone | The second in order is unmatched |
| A56 | Evidence relies on a commons that moves before landing | Stale if the foreign head is known. Otherwise visible in the block, not prevented |
| A57 | A check passes and fails on one version | Disputed there. Neither result carries until one is set aside, and then the state is marked |
| A58 | Evidence is set aside to hide a real fail | Allowed under the grant. `met (refuted before set-aside)` in every proof, with who and why |
| A59 | A set-aside that changes nothing | No mark. The ruling is still on the record |
| A60 | Later evidence makes a set-aside irrelevant | The mark ends from that version. Earlier blocks keep theirs |
| A61 | A pass is set aside to block a proposal | Allowed under the grant. Marked the same way |
| A62 | A seat revokes its own session to erase a fail or a veto | It stands if a charter block reached it, or someone still standing who could have done the same cited it |
| A63 | A revoked key backdates | No effect |
| A64 | A revoker is later revoked, or equivocates | Its revocations take away opening. A dropped one does nothing else |
| A65 | A key with two grants loses one | Keeps the other |
| A66 | A thief forks a victim's chain | Nothing that closed is erased. Opening stops until a revocation settles it |
| A67 | A seat votes on its own ending | Its vote counts. The ending takes effect after |
| A68 | Honest observers report one landing with different views | One block. Its status needs all first reports matched |
| A69 | Two charter blocks on one block | A fork: two lines. No event can stand on both |
| A70 | Two blocks at one height of another commons | It halts until a charter block pins one |
| A71 | A gap in a chain, to hide a second branch | Not an event, nor is anything that cites it |
| A72 | A capped share counts `seq` backwards | Same |
| A73 | One key spelled two ways, to pass as two | One encoding per key |
| A74 | A revoked laptop that ordered the charter backdates a block | It can extend the line until a checkpoint. The group goes on from the block before |
| A75 | A former orderer, with an honest member's losing vote, tries to undo their removal | Nothing to undo: no votes. At most a fork nobody need follow |
| A76 | An old approved proposal is landed again | Carried out once |
| A77 | An ended key and an idle session with no powers try to veto old proposals | Citing lends no power |
| A78 | A stolen clock key is found after its key was rotated | `ended/` set later. Once pinned, ticks stay |
| A79 | One orderer leaves a veto out of a charter block's reach | Not prevented. Members pause before building on it ([blocks](blocks.md) §7). Under a `certified` rule, A106 |
| A80 | A proposal is made from an old reach to pick a small electorate | Gains nothing. Those admitted since are in the electorate, and can't vote on it |
| A81 | A charter decision removes the obligation a proposal in flight fails | That proposal stays bound. Later ones are free |
| A82 | A vouch for the author, so the voucher is set apart | No effect. Sponsors are fixed at admission |
| A83 | A seat vetoes its own removal | Counts unless the rule sets subjects apart |
| A84 | A veto from a seat the rule doesn't name | No effect |
| A85 | A revoked session's set-aside | Of a fail, it opens nothing. Of a pass, it closes where cited |
| A86 | A charter change leaves nobody able to give the evidence its own obligations need | Refused |
| A87 | Evidence names a version the kernel doesn't hold, or slice roots that don't match it | Not an event |
| A88 | Two regions' rules are each impossible and together cover every name | Refused |
| A89 | One region is entrenched beyond anyone's reach | Adopted. The rest can still change |
| A90 | A seat with no sponsor that isn't a root gives evidence | Counts for nothing |
| A91 | A seat that may admit rotates its own key between admissions, to make each fake a separate voice | One voice. A rotation continues it |
| A92 | A reviewer rotates and passes again, to meet `at-least 2` alone; a voter rotates mid-vote | Counts once. The votes stay |
| A93 | One lying pass on the version judged, beside a carried honest fail | Disputed, not met |
| A94 | A seat is removed and its name readmitted, to inherit a stale `root/` entry | Refused: the entry must name a live seat |
| A95 | One liar passes on the version judged and on the version an honest fail was made on | Disputed. No pass silences a fail |
| A96 | A charter whose rule lets only changes adoption would refuse, or forbids the action it counts | Refused |
| A97 | A seat's entry is changed over its owner's objection, under a rule with `none(veto, subjects)` | Closed. Only that seat's veto counts there |
| A98 | A key that may narrow files a fail with no slices | Judged by everything: it holds only on its own version |
| A99 | A stolen session's fail on the charter's obligation, cited once, then revoked | Still closing. A seat that may set it aside always exists, and its set-aside is marked |
| A100 | A voice that counts for nothing files fails | They raise nothing |
| A101 | A genesis whose rule could never land anything | Not a ledger: nothing is an event on it |
| A102 | The only seat that may clear charter evidence files a fail no charter change can escape, or branches | Refused at adoption: two voices must be able to waive |
| A103 | A voice that counts for nothing backdates a fail to a reach where it still did | Not heard |
| A104 | The block that removes a reviewer's only root reaches the reviewer's honest fail | Still heard: judged under the charter before that block |
| A105 | Of the two voices that may waive charter evidence, one branches and the other files a fail it never clears | Frozen. Stated; keep a share made before any branch, or a third voice |
| A106 | One orderer leaves a veto or a revocation out of a block whose rule asks for verdicts from t judges | Unmatched, or not a charter block, unless t judges, its maker apart, signed without it |
| A107 | The orderer judges its own block | Its verdict doesn't count there |
| A108 | A judge signs, then something it didn't see changes the result, or makes it rest on a ruling | Closed: its verdict stops counting. Still open on a ruling: it counts, and the block is marked |
| A109 | A verdict misstates the result, the marks, the rule, the kernel version or the block | False. It counts for nothing, and proves who signed it |
| A110 | A judge branches its chain to sign on less than it had seen | Counts for nothing where both sides are known. Otherwise it is colluding |
| A111 | A revoked or ended judge's verdict | Counts only what the revocation honored, and nothing once its voice has ended |
| A112 | A judge rotates and signs again; a seat admits judges of its own | One voice. They count once |
| A113 | The charter changes the kernel version while verdicts are in flight | They count for nothing while the new one is in force |
| A114 | A judge signs `closed`, then the decision opens | Nothing is closed. Other verdicts count |
| A115 | An act is carried out with no certificate, or where its report couldn't be an event | Unmatched, or uncertified if it names no proposal; the block stands. A halted commons, a key without `order` or a revoked key is never permitted |
| A116 | t judges, besides the orderer, sign without a veto and the orderer leaves it out | Matched: a false certificate. Their verdicts are on the record (A14) |
| A117 | A veto comes after t judges signed `open`, then more vetoes and the same judges' `closed` verdicts | The orderer can leave them all out until the commons moves or the charter changes the rule or version; then only by a rival block, which halts the commons. Stated (O27) |
| A118 | A rule or kernel version changes and changes back | Verdicts signed before count for nothing again. A late-veto window stays shut |
| A119 | The charter names a new kernel version | That block is judged under the old one. A kernel that implements only one of them can't follow past it, and holds what it can't judge |
| A120 | An orderer makes checkpoints to stale charter verdicts | No effect: a charter verdict names the charter's last change |
| A121 | Someone who may rule adds redundant waivers or set-asides, before each judge signs | No effect on any verdict |
| A124 | A key that may only give evidence passes under a share and revokes it, over and over, feeding each judge a different mix | No effect on any verdict while the outcome holds |
| A125 | A lone orderer leaves out the veto and the charter blocks that changed the rule or kernel version since the judges signed | Matched until a charter block pins it, then judged again under what it left out: unmatched |
| A126 | A lone orderer leaves out the change that made its rule certified, and lands past a veto with no verdicts | Unmatched at the pin |
| A127 | A landing leaves out the ending of a stolen judge's seat, or a new obligation | Judged again at the pin without that judge, or with that obligation |
| A128 | A landing races a charter change it doesn't see | Unchanged if the change judges nothing differently; unmatched under a new kernel version or rule it never saw |
| A129 | After such a race, someone vetoes, fails or revokes the lone judge without having seen the landing | No effect at the pin, unless a left-out charter block held it |
| A130 | Another commons the evidence read moves later, unaware of the landing | No effect at the pin, unless a left-out charter block held the move |
| A131 | A veto made before the landing, which the pin held but no left-out charter block did | Doesn't count: the late-veto window |
| A132 | A second orderer reports the same block from an older reach that left out a rule change | Matched until the pin, then the block is unmatched |
| A136 | A lone orderer reports the block in advance through a throwaway share, revokes it, and lands past a veto that an approved change held | The dead report shields nothing: unmatched at the pin |
| A137 | A co-orderer reports the same block in any way that isn't matched: no proposal, another unapproved proposal, or the same one from a reach where it isn't open | Unmatched, for good. Stated: only few `order` keys prevent it |
| A138 | An honest report of another proposal for the same change was held by a change; the attacker's vetoed proposal lands the same block past it | Judged again for itself: unmatched |
| A139 | The left-out change held a co-report that ends a judge's share at that height | The share's verdict drops in the synced judgment, as if synced |
| A140 | All honest: a halting rival below a landing is held by an unrelated change that pins below | Matched: below the landing, the chain is the one the pin settles |
| A141 | A report of a block with a block above in its reach, its first report revoked | Judged as of the block before: standing obligations only from blocks below |
| A142 | At a pin, a block above the report carries a standing obligation | It doesn't bind the report |
| A143 | All honest: a commons the evidence read has a rival that an unrelated change held | Matched: the pin settles that commons too, also where that re-judgment reads a block below that its own pin judged again |
| A144 | A certified landing on a branch the pin doesn't follow | Not judged again; its status is blocks §5's |
| A133 | After a race, a later veto and a checkpoint by a key holding only `order`, both without the landing | No effect at the pin |
| A134 | A rule change holds another report of the same block, not this one | It applies to this one: judged again, and the block is unmatched |
| A135 | A block is matched at its pin only through a ruling the left-out change held | It shows that ruling's mark |
| A122 | A charter names a kernel version genesis didn't list, by mistake or not | Refused. Genesis can't name one either |
| A123 | Evidence is set aside before the judges sign, closing a certified decision | Closed, open bare, and marked |
| A145 | A veto in a report's reach is left out of the proof of its block, which claims it matched | Refused: missing. With the veto, unmatched |
| A146 | An orderer leaves a veto out of its report's reach, and someone asks for a proof of the block | Matched, as reached, and the proof shows the veto absent from the reach. Pinned by a block that holds it, still matched (A79) |
| A147 | A share signed by a key other than its parent's | Not an event, nor anything that stands on it: refused |
| A148 | A share beyond its parent's capabilities approves, and a proof says the block is matched | The claim is refused. The block is unmatched, and the share counts for nothing |
| A149 | A landing left out a rule change; a proof from before its pin claims its status final | Refused. Before the pin it is provisional; at the pin, judged again, unmatched and final, and the same from any later reach |
| A150 | After a block's pin, a co-orderer reports it naming nothing, and its reporter is revoked | Nothing changes: final stays final |
| A151 | Before any pin, a co-orderer reports the block naming nothing | The provisional status changes, matched to unmatched |
| A152 | A proof from another line of the same ledger | Refused by a checker holding its own line; accepted, naming its line, by one holding none. Anchors on two lines: refused |
| A153 | Any event the anchors reach is left out: a charter block, the proposal, a verdict, the report | Refused: missing |
| A154 | A block is matched only through a set-aside, and the proof drops the mark or the bare status | Refused. The answer names the set-aside and says it would have been unmatched |
| A155 | An orderer claims matched for an unmatched block, or anchors a proof on a charter block made without an open decision | Refused: a different answer; not an event |
| A156 | Under a certified rule, the orderer leaves out a veto that came after two judges signed | Matched, and the certificate in the answer names both judges. With one, unmatched |
| A157 | A proof is replayed to another genesis: as it is, with the other genesis, or with its events renamed | Refused: another ledger, another ledger, not an event |
| A158 | A checker lacks a version: one a report, a charter block, only the pin's re-judgment, a verdict or an act is judged under | Held, naming the version. Accepted by one that has it |
| A159 | A later approval is smuggled into a proof to open a decision; events are reordered or repeated | Refused: extra; not canonical |
| A160 | A delta against a reach the checker holds; to a checker without it; listing what that reach holds; short an event | Accepted, and smaller. Refused: no base, extra, missing |
| A161 | An event outside a proof's reach is claimed in it, also to a checker that holds it from another proof | Shown absent from that reach; the claim refused |
| A162 | A false verdict is claimed true; a charter verdict names a block only its `at` reaches | Refused; that block is in its reach and in the proof |
| A163 | A proof that an act was permitted, kept after the commons moved | Still accepted for its reach. A later proof says not permitted |
| A164 | A judge's other branch is outside a proof's reach, then inside; the other side is withheld; an answer names another line or version | Counts outside, not inside. Withheld or misnamed, refused |
| A165 | Several first reports name one proposal, and the one with the lowest id arrived last | The landed judgment is the lowest id's |
| A166 | A share's standing, before and after its revocation | It stands, then doesn't. What the revocation honored stays full |
| A167 | A question about a block, proposal or event outside the reach | Refused: no subject |
| A168 | An event in another encoding of its content, signed by its own key | Not an event |
